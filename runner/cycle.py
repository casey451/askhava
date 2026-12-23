"""One runner cycle (BUILD_BRIEF.md:205-292). The outside world comes in through Env."""

from __future__ import annotations

import copy
import json
import re
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, Protocol, cast

from runner import api_death, lanes, model_window, outbox, proof, state as st, verify, wip
from runner.state import State

MAX_ATTEMPTS = 3  # BUILD_BRIEF.md:540; one more only through a plan-fix re-queue (D-677); FIX-MAIN re-arms (D-1099)
HOURLY = timedelta(hours=1)
FABLE = "fable"  # the kit/tasks.json `models` key that names Fable; absent, no attempt runs on it (D-4761)
FABLE_OFF = "fable_fallback"  # a task entry's record that Fable refused it or hit its limit: Opus from then on
WAIT_RESULTS = ("merge_pending", "not_done", "check_failed", "no_changes", "unreviewed_head",
                "branch_updated", "update_conflict", "update_push_failed")
# Stage C (D-620, D-891): a reviewed head that fell behind main is brought up to date by the runner's own
# update merge. A real conflict is never resolved by the runner: it hands the branch back to a worker on the
# same attempt (a resync), at most RESYNC_LIMIT times per attempt; past that the attempt fails.
RESYNC = "resync"  # the result of a conflict handed to a resync worker (D-891)
RESYNC_LIMIT = 2  # resyncs per attempt before a conflict fails the attempt (D-891)
UPDATE_CONFLICT = ("merging main into the task branch conflicts in {paths} again after {limit} resyncs in this attempt, "
                   "so this attempt fails and the next one starts from the branch with main merged in, or fresh from "
                   "main when that still conflicts (D-583, D-620, D-891)")
RESYNC_CLOSE = ("Closed by the runner: merging main into this branch conflicts in {paths}, and auto-merge was on. A "
                "worker merges main in on the same attempt and the merge is reviewed again before it is pushed; the "
                "runner then opens a fresh pull request (D-891).")
UPDATE_PUSH_LIMIT = 3  # rejected update-merge pushes (not races) before the attempt fails (D-620)
UPDATE_WAIT = timedelta(hours=2)  # how long an update merge git cannot make waits before the attempt fails (D-620)
# A branch whose update merge has waited this long (`update_waiting_since`) no longer holds the merge line:
# it still retries its own update until UPDATE_WAIT fails it, but the next branch gets the turn (D-3418).
MERGE_LINE_STUCK = timedelta(minutes=30)
# A turn holder that neither merged nor got a new head for this long gives up the turn (D-3418, D-7600): Ci takes
# 60 to 65 minutes, Governance 5 to 9 more and auto-merge lands within minutes after, so 150 minutes is about
# twice a normal turn and past the longest job limit in ci.yml (E2e, 120), while a check that never runs or a
# red ruleset check can no longer block the line for good.
MERGE_LINE_TURN_LIMIT = timedelta(minutes=150)
# However often its branch gets a new head, a turn ends this long after it began (D-4392): a holder whose update
# keeps being overtaken by `main` cannot keep the turn forever either. Two limits.
MERGE_LINE_TURN_CAP = timedelta(minutes=300)
# The merge train (D-4281): while the turn holder's head runs its checks, the next "line" task's reviewed head
# merged with that head is tested ahead on a throwaway ref `claude/train/<task>-<head first 12 hex>` that T640's
# `Ci` counts as proof for the task's real update merge. At depth 3 (D-5018) the "line" task after that one is
# tested the same way on the second car's tip, `claude/train/<task>-<that tip's first 12 hex>`. Depth 3 at most;
# a ref over TRAIN_MAX_AGE old (by its commit's committer time) is deleted on the next merge-line pass.
TRAIN_DEPTH_MAX = 3
TRAIN_MAX_AGE = timedelta(hours=6)
RULESET_ONLY_CHECKS = ("Governance",)  # required by the repository ruleset, not by verify.REQUIRED_CHECKS (D-483, D-494)
UPDATE_STUCK = "the branch could not be brought up to date with main for {wait}: {why} (D-620)"
UPDATE_CLOSE = ("Closed by the runner: this branch could not be brought up to date with main, and auto-merge was on "
                "({why}). The next attempt continues this branch with main merged in, or starts fresh when that "
                "still conflicts (D-620).")
NO_FREE_LANE = "no_free_lane"  # a run whose lane is busy or above the lanes in use, with nothing else to do (D-620)
# An empty hand-in (no commits on top of main): GitHub opens no pull request for it, so it can never
# merge. Only a cleanup task may legitimately find nothing to change (D-551).
NO_CHANGES = "no changes: the hand-in has no commits on top of main (only a cleanup task may hand in nothing, D-551)"
# A branch push rejected as not a fast-forward is the attempt's fault, never the credential's (D-583).
PUSH_NOT_FAST_FORWARD = ("branch push rejected as not a fast-forward: the remote task branch has commits this attempt "
                         "did not build on (the next attempt starts from it, D-583)")
REQUEUE_HINT = 'run `python3 -m runner --requeue <task> --reason "..."` (D-583)'
UNREVIEWED_MERGE = ("merged head {head} is not the reviewed head {reviewed}: work nobody reviewed was merged, so main "
                    "is red and FIX-MAIN reverts it (D-583, D-584)")
UNREVIEWED_HEAD = ("pull request head {head} is not the reviewed head {reviewed}: commits were pushed after the review, "
                   "so auto-merge is refused for it; the next attempt continues the branch and is reviewed again (D-584)")
UPDATED_HEAD = ("pull request head {head} is the reviewed head {reviewed} updated from main, but auto-merge is off and the "
                "runner turns it on only for a reviewed head; the next attempt continues the branch (D-584)")
UNREVIEWED_CLOSE = ("Closed by the runner: head `{head}` is not the head its review approved, and auto-merge was on, "
                    "so it could have merged unreviewed work. The next attempt continues this branch and is reviewed again (D-584).")
HEAD_UNPLACED = ("unchecked merge: merged head {head} (merge {merge}) could not be checked against the reviewed head "
                 "for {wait}; a person must look at that merge, then re-queue the task with --requeue (D-584)")
HEAD_CHECK_WAIT = timedelta(hours=2)  # how long a merged head git cannot place waits before it is BLOCKED (D-584)
# A lease whose session is a backup-runner run (`actions-<run id>`, backup-runner.yml) is freed early once that
# run has been completed for DEAD_RUN_GRACE without handing in (dead_sessions, D-3417).
ACTIONS_SESSION = re.compile(r"^actions-(\d+)$")
DEAD_RUN_GRACE = timedelta(minutes=10)
# The marker the runner's GitHubEnv puts in an auto-merge closing comment (runner/github_env.py DROP_MARKER).
DROP_MARKER = "<!-- laftly-runner: closed to drop auto-merge (D-584) -->"
# The BLOCKED reasons that are not the task's own fault, the only ones `--requeue` lifts (D-583).
REQUEUABLE = ("branch push rejected", "no head to push", "permission blocked", st.PROOF_MISSING, "unchecked merge")
# `--requeue T### --plan-fix D-###`: one more attempt for a capped task after a logged plan fix (D-677).
PLAN_FIX_ID = re.compile(r"^D-\d{3,}$")
# A worker's report that only a plan change can unblock its task (D-2859): the outcome `plan_gap`, which
# `--after` also reads from a `tests_failed` log that opens with PLAN_GAP_MARKER (the line kit/prompts/TEMPLATE.md
# has the worker write) or, as a narrow fallback, whose first sentence (up to the first ". " or line end) says
# "a/the plan change must" or "<T###|it|this task|the task|;|:|,> needs a plan/harness change|task|fix" (or
# "needs plan/harness fix") with no hedge in that sentence (PLAN_GAP_HEDGES: a negation, "but", "thought", "if",
# "goal", "says", a quotation mark or backtick), so a denial, a doubt or a quoted task goal never matches. The attempt
# counts and the task is BLOCKED with a reason opening with PLAN_GAP_REPORTED and an outbox item `T###-plan-gap`.
PLAN_GAP = "plan_gap"
PLAN_GAP_MARKER = "PLAN GAP:"
PLAN_GAP_PHRASES = re.compile(
    r"\b(?:a|the) plan change must\b"
    r"|(?:^|[;:,]\s*|\b(?:T\d{3,}|it|this task|the task)\s+)needs (?:a )?(?:(?:plan|harness) (?:change|task|fix)|plan/harness fix)\b",
    re.IGNORECASE)
PLAN_GAP_HEDGES = re.compile(
    r"\b(?:not|no|never|but|thought|thinks?|if|whether|maybe|might|goal|says|said)\b|n't\b|[\"`\u201c\u201d]", re.IGNORECASE)
PLAN_GAP_SENTENCE_END = re.compile(r"\.(?:\s|$)|\n")
PLAN_GAP_REPORTED = "plan gap reported"
# The worker's ownership-first report (D-4720): `PLAN GAP: outside ownership: <path>, <path>`; the paths land in
# the task's `plan_gap` record as `paths`.
OUTSIDE_OWNERSHIP = re.compile(r"PLAN GAP:\s*outside ownership:\s*([^\n]+)", re.IGNORECASE)
# A session whose reviewer still ends with `REVIEW-VERDICT: FINDINGS` after step 4's findings round (D-4720): it counts
# exactly as `tests_failed` (record_failure); its head may be kept on a WIP ref (_keep_wip).
REVIEW_FAILED = "review_failed"
# A session stopped at its worker attempt budget (D-6028): the attempt counts and the task is BLOCKED at once with a
# reason opening with OVER_BUDGET_REASON (record_over_budget) and an outbox item `T###-over-budget-a<n>` (D-6101);
# only a `--plan-fix` requeue lifts it (plan_fix_precheck), never a plain `--requeue` (D-6035). FIX-MAIN's counts
# as an ordinary failure (D-6101).
OVER_BUDGET = "over_budget"
OVER_BUDGET_REASON = "over budget"
# A second red hand-in suite (T888, D-6028): counted exactly as `tests_failed`; its head is kept as kind `review`.
SUITES_FAILED = "suites_failed"
# A failure log naming test weakening or protected-path tampering: such a head is never kept on a WIP ref (D-4720).
# `tamper` counts only as a whole word, never inside a name such as `browser_tamper.rs` (D-6869).
WIP_TAMPER = re.compile(r"weaken|assertions? removed|tests? removed|removed (?:an? |the )?(?:assertion|test)|protected[ -]path"
                        r"|(?<![\w-])tamper(?:s|ed|ing)?(?![\w-])", re.IGNORECASE)
WIP_KINDS = ("review", "plan_gap", "stopped", "blocked")  # a `wip` record's kinds (D-4720, D-6020)
WIP_PLAN_FIXED = ("plan_gap", "blocked")  # kinds a claim offers only after a later `--plan-fix` requeue (D-677)
# The log of the safety hand-in a session that stopped without handing in gets (backup-runner.yml, D-503); `after`
# may append "; the last pre-hand-in gate before it: ..." (D-6035). Its head is kept as kind `stopped` (D-6020).
SAFETY_HAND_IN = "session ended without handing in"
PLAN_GAP_KEPT = 600  # characters of the worker's report kept in the BLOCKED reason (the whole text goes to last_failure)


@dataclass
class WorkerResult:
    """What a worker session reports. 'outcome' is one of: submitted, tests_failed, review_failed (counted
    as tests_failed; the reviewer still found problems after the findings round, D-4720), suites_failed (a
    second red hand-in suite, counted as tests_failed, D-6028), over_budget (stopped at the worker attempt
    budget, D-6028), plan_gap (only a plan change can unblock the task, D-2859), usage_limit, permission_blocked, vendor_outage, api_error
    (the session died of an Anthropic API error before handing in, with nothing pushed, D-3443), or
    handed_off (the starting session does the work itself and calls `python3 -m runner --after`; the
    lease stays held). A crash is an exception, not a result. changed_paths, model_evidence,
    reviewer_evidence, usage and commits_ahead are read by the runner from git and the transcripts, never from what the worker
    says (BUILD_BRIEF.md:247-248). commits_ahead counts the head's commits that main lacks
    (`git rev-list --count main..head`): 0 is an empty hand-in, None unknown (D-551).
    """

    outcome: str
    changed_paths: list[str] = field(default_factory=list)
    model_evidence: list[str] = field(default_factory=list)
    reset_at: datetime | None = None
    log: str = ""
    branch: str = ""
    head_sha: str = ""
    reviewer_evidence: list[str] = field(default_factory=list)
    usage: dict[str, int] = field(default_factory=dict)
    commits_ahead: int | None = None
    # usage split by role (D-3305): {"worker": {"tokens", "turns"}, "reviewer": {...}}; empty when not read.
    usage_split: dict[str, dict[str, int]] = field(default_factory=dict)


class Env(Protocol):
    """The runner's outside world.

    push_state(new, base) writes kit/state.json to claude/kit-state and returns False when the
    push is rejected. The real Env fetches and retries when only inbox/outbox files moved and
    returns False only if the state itself (the lease) changed (K0 review N2).

    update_state(transform) reads the state fresh, applies transform (State -> State, or None to
    give up) and pushes the result, reading and applying again up to 5 times when the push loses a
    race; it returns the state it pushed (the fresh state when transform changed nothing) or None.
    The transform re-checks its own preconditions on the fresh state each time (D-515).
    """

    def read_state(self) -> State: ...
    def push_state(self, new: State, base: State) -> bool: ...
    def update_state(self, transform: Callable[[State], State | None]) -> State | None: ...
    def read_inbox(self) -> list[tuple[str, str, str]]:
        """New inbox files as (file id, outbox id, text); they stay until ack_inbox."""
        ...

    def ack_inbox(self, file_ids: list[str]) -> None:
        """Move the files to inbox/done/; called only after the state recording them was pushed."""
        ...

    def pr_for(self, task_id: str) -> dict[str, Any] | None: ...
    def gate_body(self, gate: dict[str, Any]) -> str: ...
    def run_worker(self, task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> WorkerResult: ...
    def read_nightly(self) -> dict[str, Any] | None:
        """kit/nightly.json from claude/kit-state (written by nightly-main), or None."""
        ...

    def main_head(self) -> str:
        """The current SHA of origin/main."""
        ...

    def smoke_main(self) -> tuple[bool, str]:
        """Run scripts/smoke.sh on main's head with the runner's own tool run: (green, head SHA). The real Env
        also sets `smoke_timed_out` (D-1178), `smoke_source` and `smoke_seconds` (D-2028), read with getattr."""
        ...

    def main_checks_green(self, head: str) -> bool | None:
        """Whether `Ci`, `Twin` and `Ally` all passed on that commit of main (None when unknown)."""
        ...

    def in_main(self, sha: str) -> bool | None:
        """Whether the commit is origin/main's head or one of its ancestors (None when git cannot say)."""
        ...

    def push_branch(self, branch: str, head_sha: str) -> bool:
        """Push the reviewed task branch (never force); called only after the review record is pushed."""
        ...

    def hand_in_merge(self, branch: str, reviewed: str) -> dict[str, Any]:
        """The update merge of main into a reviewed head that is behind main, built and checked as stage C
        builds it but not pushed (D-2798): {"status": "built" (with "sha", "main") | "current" |
        "conflict" (with "paths") | "error" (with "why")}. Optional: an Env without it pushes the reviewed
        head unmerged, as before."""
        ...

    def push_rejection(self) -> str:
        """The git output of the last rejected push_branch, '' when none or unknown (D-583)."""
        ...

    def reviewed_plus_main(self, reviewed: str, head: str, number: int) -> bool | None:
        """Whether a PR head holds exactly the reviewed work combined with main (GitHub's "Update branch",
        by merge or by rebase; never a merge that adds content of its own): True or False, None when git
        cannot say (D-584)."""
        ...

    def close_pr(self, number: int, body: str) -> bool:
        """Close a pull request (which also clears its auto-merge) and then comment on it; False when the
        close failed, and then no comment is posted (D-584)."""
        ...

    def prepare_branch(self, task: dict[str, Any], attempt: int, session: str) -> dict[str, Any]:
        """Make the local task branch the attempt works on before the worker starts: on top of origin's
        task branch (main merged in) when an earlier attempt pushed one, else from main; a new name when
        that branch's pull request was closed or merged or main does not merge cleanly. An open pull
        request with auto-merge on is closed first, while `session` holds the lease. Returns what it made
        ({"branch", "branch_ready", "base", "renamed_from"?, "dropped_pr"?, ...}), {} when nothing (D-583)."""
        ...

    def enable_auto_merge(self, branch: str, head_sha: str) -> tuple[bool, str]:
        """Find (or open, REST) the branch's PR and turn on squash auto-merge as the runner's own identity,
        so the merge starts workflows (pull_request.closed); returns (done, how or why not)."""
        ...

    def merge_main(self) -> str:
        """Merge main into claude/kit-state with a normal merge commit (BUILD_BRIEF.md Appendix B, K0 step 4)."""
        ...

    def update_branch(self, branch: str, reviewed: str) -> dict[str, Any]:
        """Merge main into a task branch whose head is the reviewed head and push it (stage C, D-620):
        {"status": "current" | "pushed" (with "sha", "main") | "conflict" (with "paths") | "push_failed"
        (with "why") | "moved" | "error"}; runner/github_env.py documents each."""
        ...

    def update_merge_of(self, reviewed: str, head: str, number: int) -> bool | None:
        """Whether `head` is an update merge of the reviewed head: parents exactly the reviewed commit and
        a commit on main, tree the update merge's own (D-620); None when git cannot say."""
        ...

    def checks_on(self, sha: str) -> dict[str, str] | None:
        """{required check name: conclusion, or "running"} on that commit (REST, read only); None when
        the checks cannot be read (D-630)."""
        ...

    def text_at(self, sha: str, path: str) -> str | None:
        """The file's text at that commit, None when no such file is there; raises when git cannot read
        the commit (D-1869). Optional: an Env without it skips the owned-files check."""
        ...

    def files_at(self, sha: str, path: str) -> list[str]:
        """The files at or under `path` at that commit (`git ls-tree -r --name-only`), [] when none;
        raises when git cannot read the commit (D-1869). Optional, like text_at."""
        ...

    def run_status(self, run_id: int) -> tuple[str, str, str] | None:
        """(status, conclusion, updated_at) of a GitHub Actions run, read from its latest attempt (a re-run
        keeps the run id), or None when it cannot be read (D-3417). Optional: an Env without it frees a
        lease only when it expires."""
        ...

    def train_depth(self) -> Any:
        """kit/runner.json "train_depth" as read, None when missing or unreadable (`train_depth` reads it,
        D-4281). Optional: an Env without it runs no merge train."""
        ...

    def train_refs(self) -> list[dict[str, Any]] | None:
        """origin's `claude/train/*` refs as {"name", "task", "base" (A' first 12 hex), "sha", "at" (the
        commit's committer time, None when unread)}; None when they cannot be listed (D-4281). Optional: an
        Env without it neither builds nor deletes train refs."""
        ...

    def train_merge(self, name: str, task: tuple[str, str], base: tuple[str, str]) -> dict[str, Any]:
        """Build the update merge of the reviewed head `task` = (branch, sha) with `base` = (A's branch, A')
        and push it as a new ref `name` (a create, never forced; D-4281): {"status": "pushed" (with "sha") |
        "exists" | "current" | "stale" | "moved" | "conflict" (with "paths") | "push_failed" | "error"}."""
        ...

    def delete_train_ref(self, name: str) -> bool:
        """Delete origin's `claude/train/<task>-<12 hex>` ref `name` and nothing else (D-4281)."""
        ...

    def commit_at(self, sha: str, branch: str) -> str | None:
        """The committer time (ISO) of commit `sha`, fetching `branch` first when it is not local; None when
        unread (D-4383). Optional: an Env without it builds train refs whatever A''s age."""
        ...


@dataclass
class Config:
    graph: list[dict[str, Any]]
    models: dict[str, str]
    protected: list[str]
    shared: list[str]
    outbox_dir: Path
    session: str
    clock: Callable[[], datetime]
    stage_gate: Callable[[State], set[str]] | None = None  # stages whose exit test passed (D-486)
    pacer: Callable[[State, dict[str, Any], datetime], tuple[str, str | None, State]] | None = None  # scripts/pacing.py
    on_usage: Callable[[State, dict[str, Any], datetime], State] | None = None  # usage windows (scripts/pacing.py)
    owner_paths: tuple[str, ...] = ()  # .github/CODEOWNERS entries: a PR touching one waits for Casey (D-511)
    lanes: int = 1  # kit/runner.json "lanes": how many tasks may be in flight at once (D-515, D-620)
    # Reads the D-numbers on main's docs/decisions.md (None when unreadable). A claim reserves the
    # task's decision numbers only when this is set and returns a set (D-530).
    decisions: Callable[[], set[int] | None] | None = None
    # The stages whose named proof the runner records itself (runner/proof.py, D-551), and the check that
    # returns (the proof record, or None, and what the proof still waits for) for one of them.
    proof_stages: frozenset[str] = frozenset()
    stage_proof: Callable[[State, str], tuple[dict[str, Any] | None, list[str]]] | None = None
    # The lane a backup-runner run serves (RUNNER_LANE, from the workflow's gate); a run with one claims
    # only that lane. None (a manual or routine run) claims the first free lane (D-620).
    lane_hint: str | None = None
    # Whether a path is in the locked blueprint (scripts/check_plan_lock.py): a task owning one also owns
    # kit/plan.lock, so two such tasks never run side by side (D-620).
    locked: Callable[[str], bool] | None = None
    # The plan-health check run before a claim (scripts/plan_health.py checker, D-1350): the problems that
    # make a task's plan unsound to claim now ([] when sound). None skips the check.
    plan_health: Callable[[State, str], list[str]] | None = None
    # kit/runner.json "model_window" (runner/model_window.py, D-2225): while it is active every claim is
    # marked with its model, which the attempt's worker and reviewer then run on. None changes nothing.
    model_window: dict[str, Any] | None = None
    # kit/runner.json "claim_first" (D-2540): task ids tried before the other claimable ones, in this
    # order; ordering only (`claim_order`). Empty keeps the state order.
    claim_first: tuple[str, ...] = ()
    # kit/runner.json "order" (D-2591): "critical_path" tries the claimable ids with the longest chain of
    # open dependents first (`chain_lengths`); anything else keeps the state order. Ordering only.
    order: str = "state"
    # kit/runner.json "prefer_disjoint_crates" (D-3082): among claimable ids of equal priority, try first
    # the ones whose `app/` crates no task in flight shares (`lanes.crowded`). Ordering only; False keeps
    # the order without it.
    prefer_disjoint_crates: bool = False
    # kit/runner.json "exclusive_crates" (D-3269): a task that writes an `app/` crate a task in flight also
    # writes is not claimed (`lanes.crate_clash`), so two lanes never edit one crate's CLAUDE.md or api.rs
    # at once. False claims as before (the D-3082 preference still orders).
    exclusive_crates: bool = False
    # kit/runner.json "crate_cap" (D-3303): with exclusive crates, the most tasks in flight one crate may hold;
    # 1 is D-3269's hard exclusion. `crate_full(crate, held)` says the crate's `CLAUDE.md` has no room left,
    # which holds that crate to 1 whatever the cap (`lanes.crate_limit`); None counts no crate as full.
    crate_cap: int = 1
    crate_full: Callable[[str, int], bool] | None = None
    # kit/runner.json "smoke_ancestry_reuse" (D-3058): how many first-parent commits back the start routine may
    # stand on a real green smoke when every commit since is a DONE task's squash merge or a merge whose identical
    # tree passed Ci, Twin and Ally (D-3156; `st.ancestry_smoke`); 0 off.
    smoke_ancestry: int = 0


# Casey reviews code-owner PRs by day. Such a task is claimed only from 06:00 to 19:00 Arizona time
# (UTC-7, no daylight saving), so its PR is ready while he is awake and never holds the serial build
# overnight; at night the runner takes the next task that merges on its own (D-511).
OWNER_HOURS = (6, 19)
ARIZONA = timezone(timedelta(hours=-7))


def needs_owner(task: dict[str, Any], owner_paths: tuple[str, ...]) -> bool:
    """True when the task owns a path in .github/CODEOWNERS (a directory entry ends with "/")."""
    owns = [str(o) for o in task.get("owns", [])]
    return any(o.startswith(p) if p.endswith("/") else o == p for o in owns for p in owner_paths)


def owner_hours(now: datetime) -> bool:
    return OWNER_HOURS[0] <= now.astimezone(ARIZONA).hour < OWNER_HOURS[1]


def _by_day(cfg: Config, ids: list[str], now: datetime) -> list[str]:
    """Outside owner hours, drop the tasks whose PR needs Casey's review (D-511).

    Off while kit/runner.json sets "owner_review" to false (D-512): with no code-owner review on the
    ruleset, every task PR merges on its own after the Opus review and the required checks."""
    if not cfg.owner_paths or owner_hours(now):
        return ids
    graph = {t["id"]: t for t in cfg.graph}
    return [i for i in ids if not needs_owner(graph.get(i, {}), cfg.owner_paths)]


def attempt_model(task: dict[str, Any], attempts: int, models: dict[str, str]) -> str:
    """The task's own model first; from the second attempt Fable when `models` names it (D-4761), else Opus
    for a task named on any other model (D-2474: a Sonnet task that failed once moves up at once) and Opus on
    the last try (BUILD_BRIEF.md:540). A task whose entry holds FABLE_OFF (a Fable refusal or usage limit)
    runs on Opus wherever this would name the Fable model that record names (`from`, D-4770)."""
    fable = models.get(FABLE)
    if attempts >= 1 and fable:
        model = fable
    elif attempts >= MAX_ATTEMPTS - 1 or (attempts >= 1 and task["model"] != models["opus"]):
        model = models["opus"]
    else:
        model = str(task["model"])
    return models["opus"] if fable and model == fable and fable_is_off(task, fable) else model


def fable_is_off(task: dict[str, Any], fable: str) -> bool:
    """Whether TASK (a plan task merged with its state entry, or the entry alone) holds a FABLE_OFF record
    for the Fable model ID FABLE: a record names the one ID that refused or hit its limit (`from`), so the
    worker (attempt_model), the reviewer (reviewer_model) and _fable_limit agree after `models` names a
    new Fable ID: the new one gets its own try, and its own record (D-4770)."""
    return (task.get(FABLE_OFF) or {}).get("from") == fable


def with_fable_off(task: dict[str, Any], entry: dict[str, Any]) -> dict[str, Any]:
    """The picked plan task with its state entry's FABLE_OFF record, if any, so attempt_model sees it (D-4761)."""
    return {**task, FABLE_OFF: entry[FABLE_OFF]} if entry.get(FABLE_OFF) else task


def fable_off(state: State, tid: str, why: str, now: datetime, models: dict[str, str]) -> State:
    """Record that Fable refused TID or hit its usage limit (D-4761): this and every later attempt of TID runs
    on Opus, and so does its reviewer (`from` and `to` name the two model IDs for reviewer_model, D-4769).
    A record for the current Fable ID stays; a second call returns the state unchanged, so the choice is
    logged once. A record for an earlier Fable ID is replaced (D-4770)."""
    if fable_is_off(st.entry(state, tid), models[FABLE]):
        return state
    off = {"at": st.iso(now), "why": " ".join(why.split())[:160], "from": models[FABLE], "to": models["opus"]}
    return st.with_task(state, tid, **{FABLE_OFF: off})


def fable_limited(res: WorkerResult) -> bool:
    """A Fable attempt that ended at a usage limit: the `usage_limit` outcome, or an API death whose safe label
    reads as a rate limit (429 or rate_limit_error, api_death.label) (D-4761)."""
    if res.outcome == "usage_limit":
        return True
    found = api_death.label(res.log) if res.outcome == api_death.API_ERROR else ""
    return " 429" in found or "rate_limit_error" in found


def _fable_limit(
    state: State, task: dict[str, Any], res: WorkerResult, cfg: Config, model: str, now: datetime
) -> State | None:
    """An attempt whose worker or reviewer is on Fable, not one the model window chose, that hit a usage limit
    (D-4761, D-4770): the task goes back to QUEUED with its attempts unchanged and FABLE_OFF set, so the
    re-run's worker and reviewer are on Opus. None for any other end. Which of the two hit the limit is not
    known; either way Fable is off for the task."""
    tid = task["id"]
    fable = cfg.models.get(FABLE)
    if not fable or model_window.mark_of(task) or fable_is_off(st.entry(state, tid), fable):
        return None
    if fable not in (model, reviewer_model(task)):
        return None
    if not fable_limited(res):
        return None
    why = f"usage limit on {fable}"
    print(f"runner: fable: {tid} hit the usage limit on {fable}; it re-runs on {cfg.models['opus']}, no attempt counted (D-4761)")
    return st.with_task(fable_off(state, tid, why, now, cfg.models), tid, status=st.QUEUED)


def worker_model(task: dict[str, Any], attempts: int, models: dict[str, str]) -> str:
    """The model this attempt's worker runs on: the model window's when the claim was marked with one
    (`window_model`, D-2225), else attempt_model. `task` is the plan entry merged with its state entry."""
    mark = model_window.mark_of(task)
    return mark["model"] if mark else attempt_model(task, attempts, models)


def reviewer_model(task: dict[str, Any]) -> str | None:
    """The model the attempt's reviewer runs on: the window's mark when the task has a reviewer (D-2225),
    else the task's own `reviewer_model` (None: no review required). A reviewer on Fable runs on Opus once
    the task's FABLE_OFF record names that Fable model (`from`, its Opus `to`; D-4769, D-4770)."""
    mark, want = model_window.mark_of(task), task.get("reviewer_model")
    if mark and want:
        return str(mark["model"])
    off = task.get(FABLE_OFF) or {}
    return str(off["to"]) if want and off.get("to") and fable_is_off(task, want) else want


def with_claim_mark(task: dict[str, Any], entry: dict[str, Any]) -> dict[str, Any]:
    """The picked task with the claim's model window mark (D-2225): the one the claim just set or removed in
    `entry`, never one the task carried over from an earlier attempt's entry. Unchanged contents without one."""
    mark = model_window.mark_of(entry)
    return {k: v for k, v in task.items() if k != model_window.MARK} | ({model_window.MARK: mark} if mark else {})


def known_models(task: dict[str, Any], models: dict[str, str]) -> list[str]:
    """The full model IDs verify.check_model accepts: kit/tasks.json `models`, plus the window's model for
    an attempt claimed inside the window (D-2225)."""
    mark = model_window.mark_of(task)
    return [*models.values(), *([mark["model"]] if mark else [])]


def record_failure(state: State, task_id: str, reason: str) -> State:
    """A failed attempt: QUEUED for the next one, or BLOCKED at MAX_ATTEMPTS. A failed resync is a failed
    attempt too, so its `resync` mark goes (the retry then follows D-583, D-891)."""
    state = _without(state, task_id, "resync") if st.entry(state, task_id).get("resync") else state
    attempts = int(st.entry(state, task_id).get("attempts", 0)) + 1
    if attempts >= MAX_ATTEMPTS:
        return st.with_task(state, task_id, status=st.BLOCKED, attempts=attempts, reason=reason)
    return st.with_task(state, task_id, status=st.QUEUED, attempts=attempts, last_failure=reason)


def session_outcome(outcome: str, log: str) -> str:
    """The outcome `--after` hands on (D-2859): PLAN_GAP for a `tests_failed` whose log (the session's own
    `--log`, never a gate's output or a stored failure) opens with PLAN_GAP_MARKER, or whose first sentence
    matches PLAN_GAP_PHRASES with no PLAN_GAP_HEDGES; any other outcome unchanged. RUNNER_WORKER_CMD's result
    file does not pass through here: its command reports `plan_gap` itself (harmless: no session writes it)."""
    if outcome != "tests_failed":
        return outcome
    text = log.strip()
    if text.upper().startswith(PLAN_GAP_MARKER):
        return PLAN_GAP
    first = PLAN_GAP_SENTENCE_END.split(text, maxsplit=1)[0]
    return PLAN_GAP if PLAN_GAP_PHRASES.search(first) and not PLAN_GAP_HEDGES.search(first) else outcome


def record_plan_gap(state: State, task_id: str, report: str) -> State:
    """A failed attempt whose worker reported that only a plan change can unblock the task (D-2859).

    The attempt counts (the 3-attempt cap still holds), but the task is not put back on the same prompt:
    it is BLOCKED at once, with a reason opening with PLAN_GAP_REPORTED that STATUS.md lists under "Needs
    attention" (and an outbox item, _plan_gap_outbox), and the report kept whole as `last_failure` for the
    attempt after the fix. `--requeue T### --plan-fix D-###` lifts it once the plan fix has merged
    (plan_fix_precheck accepts it with attempts left); a plain `--requeue T### --reason` lifts a mistaken
    block while attempts remain (requeue_refusal). A `resync` mark goes, as in record_failure."""
    state = _without(state, task_id, "resync") if st.entry(state, task_id).get("resync") else state
    attempts = int(st.entry(state, task_id).get("attempts", 0)) + 1
    text = report.strip() or PLAN_GAP
    reason = (f"{PLAN_GAP_REPORTED}: {text[:PLAN_GAP_KEPT]}; fix the plan (the task's kit/tasks.json entry or prompt, the "
              f"decision in its `decisions` list), then run `python3 -m runner --requeue {task_id} --plan-fix D-### "
              '--reason "..."` (D-2859)')
    return st.with_task(state, task_id, status=st.BLOCKED, attempts=attempts, reason=reason, last_failure=text)


def record_over_budget(state: State, task_id: str, report: str) -> State:
    """An attempt stopped at its worker budget (D-6028): it counts, and the task is BLOCKED at once, below or at
    MAX_ATTEMPTS, with a reason opening with OVER_BUDGET_REASON and the report (the session's `--log`, its
    findings) kept whole as `last_failure` for the attempt after a `--plan-fix` requeue (D-6101). A `resync`
    mark goes, as in record_failure."""
    state = _without(state, task_id, "resync") if st.entry(state, task_id).get("resync") else state
    attempts = int(st.entry(state, task_id).get("attempts", 0)) + 1
    text = report.strip() or OVER_BUDGET
    reason = (f"{OVER_BUDGET_REASON}: {text[:PLAN_GAP_KEPT]}; split the task or fix the plan, then run "
              f'`python3 -m runner --requeue {task_id} --plan-fix D-### --reason "..."` (D-6028)')
    return st.with_task(state, task_id, status=st.BLOCKED, attempts=attempts, reason=reason, last_failure=text)


def _over_budget_blocked(entry: dict[str, Any]) -> bool:
    """Whether a task is BLOCKED by record_over_budget (D-6028): only a plan fix lifts it."""
    return entry.get("status") == st.BLOCKED and str(entry.get("reason") or "").startswith(OVER_BUDGET_REASON)


def _earlier_over_budget(before: dict[str, Any]) -> bool:
    """Whether an attempt before this one stopped over budget (D-6028, D-6089): a `requeues` entry whose `was`
    (kept by requeue_plan_fix) opens with OVER_BUDGET_REASON, or a history row marked `over_budget` (_free_marks)."""
    was = any(str(r.get("was") or "").startswith(OVER_BUDGET_REASON) for r in before.get("requeues") or [])
    return was or any(row.get("over_budget") is True for row in before.get("history") or [])


def _ending_outbox(cfg: Config, tid: str, res: WorkerResult, pair: tuple[dict[str, Any], dict[str, Any]], attempt: int) -> None:
    """finish's outbox step after `_keep_wip`: the plan-gap (D-6020) or over-budget (D-6028) item, naming only a
    WIP kept by this attempt. `pair` is the task's entry before and after this attempt. FIX-MAIN gets neither."""
    kept = pair[1].get("wip") or {}
    saved = kept if kept.get("attempt") == attempt else None
    if res.outcome == PLAN_GAP and tid != st.FIX_MAIN:
        _plan_gap_outbox(cfg, tid, res.log, saved)
    elif res.outcome == OVER_BUDGET and tid != st.FIX_MAIN:
        _over_budget_outbox(cfg, tid, attempt, pair[0], saved)


def _over_budget_outbox(cfg: Config, tid: str, attempt: int, before: dict[str, Any], kept: dict[str, Any] | None) -> None:
    """The outbox item `T###-over-budget-a<attempt>` (D-6028, D-6101: one per attempt, so a second stop is a new
    item): the attempt, its last progress note (already cleaned at `--renew`) and the kept WIP ref. A second stop
    (_earlier_over_budget) says a split or plan fix is due; that is advice only, MAX_ATTEMPTS still caps it."""
    notes = [p for p in before.get("progress") or [] if p.get("attempt") == attempt]
    note = str(notes[-1].get("note") or "") if notes else ""
    saved = (f"This attempt's work is kept on `{kept['ref']}` at `{kept['sha']}`; a `--plan-fix` requeue offers it to "
             "the next attempt." if kept else "No work of this attempt was kept.")
    advice = ("This is a second over-budget stop: a split or a plan fix is due, never a third requeue on the same plan."
              if _earlier_over_budget(before) else
              f'Split the task or fix its plan, then run `python3 -m runner --requeue {tid} --plan-fix D-### --reason "..."`.')
    body = (f"{tid} attempt {attempt} stopped at its worker budget; the task is BLOCKED (D-6028).\n\nLast progress "
            f"note: {note or '(none recorded)'}\n\n{saved}\n\n{advice}")
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-over-budget-a{attempt}", f"{tid}: over budget, blocked for a split or plan fix",
                        "blocked", body)


def _gap_paths(state: State, tid: str, report: str, now: datetime) -> State:
    """The task's `plan_gap` record with `paths` when the worker's report is `PLAN GAP: outside ownership: <path>,
    <path>` (its ownership check before any edit, D-4720); the state unchanged for any other report. A
    requeue drops the record again (`_without_reported_gap`), so the plan-health hold it resembles never sticks."""
    found = OUTSIDE_OWNERSHIP.match(report.strip())
    paths = [p.strip().strip("`") for p in found.group(1).split(",") if p.strip().strip("`")] if found else []
    if not paths:
        return state
    gap = {"at": st.iso(now), "problems": [f"outside ownership: {', '.join(paths)}"], "paths": paths}
    return st.with_task(state, tid, plan_gap=gap)


def _without_reported_gap(state: State, tid: str) -> State:
    """The state without a `plan_gap` record a worker's report set (`_gap_paths`: it has `paths`), at a requeue."""
    return _without(state, tid, "plan_gap") if (st.entry(state, tid).get("plan_gap") or {}).get("paths") else state


def _plan_gap_outbox(cfg: Config, tid: str, report: str, kept: dict[str, Any] | None = None) -> None:
    """The outbox item `T###-plan-gap` for a task BLOCKED by record_plan_gap, so the overseer hears of it in
    the same cycle, as an owned gap is told (D-1869, D-2859); written by finish after `_keep_wip`, so it names
    the WIP ref and sha this attempt's work was kept on, when it was (D-6020)."""
    saved = (f"\n\nThis attempt's work is kept on `{kept['ref']}` at `{kept['sha']}`; a `--plan-fix` requeue offers "
             "it to the next attempt (D-6020)." if kept else "")
    body = (f"{tid}'s worker reported that only a plan change can unblock it; the task is BLOCKED and is not "
            f"retried on its unchanged prompt.\n\n{report.strip()[:PLAN_GAP_KEPT * 3] or PLAN_GAP}{saved}\n\nCheck the "
            f"cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or "
            f"prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue {tid} --plan-fix "
            f'D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue {tid} --reason "..."` '
            "brings it back with the attempts it has left (D-2859).")
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-plan-gap", f"{tid}: plan gap reported, blocked for a plan fix", "blocked", body)


NOT_OWNED = ": not owned by "  # the path-check problem of a file the plan did not list (verify.check_paths)


def plan_gap_failure(state: State, task_id: str, problems: list[str], now: datetime) -> State | None:
    """A first plan-gap failure, which costs no attempt (D-1058); None when the failure counts normally.

    When every problem of a submitted attempt is a file its plan did not list ("<path>: not owned by
    T###"), with no test, model, review or protected-path problem beside it, and the task has no
    `plan_gap_strikes` yet, the task goes back to QUEUED with `attempts` unchanged, the paths in
    `last_failure` and one strike ({at, paths, attempt}) recorded. A second such failure is None here,
    so record_failure counts it: a worker that insists on scope creep still runs out of attempts. A task
    already at MAX_ATTEMPTS (its one plan-fix attempt, D-677) gets no free retry: that stays exactly one."""
    entry = st.entry(state, task_id)
    if int(entry.get("attempts", 0)) >= MAX_ATTEMPTS:
        return None
    if entry.get("plan_gap_strikes") or not problems or not all(p.endswith(f"{NOT_OWNED}{task_id}") for p in problems):
        return None
    paths = [p.rsplit(NOT_OWNED, 1)[0] for p in problems]
    strike = {"at": st.iso(now), "paths": paths, "attempt": int(entry.get("attempts", 0)) + 1}
    note = ("; this first plan-gap failure costs no attempt: keep to the files the task owns and report a "
            "file the plan should list (D-1058)")
    state = _without(state, task_id, "resync") if entry.get("resync") else state
    return st.with_task(state, task_id, status=st.QUEUED, last_failure="; ".join(problems) + note, plan_gap_strikes=[strike])


def _outage(state: State, tid: str, now: datetime) -> State:
    n = int(st.entry(state, tid).get("outages", 0))
    after = now + timedelta(minutes=st.backoff_minutes(n))
    return st.with_task(state, tid, status=st.RETRY_LATER, outages=n + 1, retry_after=st.iso(after))


def _api_death(state: State, tid: str, res: WorkerResult, cfg: Config, now: datetime) -> State:
    """A session that died of an Anthropic API error before handing in, with nothing pushed (D-3443): the
    death is noted in `api_deaths`, the outbox item `api-deaths` is written once ALARM_COUNT deaths fall within
    the hour (at most once an hour), and the task goes back to QUEUED with its attempts unchanged, at most FREE_REQUEUES times in a
    row (`api_death.settle`); past that, or with no API-error label in the log, it is a failed attempt."""
    found = api_death.label(res.log)
    noted = api_death.note(state, tid, found or api_death.API_ERROR, now)
    deaths = api_death.recent(noted, now)
    if api_death.alarm_due(noted, now):  # once per hour, so a dead token does not re-ping Casey on every death
        title, body = api_death.alarm_note(deaths)
        outbox.write_outbox(cfg.outbox_dir, api_death.OUTBOX_ID, title, "info", body)
        print(f"runner: {title} (outbox {api_death.OUTBOX_ID}, D-3443)")
        noted = dict(noted, **{api_death.ALARMED: st.iso(now)})
    freed = api_death.settle(noted, tid, found, now) if found else None
    why = api_death.LOG + found if found else res.log or api_death.API_ERROR  # only the safe label is kept
    return freed if freed is not None else record_failure(noted, tid, why)


def _after_worker(
    state: State, task: dict[str, Any], res: WorkerResult, cfg: Config, model: str, now: datetime
) -> State:
    tid = task["id"]
    limited = _fable_limit(state, task, res, cfg, model, now)
    if limited is not None:
        return limited
    if res.outcome == api_death.API_ERROR:
        return _api_death(state, tid, res, cfg, now)
    state = api_death.end_run(state, tid)  # any other end breaks a run of free requeues (D-3443)
    if res.outcome == "usage_limit":
        when = st.iso(res.reset_at or now + HOURLY)
        usage = dict(state.get("usage") or {}, limit_hit={"task": tid, "at": st.iso(now), "reset_at": when})
        return st.with_task(dict(state, usage=usage), tid, status=st.RETRY_AFTER_RESET, retry_after=when)
    if res.outcome == "vendor_outage":
        return _outage(state, tid, now)
    if res.outcome == "permission_blocked":
        return st.with_task(state, tid, status=st.BLOCKED, reason=f"permission blocked: {res.log}")
    if res.outcome == PLAN_GAP and tid != st.FIX_MAIN:  # finish writes its outbox item after the WIP step
        return _gap_paths(record_plan_gap(state, tid, res.log), tid, res.log, now)
    if res.outcome == OVER_BUDGET and tid != st.FIX_MAIN:  # finish writes its outbox item after the WIP step
        return record_over_budget(state, tid, res.log)
    if res.outcome != "submitted":
        return record_failure(state, tid, res.log or res.outcome)
    problems = verify.check_paths(res.changed_paths, task, cfg.protected, cfg.shared)
    problems += verify.check_model(res.model_evidence, model, known_models(task, cfg.models))
    problems += _review_problems(task, res, cfg)
    if problems:
        return plan_gap_failure(state, tid, problems, now) or record_failure(state, tid, "; ".join(problems))
    if res.commits_ahead == 0 and task.get("type") != "cleanup":
        return record_failure(state, tid, NO_CHANGES)
    return st.with_task(state, tid, status=st.MERGE_PENDING)


def _review_problems(task: dict[str, Any], res: WorkerResult, cfg: Config) -> list[str]:
    """The fresh-eyes reviewer must have run on the task's reviewer model (BUILD_BRIEF.md:250, governance 7)."""
    want = reviewer_model(task)
    if not want:
        return []
    return [f"review: {p}" for p in verify.check_model(res.reviewer_evidence, str(want), known_models(task, cfg.models))]


def _close_history(state: State, tid: str, pr: dict[str, Any], result: str) -> State:
    """Fill the open attempt's pr, checks and result once its PR resolves (per-attempt history, D-486)."""
    history = [dict(h) for h in st.entry(state, tid).get("history", [])]
    if not history:
        return state
    head = pr.get("head_sha", "")
    checks = [{"name": c.get("name"), "conclusion": c.get("conclusion")} for c in pr.get("checks", []) if c.get("sha") == head]
    history[-1].update(pr=pr.get("number"), checks=checks, result=result)
    return st.with_task(state, tid, history=history)


def _resolve_merges(state: State, env: Env, cfg: Config, now: datetime,
                    open_only: bool = False) -> tuple[State, list[tuple[str, str, str]]]:
    """Resolve every MERGE_PENDING task, each on its own lane (D-620); [(task, lane, result)] in state
    order. With one lane there is at most one, exactly as before.

    The merge line (D-3418): only one branch at a time is brought up to date with `main`. Updating every
    behind branch at once restarted Ci, Twin and Ally on all of them each time `main` moved, and all but
    the next to merge were wasted (about 1.9 runs per merge). Tasks are taken in `_merge_line` order and
    the turn goes to the first whose `_line_place` is "line" (`_mark_turn` records since when); one that
    leaves the line in its step (a resync, a failed attempt, DONE) passes it on in the same cycle. A
    "late" task (a ruleset-only check failed) is taken last and may update only if the turn is still
    free, taking it when it pushes. A task whose turn ran out goes to the back of the line (D-4392,
    `_merge_line` with `now`) and takes a fresh turn when it comes round again. Every other task skips `_update_step` but still gets auto-merge, so a branch already
    current with `main` merges without waiting for its turn. `open_only` (`resolve_merged`'s pass, D-4180)
    skips every task whose `_current_pr` is merged or absent: such a task is "out" and never holds the turn.
    Last, `_train_pass` (D-4281) may test the next "line" task ahead on a train ref and deletes stale ones;
    it reads and writes no state, so the state and outcomes are exactly what they are without it."""
    outcomes: dict[str, tuple[str, str, str]] = {}
    turn_free, late, seen, holder = True, [], [], None
    for tid in _merge_line(state, now):
        task = st.entry(state, tid)
        pr = _current_pr(env, task)
        if open_only and (pr is None or pr.get("merged")):
            continue  # left to the session's cycle as read (D-3141, D-4180)
        place = _line_place(task, pr, now)
        if place == "late":
            late.append((tid, pr))
            continue
        holds = turn_free and place == "line" and not _main_red_for(state, tid)  # red main: only FIX-MAIN (D-620)
        state = _mark_turn(state, tid, now, holds) if place == "line" else state
        state, _ = _resolve_line_task(state, env, cfg, now, (tid, pr, holds or place == "stuck"), outcomes)
        seen.append((tid, pr, place))
        if holds and st.status(state, tid) == st.MERGE_PENDING:
            turn_free, holder = False, (tid, pr)
    for tid, pr in late:
        state, result = _resolve_line_task(state, env, cfg, now, (tid, pr, turn_free), outcomes)
        turn_free = turn_free and result != "branch_updated"
    _train_pass(state, env, now, _train_cars(state, holder, seen, outcomes))
    return state, [outcomes[t["id"]] for t in state["tasks"] if t["id"] in outcomes]


def train_depth(env: Env) -> int:
    """How deep the merge train runs (D-4281): the Env's `train_depth()` (GitHubEnv reads kit/runner.json
    under its root). 1 means off, today's merge line exactly: a value of 1 or less, missing, malformed or a
    bool, and an Env without the reader. Above TRAIN_DEPTH_MAX it reads as TRAIN_DEPTH_MAX."""
    reader = getattr(env, "train_depth", None)
    raw = reader() if callable(reader) else None
    if isinstance(raw, bool) or not isinstance(raw, int) or raw <= 1:
        return 1
    return min(raw, TRAIN_DEPTH_MAX)


def _train_cars(state: State, holder: tuple[str, dict[str, Any] | None] | None, seen: list[tuple[str, dict[str, Any] | None, str]],
                outcomes: dict[str, tuple[str, str, str]]) -> list[tuple[str, str, str]]:
    """The merge train's cars as (task, its branch, its reviewed head): [A, B] or [A, B, C], [] when there is
    no train (D-4281, D-5018). A is the turn holder and A' its reviewed head: its update merge just pushed,
    or its open pull request's head (an adopted update merge or a head already current with main; the Env
    checks main is in it) with Ci, Twin or Ally still pending. B, then C, are the next tasks after A in
    merge-line order whose place was "line", each still MERGE_PENDING with its pull request on its reviewed
    head; the first that is not ends the train there. [] while main is red and for FIX-MAIN (D-620), and
    whenever A's head is not its reviewed head or its checks finished."""
    if holder is None or holder[1] is None or state.get("main_red"):
        return []
    a, a_pr = holder
    task_a = st.entry(state, a)
    a_head = str(task_a.get("reviewed_sha") or "")
    pushed = outcomes[a][2] == "branch_updated"
    if a == st.FIX_MAIN or not a_head or not (pushed or (a_pr.get("head_sha") == a_head and verify.checks_state(a_pr) == "pending")):
        return []
    cars = [(a, str(task_a.get("branch") or ""), a_head)]
    after = [(tid, pr) for tid, pr, place in seen[[t for t, _, _ in seen].index(a) + 1:] if place == "line"]
    for tid, pr in after[:TRAIN_DEPTH_MAX - 1]:
        task = st.entry(state, tid)
        tip = str(task.get("reviewed_sha") or "")
        if pr is None or tid == st.FIX_MAIN or task.get("status") != st.MERGE_PENDING or not tip or pr.get("head_sha") != tip:
            break
        cars.append((tid, str(task.get("branch") or ""), tip))
    return cars if len(cars) > 1 else []


def _train_pass(state: State, env: Env, now: datetime, cars: list[tuple[str, str, str]]) -> None:
    """The merge train's ref work on every merge-line pass (D-4281), whatever the depth: list the
    `claude/train/*` refs (`env.train_refs`; an Env without it, `train_merge` or `delete_train_ref` does
    nothing), build and push the train refs of `cars` as far as the depth allows (`_build_cars`: B's at
    depth 2 or more, C's only at depth 3, D-5018), then delete each stale ref (`_train_stale`) through
    `env.delete_train_ref`. A failed delete is logged and tried again on the next pass. Nothing is recorded
    in the state: the refs are the record."""
    lister = getattr(env, "train_refs", None)
    if not all(callable(getattr(env, call, None)) for call in ("train_merge", "delete_train_ref")):
        return
    refs = lister() if callable(lister) else None
    if not isinstance(refs, list):
        return
    listed = [r for r in refs if isinstance(r, dict)]
    made = _build_cars(env, listed, cars[:train_depth(env)], now)
    live = _train_live(state, listed, now, made)
    for ref in listed:
        why = _train_stale(ref, live, now, [name for name, _ in made])
        if not why:
            continue
        name = str(ref.get("name") or "")
        if env.delete_train_ref(name):
            print(f"runner: merge train: deleted {name}: {why} (D-4281)")
        else:
            print(f"runner: merge train: delete of {name} failed ({why}); tried again next pass (D-4281)")


def _build_cars(env: Env, refs: list[dict[str, Any]], cars: list[tuple[str, str, str]], now: datetime) -> list[tuple[str, str]]:
    """Build the train refs of `cars` = [A, B] or [A, B, C], already cut to the depth; the (name, sha) of
    each ref pushed in this pass (D-4281, D-5018). The second car is B's reviewed head on A'. The third is
    C's reviewed head on the second car's tip X1, named `claude/train/<C>-<X1 first 12 hex>` and built by
    the same `env.train_merge` (a create, never forced, with its own tree check), only when X1 was pushed
    in this pass or is listed live and not over TRAIN_MAX_AGE old; with no second car there is no third."""
    made: list[tuple[str, str]] = []
    base = cars[0] if cars else ("", "", "")
    for car in cars[1:]:
        name = f"claude/train/{car[0]}-{base[2][:12]}"
        sha = _build_train(env, refs, (*car, *base), now)
        if sha:
            made.append((name, sha))
        else:
            sha = next((str(r.get("sha") or "") for r in refs if r.get("name") == name and not _train_spent(r, now, [])), "")
        if not sha:
            break
        base = (name, name, sha)
    return made


def _build_train(env: Env, refs: list[dict[str, Any]], pair: tuple[str, ...], now: datetime) -> str:
    """Build and push B's train ref on A' (`env.train_merge`, D-4281); the pushed commit's sha, else ''.
    `pair` = (B, B's branch, B's reviewed head, A, A's branch, A'); for a third car (D-5018) B is C and A
    is the second car's ref with its tip. A ref already listed for the same pair is left as it is; a
    create rejected because the ref exists is benign; a conflict, a failed tree check or any other failure
    makes no ref, is logged, and leaves B as it was (its own update merge comes on its turn, exactly as
    without the train). No ref is built when A' is over TRAIN_MAX_AGE old by its committer time
    (`env.commit_at`): the update merge carries A''s committer time, so `_train_stale` would delete it on
    the next pass and a later pass build it again, a new Ci run each time (D-4383)."""
    b, b_branch, b_head, a, a_branch, a_head = pair
    name = f"claude/train/{b}-{a_head[:12]}"
    if any(r.get("name") == name for r in refs):
        return ""
    reader = getattr(env, "commit_at", None)
    at = reader(a_head, a_branch) if callable(reader) else None
    if at and now - st.parse(str(at)) > TRAIN_MAX_AGE:
        print(f"runner: merge train: no ref for {b}: {a}'s head {a_head[:12]} is over {TRAIN_MAX_AGE} old, so its "
              f"train ref would be stale at once (D-4383)")
        return ""
    done = env.train_merge(name, (b_branch, b_head), (a_branch, a_head))
    status, why = done.get("status"), str(done.get("why") or ", ".join(done.get("paths") or []))
    if status == "pushed":
        print(f"runner: merge train: {b}'s reviewed head {b_head[:12]} merged with {a}'s head {a_head[:12]} "
              f"as {str(done.get('sha'))[:12]}, pushed to {name} (D-4281)")
        return str(done.get("sha") or "")
    if status == "exists":
        print(f"runner: merge train: {name} already exists, left as it is (D-4281)")
    else:
        print(f"runner: merge train: no ref for {b} on {a}'s head {a_head[:12]} ({status}: {why[:200]}); {b} is left as it was (D-4281)")
    return ""


def _train_live(state: State, refs: list[dict[str, Any]], now: datetime, made: list[tuple[str, str]]) -> tuple[set[str], set[str], set[str]]:
    """What `_train_stale` judges by (D-4281, D-5018): (MERGE_PENDING task ids; live bases; held names).
    A live base is the first 12 hex of a MERGE_PENDING or DONE task's head, or of the tip of a second car
    (a ref on such a head, listed or pushed in this pass) that itself stays, so a third car's base is
    live exactly while its second car stays. Held are the second cars of DONE tasks that a listed third
    car still needs: sound but for their task (on a live head, not over TRAIN_MAX_AGE old), and named as
    base by a listed ref of a MERGE_PENDING task that is itself neither too old nor replaced. Without
    that, C's proof would lose its base the moment B merges."""
    pending = {t["id"] for t in state["tasks"] if t.get("status") == st.MERGE_PENDING}
    done = {t["id"] for t in state["tasks"] if t.get("status") == st.DONE}
    heads = {str(t.get("reviewed_sha") or "")[:12] for t in state["tasks"] if t.get("status") in (st.MERGE_PENDING, st.DONE)}
    names = [name for name, _ in made]
    wanted = {str(r.get("base") or "") for r in refs if str(r.get("task") or "") in pending and not _train_spent(r, now, names)}
    tips = {sha[:12] for name, sha in made if name.rsplit("-", 1)[-1] in heads}
    held: set[str] = set()
    for ref in refs:
        task, tip = str(ref.get("task") or ""), str(ref.get("sha") or "")[:12]
        if not tip or str(ref.get("base") or "") not in heads or _train_spent(ref, now, names):
            continue
        if task in done and tip in wanted:
            held.add(str(ref.get("name") or ""))
        if task in pending or (task in done and tip in wanted):
            tips.add(tip)
    return pending, heads | tips, held


def _train_stale(ref: dict[str, Any], live: tuple[set[str], set[str], set[str]], now: datetime, made: list[str]) -> str:
    """Why a listed train ref is deleted, '' when it stays (D-4281): its task is not MERGE_PENDING (merged,
    failed, resyncing); its base is no longer live: neither the head of a MERGE_PENDING or DONE task (A
    got a newer head or failed) nor, for a third car, the tip of a second car that stays (D-5018); it is
    over TRAIN_MAX_AGE old by its commit's committer time; or this pass made a newer ref for the same
    task. A DONE task's second car that a third car still needs is held. `live` is `_train_live`'s."""
    name, task = str(ref.get("name") or ""), str(ref.get("task") or "")
    pending, bases, held = live
    if name in made or name in held:
        return ""
    if task not in pending:
        return f"{task or '?'} is not MERGE_PENDING"
    if str(ref.get("base") or "") not in bases:
        return "its base is no longer the head of a MERGE_PENDING or DONE task"
    return _train_spent(ref, now, made)


def _train_spent(ref: dict[str, Any], now: datetime, made: list[str]) -> str:
    """Why a train ref is spent whatever its task and base, '' when it is not (D-4281): over TRAIN_MAX_AGE
    old by its commit's committer time, or a ref of the same task was made in this pass (`made`)."""
    at = str(ref.get("at") or "")
    if at and now - st.parse(at) > TRAIN_MAX_AGE:
        return f"over {TRAIN_MAX_AGE} old"
    newer = [m for m in made if m != ref.get("name") and m.startswith(f"claude/train/{ref.get('task') or ''}-")]
    return f"{newer[0]} replaced it" if newer else ""


def _resolve_line_task(state: State, env: Env, cfg: Config, now: datetime, item: tuple[str, dict[str, Any] | None, bool],
                       outcomes: dict[str, tuple[str, str, str]]) -> tuple[State, str]:
    """Resolve one task of the merge line, `item` = (task, its `_current_pr`, may_update), record its
    outcome and the lane's (`_lane_outcome`)."""
    tid, pr, may_update = item
    lane = st.task_lane(st.entry(state, tid))
    state, result = _resolve_one(state, env, cfg, now, st.entry(state, tid), pr, may_update)
    outcomes[tid] = (tid, lane, result)
    return _lane_outcome(state, tid, lane, result, now, env.checks_on), result


def _line_place(task: dict[str, Any], pr: dict[str, Any] | None, now: datetime) -> str:
    """The task's place in the merge line (D-3418). "line": it may hold the turn (an open pull request
    whose required checks have not failed). "stuck": its update has waited MERGE_LINE_STUCK, so it keeps
    retrying its own update until UPDATE_WAIT fails it (D-620) but never holds the turn. "late": a
    ruleset-only check failed on its head (`_ruleset_red`), so GitHub may never merge it; it updates only
    when no one else holds the turn. "out": no pull request yet, a merged one or red required checks; its
    step needs no update merge. A task whose turn ran out (`_turn_spent`) is "line" again, re-queued at
    the back by `_merge_line` (D-4392): a branch that got no new head in its turn is not kept late, since
    the state cannot tell a branch that was current from one no runner cycle reached."""
    if pr is None or pr.get("merged") or verify.checks_state(pr) == "failed":
        return "out"
    if _line_stuck(task, now):
        return "stuck"
    return "late" if _ruleset_red(pr) else "line"


def _ruleset_red(pr: dict[str, Any]) -> bool:
    """Whether a check the repository ruleset requires but `verify.REQUIRED_CHECKS` does not (`Governance`,
    D-483, D-494) failed on the PR head: auto-merge then never lands, so the task must not hold the merge
    line (D-3418). Read from the check runs `pr_for` already fetched; the attempt itself is not failed."""
    head = pr.get("head_sha")
    return any(c.get("sha") == head and c.get("name") in RULESET_ONLY_CHECKS and c.get("conclusion") in ("failure", "cancelled", "timed_out")
               for c in pr.get("checks", []))


def _mark_turn(state: State, tid: str, now: datetime, holds: bool) -> State:
    """Record when a "line" task took the merge line's turn (`merge_turn_since`, D-3418, D-4392). The
    holder keeps it while its turn lasts and takes a fresh one (`now`) when its turn is spent, so it
    holds a whole turn again. A task that does not hold the turn keeps a spent `merge_turn_since`: that
    is its place at the back of the line, and clearing it would put it back at its hand-in time to
    preempt the holder next cycle. One not spent is cleared (an earlier task, FIX-MAIN or a late branch
    that pushed, holds the turn instead), so a task's turn time only counts while it is really its turn."""
    task = st.entry(state, tid)
    since, spent = task.get("merge_turn_since"), _turn_spent(task, now)
    if holds:
        return state if since and not spent else st.with_task(state, tid, merge_turn_since=st.iso(now))
    return state if not since or spent else st.with_task(state, tid, merge_turn_since=None)


def _turn_end(task: dict[str, Any]) -> datetime | None:
    """When the task's turn ends (D-3418, D-4392), None when it never took the turn: MERGE_LINE_TURN_LIMIT
    after the later of `merge_turn_since`, its hand-in and its update merges' `at` (D-620, D-2798), but
    never later than MERGE_LINE_TURN_CAP after `merge_turn_since`."""
    since = task.get("merge_turn_since")
    if not since:
        return None
    stamps = [str(since), _handed_in_at(task)] + [str(u.get("at") or "") for u in task.get("update_merges") or []]
    moved = max(st.parse(s) for s in stamps if s)
    return min(moved + MERGE_LINE_TURN_LIMIT, st.parse(str(since)) + MERGE_LINE_TURN_CAP)


def _turn_spent(task: dict[str, Any], now: datetime) -> bool:
    """Whether the task's turn has ended (`_turn_end`, D-3418, D-4392): a holder that neither merged nor
    moved for MERGE_LINE_TURN_LIMIT (a check that never ran, a ruleset check GitHub waits on), or held
    MERGE_LINE_TURN_CAP however often `main` overtook its update, goes to the back of the line. A task
    that never held the turn never runs out."""
    end = _turn_end(task)
    return end is not None and now >= end


def _merge_line(state: State, now: datetime | None = None) -> list[str]:
    """MERGE_PENDING task ids in merge-line order (D-3418, D-4392): FIX-MAIN first, then by line time as
    parsed times (a task without one last), then by task id so every runner agrees. The line time is
    `_handed_in_at`, or, with `now` and a spent turn (`_turn_spent`), its `_turn_end`: a task whose turn
    ran out goes behind every task handed in or re-queued before that moment (round robin). With `now`
    None the order is hand-in order. Why it is enough: one turn flag, so never two holders; a task
    re-queued at r has ahead of it only tasks whose line time is before r, each of which holds at most
    once more, for at most MERGE_LINE_TURN_CAP, before it merges, leaves or is re-queued behind r; so with
    `main` green it holds the turn within (tasks ahead) x MERGE_LINE_TURN_CAP plus one cycle gap."""
    pending = [t for t in state["tasks"] if t.get("status") == st.MERGE_PENDING]
    return [t["id"] for t in sorted(pending, key=lambda t: _line_key(t, now))]


def _line_key(task: dict[str, Any], now: datetime | None) -> tuple[Any, ...]:
    """`_merge_line`'s sort key for one task (D-4392): (not FIX-MAIN, no line time, line time, id)."""
    handed = _handed_in_at(task)
    at = st.parse(handed) if handed else None
    if now is not None and _turn_spent(task, now):
        at = _turn_end(task)
    return (task["id"] != st.FIX_MAIN, at is None, at, task["id"])


def _handed_in_at(task: dict[str, Any]) -> str:
    """When the task's current attempt was handed in (D-3418): its last hand-in update merge's `at`
    (D-2798), else its last attempt's `ended_at`; '' when neither is recorded."""
    notes = [u for u in task.get("update_merges") or [] if u.get("how") == "hand-in"]
    if notes and notes[-1].get("at"):
        return str(notes[-1]["at"])
    history = task.get("history") or []
    return str(history[-1].get("ended_at") or "") if history else ""


def _line_stuck(task: dict[str, Any], now: datetime) -> bool:
    """Whether the task's update merge has waited MERGE_LINE_STUCK or longer, so it no longer holds the
    merge line (D-3418); its own UPDATE_WAIT still runs and fails the attempt in the end (D-620). The
    wait keeps ageing while the task is off the turn, exactly as it always has while `main` is red
    (the red-`main` guard skips the update first): FIX-MAIN is the only task that comes before it."""
    since = task.get("update_waiting_since")
    return bool(since) and now - st.parse(str(since)) >= MERGE_LINE_STUCK


def _current_pr(env: Env, task: dict[str, Any]) -> dict[str, Any] | None:
    """The task's pull request for this attempt, or None when it has none yet or the branch's latest
    is an earlier attempt's beside an empty hand-in already on main (D-584)."""
    pr = env.pr_for(task["id"])
    return None if pr is not None and _earlier_pr(task, pr, env) else pr


def _resolve_one(state: State, env: Env, cfg: Config, now: datetime, task: dict[str, Any],
                 pr: dict[str, Any] | None, may_update: bool) -> tuple[State, str]:
    """One MERGE_PENDING task with its `_current_pr`: merged (DONE or a red main), still open, or absent;
    `may_update` is whether it may bring its branch up to date with main (the merge line, D-3418)."""
    if pr is None:
        return _without_pr(state, env, task, now)
    return _resolve_pr(state, env, cfg, now, task["id"], pr, may_update)


def _resolve_pr(state: State, env: Env, cfg: Config, now: datetime, tid: str, pr: dict[str, Any],
                may_update: bool = True) -> tuple[State, str]:
    """A MERGE_PENDING task whose pull request exists: merged (DONE or a red main) or still open. The one rule
    by which both the cycle and `resolve_merged` (D-3141) close a merge; `may_update` (the merge line's
    turn, D-3418) only matters to an open pull request."""
    reviewed = _head_reviewed(state, env, tid, pr)
    if reviewed is not None and st.entry(state, tid).get("head_check_since"):
        state = st.with_task(state, tid, head_check_since=None)  # the head was placed: the wait is over (D-584)
    if not pr.get("merged"):
        return _open_pr_step(state, env, tid, pr, reviewed, now, may_update)
    if verify.checks_state(pr) == "pending":
        return state, "merge_pending"
    if reviewed is None:
        return _unplaced_merge(state, cfg, tid, pr, now)
    state, result = _merged(state, tid, pr, cfg, now, reviewed)
    return mark_owned_gap(state, env, cfg, tid, now), result


MERGES_RESOLVED = "merges_resolved"  # `--resolve-merges` closed at least one merged task (D-3141)
NO_MERGED = "no_merged"  # `--resolve-merges` found nothing merged to close; it writes no log row (D-3141)


class _EarlyEnv:
    """The Env of `resolve_merged`'s merge-line pass (D-4180): every call goes to the real Env, but
    `_auto_merge` leaves `auto_merge` as read. In the early step `gh pr merge --auto` may fall back to the
    job's own `github.token` (D-502), and a merge that token turned auto-merge on for starts no workflow
    (D-500, D-505), so turning auto-merge on stays the session's cycle's."""

    def __init__(self, env: Env) -> None:
        self._env = env

    def __getattr__(self, name: str) -> Any:
        return getattr(self._env, name)


def resolve_merged(cfg: Config, env: Env, now: datetime) -> str:
    """`python3 -m runner --resolve-merges` (backup-runner.yml, before the smoke warm-up, D-3141).

    The run a merge starts used to close that merge only in the session's cycle, after the warm-up and the
    pre-session smoke: T388 merged at 22:53Z on November 11 and stayed MERGE_PENDING, holding its lane and its
    dependents, until 23:19Z. This closes every MERGE_PENDING task whose pull request has merged and whose
    checks have all finished, by the cycle's own rule (`_close_merged`). When it closed one, the cycle's own
    merge-line pass (`_resolve_merges`, D-3418) then runs on the open pull requests, so the next turn holder
    gets its update merge now, not a lane's session cycle later (T572 merged 14:16Z, T202's update came at
    14:29Z, D-4180); that pass never turns auto-merge on (`_EarlyEnv`). The one resulting state is pushed
    once against the state read. An absent pull request, checks still running, a merged head git cannot
    place yet, auto-merge and everything else the cycle does (inbox, smoke, claims) are left to the cycle.
    A lost race changes nothing in the state: the session's cycle resolves the merge as before and adopts
    an update merge already pushed (`update_merge_of`, D-584)."""
    base = env.read_state()
    state, closed = _close_merged(base, env, cfg, now)
    if not closed:
        return NO_MERGED
    state, _ = _resolve_merges(state, cast(Env, _EarlyEnv(env)), cfg, now, open_only=True)
    _note_fallback(cfg, base, state)
    if not env.push_state(state, base):
        _drop_fallback_note(cfg)
        return "lost_race"
    return MERGES_RESOLVED


def _close_merged(base: State, env: Env, cfg: Config, now: datetime) -> tuple[State, bool]:
    """`resolve_merged`'s close (D-3141): every MERGE_PENDING task whose pull request merged with all checks
    finished, by `_resolve_pr` (DONE only from `verify.check_done`, i.e. Ci, Twin and Ally green on the merged
    head, the squash tree equal to it and a reviewed head; otherwise BLOCKED and a red main, as in the
    cycle), each outcome through `_lane_outcome`; (state, whether any was closed)."""
    state, closed = base, False
    for task in [t for t in base["tasks"] if t.get("status") == st.MERGE_PENDING]:
        tid, pr = task["id"], env.pr_for(task["id"])
        if pr is None or not pr.get("merged") or verify.checks_state(pr) == "pending" or _earlier_pr(task, pr, env):
            continue
        if not _proof_ok(state, tid):
            continue  # a cleanup task whose stage proof the cycle records first (`record_proofs`, D-551)
        resolved, result = _resolve_pr(state, env, cfg, now, tid, pr)
        if result == "merge_pending":
            continue  # a merged head not placed yet: its wait is the cycle's to start (D-584)
        state, closed = _lane_outcome(resolved, tid, st.task_lane(task), result, now, env.checks_on), True
    return state, closed


def _lane_outcome(state: State, tid: str, lane: str, result: str, now: datetime,
                  reread: Callable[[str], dict[str, str] | None] = lambda sha: None) -> State:
    """Strikes for the lane fall back (D-620), only for an attempt that ended: a task on the lane DONE
    clears them; a required check that failed on an update merge after the same check passed on the
    reviewed head before it (main's change broke it, `_earlier_of_failed`, which reads a check that was
    still running at the update again through `reread`), or an update merge that conflicted or could
    not be pushed for good, is a strike; any other failed check is the task's own and clears them. A
    merge still waiting never strikes, and neither does a failed check on a hand-in merge, which also leaves
    the strikes as they are (`_unjudged_hand_in`, D-2798), nor one whose earlier results hold no `success`
    and at least one `cancelled` (a run cancelled on a superseded head, D-5554). Lane "1" and the "fix"
    lane never strike."""
    if lane in (st.LANE_ONE, st.FIX_LANE):
        return state
    if result == "check_failed" and _unjudged_hand_in(st.entry(state, tid)):
        return state  # no earlier round to tell main's change from the task's: neither strike nor clear (D-2798)
    earlier = _earlier_of_failed(st.entry(state, tid), reread) if result == "check_failed" else []
    if "success" not in earlier and "cancelled" in earlier:
        return state  # a cancelled earlier run judges nothing: neither strike nor clear (D-5554)
    if result == "done" or (result == "check_failed" and "success" not in earlier):
        return lanes.clear_strikes(state, lane)
    if result in ("check_failed", "update_conflict", "update_push_failed"):
        why = str(st.entry(state, tid).get("last_failure") or st.entry(state, tid).get("reason") or result)
        return lanes.strike(state, lane, f"{tid} {result}: {why[:200]}", now)
    return state


def _unjudged_hand_in(task: dict[str, Any]) -> bool:
    """Whether the attempt's last update merge is a hand-in merge with no checks kept (D-2798): the reviewed
    head never ran a round of its own, so a check that failed on the merge cannot be told apart from one
    main brought in, and `_lane_outcome` neither strikes the lane nor clears its strikes."""
    updates = task.get("update_merges") or []
    return bool(updates) and updates[-1].get("how") == "hand-in" and not updates[-1].get("checks")


FAILED = ("failure", "cancelled", "timed_out")


def _earlier_of_failed(task: dict[str, Any], reread: Callable[[str], dict[str, str] | None]) -> list[str]:
    """The conclusions, on the reviewed head the last update merge started from, of each check that failed
    on the attempt's last head: a `success` among them means main's change broke it (D-620). A check that
    had not finished when the update was recorded is read again now (`reread`, the Env's `checks_on` of
    that head), so it is judged on its final conclusion (D-630); no update or history gives none."""
    updates, history = task.get("update_merges") or [], task.get("history") or []
    if not updates or not history:
        return []
    failed = {str(c.get("name")) for c in history[-1].get("checks") or [] if c.get("conclusion") in FAILED}
    before = dict(updates[-1].get("checks") or {})
    if any(before.get(name) in (None, "None") for name in failed) and updates[-1].get("from"):
        before.update({k: v for k, v in (reread(str(updates[-1]["from"])) or {}).items() if before.get(k) in (None, "None")})
    return [str(before.get(name)) for name in sorted(failed)]


def _earlier_pr(task: dict[str, Any], pr: dict[str, Any], env: Env) -> bool:
    """Whether the branch's latest PR is not this attempt's: the task's reviewed head is already on main
    (an empty hand-in, for which GitHub opens no PR) and the PR carries another head, so the hand-in is
    resolved by _without_pr and never judged by an old merge (D-584)."""
    reviewed = str(task.get("reviewed_sha") or "")
    return bool(reviewed) and pr.get("head_sha") != reviewed and env.in_main(reviewed) is True


def _head_reviewed(state: State, env: Env, tid: str, pr: dict[str, Any]) -> bool | None:
    """Whether the PR's head is the task's `reviewed_sha`, or holds exactly that work combined with main
    (GitHub's "Update branch", by merge or rebase); True when the task has no `reviewed_sha` to compare
    with; None when git cannot say (D-583, D-584)."""
    reviewed, head = str(st.entry(state, tid).get("reviewed_sha") or ""), str(pr.get("head_sha") or "")
    if not reviewed or head == reviewed or head in _earlier_reviewed(st.entry(state, tid)):
        return True
    return env.reviewed_plus_main(reviewed, head, int(pr.get("number") or 0))


def _earlier_reviewed(task: dict[str, Any]) -> set[str]:
    """The task's reviewed heads before its update merges (D-620): reviewed work on an older main. A PR
    still showing one just after an update merge was pushed is GitHub catching up, not new work."""
    return {str(u.get("from")) for u in task.get("update_merges") or [] if u.get("from")}


def _open_pr_step(state: State, env: Env, tid: str, pr: dict[str, Any], reviewed: bool | None, now: datetime,
                  may_update: bool = True) -> tuple[State, str]:
    """An unmerged PR (D-584). A head nobody reviewed (or one git cannot place) is a failed attempt,
    never a wait for an auto-merge the runner refuses; if auto-merge is on, the PR is closed first so
    GitHub cannot merge that head, and if the close fails the task stays MERGE_PENDING so `_merged`
    still judges whatever merges. Red checks fail the attempt. An update merge of the reviewed head
    (the runner's own whose record was lost, or GitHub's "Update branch" by merge) becomes the reviewed
    head, and a reviewed head that fell behind main is brought up to date (`_update_step`, D-620), only
    while `may_update` (the merge line's turn, D-3418).
    Another reviewed head updated from main merges only if auto-merge is already on; with it off the
    runner cannot turn it on for that head, so that too is a failed attempt. Otherwise auto-merge is
    turned on."""
    head, task = str(pr.get("head_sha") or ""), st.entry(state, tid)
    if not reviewed:
        return _unreviewed_step(state, env, tid, pr, head)
    if verify.checks_state(pr) == "failed":
        reason = pr.get("failure_log") or "required check failed on head"
        return _close_history(record_failure(state, tid, reason), tid, pr, "check_failed"), "check_failed"
    if state.get("main_red") and tid != st.FIX_MAIN:
        return state, "merge_pending"  # while main is red only FIX-MAIN moves: no update merge, no auto-merge (D-620)
    sha = str(task.get("reviewed_sha") or "")
    if sha and head != sha and head in _earlier_reviewed(task):
        return _update_wait(state, env, tid, pr, f"the pull request still shows {head[:12]}, the head before the update merge {sha[:12]}", now)
    if sha and head != sha and env.update_merge_of(sha, head, int(pr.get("number") or 0)) is True:
        state, sha = _adopt_update(state, tid, {"from": sha, "to": head, "how": "adopted"}, now), head
    if sha and head == sha and may_update:
        state, stepped = _update_step(state, env, tid, pr, now)
        if stepped:
            return state, stepped
    if pr.get("auto_merge"):
        return state, "merge_pending"
    if sha and head != sha:
        why = UPDATED_HEAD.format(head=head[:12], reviewed=sha[:12])
        return _close_history(record_failure(state, tid, why), tid, pr, "unreviewed_head"), "unreviewed_head"
    return _auto_merge(state, env, tid, head), "merge_pending"


def _unreviewed_step(state: State, env: Env, tid: str, pr: dict[str, Any], head: str) -> tuple[State, str]:
    """A PR head nobody reviewed: close it first when auto-merge is on, then fail the attempt (D-584)."""
    task = st.entry(state, tid)
    state, closed = _drop_auto_merge(state, env, tid, pr, UNREVIEWED_CLOSE.format(head=head[:12]))
    if not closed:
        why = f"PR head {head[:12]} is not the reviewed head and its auto-merge could not be turned off in time; waiting so any merge is judged"
        return st.with_task(state, tid, auto_merge={"enabled": True, "why": why, "head": head}), "merge_pending"
    why = UNREVIEWED_HEAD.format(head=head[:12], reviewed=str(task.get("reviewed_sha"))[:12])
    return _close_history(record_failure(state, tid, why), tid, pr, "unreviewed_head"), "unreviewed_head"


def _drop_auto_merge(state: State, env: Env, tid: str, pr: dict[str, Any], body: str) -> tuple[State, bool]:
    """Close a PR whose auto-merge is on (closing clears it), with the DROP_MARKER comment, and record it
    in `runner_closed_prs` so the retry continues the branch (D-584). (state, False) when the close
    failed or GitHub merged it just before (a close of a merged PR can still answer 200): the task then
    stays MERGE_PENDING so `_merged` judges whatever merged. A PR without auto-merge is left open."""
    if not pr.get("auto_merge"):
        return state, True
    closed = env.close_pr(int(pr.get("number") or 0), body + "\n\n" + DROP_MARKER)
    if not closed or (env.pr_for(tid) or {}).get("merged"):
        return state, False
    known = st.entry(state, tid).get("runner_closed_prs") or []
    return st.with_task(state, tid, runner_closed_prs=[*known, pr.get("number")]), True


def _adopt_update(state: State, tid: str, note: dict[str, Any], now: datetime) -> State:
    """The update merge `note["to"]` of the reviewed head `note["from"]` becomes the task's `reviewed_sha`:
    it holds exactly the reviewed work plus main (checked by the caller against `UpdateMerge.tree`), so
    `_merged`, the unreviewed-head path and auto-merge treat it as reviewed (D-584, D-620)."""
    task = st.entry(state, tid)
    record = {**note, "at": st.iso(now)}
    return st.with_task(state, tid, reviewed_sha=note["to"], update_merges=[*(task.get("update_merges") or []), record][-10:],
                        update_waiting_since=None, update_push_failures=None)


def _update_step(state: State, env: Env, tid: str, pr: dict[str, Any], now: datetime) -> tuple[State, str]:
    """Keep the reviewed head current with main (stage C, D-620); the result is '' when it already is.

    A clean merge is pushed by `env.update_branch` and becomes the reviewed head, and auto-merge stays
    on (or is turned on) for it. A real conflict goes to a resync worker on the same attempt
    (`_conflict_step`, D-891). A rejected push that is not a race counts toward UPDATE_PUSH_LIMIT; a
    merge git cannot make waits at most UPDATE_WAIT."""
    task = st.entry(state, tid)
    done = env.update_branch(str(task.get("branch") or ""), str(task.get("reviewed_sha") or ""))
    status, why = done.get("status"), str(done.get("why") or "")
    if status == "current":
        return (st.with_task(state, tid, update_waiting_since=None) if task.get("update_waiting_since") else state), ""
    if status == "pushed":
        note = {"from": task.get("reviewed_sha"), "to": done["sha"], "main": done.get("main"), "how": "runner", "checks": _head_checks(pr)}
        state = _adopt_update(state, tid, note, now)
        return (state if pr.get("auto_merge") else _auto_merge(state, env, tid, str(done["sha"]))), "branch_updated"
    if status == "conflict":
        return _conflict_step(state, env, tid, pr, done, now)
    if status == "push_failed" and not ("non-fast-forward" in why or "fetch first" in why):
        count = int(task.get("update_push_failures") or 0) + 1
        if count >= UPDATE_PUSH_LIMIT:
            return _update_failed(state, env, tid, pr, f"the update merge could not be pushed {count} times: {why[:300]} (D-620)", "update_push_failed")
        return st.with_task(state, tid, update_push_failures=count), "merge_pending"  # not a strike until the attempt fails
    return _update_wait(state, env, tid, pr, why or str(status), now)


def _head_checks(pr: dict[str, Any]) -> dict[str, str]:
    """{check name: conclusion} of the required checks on the PR's head, kept with an update merge so a
    later failure can be told apart from one main brought in (`_earlier_of_failed`, D-620)."""
    head = pr.get("head_sha")
    # Only finished checks: one still running is left out, and _earlier_of_failed reads it again later (D-630).
    return {str(c.get("name")): str(c.get("conclusion")) for c in pr.get("checks", [])
            if c.get("sha") == head and c.get("name") in verify.REQUIRED_CHECKS and c.get("conclusion")}


def _conflict_step(state: State, env: Env, tid: str, pr: dict[str, Any], done: dict[str, Any], now: datetime) -> tuple[State, str]:
    """A real conflict merging main into the reviewed head (D-891). Within RESYNC_LIMIT resyncs of this
    attempt the task goes back to QUEUED with `resync` set and its `attempts` unchanged, after a PR with
    auto-merge on is closed (a failed close keeps it MERGE_PENDING, so any merge is judged); the next
    claim runs a worker that merges main in on the same branch (`_next_step` takes it first), and its
    hand-in is reviewed and pushed like any other. Past the limit the attempt fails (`_update_failed`)."""
    task, paths = st.entry(state, tid), [str(p) for p in done.get("paths") or ["?"]]
    attempt = int(task.get("attempts", 0)) + 1
    if len([r for r in task.get("resyncs") or [] if r.get("attempt") == attempt]) >= RESYNC_LIMIT:
        return _update_failed(state, env, tid, pr, UPDATE_CONFLICT.format(paths=", ".join(paths), limit=RESYNC_LIMIT), "update_conflict")
    state, closed = _drop_auto_merge(state, env, tid, pr, RESYNC_CLOSE.format(paths=", ".join(paths)))
    if not closed:
        return _held_open(state, tid, pr, f"merging main into the task branch conflicts in {', '.join(paths)}"), "merge_pending"
    note = {"attempt": attempt, "from": str(task.get("reviewed_sha") or ""), "main": str(done.get("main") or ""),
            "paths": paths, "at": st.iso(now)}
    why = f"merging main into the reviewed head conflicts in {', '.join(paths)}; a resync merges it in on this attempt (D-891)"
    queued = st.with_task(state, tid, status=st.QUEUED, resync=note, resyncs=[*(task.get("resyncs") or []), note][-10:],
                          last_failure=why, update_waiting_since=None, update_push_failures=None)
    return _close_history(queued, tid, pr, RESYNC), RESYNC


def _held_open(state: State, tid: str, pr: dict[str, Any], reason: str) -> State:
    """A PR whose auto-merge could not be turned off: the task stays MERGE_PENDING so any merge is judged."""
    why = f"{reason[:300]}; its auto-merge could not be turned off in time, so it waits and any merge is judged"
    return st.with_task(state, tid, auto_merge={"enabled": True, "why": why, "head": str(pr.get("head_sha") or "")})


def _update_failed(state: State, env: Env, tid: str, pr: dict[str, Any], reason: str, result: str) -> tuple[State, str]:
    """The update merge failed for good: close the PR first when its auto-merge is on (so nothing merges
    while the task is back in the queue), then fail the attempt; a failed close keeps it MERGE_PENDING."""
    state, closed = _drop_auto_merge(state, env, tid, pr, UPDATE_CLOSE.format(why=reason[:300]))
    if not closed:
        return _held_open(state, tid, pr, reason), "merge_pending"
    failed = st.with_task(record_failure(state, tid, reason), tid, update_waiting_since=None, update_push_failures=None)
    return _close_history(failed, tid, pr, result), result


def _update_wait(state: State, env: Env, tid: str, pr: dict[str, Any], why: str, now: datetime) -> tuple[State, str]:
    """An update merge git could not make or push for a passing reason (origin moved, a push race, a git
    error): wait, saying why, for at most UPDATE_WAIT; a behind branch can never merge, so after that the
    attempt fails instead of stalling the build."""
    since = str(st.entry(state, tid).get("update_waiting_since") or st.iso(now))
    if now - st.parse(since) >= UPDATE_WAIT:
        return _update_failed(state, env, tid, pr, UPDATE_STUCK.format(wait=UPDATE_WAIT, why=why[:300]), "update_push_failed")
    return st.with_task(state, tid, update_waiting_since=since), "merge_pending"


def _unplaced_merge(state: State, cfg: Config, tid: str, pr: dict[str, Any], now: datetime) -> tuple[State, str]:
    """A merged head git cannot place against the reviewed head (D-584): never a red main on a guess,
    and never a wait without end. It waits up to HEAD_CHECK_WAIT, saying why; then the task is BLOCKED
    with the reason and an outbox item asks a person to look at that merge."""
    head = str(pr.get("head_sha") or "")
    since = str(st.entry(state, tid).get("head_check_since") or st.iso(now))
    if now - st.parse(since) < HEAD_CHECK_WAIT:
        return st.with_task(state, tid, head_check_since=since), "merge_pending"
    reason = HEAD_UNPLACED.format(head=head[:12], merge=str(pr.get("merged_sha", ""))[:12], wait=HEAD_CHECK_WAIT)
    body = f"{reason}\n\nLook at that merge on main: revert it if it holds work nobody reviewed, then re-queue the task."
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-merged-head", f"{tid}: a merged head the runner could not check", "blocked", body)
    return _close_history(st.with_task(state, tid, status=st.BLOCKED, reason=reason), tid, pr, "not_done"), "not_done"


def _merged(state: State, tid: str, pr: dict[str, Any], cfg: Config, now: datetime, reviewed: bool = True) -> tuple[State, str]:
    """A merged PR: DONE only from check_done and a reviewed head; otherwise main is red (governance
    section 5). A merged head nobody reviewed (work pushed after the review that merged on its own) is
    treated like a tree mismatch: the task is BLOCKED and main is red with check "review", so FIX-MAIN
    reverts the merge and the task then returns to the queue with its attempt counted (D-583, D-584)."""
    problems = verify.check_done(pr, pr.get("head_tree", ""), pr.get("merge_tree", ""))
    if not reviewed:
        entry_sha = str(st.entry(state, tid).get("reviewed_sha") or "")
        problems = [UNREVIEWED_MERGE.format(head=str(pr.get("head_sha"))[:12], reviewed=entry_sha[:12]), *problems]
    if problems and tid == st.FIX_MAIN:
        return _close_history(record_failure(state, tid, "; ".join(problems)), tid, pr, "not_done"), "not_done"
    if problems:
        out = st.with_task(state, tid, status=st.BLOCKED, reason="; ".join(problems))
        merge = str(pr.get("merged_sha", ""))
        out = set_main_red(out, cfg, "tree" if reviewed else "review", merge, (tid, merge, list(pr.get("files", []))), now)
        return _close_history(out, tid, pr, "not_done"), "not_done"
    facts = {
        "merged_sha": pr.get("merged_sha", ""),
        "merged_at": pr.get("merged_at", ""),  # read by scripts/progress.py (D-479)
        "files": list(pr.get("files", [])),  # what FIX-MAIN may touch if this merge turns main red
    }
    return _mark_done(state, tid, pr, facts)


def _mark_done(state: State, tid: str, pr: dict[str, Any], facts: dict[str, Any]) -> tuple[State, str]:
    """DONE with the merge facts, or BLOCKED for a cleanup task whose stage proof is not recorded yet."""
    if not _proof_ok(state, tid):
        blocked = st.with_task(state, tid, status=st.BLOCKED, reason=PROOF_MISSING, **facts)
        return _close_history(blocked, tid, pr, "proof_missing"), "done"
    return _close_history(st.with_task(state, tid, status=st.DONE, **facts), tid, pr, "done"), "done"


def _without_pr(state: State, env: Env, task: dict[str, Any], now: datetime) -> tuple[State, str]:
    """MERGE_PENDING with no pull request. A reviewed head that main already contains is an empty
    hand-in, for which GitHub opens no pull request, so it is resolved here instead of waiting
    forever (T008 on October 30 stalled the build this way, D-551): a cleanup task's is resolved
    by _resolve_empty, any other task's is a failed attempt. Otherwise the pull request is still to come."""
    tid, head = task["id"], str(task.get("reviewed_sha") or "")
    if not head or env.in_main(head) is not True:
        return state, "merge_pending"
    if task.get("type") != "cleanup":
        failed = record_failure(state, tid, NO_CHANGES)
        return _close_history(failed, tid, {"head_sha": head}, "no_changes"), "no_changes"
    return _resolve_empty(state, env, tid, head, now)


def _resolve_empty(state: State, env: Env, tid: str, head: str, now: datetime) -> tuple[State, str]:
    """A cleanup task that found nothing to change certifies main as it was at hand-in, `head` (D-551).

    Nothing merges, so `merged_sha` is that commit and no files move. It counts as DONE (or BLOCKED
    for its stage proof, like any cleanup merge) once `Ci`, `Twin` and `Ally` are known green on it:
    either it is a merge the runner already marked DONE from its pull request's green checks and equal
    trees, or main's own checks say so (BUILD_BRIEF.md:261-263). A check that failed on it is a failed
    attempt (the next one runs on the newer main); while the checks are unknown it waits, saying why,
    for at most EMPTY_WAIT after the attempt ended, then that too is a failed attempt, so it never
    stalls the build the way the missing pull request did."""
    green = _green_on_main(state, env, head)
    if green is False:
        return _empty_failed(state, tid, head, f"empty hand-in: Ci, Twin or Ally failed on main {head[:12]}")
    if green is None:
        since = _empty_since(state, tid, now)
        if now - st.parse(since) >= EMPTY_WAIT:
            return _empty_failed(state, tid, head, f"empty hand-in: Ci, Twin and Ally still unknown on main {head[:12]} after {EMPTY_WAIT}")
        why = f"empty hand-in, nothing to merge; waiting for Ci, Twin and Ally green on main {head[:12]}"
        return st.with_task(state, tid, auto_merge={"enabled": False, "why": why, "head": head}, empty_since=since), "merge_pending"
    facts = {"merged_sha": head, "merged_at": st.iso(now), "files": [], "empty_handin": True}
    return _mark_done(state, tid, {"head_sha": head}, facts)


EMPTY_WAIT = timedelta(hours=4)  # how long an empty hand-in waits for main's checks to be known (D-551)


def _green_on_main(state: State, env: Env, head: str) -> bool | None:
    """True for a merge the runner marked DONE (not an empty hand-in), else main's checks on it (None: unknown)."""
    merges = {t.get("merged_sha") for t in state["tasks"] if t.get("status") == st.DONE and not t.get("empty_handin")}
    return True if head in merges else env.main_checks_green(head)


def _empty_since(state: State, tid: str, now: datetime) -> str:
    """When the empty hand-in started waiting: kept on the task, else its attempt's end, else now."""
    task = st.entry(state, tid)
    history = task.get("history") or [{}]
    return str(task.get("empty_since") or history[-1].get("ended_at") or st.iso(now))


def _empty_failed(state: State, tid: str, head: str, reason: str) -> tuple[State, str]:
    failed = st.with_task(record_failure(state, tid, reason), tid, empty_since=None)
    return _close_history(failed, tid, {"head_sha": head}, "check_failed"), "check_failed"


PROOF_MISSING = st.PROOF_MISSING


def _proof_ok(state: State, tid: str) -> bool:
    """A cleanup task is DONE only with its stage's named proof recorded (governance section 6)."""
    task = st.entry(state, tid)
    if task.get("type") != "cleanup":
        return True
    proof = (state.get("stage_proofs") or {}).get(str(task.get("stage"))) or {}
    return bool(str(proof.get("evidence", "")).strip())


def record_proofs(cfg: Config, state: State, now: datetime) -> State:
    """For each cleanup task waiting for its stage proof in a stage the runner proves itself
    (cfg.proof_stages, runner/proof.py): record `stage_proofs[N]` once the check finds the evidence
    true, else note on the task what the proof still waits for (`proof_waits_for`, shown in STATUS.md).
    In a stage proved by hand (proof.HAND_RECORDED) the note is the reason and the command (D-1473).
    Nothing is ever recorded that the check did not find true (D-551)."""
    out = state
    for task in state["tasks"]:
        stage = str(task.get("stage"))
        if not st.awaits_proof(task) or _proof_ok(out, task["id"]):
            continue
        if stage in proof.HAND_RECORDED:
            out = _note_proof_waits(out, task, [proof.hand_reason(stage)])
            continue
        if cfg.stage_proof is None or stage not in cfg.proof_stages:
            continue
        try:
            record, missing = cfg.stage_proof(out, stage)
        except Exception as exc:  # noqa: BLE001  # reason: an unreadable nightly or git error must not stop the cycle (D-551)
            record, missing = None, [f"the proof check failed: {str(exc)[:200]}"]
        if record:
            proofs = dict(out.get("stage_proofs") or {}, **{stage: dict(record, at=st.iso(now))})
            out = st.with_task(dict(out, stage_proofs=proofs), task["id"], proof_waits_for=None)
        else:
            out = _note_proof_waits(out, task, missing)
    return out


def _note_proof_waits(state: State, task: dict[str, Any], missing: list[str]) -> State:
    """Set `proof_waits_for` only when it changed, so an unchanged note writes nothing."""
    return state if task.get("proof_waits_for") == missing else st.with_task(state, task["id"], proof_waits_for=missing)


def release_proven(state: State) -> State:
    """A cleanup task blocked only for its missing proof becomes DONE once the proof is recorded."""
    out = state
    for task in state["tasks"]:
        if task.get("status") == st.BLOCKED and task.get("reason") == PROOF_MISSING and _proof_ok(state, task["id"]):
            out = st.with_task(out, task["id"], status=st.DONE, reason=None)
    return out


def _auto_merge(state: State, env: Env, tid: str, head: str) -> State:
    """Turn on auto-merge only for the reviewed head under the task's lease (D-486); record the outcome.
    The early step's pass (`_EarlyEnv`, D-4180) leaves it, and the state, to the session's cycle."""
    if isinstance(env, _EarlyEnv):
        return state
    task = st.entry(state, tid)
    reason = verify.auto_merge_reason(state, str(task.get("branch", "")), head, st.leases_of(state))
    if reason:
        return st.with_task(state, tid, auto_merge={"enabled": False, "why": reason, "head": head})
    done, how = env.enable_auto_merge(str(task.get("branch", "")), head)
    return st.with_task(state, tid, auto_merge={"enabled": done, "why": how, "head": head})


# ---- red main (docs/governance.md section 5)


def _fix_main_fields(cfg: Config, offending: tuple[str, str, list[str]]) -> dict[str, Any]:
    """FIX-MAIN as a real task: harness class, Sonnet worker, Opus reviewer, revert first (5.2)."""
    tid, sha, files = offending
    goal = (
        f"Fix main. First option: `git revert --no-edit {sha or '<offending squash commit>'}` "
        f"(the merge of {tid or 'an unknown task'}), then `git checkout origin/main -- docs/decisions.md` so the "
        "log keeps every entry (it is append-only; the reverted task's entries stand as history, D-1088) and "
        "append your own entry at the end; if the revert touches a protected or locked path, end the commit "
        "message with a `Plan-Change: D-<your entry>` trailer. Patch over only if the revert itself would break main, "
        "and say why in the report."
    )
    return {
        "type": "harness", "model": cfg.models["sonnet"], "reviewer_model": cfg.models["opus"],
        "owns": sorted(set(files)), "deps": [], "status": st.QUEUED, "attempts": 0, "slug": "revert",
        "branch": "claude/task/FIX-MAIN-revert", "revert_sha": sha, "offending_task": tid, "goal": goal,
        "retry_after": None, "last_failure": None, "reason": None,
    }


def set_main_red(
    state: State, cfg: Config, check: str, sha: str, offending: tuple[str, str, list[str]], now: datetime
) -> State:
    """Set main_red with the failing check and SHA and queue FIX-MAIN for the offending merge (5.1, 5.2)."""
    tid, merge, files = offending
    out = copy.deepcopy(state)
    out["main_red"] = {"check": check, "sha": sha, "task": tid, "revert_sha": merge, "files": files, "set_at": st.iso(now)}
    return st.with_task(out, st.FIX_MAIN, **_fix_main_fields(cfg, offending), **fresh_rounds())


def offending_merge(state: State) -> tuple[str, str, list[str]]:
    """The latest DONE merge (task, squash SHA, files): what a red nightly or smoke run blames first.
    An empty hand-in merged nothing (its `merged_sha` is another task's merge), so it is never blamed (D-551)."""
    merged = [
        t for t in state["tasks"]
        if t.get("status") == st.DONE and t.get("merged_sha") and t["id"] != st.FIX_MAIN and not t.get("empty_handin")
    ]
    if not merged:
        return "", "", []
    last = max(merged, key=lambda t: str(t.get("merged_at", "")))
    return str(last["id"]), str(last["merged_sha"]), list(last.get("files", []))


def _smoke(state: State, env: Env, now: datetime, why: str) -> tuple[State, bool, str]:
    """Run the smoke test on main and record the run in state (the 'verified' of governance 5.3).
    A run that outran its budget is recorded with `timed_out` (D-1178). A result this job's step before the
    session produced for the same head (the real Env's `smoke_source`) has it in `why`, e.g. "start routine
    (pre-session)", and `seconds` is how long smoke.sh ran when the env says (D-2028). A smoke still running in
    the background (the real Env's `smoke_pending`) is no verdict and is not recorded: the next call collects it
    (D-2560)."""
    ok, head = env.smoke_main()
    if _smoke_pending(env):
        return state, False, head
    source = str(getattr(env, "smoke_source", "") or "")
    run: dict[str, Any] = {"sha": head, "ok": ok, "at": st.iso(now), "why": f"{why} ({source})" if source else why}
    seconds = getattr(env, "smoke_seconds", None)
    if isinstance(seconds, int) and not isinstance(seconds, bool):
        run["seconds"] = seconds
    if _smoke_timed_out(env):
        run["timed_out"] = True
    out = dict(state, smoke_runs=[*state.get("smoke_runs", [])[-19:], run])
    return out, ok, head


def _smoke_pending(env: Env) -> bool:
    """Whether the env's smoke is still running in the background past this call's wait (the real Env sets
    `smoke_pending`, D-2560): no verdict yet, the session runs the runner again to collect it."""
    return bool(getattr(env, "smoke_pending", False))


SMOKE_PENDING = "smoke_pending"  # the cycle result while the smoke runs on in the background (D-2560)


def _start_smoke(state: State, env: Env, now: datetime, ancestry: int = 0) -> tuple[State, bool, str]:
    """The start routine's smoke (BUILD_BRIEF.md:240): a green run already recorded for main's very head is reused
    (`st.reusable_smoke`) when the nightly is not red on that head and `main`'s own checks on it are not red, and
    the reuse is recorded as a run of its own (`why` "start routine (reused <at>)", `reused` the green run's time,
    no `seconds`); otherwise the smoke runs (`_smoke`). Reuse is only ever green on a head that was smoked green,
    so `main_red` and FIX-MAIN are untouched by it (D-2560). When this job has its own smoke for the head (the real
    Env's `own_smoke_for`: a pre-session or background result, or a background smoke still running), that is judged,
    so a red of its own always counts (D-498, set_main_red); the one exception (D-3058) is an own smoke still running
    with no verdict while a green on the head passes the reuse in full: the env stops it (`yield_own_smoke`, which
    refuses once a result exists) and the green stands. With no own smoke and no same-head green, the last real green
    on an ancestor at most `ancestry` first-parent commits back stands when every commit since is a DONE task's
    squash merge, or a merge whose identical tree passed `Ci`, `Twin` and `Ally` (D-3156), that nothing doubts
    (`_ancestry_reuse`, D-3058); any doubt or error runs the smoke. D-4180: first, this job's own smoke of an
    ancestor A that would be that base once green (`_keep_ancestor_smoke`) is kept rather than stopped and its
    verdict recorded on A; a timeout or one still running ends this call there, before `settle_background_smoke`."""
    head = env.main_head()
    state, verdict = _keep_ancestor_smoke(state, env, now, head, ancestry)
    if verdict is not None:
        return state, False, verdict
    settle = getattr(env, "settle_background_smoke", None)
    if callable(settle):
        settle(head)  # a smoke of a head main has left is stopped first, so a reuse may stand (D-2560)
    own = _own_smoke_for(env, head)
    kept = st.reusable_smoke(state, head, now)
    if kept is not None and _head_doubted(env, head):
        kept = None
    if own and not (kept is not None and _yield_own_smoke(env, head)):
        return _smoke(state, env, now, "start routine")
    if kept is not None:
        since = str(kept.get("reused") or kept.get("at"))
        run = {"sha": head, "ok": True, "at": st.iso(now), "why": f"start routine (reused {since})", "reused": since}
        return dict(state, smoke_runs=[*state.get("smoke_runs", [])[-19:], run]), True, head
    based = _ancestry_reuse(state, env, head, now, ancestry)
    if based is None:
        return _smoke(state, env, now, "start routine")
    base, since = based
    run = {"sha": head, "ok": True, "at": st.iso(now), "why": f"start routine (ancestry reuse of {base[:12]}, {since})",
           "reused": since, "base": base}
    return dict(state, smoke_runs=[*state.get("smoke_runs", [])[-19:], run]), True, head


def _keep_ancestor_smoke(state: State, env: Env, now: datetime, head: str, limit: int) -> tuple[State, str | None]:
    """D-4180: when this job's own smoke is for an ancestor A of `head` (`own_smoke_state`) and `head` has neither
    a same-head nor an ancestry reuse standing now but A qualifies (`_ancestor_qualifies`), the smoke is kept and
    collected (`collect_own_smoke`). Still running: (state, A), `smoke_pending`, nothing recorded. Finished: its
    verdict is recorded as a real run on A (`_record_ancestor_run`); a timeout or a smoke lost without a result
    gives (state, A) with `smoke_timed_out`; a green or red gives (state, None), so the start routine goes on as
    before: a green on A makes the ancestry reuse stand, a red on A doubts it and the head is smoked. A red on A
    never sets `main` red. Anything else, an env without the readers included: (state, None), unchanged."""
    read, collect = getattr(env, "own_smoke_state", None), getattr(env, "collect_own_smoke", None)
    if limit < 1 or not callable(read) or not callable(collect):
        return state, None
    own = read(head)
    sha = str(own.get("sha") or "") if isinstance(own, dict) else ""
    if not sha or sha == head or _reuse_stands(state, env, head, now, limit):
        return state, None
    if not _ancestor_qualifies(state, env, head, sha, limit):
        return state, None
    ok, _ = collect(own)
    if _smoke_pending(env):
        return state, sha
    state = _record_ancestor_run(state, env, now, head, sha, ok)
    return state, (sha if not ok and _smoke_timed_out(env) else None)


def _reuse_stands(state: State, env: Env, head: str, now: datetime, limit: int) -> bool:
    """Whether `head` has a same-head reuse (D-2560) or an ancestry reuse (D-3058) standing now."""
    if st.reusable_smoke(state, head, now) is not None and not _head_doubted(env, head):
        return True
    return _ancestry_reuse(state, env, head, now, limit) is not None


def _ancestor_qualifies(state: State, env: Env, head: str, sha: str, limit: int) -> bool:
    """Whether `sha` would be the ancestry reuse's base for `head` once a fresh real green is recorded on it (D-4180):
    `st.ancestry_pending` over `main_first_parents(head, limit + 1)` with `green_twin_tree` as the proof, and
    `_head_doubted` holds for no commit from the head to `sha`, both included. Any error is False."""
    parents, twin = getattr(env, "main_first_parents", None), getattr(env, "green_twin_tree", None)
    if not callable(parents):
        return False
    try:
        chain = list(parents(head, limit + 1) or [])
        if not chain or chain[0] != head:
            return False
        if not st.ancestry_pending(state, chain, sha, st.done_merges(state), limit, twin if callable(twin) else None):
            return False
        return not any(_head_doubted(env, c) for c in chain[: chain.index(sha) + 1])
    except Exception:  # noqa: BLE001  # reason: an unreadable chain, state or check stops the ancestor's smoke as before (D-4180)
        return False


def _record_ancestor_run(state: State, env: Env, now: datetime, head: str, sha: str, ok: bool) -> State:
    """`state` with the kept ancestor smoke's verdict as a real run on `sha` (D-4180): `at` the result's own time
    (`smoke_at`) when it parses, else now; `why` "start routine (<source>, ancestor of <head>)"; `seconds` when
    known; `timed_out` for a timeout or a smoke lost without a result. Not recorded again when a run on `sha` with
    the same verdict, no `reused` and no `base`, is already recorded at or after that time."""
    try:
        at = st.iso(st.parse(str(getattr(env, "smoke_at", "") or "")))
    except ValueError:
        at = st.iso(now)
    source = str(getattr(env, "smoke_source", "") or "")
    run: dict[str, Any] = {"sha": sha, "ok": ok, "at": at,
                           "why": f"start routine ({source + ', ' if source else ''}ancestor of {head[:12]})"}
    seconds = getattr(env, "smoke_seconds", None)
    if isinstance(seconds, int) and not isinstance(seconds, bool):
        run["seconds"] = seconds
    if _smoke_timed_out(env):
        run["timed_out"] = True
    if any(_same_result(r, run) for r in state.get("smoke_runs") or []):
        return state
    return dict(state, smoke_runs=[*state.get("smoke_runs", [])[-19:], run])


def _same_result(old: Any, run: dict[str, Any]) -> bool:
    """Whether `old` already records `run`'s result (D-4180): the same SHA and verdict, no reuse, at or after its time."""
    if not isinstance(old, dict) or old.get("sha") != run["sha"] or old.get("reused") or old.get("base"):
        return False
    if old.get("ok") is not run["ok"] or bool(old.get("timed_out")) != bool(run.get("timed_out")):
        return False
    try:
        return st.parse(str(old.get("at") or "")) >= st.parse(run["at"])
    except ValueError:
        return False


def _yield_own_smoke(env: Env, head: str) -> bool:
    """The env's `yield_own_smoke(head)` (D-3058): True when it stopped this job's own smoke of `head`, still running
    with no result; an env without one (the drills' FakeEnv) never stops it."""
    stop = getattr(env, "yield_own_smoke", None)
    return bool(stop(head)) if callable(stop) else False


def _ancestry_reuse(state: State, env: Env, head: str, now: datetime, limit: int) -> tuple[str, str] | None:
    """(base SHA, its real green run's time) for an ancestry reuse (D-3058), or None (run the smoke). `main`'s
    first-parent chain comes from the env's `main_first_parents` (absent: no reuse); `st.ancestry_smoke` judges the
    state, then the nightly and `main`'s checks must doubt none of the commits after the base, nor the base
    (`_head_doubted`). A commit that is no DONE task's squash merge may stand in the chain when the env's
    `green_twin_tree` says a commit with its identical tree passed `Ci`, `Twin` and `Ally` (D-3156); an env without
    one (the drills' FakeEnv) proves nothing. Any error is no reuse."""
    parents = getattr(env, "main_first_parents", None)
    if limit < 1 or not callable(parents):
        return None
    twin = getattr(env, "green_twin_tree", None)
    try:
        chain = list(parents(head, limit + 1) or [])
        if not chain or chain[0] != head:
            return None
        found = st.ancestry_smoke(state, chain, st.done_merges(state), now, limit, twin if callable(twin) else None)
        if found is None or any(_head_doubted(env, sha) for sha in chain[: chain.index(found[0]) + 1]):
            return None
        return found[0], str(found[1]["at"])
    except Exception:  # noqa: BLE001  # reason: an unreadable chain, state or check must run the smoke, never stop the cycle (D-3058)
        return None


def _own_smoke_for(env: Env, head: str) -> bool:
    """The env's `own_smoke_for(head)` (D-2560); an env without one (the drills' FakeEnv) has none."""
    own = getattr(env, "own_smoke_for", None)
    return bool(own(head)) if callable(own) else False


def _head_doubted(env: Env, head: str) -> bool:
    """Whether something outside `smoke_runs` doubts `head` (D-2560): kit/nightly.json is for it and not a success,
    or `Ci`, `Twin` or `Ally` failed on it. Either way the start routine runs the smoke rather than reuse a green."""
    nightly = env.read_nightly() or {}
    if nightly.get("sha") == head and nightly.get("conclusion") != "success":
        return True
    return env.main_checks_green(head) is False


def _smoke_timed_out(env: Env) -> bool:
    """Whether the env's last smoke run outran SMOKE_TIMEOUT (the real Env sets `smoke_timed_out`)."""
    return bool(getattr(env, "smoke_timed_out", False))


SMOKE_TIMEOUTS_BEFORE_NOTE = 3  # timeouts on one head before the outbox hears of it (D-1178)


def _smoke_timeouts(state: State, head: str) -> int:
    return sum(1 for r in state.get("smoke_runs", []) if r.get("sha") == head and r.get("timed_out"))


def _nightly_red_on_head(env: Env) -> str:
    nightly = env.read_nightly() or {}
    sha = str(nightly.get("sha", ""))
    if nightly.get("conclusion") == "failure" and sha and sha == env.main_head():
        return sha
    return ""


def clear_main_red(cfg: Config, state: State, env: Env, now: datetime) -> tuple[State, str]:
    """Clear main_red only on a recorded green smoke run on main's head and, when kit/nightly.json is
    for that head, a successful nightly; then the reverted task returns with attempts+1 (5.3, 5.4), but
    only when FIX-MAIN's merged files revert its work (`fix_main_reverted`, D-3752); the history record
    says `outcome` ("reverted" or "fixed_otherwise") and `fix_files`. A red smoke run after FIX-MAIN merged is revert_landed_red: FIX-MAIN stays DONE (D-1099)."""
    state, ok, head = _smoke(state, env, now, "verify FIX-MAIN")
    if not ok and _smoke_pending(env):
        return state, SMOKE_PENDING  # still running: the session collects it with its next call (D-2560)
    if not ok and _smoke_timed_out(env):
        return state, "main_red"  # no verdict yet: main stays red until a smoke finishes (D-1178)
    if not ok:
        return revert_landed_red(cfg, state, head, now), "main_red"
    nightly = env.read_nightly() or {}
    if nightly.get("sha") == head and nightly.get("conclusion") != "success":
        return state, "main_red"
    fix = st.entry(state, st.FIX_MAIN)
    reverted = fix_main_reverted(state["main_red"], fix, cfg.shared)
    red = dict(state["main_red"], cleared_at=st.iso(now), cleared_on=head,
               outcome="reverted" if reverted else "fixed_otherwise", fix_files=list(fix.get("files") or []))
    out = dict(state, main_red=None, main_red_history=[*state.get("main_red_history", []), red])
    if red.get("task") and reverted:
        out = record_failure(out, str(red["task"]), f"reverted by FIX-MAIN ({red['check']} red on {str(red['sha'])[:12]})")
    return out, "main_cleared"


DECISIONS_LOG = "docs/decisions.md"  # append-only: every FIX-MAIN adds its entry, so it proves no revert (D-3752)


def fix_main_reverted(red: dict[str, Any], fix: dict[str, Any], shared: list[str]) -> bool:
    """Whether the merged FIX-MAIN changed the offending task's work back (D-3752, governance 5.3 and 5.4).

    FIX-MAIN is squash-merged, so neither main's history nor the squash message proves a revert; the
    merged files do. `red["files"]` are the offending merge's files, `fix["files"]` FIX-MAIN's merged
    ones. The offending task's own paths are its files not under a shared path (matched as
    runner/verify.py matches them); with none, any of its files but the decisions log counts. An empty
    hand-in reverted nothing. Unknown stays on the safe side, a revert: FIX-MAIN's files not recorded,
    or the offending merge's files not recorded."""
    fix_files = set(fix.get("files") or [])
    if fix.get("empty_handin") and not fix_files:
        return False
    red_files = list(red.get("files") or [])
    if not fix_files or not red_files:
        return True
    own = [f for f in red_files if not verify._under(f, shared) and not verify._shared_notes(f, tuple(shared))]
    candidates = own or [f for f in red_files if f != DECISIONS_LOG]
    return bool(fix_files.intersection(candidates))


def _red_main_step(cfg: Config, env: Env, state: State, now: datetime) -> tuple[State, str]:
    """Turn main red on a failed nightly for its head; re-arm a BLOCKED FIX-MAIN (D-1099); try to clear
    once FIX-MAIN is DONE."""
    if not state.get("main_red"):
        sha = _nightly_red_on_head(env)
        if not sha:
            return state, ""
        return set_main_red(state, cfg, "nightly", sha, offending_merge(state), now), "main_red"
    red_sha = str(state["main_red"].get("sha", ""))
    if _false_smoke_red(state) and _smoke_env_strikes(state, red_sha) < SMOKE_ENV_STRIKES and env.main_checks_green(red_sha) is True:
        return clear_false_red(state, now), "false_red_cleared"
    if st.status(state, st.FIX_MAIN) == st.BLOCKED:
        return blocked_fix_main(cfg, state, now)
    if st.status(state, st.FIX_MAIN) != st.DONE:
        return state, ""
    return clear_main_red(cfg, state, env, now)


# ---- a BLOCKED FIX-MAIN while main is red (D-1099)

FIX_MAIN_ROUNDS = 3  # retries (fresh sets of attempts) of a BLOCKED FIX-MAIN while main is red, before a person must act
FIX_MAIN_COOL_OFF = timedelta(minutes=30)  # from the cycle that first finds FIX-MAIN BLOCKED to its retry
FIX_MAIN_BLOCKED = "fix_main_blocked"  # the cycle result while a BLOCKED FIX-MAIN cools off or waits for a person
ROUNDS_MARK = "\n\nEarlier sets of FIX-MAIN attempts ended BLOCKED (D-1099):"
REVERT_LANDED = "the revert merged, but the smoke test is still red on main {head} (D-1099)"


def fresh_rounds() -> dict[str, Any]:
    """The retry fields of a FIX-MAIN queued for a new red main: no retries, no cool-off, no escalation."""
    return {"fix_main_rounds": [], "blocked_at": None, "escalated_at": None}


def blocked_fix_main(cfg: Config, state: State, now: datetime) -> tuple[State, str]:
    """FIX-MAIN BLOCKED while main is red, whatever the cause (every attempt used, a permission block, a
    rejected push): retried by the runner itself, never left for a hand edit of the state (D-1099).

    The cycle that first finds it BLOCKED stamps `blocked_at`; once FIX_MAIN_COOL_OFF has passed from
    then, rearm_fix_main starts the next retry ("main_red", which chains the next cycle, D-500). After
    FIX_MAIN_ROUNDS retries it stays BLOCKED and escalate_fix_main asks a person, once. Main stays red
    throughout: only a verified green run clears it (governance 5.3)."""
    fix = st.entry(state, st.FIX_MAIN)
    if len(fix.get("fix_main_rounds") or []) >= FIX_MAIN_ROUNDS:
        return escalate_fix_main(cfg, state, now), FIX_MAIN_BLOCKED
    since = fix.get("blocked_at")
    if not since:
        return st.with_task(state, st.FIX_MAIN, blocked_at=st.iso(now)), FIX_MAIN_BLOCKED
    if now - st.parse(str(since)) < FIX_MAIN_COOL_OFF:
        return state, FIX_MAIN_BLOCKED
    return rearm_fix_main(cfg, state, now), "main_red"


def rearm_fix_main(cfg: Config, state: State, now: datetime) -> State:
    """Retry N: QUEUED with `attempts` 0 (Sonnet first again, attempt_model), the retry kept in the task's
    and main_red's `fix_main_rounds` ({round: N, at, blocked_at, reason: why the set before it ended}),
    every earlier set's failure added to the goal and the last one in `last_failure`, and one outbox
    item for Casey (D-1099). `owns`, `revert_sha`, `offending_task` and the branch stay as they are."""
    fix = st.entry(state, st.FIX_MAIN)
    reason = str(fix.get("reason") or fix.get("last_failure") or "unknown")
    n = len(fix.get("fix_main_rounds") or []) + 1
    rounds = [*(fix.get("fix_main_rounds") or []), {"round": n, "at": st.iso(now), "blocked_at": fix.get("blocked_at"),
                                                     "reason": reason[:1500]}]
    last = f"FIX-MAIN retry {n} of {FIX_MAIN_ROUNDS}: the set of attempts before it ended BLOCKED: {reason}"
    out = st.with_task(state, st.FIX_MAIN, status=st.QUEUED, attempts=0, reason=None, retry_after=None, blocked_at=None,
                       last_failure=last, goal=_goal_with_rounds(str(fix.get("goal") or ""), rounds), fix_main_rounds=rounds)
    out["main_red"] = dict(out["main_red"], fix_main_rounds=rounds)
    title = f"Main is red: FIX-MAIN is blocked; retry {n} of {FIX_MAIN_ROUNDS} started"
    body = _fix_main_report(out, reason) + (f"\n\nThe runner started retry {n} of {FIX_MAIN_ROUNDS}: {MAX_ATTEMPTS} fresh "
                                            f"attempts, at least {FIX_MAIN_COOL_OFF} after it found FIX-MAIN blocked. "
                                            "Nothing is needed from you yet.")
    outbox.write_outbox(cfg.outbox_dir, f"{_red_id(out)}-retry-{n}", title, "info", body)
    return out


def escalate_fix_main(cfg: Config, state: State, now: datetime) -> State:
    """Every retry used: FIX-MAIN stays BLOCKED and one outbox item says what a person must do (D-1099)."""
    fix = st.entry(state, st.FIX_MAIN)
    if fix.get("escalated_at"):
        return state
    red = state.get("main_red") or {}
    body = _fix_main_report(state, str(fix.get("reason") or "")) + (
        f"\n\nFIX-MAIN ended BLOCKED after its first set of attempts and after each of its {FIX_MAIN_ROUNDS} retries, so "
        "the runner stops retrying and the build stays stopped until a person acts. Find why the revert fails (the "
        f"failures above), then either make `git revert --no-edit {red.get('revert_sha') or '<offending merge>'}` pass on "
        "a branch that changes only the files listed, or fix what blocks it. Then, from a session that can write "
        'claude/kit-state, run `python3 -m runner --requeue FIX-MAIN --reason "..."`: FIX-MAIN starts again with fresh '
        "attempts. Main clears only when the runner's own smoke run is green on the new head (docs/governance.md section 5).")
    stuck = f"{_red_id(state)}-stuck-{len(fix.get('requeues') or []) + 1}"
    outbox.write_outbox(cfg.outbox_dir, stuck, "Main is red and FIX-MAIN is stuck: a person must act", "blocked", body)
    return st.with_task(state, st.FIX_MAIN, escalated_at=st.iso(now))


def revert_landed_red(cfg: Config, state: State, head: str, now: datetime) -> State:
    """The smoke run is red after FIX-MAIN's revert merged (D-1099). Running the revert again cannot help,
    so FIX-MAIN stays DONE (every cycle smoke-tests main's head again and clears main once it is green,
    clear_main_red) and one outbox item asks a person at once; later red runs write nothing more."""
    fix = st.entry(state, st.FIX_MAIN)
    if fix.get("escalated_at"):
        return state
    reason = REVERT_LANDED.format(head=head[:12])
    body = _fix_main_report(state, reason) + (
        f"\n\nFIX-MAIN's revert is on main (merge `{str(fix.get('merged_sha') or 'unknown')[:12]}`), yet the smoke test "
        "is still red, so the runner does not run the revert again. A person must find what still breaks main and fix "
        "it in a pull request to main. The runner smoke-tests main's head every cycle and clears the red on its own once "
        "it is green (docs/governance.md section 5).")
    outbox.write_outbox(cfg.outbox_dir, f"{_red_id(state)}-revert-landed", "Main is still red after the revert: a person must act",
                        "blocked", body)
    return st.with_task(state, st.FIX_MAIN, escalated_at=st.iso(now), last_failure=reason)


def _red_id(state: State) -> str:
    """The outbox id stem of this red main: FIX-MAIN and the red SHA's first 12 characters."""
    sha = re.sub(r"[^A-Za-z0-9]", "", str((state.get("main_red") or {}).get("sha") or "unknown"))[:12]
    return f"{st.FIX_MAIN}-{sha or 'unknown'}"


def _goal_with_rounds(goal: str, rounds: list[dict[str, Any]]) -> str:
    """The FIX-MAIN goal without any earlier note, then one line per ended set of attempts."""
    lines = "".join(f"\n- before retry {r['round']}: {str(r.get('reason'))[:600]}" for r in rounds)
    return goal.split(ROUNDS_MARK)[0] + ROUNDS_MARK + lines


def _fix_main_report(state: State, reason: str) -> str:
    """What failed, for an outbox item about FIX-MAIN: the red, the merge, the files, the retries."""
    red, fix = state.get("main_red") or {}, st.entry(state, st.FIX_MAIN)
    files = list(red.get("files") or fix.get("owns") or [])
    shown = "".join(f"\n- `{f}`" for f in files[:40]) + (f"\n- ... and {len(files) - 40} more" if len(files) > 40 else "")
    rounds = "".join(f"\n- before retry {r['round']} ({r['at']}): {str(r.get('reason'))[:400]}" for r in fix.get("fix_main_rounds") or [])
    return (f"Main is red: check `{red.get('check')}` on `{red.get('sha')}` since {red.get('set_at', 'unknown')}. "
            f"FIX-MAIN reverts `{red.get('revert_sha') or fix.get('revert_sha')}`, the merge of "
            f"{red.get('task') or fix.get('offending_task') or 'an unknown task'}.\n\nThe last failure:\n{reason[:1500]}"
            f"\n\nFiles FIX-MAIN may change:{shown or ' none recorded'}\n\nEarlier sets of attempts that ended BLOCKED:{rounds or ' none'}")


def _false_smoke_red(state: State) -> bool:
    """main_red came from a smoke run and FIX-MAIN has not started: still safe to withdraw (D-498). A FIX-MAIN
    retried by the runner or re-queued by a person since this red was set has started, even with `attempts`
    back at 0 (D-1099)."""
    red = state.get("main_red") or {}
    fix = st.entry(state, st.FIX_MAIN) or {}
    since = str(red.get("set_at") or "")
    requeued = any(str(r.get("at") or "") >= since for r in fix.get("requeues") or [])
    fresh = not fix.get("attempts") and not fix.get("fix_main_rounds") and not requeued
    return red.get("check") == "smoke" and fix.get("status") in (st.QUEUED, None) and fresh


def clear_false_red(state: State, now: datetime) -> State:
    """Withdraw a smoke-set main_red that the head's own checks contradict: no revert, no blame (D-498).

    The third Actions cycle under the OAuth token marked main red because the smoke test failed in a
    runner image without the test's prerequisites while Ci, Twin and Ally were green on the same
    commit; FIX-MAIN would have reverted an unrelated, older merge."""
    red = dict(state["main_red"], cleared_at=st.iso(now), false_red=True)
    out = dict(state, main_red=None, main_red_history=[*state.get("main_red_history", []), red])
    out = st.with_task(out, st.FIX_MAIN, status=st.SKIPPED, reason="false red: the head's checks were green (D-498)")
    return _note_smoke_env(out, str(red.get("sha", "")), now)


SMOKE_ENV_STRIKES = 3  # smoke reds on one head that green checks excuse before the red is believed (D-498)


def _smoke_env_strikes(state: State, head: str) -> int:
    return sum(1 for n in state.get("smoke_env_problems", []) if n.get("sha") == head)


def _note_smoke_env(state: State, head: str, now: datetime) -> State:
    note = {"sha": head, "at": st.iso(now), "why": "smoke red while Ci, Twin and Ally were green on the head"}
    return dict(state, smoke_env_problems=[*state.get("smoke_env_problems", [])[-9:], note])


def _record_inbox(state: State, cfg: Config, items: list[tuple[str, str, str]], now: datetime) -> State:
    gates = {t["id"]: t for t in cfg.graph if t.get("type") == "gate"}
    for file_id, raw_id, text in items:
        # Outbox ids are task ids, but a hand-written outbox file may carry the lowercase form
        # (`gate-p` on October 27): the first live cycle recorded Casey's answer and cleared
        # nothing because of the case (D-497). Match the id the way GitHub shows it.
        outbox_id = raw_id.strip().upper()
        if outbox_id == outbox.GATE_P:
            state = outbox.apply_gate_p_answer(state, text)
        elif outbox_id in gates and st.status(state, outbox_id) == st.WAITING_FOR_OWNER:
            state = _answer_gate(state, cfg, gates[outbox_id], text, now)
        state = dict(state, inbox_processed=[*state.get("inbox_processed", []), file_id])
        note = {"file": file_id, "outbox_id": raw_id, "note": text[:200]}
        state["owner_answers"] = [*state.get("owner_answers", []), note]
    return _release_held_gates(state, gates, now)


def _open_deps(state: State, gate: dict[str, Any]) -> tuple[str, ...]:
    """The gate's graph deps that are not DONE or SKIPPED, in graph order (D-7359)."""
    return tuple(d for d in gate.get("deps") or [] if st.status(state, d) not in st.SATISFIED)


def _answer_gate(state: State, cfg: Config, gate: dict[str, Any], text: str, now: datetime) -> State:
    """Record an owner answer to a waiting gate; a phrase answer while deps are open is held, not applied,
    and the first such hold writes one outbox note naming the open deps (D-7359, D-7316)."""
    open_deps = _open_deps(state, gate)
    out = outbox.apply_owner_answer(state, gate, text, now, open_deps)
    if not st.entry(out, gate["id"]).get("held_answer") or st.entry(out, gate["id"]).get("deps_noted"):
        return out
    title, body = outbox.deps_note(gate, open_deps)
    outbox.write_outbox(cfg.outbox_dir, f"{gate['id']}-waits-for-deps", title, "info", body)
    return st.with_task(out, gate["id"], deps_noted=True)


def _release_held_gates(state: State, gates: dict[str, dict[str, Any]], now: datetime) -> State:
    """Clear each waiting gate whose held phrase answer can now apply: all its deps are DONE or SKIPPED (D-7359)."""
    for gid, gate in gates.items():
        if st.status(state, gid) == st.WAITING_FOR_OWNER and not _open_deps(state, gate):
            state = outbox.release_held(state, gate, now)
    return state


def _adopt_orphan_pr(before: State, after: State, env: Env) -> State:
    """A worker that died after its reviewed head was pushed but before MERGE_PENDING: look at the PR,
    don't redo the work.

    Every lane's lease is looked at (D-515). Only a PR this very attempt finished is adopted (D-584): it
    is open (or already merged) and not one the runner closed itself (`runner_closed_prs`), its head is the task's
    `reviewed_sha`, and that review was made under the lease that died (`review_lease`). Any other PR
    (a closed one with red checks, a head nobody reviewed, an earlier attempt's) leaves the task QUEUED
    for its retry, which continues the branch and is reviewed again."""
    for lease in st.leases_of(before).values():
        if not lease or st.status(before, lease["task"]) != st.IN_PROGRESS:
            continue
        tid = lease["task"]
        if st.status(after, tid) != st.QUEUED:
            continue
        pr = env.pr_for(tid)
        if pr is not None and _finished_by(st.entry(after, tid), pr, lease):
            after = st.with_task(after, tid, status=st.MERGE_PENDING)
    return after


def _finished_by(task: dict[str, Any], pr: dict[str, Any], lease: dict[str, Any]) -> bool:
    """Whether the PR carries the head this lease's attempt reviewed, and is open or already merged (D-584)."""
    closed = pr.get("state", "open") != "open" or pr.get("number") in (task.get("runner_closed_prs") or [])
    if closed and not pr.get("merged"):
        return False
    reviewed = str(task.get("reviewed_sha") or "")
    return bool(reviewed) and pr.get("head_sha") == reviewed and (task.get("review_lease") or {}).get("session") == lease.get("session")


def dead_sessions(state: State, env: Env, own: str, now: datetime) -> set[str]:
    """The sessions of live leases whose worker's backup-runner run is over without handing in (D-3417).

    Only a session named `actions-<run id>` is looked at, never `own` (this cycle's session). Its run is
    dead when its latest attempt is `completed` and was last updated at least DEAD_RUN_GRACE ago: a VM lost
    mid-step ends the job before the always() safety hand-in (backup-runner.yml, D-503) can run, so the
    lease would otherwise hold its lane for the rest of its 3 hours. Fail closed: a queued, in-progress,
    waiting or requested run (a re-run reuses the id), an unreadable run, an Env without `run_status` or
    an answer that does not parse keeps the lease. Nothing here cancels a run."""
    ask = getattr(env, "run_status", None)
    if ask is None:
        return set()
    dead: set[str] = set()
    for lease in st.live_leases(state, now).values():
        session = str(lease.get("session") or "")
        found = ACTIONS_SESSION.match(session)
        if found and session != own and _run_dead(ask, int(found.group(1)), now):
            dead.add(session)
    return dead


def _run_dead(ask: Callable[[int], Any], run_id: int, now: datetime) -> bool:
    """Whether `ask(run_id)` says the run is completed and was last updated DEAD_RUN_GRACE ago or more;
    False on any error or unexpected answer (D-3417)."""
    try:
        status, _, updated = ask(run_id)
        return bool(status == "completed" and st.parse(str(updated)) <= now - DEAD_RUN_GRACE)
    except Exception:  # noqa: BLE001  # reason: any failure keeps the lease (fail closed, D-3417)
        return False


def run_cycle(cfg: Config, env: Env, now: datetime) -> str:
    """Run one cycle and return what it did (for logs and the drills)."""
    env.merge_main()
    base = env.read_state()
    items = env.read_inbox()
    state = st.release_expired(_record_inbox(st.sync_graph(base, cfg.graph), cfg, items, now), now)
    state = st.release_dead(state, dead_sessions(state, env, cfg.session, now))  # pushed against `base` below (D-3417)
    state = release_proven(record_proofs(cfg, state, now))
    state = _adopt_orphan_pr(base, state, env)
    state = drop_closed_wips(recheck_owned_gaps(state, env))
    if state != base:
        if not env.push_state(state, base):
            return "lost_race"  # inbox files stay put and are read again next cycle
        base = state
    env.ack_inbox([file_id for file_id, _, _ in items])
    state, outcomes = _resolve_merges(state, env, cfg, now)
    if outcomes:
        _note_fallback(cfg, base, state)
        if state != base and not env.push_state(state, base):
            _drop_fallback_note(cfg)
            return "lost_race"
        base = state
    wip_sweep(env)  # beside the merge pass's stale-train sweep; reads the state fresh, writes none (D-4720)
    lane = lanes.claim_lane(cfg.lanes, state, now, cfg.lane_hint) or lanes.fix_lane(state, now)
    if lane is None and state.get("main_red"):
        # No lane can claim, yet a red main must still be cleared once FIX-MAIN is DONE, or a task the
        # red-main guard holds in a full lane would stall the build for good (D-630).
        state, red = _red_main_step(cfg, env, state, now)
        if red:
            return red if state == base or env.push_state(state, base) else "lost_race"
    stop = _stop_result(outcomes, lane or cfg.lane_hint, lane is not None, (state, now))
    if stop:
        return stop
    state, red = _red_main_step(cfg, env, state, now)
    if red:
        return red if state == base or env.push_state(state, base) else "lost_race"
    done = next((r for _, _, r in outcomes if r in ("done", RESYNC)), "")
    return _next_step(cfg, env, state, base, now, done, str(lane))


def _stop_result(outcomes: list[tuple[str, str, str]], lane: str | None, claims: bool, at: tuple[State, datetime]) -> str:
    """Why the cycle ends after resolving merges, '' when it goes on to claim (D-620).

    `lane` is the lane this cycle claims on, or (when `claims` is false) the lane its run serves, if
    any. A waiting or failed result on that lane ends the cycle, as with one lane (where every task is
    on lane "1"); one on another lane does not, so a run serving a free lane still claims. With nothing
    to claim, the cycle ends with its own lane's result, else the first waiting result, else
    "lease_live" (a live lease holds the lane), else NO_FREE_LANE."""
    waits = [(task_lane, r) for _, task_lane, r in outcomes if r in WAIT_RESULTS]
    own = [r for task_lane, r in waits if lane is None or task_lane == lane]
    if own:
        return own[0]
    if claims:
        return ""
    if waits:
        return waits[0][1]
    state, now = at
    return "lease_live" if st.live_leases(state, now) else NO_FREE_LANE


def _note_fallback(cfg: Config, before: State, after: State) -> None:
    """The write that sets `lanes_fallback` tells Casey why, through the outbox (D-620)."""
    if lanes.fell_back(before, after):
        outbox.write_outbox(cfg.outbox_dir, "lanes-fallback", "Runner: back to one lane", "info", lanes.fallback_note(after))


def refill_lanes(cfg: Config, state: State, now: datetime, own: str | None = None) -> list[str]:
    """The free lanes a new run should be started for, at most one per task that could be claimed beside
    the tasks in flight; the backup-runner chain step dispatches one run per lane (D-620). None while the
    pacer's last decision is still a wait (`pacing.waiting_until` in the future): nothing fits the usage
    windows then, so a started run would only report `paced` (D-723). None while `main` is red: only
    FIX-MAIN may be claimed then, and the gate's lane pick (`state.run_lane`, the "fix" lane) places it,
    so every run that ends can start these without ever adding a run beside a red main (D-3140). `own`, a
    lane this very run's session is about to claim on (`--resolve-merges`, D-3141), is left out and takes one
    of the tasks. A task a claim has already refused on plan health (its `plan_gap` mark, `plan_health_pass`,
    D-1350) gets no lane either while the check still refuses it: judged read-only (`_plan_keep`; no mark is
    written, only the claim records one) and only on the ids left after the crate rule, as in the claim, so a
    QUEUED task the plan no longer holds (T365, gone from kit/tasks.json by D-3106) cannot start one idle
    run after another (D-3812). An unmarked task is never refused here: this run's checkout may be a task
    branch cut before later merges, so its disk is no evidence against a task no claim has judged."""
    free = lanes.free_lanes(cfg.lanes, state, now)
    if not free or state.get("main_red") or _pacer_waiting(state, now):
        return []
    ids = _by_day(cfg, st.eligible(state, now, _passed(cfg, state), cfg.proof_stages), now)
    ready = lanes.compatible_ids(ids, state, now, lambda tid: _task_def(cfg, state, tid), cfg.locked, cfg.proof_stages)
    keep = _plan_keep(cfg, state)
    if cfg.exclusive_crates:  # the claim's own rule, run claim after claim: no lane for a task over a crate's limit (D-3269, D-3303)
        ready = lanes.claimable_together(_claim_ordered(cfg, state, ready, now), state, now,
                                         lambda tid: _task_def(cfg, state, tid), _crate_limit(cfg), keep)
    else:
        ready = [tid for tid in ready if keep(tid)]
    if own in free:
        free, ready = [lane for lane in free if lane != own], ready[1:]
    return free[: len(ready)]


def _pacer_waiting(state: State, now: datetime) -> bool:
    """True while the recorded pacing decision is a wait whose `waiting_until` is still ahead (D-723)."""
    pace = state.get("pacing") or {}
    until = pace.get("waiting_until")
    if pace.get("decision") != "wait" or not isinstance(until, str):
        return False
    try:
        return st.parse(until) > now
    except ValueError:
        return False


def _open_gate_p(cfg: Config, state: State) -> State | None:
    if st.status(state, "K9") != st.DONE:
        return None
    if st.status(state, outbox.GATE_P) in (st.DONE, st.WAITING_FOR_OWNER, st.SKIPPED):
        return None
    return outbox.hold_for_gate_p(state, cfg.outbox_dir)


def _next_gate(cfg: Config, env: Env, state: State) -> State | None:
    specs = {t["id"]: t for t in cfg.graph if t.get("type") == "gate" and "gate" in t}
    skip = (outbox.GATE_P, *[t["id"] for t in state["tasks"] if t.get("type") == "gate" and t["id"] not in specs])
    gate = st.next_gate(state, skip)
    if gate is None:
        return None
    spec = specs[gate["id"]]
    return outbox.open_gate(state, spec, env.gate_body(spec), cfg.outbox_dir)


def _passed(cfg: Config, state: State) -> set[str] | None:
    return cfg.stage_gate(state) if cfg.stage_gate else None


def _next_step(cfg: Config, env: Env, state: State, base: State, now: datetime, result: str, lane: str = st.LANE_ONE) -> str:
    """Open a gate, or claim the first eligible task that may run beside the tasks in flight on `lane`."""
    opened = _open_gate_p(cfg, state) or _next_gate(cfg, env, state)
    if opened is not None:
        return "gate_open" if env.push_state(opened, base) else "lost_race"
    ids = _by_day(cfg, st.eligible(state, now, _passed(cfg, state), cfg.proof_stages), now)
    ids = lanes.compatible_ids(ids, state, now, lambda tid: _task_def(cfg, state, tid), cfg.locked, cfg.proof_stages)
    ids = _claim_ordered(cfg, state, ids, now)  # resync, `claim_first`, chain, disjoint crates (D-3082)
    ids = _exclusive(cfg, state, ids, now)  # with exclusive crates, none whose crate a task in flight writes (D-3269)
    ids, state = plan_health_pass(cfg, state, ids, now)
    if not ids:
        if state != base and not env.push_state(state, base):
            return "lost_race"
        return "fix_main" if state.get("main_red") else (result or "idle")
    if ids[0] != st.FIX_MAIN:
        state, ok, head = _start_smoke(state, env, now, cfg.smoke_ancestry)  # BUILD_BRIEF.md:240; D-2560, D-3058
        if not ok and _smoke_pending(env):
            return SMOKE_PENDING if state == base or env.push_state(state, base) else "lost_race"
        if not ok and _smoke_timed_out(env):
            # The smoke outran its budget: no verdict on main, no strike (D-498 is for a red result),
            # nothing claimed this cycle; the next run tries again. After a few on one head Casey's
            # outbox hears of it, since a smoke that never finishes starves the build (D-1178).
            if _smoke_timeouts(state, head) == SMOKE_TIMEOUTS_BEFORE_NOTE:
                outbox.write_outbox(cfg.outbox_dir, "smoke-timeouts", "Runner: the smoke test keeps timing out", "info",
                                    f"{SMOKE_TIMEOUTS_BEFORE_NOTE} smoke runs on main at {head[:12]} outran their budget; "
                                    "the build is not red, but no task is claimed until a smoke finishes.")
            return "smoke_timeout" if state == base or env.push_state(state, base) else "lost_race"
        if not ok:
            if env.main_checks_green(head) is True and _smoke_env_strikes(state, head) < SMOKE_ENV_STRIKES:
                # Ci, Twin and Ally passed on this very commit: the smoke failed in the runner's own
                # environment (a missing tool or database), not on main. Record it and stop; nothing is
                # claimed and main is not blamed (D-498). Three strikes on the same head and the red
                # is believed after all: two green branches can still break main together.
                state = _note_smoke_env(state, head, now)
                return "smoke_env" if state == base or env.push_state(state, base) else "lost_race"
            red = set_main_red(state, cfg, "smoke", head, offending_merge(state), now)
            return "main_red" if env.push_state(red, base) else "lost_race"
    state = close_window_on_limit(cfg, state, now)  # D-2225: unchanged unless the limit just closed the window
    task, state = _paced_pick(cfg, state, ids, now)
    if task is None:
        return "paced" if state == base or env.push_state(state, base) else "lost_race"
    claimed = st.claim(state, task["id"], cfg.session, now, lane, taken=cfg.decisions() if cfg.decisions else None)
    claimed = model_window.mark_claim(claimed, task["id"], cfg.model_window, now)  # D-2225; unchanged outside a window
    if not env.push_state(claimed, base):
        return "lost_race"
    done = _work(cfg, env, claimed, task, now)
    # A handed-off FIX-MAIN must reach the session as `handed_off`, or the session stops and the claimed
    # revert is never worked (D-501); only a finished FIX-MAIN cycle reports `fix_main`.
    return "fix_main" if task["id"] == st.FIX_MAIN and done not in ("lost_race", "handed_off") else done


def _exclusive(cfg: Config, state: State, ids: list[str], now: datetime) -> list[str]:
    """With kit/runner.json "exclusive_crates", `lanes.exclusive_ids` over the ordered ids under each crate's limit
    (`_crate_limit`, D-3269, D-3303); else the ids. When every candidate is over a limit the list is empty and the
    cycle ends as with nothing eligible (`idle`): no strike, the lane stays, and no refill run is started."""
    if not cfg.exclusive_crates:
        return ids
    return lanes.exclusive_ids(ids, state, now, lambda tid: _task_def(cfg, state, tid), _crate_limit(cfg))


def _crate_limit(cfg: Config) -> lanes.Limit:
    """Each crate's most tasks in flight: kit/runner.json "crate_cap", 1 in a crate at its `CLAUDE.md` line limit (D-3303)."""
    return lanes.crate_limit(cfg.crate_cap, cfg.crate_full)


def _claim_ordered(cfg: Config, state: State, ids: list[str], now: datetime) -> list[str]:
    """`claim_order` with this cycle's settings: the chains when kit/runner.json asks for critical-path
    order (D-2591), and the ids that share an `app/` crate with a task in flight when it asks for
    "prefer_disjoint_crates" (D-3082)."""
    chains = _chains_or_none(cfg, state)
    crowded: frozenset[str] = frozenset()
    if cfg.prefer_disjoint_crates:
        crowded = lanes.crowded(ids, state, now, lambda tid: _task_def(cfg, state, tid))
    return claim_order(ids, state, cfg.claim_first, chains, crowded)


def claim_order(ids: list[str], state: State, first: tuple[str, ...] = (), chains: dict[str, int] | None = None,
                crowded: frozenset[str] = frozenset()) -> list[str]:
    """The claimable ids in the order the cycle tries them. A resync finishes reviewed work first (D-891);
    then the ids kit/runner.json lists in `claim_first`, in its order (D-2540); then, when `chains` is
    given (kit/runner.json "order": "critical_path", D-2591), the longest chain of open dependents first;
    then, among ids equal on all of those, the ones not in `crowded` (an `app/` crate shared with a task
    in flight, D-3082) before the ones in it; then state order (the sort is stable). Only the order
    changes: a listed id that is not claimable is not in `ids` and is ignored, so a listed task still
    waits for its dependencies, its lane, plan health and pacing, and a crowded id is still claimed when
    nothing else is."""
    rank: dict[str, int] = {}
    for tid in first:
        rank.setdefault(tid, len(rank))
    chain = chains or {}
    return sorted(ids, key=lambda tid: (not st.entry(state, tid).get("resync"), rank.get(tid, len(rank)),
                                        -chain.get(tid, 1), tid in crowded))


CRITICAL_PATH = "critical_path"  # kit/runner.json "order" value that turns on `chain_lengths` (D-2591)


def _chains_or_none(cfg: Config, state: State) -> dict[str, int] | None:
    """`chain_lengths` when kit/runner.json asks for critical-path order (D-2591), else None (state order).
    Any error in it prints one note and gives None, so a malformed graph can never stop a cycle."""
    if cfg.order != CRITICAL_PATH:
        return None
    try:
        return chain_lengths(cfg.graph, state)
    except Exception as exc:  # noqa: BLE001  # reason: ordering is optional; a broken graph must never stop a cycle (D-2591)
        print(f"runner: critical-path order unavailable, using state order: {str(exc)[:200]}")
        return None


def chain_lengths(graph: list[dict[str, Any]], state: State) -> dict[str, int]:
    """For every plan task, the number of tasks on its longest chain of dependents (kit/tasks.json `deps`
    read backwards) that are not DONE or SKIPPED, counting the task itself (D-2591). A finished dependent
    adds nothing and ends that chain. Gate tasks count like any other: an owner wait on the path still
    takes time before the build ends. Memoised and iterative, so ~350 tasks cost one pass; a dependency
    cycle (which `scripts/validate_tasks.py` forbids) is cut where it closes instead of looping forever."""
    finished = (st.DONE, st.SKIPPED)
    open_ids = {t["id"] for t in graph if st.entry(state, t["id"]).get("status") not in finished}
    dependents: dict[str, list[str]] = {t["id"]: [] for t in graph}
    for t in graph:
        for dep in t.get("deps", []):
            if dep in dependents and t["id"] in open_ids:
                dependents[dep].append(t["id"])
    memo: dict[str, int] = {}
    for tid in dependents:
        _chain_from(tid, dependents, memo)
    return memo


def _chain_from(root: str, dependents: dict[str, list[str]], memo: dict[str, int]) -> None:
    """Fill `memo` for `root` and everything below it by an explicit-stack depth-first walk; a node met
    again while still on the stack (a cycle) counts as 0 for the edge that closes it."""
    on_stack: set[str] = set()
    stack: list[tuple[str, bool]] = [(root, False)]
    while stack:
        node, expanded = stack.pop()
        if node in memo:
            continue
        if expanded:
            on_stack.discard(node)
            memo[node] = 1 + max((memo.get(d, 0) for d in dependents[node]), default=0)  # on-stack: not in memo, 0
            continue
        on_stack.add(node)
        stack.append((node, True))
        stack.extend((d, False) for d in dependents[node] if d not in memo and d not in on_stack)


PLAN_GAP_PROBLEMS_KEPT = 10  # problems stored per task; the rest are counted, not listed


def plan_health_pass(cfg: Config, state: State, ids: list[str], now: datetime) -> tuple[list[str], State]:
    """Run the plan-health check (scripts/plan_health.py) on the candidates in order, before any claim
    (A+ plan item 3, D-1350). A task with problems stays QUEUED with its `attempts` untouched and gets a
    `plan_gap` mark ({at, problems}) that STATUS.md lists, and drops out of the list, so the claim goes
    to the next sound candidate. Every candidate is checked, since the pacer may pass over the first sound
    one; a sound task's stale mark is cleared, so a plan fixed on main frees the task by itself. A mark is
    judged only while its task is a candidate: one that stops being eligible (a dependency reopened, a
    stage held) keeps its last mark, which STATUS.md still lists, until its next turn as a candidate;
    that is kept on purpose, since the plan problem it names usually still stands. FIX-MAIN is never
    checked: it is not in the plan."""
    if cfg.plan_health is None:
        return ids, state
    sound: list[str] = []
    for tid in ids:
        problems = [] if tid == st.FIX_MAIN else _health(cfg.plan_health, state, tid)
        state = state if problems is None else _mark_plan_gap(state, tid, problems, now)
        sound += [] if problems else [tid]
    return sound, state


def _plan_keep(cfg: Config, state: State) -> Callable[[str], bool]:
    """Refill's read-only plan-health verdict (D-3812), asked only for the ids that reach it, each checked at
    most once: False only for a task whose entry already carries a `plan_gap` mark (a claim refused it) and
    which the check still refuses. True with no check set, for FIX-MAIN (never checked), for an unmarked task
    (refill's checkout may predate main, so only a claim's own refusal counts), and when the check itself
    fails (None: fail open, as the claim does, D-1350)."""
    check, seen = cfg.plan_health, dict[str, bool]()
    if check is None:
        return lambda _tid: True

    def keep(tid: str) -> bool:
        if tid not in seen:
            marked = tid != st.FIX_MAIN and "plan_gap" in st.entry(state, tid)
            seen[tid] = not (marked and _health(check, state, tid))
        return seen[tid]

    return keep


def _health(check: Callable[[State, str], list[str]], state: State, tid: str) -> list[str] | None:
    """The check's problems, or None when the check itself fails: the task may be claimed as before D-1350
    and its entry, any mark included, is left as it is (an error is no evidence the plan was fixed)."""
    try:
        return list(check(state, tid))
    except Exception as exc:  # noqa: BLE001  # reason: a broken plan-health check must never stop the build (D-1350)
        print(f"runner: plan-health check failed for {tid}: {str(exc)[:200]}")
        return None


def _mark_plan_gap(state: State, tid: str, problems: list[str], now: datetime) -> State:
    """Set, refresh or clear one task's `plan_gap` mark; an unchanged list writes nothing (no churn), and a
    changed one keeps the first `at`, so STATUS.md's "since" is when the hold began."""
    entry = st.entry(state, tid)
    if not problems:
        return _without(state, tid, "plan_gap") if "plan_gap" in entry else state
    kept = problems[:PLAN_GAP_PROBLEMS_KEPT]
    if len(problems) > len(kept):
        kept.append(f"and {len(problems) - len(kept)} more (python3 scripts/plan_health.py {tid})")
    held = entry.get("plan_gap") or {}
    if held.get("problems") == kept:
        return state
    return st.with_task(state, tid, plan_gap={"at": held.get("at") or st.iso(now), "problems": kept})


# ---- owned files and routes at a task's close (T285, D-1869)

OWNED_GAP_TITLE = "{tid}: owned file missing at close"
ROUTES_HEADING = "## 13. Routes"  # docs/architecture.md section 13, T284's route table (D-1868)


def owned_problems(env: Env, tid: str, sha: str, plan_sha: str) -> list[str] | None:
    """What of `tid`'s plan is missing at commit `sha`: each path it owns in `kit/tasks.json` at `plan_sha`
    (a path ending in `/` must be a non-empty folder) and each route row in docs/architecture.md section 13
    whose Wired cell still names it. None when git cannot say or the Env cannot read commits (D-1869)."""
    show, ls = getattr(env, "text_at", None), getattr(env, "files_at", None)
    if show is None or ls is None or not sha or not plan_sha:
        return None
    try:
        plan = show(plan_sha, "kit/tasks.json")
        if plan is None:
            return None
        owns = _owns(plan, tid)
        missing = [p for p in owns if not _present(p, list(ls(sha, p)))]
        rows = _unwired_routes(show(sha, "docs/architecture.md") or "", tid)
    except Exception as exc:  # noqa: BLE001  # reason: a failed git read is no evidence either way (D-1350, D-1869)
        print(f"runner: owned-files check failed for {tid}: {str(exc)[:200]}")
        return None
    return [f"{tid}: {p} missing on main" for p in missing] + [
        f"{tid}: route {r} still reads Wired {tid} in docs/architecture.md section 13" for r in rows]


def _owns(plan_text: str, tid: str) -> list[str]:
    """The `owns` list of `tid` in a kit/tasks.json text ([] when the task is not in it), without the files
    it lists under `deletes`: its goal removes them from main, so their absence is no gap (D-2922); nor the folder of an owned
    `.rs` file, which only gives a file at its ceiling room to grow (D-7627)."""
    tasks = json.loads(plan_text).get("tasks", [])
    found = next((t for t in tasks if t.get("id") == tid), {})
    gone = set(found.get("deletes") or []) | {f"{str(p)[:-3]}/" for p in found.get("owns") or [] if str(p).endswith(".rs")}
    return [str(p) for p in found.get("owns") or [] if p not in gone]


def _present(path: str, files: list[str]) -> bool:
    """A folder path (ending in `/`) has a file under it; a file path is itself a file."""
    return bool(files) if path.endswith("/") else path in files


def _unwired_routes(arch: str, tid: str) -> list[str]:
    """`METHOD path` of every section-13 row whose Wired cell is `tid`."""
    section = arch.split(ROUTES_HEADING, 1)[1].split("\n## ", 1)[0] if ROUTES_HEADING in arch else ""
    rows = [[c.strip() for c in line.strip().strip("|").split("|")] for line in section.splitlines() if line.startswith("|")]
    return [f"{r[0]} {r[1]}" for r in rows if len(r) == 4 and r[3] == tid]


def mark_owned_gap(state: State, env: Env, cfg: Config, tid: str, now: datetime) -> State:
    """At a close that made the task DONE (not an empty hand-in, not FIX-MAIN), check its plan at the merge.
    A miss never un-merges and never holds the lane: the task stays DONE with an `owned_gap` mark ({at,
    problems}) and one outbox item, so the overseer hears of it in the same cycle (D-1869)."""
    entry = st.entry(state, tid)
    if entry.get("status") != st.DONE or entry.get("empty_handin") or tid == st.FIX_MAIN:
        return state
    merge = str(entry.get("merged_sha") or "")
    problems = owned_problems(env, tid, merge, merge)
    if not problems:
        return state
    kept = _kept(problems)
    body = ("The task merged and is DONE, but its plan is not all on main:\n\n" + "\n".join(f"- {p}" for p in kept) +
            "\n\nA later task or a plan change must add or move these; the mark clears by itself once main has them (D-1869).")
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-owned-gap", OWNED_GAP_TITLE.format(tid=tid), "blocked", body)
    return st.with_task(state, tid, owned_gap={"at": st.iso(now), "problems": kept})


def _kept(problems: list[str]) -> list[str]:
    """At most PLAN_GAP_PROBLEMS_KEPT problems, then one line counting the rest."""
    kept = problems[:PLAN_GAP_PROBLEMS_KEPT]
    return kept + ([f"and {len(problems) - len(kept)} more"] if len(problems) > len(kept) else [])


def recheck_owned_gaps(state: State, env: Env) -> State:
    """Each cycle, judge every DONE task's `owned_gap` mark against main's head and main's kit/tasks.json:
    it clears once nothing is missing (the file arrived, a plan change moved it, the row reads `yes` or names
    another task) and narrows to what is still missing; a git error leaves it as it is (D-1350, D-1869).
    No mark, no git read."""
    marked = [t["id"] for t in state["tasks"] if t.get("owned_gap") and t.get("status") == st.DONE]
    head = env.main_head() if marked else ""
    for tid in marked:
        problems = owned_problems(env, tid, head, head)
        held = st.entry(state, tid)["owned_gap"]
        if problems == []:
            state = _without(state, tid, "owned_gap")
        elif problems is not None and _kept(problems) != held.get("problems"):
            state = st.with_task(state, tid, owned_gap={"at": held.get("at"), "problems": _kept(problems)})
    return state


def _task_def(cfg: Config, state: State, tid: str) -> dict[str, Any]:
    graph_def = next((t for t in cfg.graph if t["id"] == tid), {})
    return {**st.entry(state, tid), **graph_def}


def _paced_pick(cfg: Config, state: State, ids: list[str], now: datetime) -> tuple[dict[str, Any] | None, State]:
    """The first eligible task that fits the usage windows (scripts/pacing.py); never idle while one fits.

    'defer' (too big for even an empty window) is claimed when nothing fits: waiting cannot help. When
    nothing fits, the state records the earliest time something will (pacing.waiting_until)."""
    if cfg.pacer is None:
        return _task_def(cfg, state, ids[0]), state
    waits: list[tuple[str, State]] = []
    deferred: tuple[dict[str, Any], State] | None = None
    for tid in ids:
        task = _task_def(cfg, state, tid)
        verdict, detail, noted = cfg.pacer(state, task, now)
        if verdict == "claim":
            return task, noted
        if verdict == "defer" and deferred is None:
            deferred = (task, noted)
        elif verdict == "wait":
            waits.append((str(detail), noted))
    if deferred is not None:
        return deferred
    return None, min(waits, key=lambda w: w[0])[1]


def _work(cfg: Config, env: Env, claimed: State, task: dict[str, Any], now: datetime) -> str:
    tid = task["id"]
    entry = st.entry(claimed, tid)
    task = with_fable_off(with_claim_mark(task, entry), entry)
    model = worker_model(task, int(entry.get("attempts", 0)), cfg.models)
    current: dict[str, Any] = {"state": claimed, "lost": False}
    lane = st.lane_of(claimed, tid) or st.LANE_ONE

    def heartbeat() -> None:
        """Renew when due, on the fresh state (update_state). It never raises. Only a fresh read showing
        this session no longer holds the task's lane lease (LeaseError: gone, expired or another
        session's) marks the lease lost, and the attempt then ends as lost_race with nothing pushed.
        A transient failure (None after every try, or any other error) changes nothing: update_state
        put its heads back, so the next beat simply tries again (D-515)."""
        moment = cfg.clock()
        if current["lost"] or not st.renewal_due(current["state"], moment, lane):
            return
        try:
            renewed = env.update_state(lambda fresh: st.renew(fresh, tid, cfg.session, moment, lane))
        except st.LeaseError:
            current["lost"] = True
            return
        except Exception:  # noqa: BLE001  # reason: a heartbeat must never crash the worker loop (D-515)
            return
        if renewed is not None:
            current["state"] = renewed

    answers = {d: a for d in task.get("deps", []) if (a := st.entry(claimed, d).get("answer"))}
    if answers:
        task = dict(task, gate_answers=answers)  # a conditional gate's yes or no reaches its dependent task (T170)
    prepared = _prepare_branch(cfg, env, current, task, lane)
    if prepared is None:
        return "lost_race"  # the lease is not this session's any more: write nothing else (D-515)
    gate = _resync_gate(cfg, env, current, prepared, lane)
    if gate == "lost":
        return "lost_race"
    if gate == "fail":
        # The reviewed head could not be made the branch (origin moved, its pull request was closed or merged by
        # someone, git failed): the resync cannot run, so the attempt fails as the conflict did before (D-891).
        lost = WorkerResult("tests_failed", log=f"{entry.get('last_failure')}; the resync could not start on the reviewed head")
        return finish(cfg, env, current["state"], task, lost, model, now)
    entry = st.entry(current["state"], tid)
    told = resync_log(entry) if entry.get("resync") else ""
    res = env.run_worker(prepared, model, told or str(entry.get("last_failure", "")), heartbeat)
    if res.outcome == "handed_off":
        return "handed_off"  # the session works the task and calls `python3 -m runner --after`
    if current["lost"]:
        return "lost_race"  # the lease may belong to another session now: write nothing (D-515)
    return finish(cfg, env, current["state"], task, res, model, now)


def _resync_gate(cfg: Config, env: Env, current: dict[str, Any], prepared: dict[str, Any], lane: str) -> str:
    """Whether a task's `resync` can run (D-891): "run" (a resync branch at the reviewed head, or no
    resync), "fail" (it cannot start), or "lost" (the lease went while clearing it). When origin's tip
    already is the task's `reviewed_sha` (a crash after the resync's reviewed merge was pushed but
    before the lease was released), the resync is done: `resync` is cleared in `current` and in the
    state, and the attempt goes on as any re-run of a crashed attempt does."""
    tid = str(prepared["id"])
    entry = st.entry(current["state"], tid)
    prep = prepared.get("branch_prep") or {}
    if not entry.get("resync") or prep.get("resync"):
        return "run"
    reviewed = str(entry.get("reviewed_sha") or "")
    if not reviewed or prep.get("remote_sha") != reviewed:
        return "fail"
    cleared = env.update_state(_resync_cleared(tid, lane, cfg))
    if cleared is None:
        return "lost"
    current["state"] = cleared
    return "run"


def _resync_cleared(tid: str, lane: str, cfg: Config) -> Callable[[State], State | None]:
    """The transform that removes a finished resync's `resync` mark, only under this session's live lease."""

    def apply(fresh: State) -> State | None:
        held = st.live_lease(fresh, cfg.clock(), lane) or {}
        if held.get("task") != tid or held.get("session") != cfg.session:
            return None
        return _without(fresh, tid, "resync")

    return apply


RESYNC_LOG = ("resync, not a new attempt (D-891): the reviewed work on this branch is finished, but merging main "
              "{main} into it conflicts in {paths}. Merge main into the branch with a normal merge commit, resolve each "
              "conflict keeping both sides' intent, change nothing else, run the smoke test and commit; never redo the task.")


def resync_log(task: dict[str, Any]) -> str:
    """What a resync worker is told in place of `last_failure` (D-891); '' for any other attempt."""
    note = task.get("resync") or {}
    if not note:
        return ""
    return RESYNC_LOG.format(main=str(note.get("main") or "main")[:12], paths=", ".join(note.get("paths") or ["?"]))


def _prepare_branch(cfg: Config, env: Env, current: dict[str, Any], task: dict[str, Any], lane: str) -> dict[str, Any] | None:
    """The task as the worker gets it, after env.prepare_branch made its local branch (D-583).

    A retry continues the branch an earlier attempt pushed, so its push fast-forwards. A new branch
    name (the old pull request was closed or merged, or main did not merge cleanly) is recorded as the
    task's `branch`, and a pull request the runner closed to drop auto-merge is added to the task's
    `runner_closed_prs` (so the next attempt still continues the branch), while this session holds the
    lease, so `--after` and auto-merge use them; None when that write finds the lease gone. A kept WIP
    (`_wip_offer`) is offered as the task's `wip_continue` first, and the same write records `wip_claim`
    and drops `wip` (`_wip_claim`, D-4720)."""
    tid = task["id"]
    entry = st.entry(current["state"], tid)
    offer = _wip_offer(env, entry)
    task = dict(task, wip_continue=offer) if offer else task
    prep = env.prepare_branch(task, int(entry.get("attempts", 0)) + 1, cfg.session)
    claim = _wip_claim(env, entry, task, prep)
    if prep.get("renamed_from") or prep.get("dropped_pr") or claim:
        recorded = env.update_state(_branch_record(tid, lane, cfg, prep, claim))
        if recorded is None:
            return None
        current["state"] = recorded
    return dict(task, branch=prep["branch"], branch_prep=prep) if prep else task


def _branch_record(tid: str, lane: str, cfg: Config, prep: dict[str, Any],
                   claim: dict[str, Any] | None = None) -> Callable[[State], State | None]:
    """The transform that records the prepared branch and a pull request closed to drop auto-merge,
    and the claim's `wip_claim` with `wip` dropped (plus `wip_used` when a WIP was offered, D-4720), only
    while this session holds the lane's live lease."""

    def apply(fresh: State) -> State | None:
        held = st.live_lease(fresh, cfg.clock(), lane) or {}
        if held.get("task") != tid or held.get("session") != cfg.session:
            return None
        if claim:
            used = {"wip_used": True} if claim.get("continued_from") or claim.get("wip_dropped") else {}
            fresh = st.with_task(_without(fresh, tid, "wip"), tid, wip_claim=claim, **used)
        if not (prep.get("renamed_from") or prep.get("dropped_pr")):
            return fresh
        closed = list(st.entry(fresh, tid).get("runner_closed_prs") or [])
        if prep.get("dropped_pr") and prep["dropped_pr"] not in closed:
            closed.append(prep["dropped_pr"])
        extra = {"runner_closed_prs": closed} if closed else {}
        return st.with_task(fresh, tid, branch=str(prep["branch"]), **extra)

    return apply


# ---- a failed attempt's kept work: the policy over runner/wip.py's mechanics (D-4720)


def _wip_on(env: Env) -> bool:
    """kit/runner.json `wip_continue` through the Env; False for an Env without the method (D-4720)."""
    flag = getattr(env, "wip_continue", None)
    return callable(flag) and flag() is True


def _wip_offer(env: Env, entry: dict[str, Any]) -> dict[str, str] | None:
    """The `wip_continue` {ref, sha} a claim gives the task (D-4720): only when its entry has a `wip` record (the
    newest kept attempt's: each keep replaces it, and `wip_used` no longer stops one, D-6020) and the flag is on;
    a `plan_gap` or `blocked` WIP only once a requeue after `--plan-fix` (the latest `requeues` item has
    `plan_fix`) came after the record (D-677), never after a plain `--requeue`."""
    rec = entry.get("wip")
    if not isinstance(rec, dict) or rec.get("kind") not in WIP_KINDS:
        return None
    if not rec.get("ref") or not rec.get("sha") or not _wip_on(env):
        return None
    if rec["kind"] in WIP_PLAN_FIXED and not _plan_fixed_after(entry, str(rec.get("at") or "")):
        return None
    return {"ref": str(rec["ref"]), "sha": str(rec["sha"])}


def _plan_fixed_after(entry: dict[str, Any], at: str) -> bool:
    """Whether the entry's latest requeue was a `--plan-fix` one, later than `at` (D-677, D-4720)."""
    last = (entry.get("requeues") or [{}])[-1]
    try:
        return bool(last.get("plan_fix")) and st.parse(str(last.get("at"))) > st.parse(at)
    except ValueError:
        return False


def _wip_claim(env: Env, entry: dict[str, Any], task: dict[str, Any], prep: dict[str, Any]) -> dict[str, Any] | None:
    """What the claim records as `wip_claim` for finish (D-4720), None when nothing: the attempt, origin's task
    branch tip at the claim (`remote_sha`, '' when origin had none) and `continued_from` or `wip_dropped` from
    `prepared`, with `continued_sha`, the offered WIP's recorded sha, beside `continued_from` (the ancestry base
    of this attempt's own kept head, never a live ref tip, D-6035). Written whenever the branch was prepared and
    the flag is on, a WIP was offered or the entry still has one (the write drops it: a prepared attempt never
    leaves an earlier WIP behind)."""
    if not prep or not (_wip_on(env) or "wip" in entry or task.get("wip_continue")):
        return None
    claim = {"attempt": int(entry.get("attempts", 0)) + 1, "remote_sha": str(prep.get("remote_sha") or "")}
    if prep.get("continued_from") and (task.get("wip_continue") or {}).get("sha"):
        claim["continued_sha"] = str(task["wip_continue"]["sha"])
    return {**claim, **{k: str(prep[k]) for k in ("continued_from", "wip_dropped") if prep.get(k)}}


def _wip_row(record: dict[str, Any], before: dict[str, Any]) -> dict[str, Any]:
    """The history row with the claim's `continued_from` or `wip_dropped` for this attempt (D-4720)."""
    claim = before.get("wip_claim") or {}
    if claim.get("attempt") != record.get("attempt"):
        return record
    return {**record, **{k: claim[k] for k in ("continued_from", "wip_dropped") if claim.get(k)}}


def _wip_kind(env: Env, pair: tuple[dict[str, Any], dict[str, Any]], res: WorkerResult, attempt: int) -> str:
    """The record's kind when this failed attempt's head may be kept (D-4720, D-6020), else '': `_ending_kind`
    names one, the claim recorded this attempt, commits ahead of main, the flag on, an Env with the methods.
    `pair` is the task's entry before and after this attempt. Neither a task branch on origin nor an earlier
    continued WIP (`wip_used`) stops it: `_wip_descent` then checks the head's ancestry."""
    before, after = pair
    if (before.get("wip_claim") or {}).get("attempt") != attempt or not res.head_sha or not (res.commits_ahead or 0) > 0:
        return ""
    methods = all(callable(getattr(env, name, None)) for name in ("wip_check", "push_wip"))
    return _ending_kind(res, before, after) if methods and _wip_on(env) else ""


def _ending_kind(res: WorkerResult, before: dict[str, Any], after: dict[str, Any]) -> str:
    """The kind an attempt's ending gives its kept head (D-4720, D-6020), narrowest first, '' for none: `review` for
    a `review_failed` with reviewer evidence or any `suites_failed` (T888's pre-review red has no reviewer yet,
    D-6028), `plan_gap`, `stopped` for the safety hand-in (`_safety_hand_in`), and
    `blocked` for any other ending that left the task BLOCKED and used an attempt. A permission block uses none
    (`_after_worker`), so its `-a<n>` ref would repeat, and keeps nothing (D-6035)."""
    if res.outcome == SUITES_FAILED or (res.outcome == REVIEW_FAILED and res.reviewer_evidence):
        return "review"
    if res.outcome == PLAN_GAP:
        return "plan_gap"
    if _safety_hand_in(res):
        return "stopped"
    used = int(after.get("attempts", 0)) > int(before.get("attempts", 0))
    return "blocked" if after.get("status") == st.BLOCKED and used else ""


def _safety_hand_in(res: WorkerResult) -> bool:
    """Whether this is the safety hand-in of a session that stopped without handing in (D-503): a `tests_failed`
    whose log is SAFETY_HAND_IN or starts with it and `; ` (D-6035); never any other log of a worker's own."""
    return res.outcome == "tests_failed" and (res.log == SAFETY_HAND_IN or res.log.startswith(f"{SAFETY_HAND_IN}; "))


def _wip_descent(env: Env, claim: dict[str, Any], head: str) -> str:
    """Why the head may not be kept for its ancestry, '' when it may (D-6020, D-6035): when origin had the task
    branch at the claim (`remote_sha`) or the attempt continued a WIP (`continued_sha`, the recorded offer, never a
    live ref tip), the head must be ahead of that sha (`wip.descends` in the Env's clone, `env.root`); with
    neither, the branch started at main and nothing is checked."""
    if claim.get("remote_sha"):
        base, what = str(claim["remote_sha"]), "origin's task branch tip at the claim"
    elif claim.get("continued_from"):
        base, what = str(claim.get("continued_sha") or ""), "the continued WIP's sha"
    else:
        return ""
    root = getattr(env, "root", None)
    if not base or not isinstance(root, Path):
        return f"the head's descent from {what} could not be checked"
    why = wip.descends(root, base, head)
    return f"{why} ({what})" if why else ""


def _wip_refusal(env: Env, res: WorkerResult) -> str:
    """Why the head may not be kept: the log names test weakening or protected-path tampering, or
    `env.wip_check` refused it (protected or locked path, binary, a scanner hit or error; any exception
    is a refusal too); '' when it may (D-4720)."""
    if WIP_TAMPER.search(res.log):
        return "the failure log names test weakening or protected-path tampering"
    try:
        why = cast(Any, env).wip_check(res.head_sha)
    except Exception as exc:  # noqa: BLE001  # reason: a broken check refuses, it never crashes finish (D-4720)
        return f"the WIP check failed: {str(exc)[:200]}"
    return why[:300] if isinstance(why, str) else "the WIP check gave no answer"


def _last_row(state: State, tid: str, **marks: Any) -> State:
    """The state with `marks` added to the task's last history row (this attempt's)."""
    history = [dict(h) for h in st.entry(state, tid).get("history") or []]
    return st.with_task(state, tid, history=[*history[:-1], {**history[-1], **marks}]) if history else state


def _keep_wip(cfg: Config, env: Env, pair: tuple[State, State], task: dict[str, Any], res: WorkerResult) -> tuple[State, State]:
    """finish's WIP step (D-4720, D-6020) on (base, final): `wip_claim` goes; for a failed attempt `_wip_kind`
    accepts, `_wip_descent` and `_wip_refusal` pass, `wip` {ref, sha, attempt, kind, at} is written through
    update_state FIRST, under this session's live lease, and only then is the head pushed to
    `claude/wip/<id>-a<attempt>` (record before push, as D-515 orders the review record before the branch push).
    A head that does not descend, a refusal, a lost record write or a failed push adds `wip_skipped` to the
    attempt's history row and changes nothing else (a failed push drops the record, so the sweep removes any ref
    it left). Returns the new (base, final) for the lease release."""
    state, final = pair
    tid, before = task["id"], st.entry(state, task["id"])
    after = st.entry(final, tid)
    final = _without(final, tid, "wip_claim") if "wip_claim" in after else final
    attempt = int(before.get("attempts", 0)) + 1
    kind, ref = _wip_kind(env, (before, after), res, attempt), f"claude/wip/{tid}-a{attempt}"
    if not kind or not wip.WIP_REF.fullmatch(ref) or st.status(final, tid) not in (st.QUEUED, st.BLOCKED):
        return state, final  # FIX-MAIN and any id a WIP ref cannot name keep nothing
    why = _wip_descent(env, before.get("wip_claim") or {}, res.head_sha) or _wip_refusal(env, res)
    if why:
        return state, _last_row(final, tid, wip_skipped=why)
    rec = {"ref": ref, "sha": res.head_sha, "attempt": attempt, "kind": kind, "at": st.iso(cfg.clock())}
    recorded = env.update_state(_wip_record(tid, st.lane_of(state, tid) or st.LANE_ONE, cfg, rec))
    if recorded is None:
        return state, _last_row(final, tid, wip_skipped="the WIP record could not be written")
    final = st.with_task(_ours_onto(state, final, recorded), tid, wip=rec)
    if cast(Any, env).push_wip(rec["ref"], rec["sha"]):
        return recorded, final
    return recorded, _last_row(_without(final, tid, "wip"), tid, wip_skipped="the WIP push failed")


def _wip_record(tid: str, lane: str, cfg: Config, rec: dict[str, Any]) -> Callable[[State], State | None]:
    """The transform that records `wip` only while this session holds the task's live lane lease and the task
    is IN_PROGRESS (D-4720, as _review_record, D-515)."""

    def apply(fresh: State) -> State | None:
        held = st.live_lease(fresh, cfg.clock(), lane) or {}
        if held.get("task") != tid or held.get("session") != cfg.session or st.status(fresh, tid) != st.IN_PROGRESS:
            return None
        return st.with_task(fresh, tid, wip=rec)

    return apply


def drop_closed_wips(state: State) -> State:
    """The state without `wip` on DONE and SKIPPED tasks, so the sweep then removes their refs (D-4720)."""
    for task in state["tasks"]:
        if "wip" in task and task.get("status") in st.SATISFIED:
            state = _without(state, task["id"], "wip")
    return state


def wip_sweep(env: Env) -> list[str]:
    """Delete every `claude/wip/*` ref that is not exactly some task's recorded `wip` (ref and sha), flag on or off
    (D-4720); the names deleted. The refs are listed FIRST, then the state is read fresh (an update_state whose
    transform writes nothing, so the cycle's own state heads are left as they were): a lane records `wip` before
    it pushes, so a ref pushed after the listing is not in it and one pushed before is already recorded. DONE,
    SKIPPED, fresh-started, removed tasks and stray names are cleared; a failed delete is retried next pass. An
    Env without `wip_refs` and `delete_wip_ref`, or a failed listing or read, deletes nothing."""
    listing, delete = getattr(env, "wip_refs", None), getattr(env, "delete_wip_ref", None)
    refs = listing() if callable(listing) and callable(delete) else None
    if not refs:
        return []
    seen: list[State] = []
    env.update_state(lambda fresh: seen.append(fresh))  # appends, returns None: a read with nothing written
    if not seen:
        return []
    kept = {(str(w.get("ref")), str(w.get("sha"))) for t in seen[0].get("tasks", []) if isinstance(w := t.get("wip"), dict)}
    return [name for name, sha in sorted(refs.items()) if (name, sha) not in kept and cast(Any, delete)(name)]


def _history_entry(state: State, task: dict[str, Any], res: WorkerResult, model: str, cfg: Config) -> dict[str, Any]:
    entry = st.entry(state, task["id"])
    path_ok = None
    if res.outcome == "submitted":
        path_ok = not verify.check_paths(res.changed_paths, task, cfg.protected, cfg.shared)
    record = {
        "attempt": int(entry.get("attempts", 0)) + 1, "model": model, "model_evidence_count": len(res.model_evidence),
        "head_sha": res.head_sha, "pr": None, "checks": None, "reviewer_model": reviewer_model(task),
        "path_check_ok": path_ok, "started_at": entry.get("attempt_started_at"), "ended_at": st.iso(cfg.clock()),
        "result": res.outcome,
    }
    if res.usage_split:
        record["usage"] = copy.deepcopy(res.usage_split)  # this attempt's worker and reviewer share (D-3305)
    return {**record, "resync": True} if entry.get("resync") else record  # the same attempt, resumed to merge main (D-891)


def _free_marks(record: dict[str, Any], res: WorkerResult, before: dict[str, Any], after: dict[str, Any]) -> dict[str, Any]:
    """The history row with `plan_gap` when this attempt was a first plan-gap failure (D-1058), and with
    `api_error` (the death's safe label) for an API-error death, plus `api_error_free` when it was requeued
    free (D-3443): an attempt that cost nothing, so the next one repeats its number; and with `over_budget` when
    record_over_budget blocked it (D-6028; finish overwrites `result` with the status)."""
    if len(after.get("plan_gap_strikes") or []) > len(before.get("plan_gap_strikes") or []):
        record = {**record, "plan_gap": True}
    if res.outcome == api_death.API_ERROR:
        record = {**record, "api_error": api_death.label(res.log) or api_death.API_ERROR}
        if int(after.get(api_death.RUN, 0)) > int(before.get(api_death.RUN, 0)):
            record["api_error_free"] = True
    if res.outcome == OVER_BUDGET and after.get("id") != st.FIX_MAIN and _over_budget_blocked(after):
        record = {**record, "over_budget": True}
    record = _wip_row(record, before)
    return record


def _record_usage(state: State, tid: str, model: str, res: WorkerResult, now: datetime, cfg: Config) -> State:
    """Add the attempt's transcript token totals to usage.by_task and the pacing windows (BUILD_BRIEF.md:510),
    and each role's tokens and model calls as `worker_tokens`, `worker_turns`, `reviewer_tokens` and
    `reviewer_turns` (D-3305; the pacing windows take only the token fields). An entry with no token field
    yet (none, or only the claim's `estimated_*`) is marked `usage_counting: "message_id"`: its figures count
    each reply once (verify.usage_in_transcript), and the pacer scales only unmarked ones (D-3475)."""
    if not res.usage:
        return state
    if cfg.on_usage is not None:
        state = cfg.on_usage(state, res.usage, now)
    usage = copy.deepcopy(state.get("usage") or {})
    mine = usage.setdefault("by_task", {}).setdefault(tid, {})
    if not any(key in mine for key in verify.USAGE_FIELDS):
        mine["usage_counting"] = "message_id"
    for key, value in res.usage.items():
        mine[key] = int(mine.get(key, 0)) + int(value)
    for role, reading in res.usage_split.items():
        for kind in ("tokens", "turns"):
            mine[f"{role}_{kind}"] = int(mine.get(f"{role}_{kind}", 0)) + int(reading.get(kind, 0))
    mine["last_model"] = model
    usage["last_reading"] = {"task": tid, "at": st.iso(now), **res.usage}
    return dict(state, usage=usage)


def finish(
    cfg: Config, env: Env, state: State, task: dict[str, Any], res: WorkerResult, model: str, now: datetime
) -> str:
    """After the worker: checks, history, usage; then the review gate: reviewed_sha and the lease are
    pushed to claude/kit-state, then the branch, then the runner itself turns on auto-merge for exactly
    that head (so the merge is the runner's identity and starts workflows), then MERGE_PENDING (D-486).
    An empty hand-in (no commits on top of main) is a failed attempt, except a cleanup task's, which has
    nothing to push and is resolved at once by _resolve_empty (D-551)."""
    tid = task["id"]
    lane = st.lane_of(state, tid) or st.LANE_ONE
    record = _history_entry(state, task, res, model, cfg)
    final = _after_worker(state, task, res, cfg, model, now)
    before = st.entry(state, tid)
    record = _free_marks(record, res, before, st.entry(final, tid))
    history = [*st.entry(state, tid).get("history", []), dict(record, result=st.status(final, tid))]
    final = _record_usage(st.with_task(final, tid, history=history), tid, model, res, now, cfg)
    state, final = _keep_wip(cfg, env, (state, final), task, res)  # D-4720: the record before the push
    _ending_outbox(cfg, tid, res, (before, st.entry(final, tid)), record["attempt"])  # D-6020, D-6028
    if st.status(final, tid) == st.MERGE_PENDING and res.commits_ahead == 0:
        # An empty cleanup hand-in: nothing to push or merge (GitHub opens no pull request), so no
        # branch push and no auto-merge; it is resolved now, or by _without_pr in a later cycle (D-551).
        final = st.with_task(final, tid, reviewed_sha=res.head_sha, branch=res.branch)
        final = _resolve_empty(final, env, tid, res.head_sha, now)[0]
    elif st.status(final, tid) == st.MERGE_PENDING:
        merge = None if _main_red_for(state, tid) else _hand_in_merge(env, res)  # main merged in when behind (D-2798)
        reviewed = env.update_state(_review_record(tid, lane, cfg, res, merge))
        if reviewed is None:
            return _lost_writes(cfg, env, tid, lane, "its review record")  # no review record, no branch push (D-515)
        pushed = str(st.entry(reviewed, tid)["reviewed_sha"])  # the reviewed head, or its adopted hand-in merge
        if not env.push_branch(res.branch, pushed):
            return _push_failed(cfg, env, reviewed, _ours_onto(state, final, reviewed), tid, (lane, pushed))
        merged = _auto_merge(reviewed, env, tid, pushed)
        entry = st.entry(reviewed, tid)
        review = {k: entry[k] for k in ("reviewed_sha", "review_lease", "branch")}
        final = st.with_task(_ours_onto(state, final, reviewed), tid, **review, auto_merge=st.entry(merged, tid)["auto_merge"])
        final = st.with_task(_without(final, tid, *UPDATE_KEYS), tid, **{k: entry[k] for k in UPDATE_KEYS if k in entry})
        state = reviewed  # the update-merge record is the review record's: none, or the hand-in merge (D-620, D-2798)
    elif st.status(final, tid) in (st.QUEUED, st.BLOCKED) and lane != st.LANE_ONE:
        final = lanes.clear_strikes(final, lane)  # a failure of the task's own work breaks a run of strikes (D-620)
    if st.status(final, tid) not in (st.RETRY_AFTER_RESET, st.RETRY_LATER):
        final = _without(final, tid, "resync")  # the resync ended; a pause (usage limit, outage) resumes it (D-891)
    final = st.with_lease(final, lane, None)
    if env.update_state(_release_onto(state, final, (tid, lane, cfg.session))) is None:
        return _lost_writes(cfg, env, tid, lane, "its lease release")
    return str(st.entry(final, tid)["status"])


def _lost_writes(cfg: Config, env: Env, tid: str, lane: str, what: str) -> str:
    """finish could not write `what` (a lost race, or the lease is not this session's): "lost_race".
    On a lane above 1 that is a harness-type strike (D-620)."""
    record_strike(cfg, env, lane, f"{tid}: the attempt could not write {what} (lost race)")
    return "lost_race"


def record_strike(cfg: Config, env: Env, lane: str | None, why: str) -> None:
    """A harness-type failure on a lane above 1, recorded on the fresh state through update_state when it
    can be; the strike that sets `lanes_fallback` also writes the outbox item (D-620). Lane "1" never strikes."""
    if not lane or lane == st.LANE_ONE:
        return
    now = cfg.clock()

    def apply(fresh: State) -> State:
        out = lanes.strike(fresh, lane, why, now)
        _note_fallback(cfg, fresh, out)
        return out

    if env.update_state(apply) is None:
        _drop_fallback_note(cfg)  # the strike was not recorded, so neither is the fall back it would have set


def _drop_fallback_note(cfg: Config) -> None:
    """Remove a fall-back outbox item whose state write was lost (D-620): it must not reach Casey later
    with a state that never fell back."""
    (cfg.outbox_dir / "lanes-fallback.md").unlink(missing_ok=True)


def _review_record(tid: str, lane: str, cfg: Config, res: WorkerResult,
                   merge: dict[str, Any] | None = None) -> Callable[[State], State | None]:
    """The transform for the review record (update_state, D-515): `reviewed_sha`, the lease held and the
    branch go on the task only while, on the fresh state, this session holds the task's lane lease (live)
    and the task is IN_PROGRESS; otherwise nothing is written, so auto-merge can never accept a head
    reviewed under a lease another session has since taken. With a hand-in merge (`_hand_in_merge`,
    D-2798) the same write then adopts it as stage C adopts its own (`_adopt_update`): `reviewed_sha`
    becomes the merge and `update_merges` records the reviewed head it came from, so the state names the
    pushed head before the push, as it does for any reviewed head."""

    def apply(fresh: State) -> State | None:
        held = st.live_lease(fresh, cfg.clock(), lane) or {}
        if held.get("task") != tid or held.get("session") != cfg.session or st.status(fresh, tid) != st.IN_PROGRESS:
            return None
        review = {"reviewed_sha": res.head_sha, "review_lease": copy.deepcopy(held), "branch": res.branch, "head_check_since": None}
        # A new review starts a new chain of update merges: an earlier attempt's never counts as reviewed (D-620).
        recorded = _without(st.with_task(fresh, tid, **review), tid, *UPDATE_KEYS)
        if not merge or _main_red_for(fresh, tid):
            return recorded  # a red main is never merged into a task, as stage C refuses it (D-620, D-2798)
        return _adopt_update(recorded, tid, merge, cfg.clock())

    return apply


def _main_red_for(state: State, tid: str) -> bool:
    """Whether `main` is red for this task: every task but FIX-MAIN gets no update merge then (D-620)."""
    return bool(state.get("main_red")) and tid != st.FIX_MAIN


def _hand_in_merge(env: Env, res: WorkerResult) -> dict[str, Any] | None:
    """The update-merge note (`_adopt_update`) of a hand-in whose reviewed head is behind main: the Env
    built the merge stage C would build later and checked it by stage C's own rule (`is_update_merge`
    against the reviewed head and main's head), so it is adopted exactly as a stage-C merge is (D-2798).
    None, and the reviewed head is pushed unmerged as before, when the head already has main, the merge
    conflicts (stage C's conflict path then takes it, D-891), or it cannot be built or fails its check.
    No `checks` are kept: the reviewed head alone never runs them, so a red check on the merge neither
    strikes the lane nor clears its strikes (`_unjudged_hand_in`). The caller skips it while `main` is red."""
    build = getattr(env, "hand_in_merge", None)
    done = build(res.branch, res.head_sha) if build and res.branch and res.head_sha else {}
    if done.get("status") != "built" or not done.get("sha"):
        return None
    return {"from": res.head_sha, "to": str(done["sha"]), "main": str(done.get("main") or ""), "how": "hand-in"}


UPDATE_KEYS = ("update_merges", "update_waiting_since", "update_push_failures", "merge_turn_since")  # an attempt's update-merge record (D-620, D-3418)


def _without(state: State, tid: str, *keys: str) -> State:
    """The state with those keys removed from the task's entry (absent keys are fine)."""
    out = copy.deepcopy(state)
    for task in out["tasks"]:
        if task["id"] == tid:
            for key in keys:
                task.pop(key, None)
    return out


def _release_onto(base: State, final: State, holder: tuple[str, str, str]) -> Callable[[State], State | None]:
    """The transform for finish's last write, the lease release (update_state, D-515).

    On an unchanged state it is `final` itself. When another writer moved the state meanwhile (an
    inbox record, a graph sync), it applies only what finish changed (the keys and task entries that
    differ from `base`) onto the fresh state, and only while this session still holds the task's
    lane lease and the task's status is still the one finish started from; otherwise it gives up.
    What it applies (see _ours_onto): this task's own entry whole, and only this attempt's part of the
    shared keys (its `usage` delta, its lane's strikes), so another lane's write is never undone."""
    tid, lane, session = holder

    def apply(fresh: State) -> State | None:
        if fresh == base:
            return final
        held = st.lease_in(fresh, lane) or {}
        if held.get("task") != tid or held.get("session") != session or st.status(fresh, tid) != st.status(base, tid):
            return None
        return st.with_lease(_ours_onto(base, final, fresh), lane, None)

    return apply


def _ours_onto(base: State, ours: State, fresh: State) -> State:
    """`fresh` with what `ours` changed from `base` laid onto it.

    A changed task entry replaces the fresh entry whole, and a changed top-level key replaces the fresh
    value, except the two keys both lanes write (D-620): `usage` takes only this attempt's delta
    (`_usage_onto`) and `lane_strikes` only the lanes `ours` changed, so a concurrent write by the
    other lane's attempt is kept. The lease keys are never taken from `ours` (the caller sets the lane)."""
    out = copy.deepcopy(fresh)
    merged = {"usage": _usage_onto, "lane_strikes": _per_key_onto, api_death.DEATHS: _per_key_onto}  # D-3443: deaths of both lanes kept
    for key in (set(base) | set(ours)) - {"tasks", "lease", "leases"}:
        if key in ours and ours[key] != base.get(key):
            join = merged.get(key)
            out[key] = join(base.get(key) or {}, ours[key] or {}, fresh.get(key) or {}) if join else copy.deepcopy(ours[key])
        elif key not in ours and key in base:
            out.pop(key, None)
    before = {t["id"]: t for t in base["tasks"]}
    for task in ours["tasks"]:
        if before.get(task["id"]) != task:
            out = _put_task(out, task)
    return out


def _per_key_onto(base: dict[str, Any], ours: dict[str, Any], fresh: dict[str, Any]) -> dict[str, Any]:
    """`fresh` with each entry `ours` changed from `base` taken from `ours`, and the rest left as fresh has them."""
    out = copy.deepcopy(fresh)
    for key, value in ours.items():
        if value != base.get(key):
            out[key] = copy.deepcopy(value)
    return out


def _usage_onto(base: dict[str, Any], ours: dict[str, Any], fresh: dict[str, Any]) -> dict[str, Any]:
    """This attempt's usage laid onto the fresh `usage` (D-620): the `by_task` entries it changed, the
    other keys it changed (`last_reading`, `limit_hit`, `source`), and its tokens added to each pacing
    window (`_windows_onto`) instead of replacing what another lane's attempt added meanwhile. A ledger
    the fresh state no longer has, though this attempt's base had it, was dropped by `close_on_limit`
    after this attempt began (D-2225): the drop is newer, so the windows stay dropped (D-2474)."""
    out = _per_key_onto({k: v for k, v in base.items() if k not in ("by_task", "windows")},
                        {k: v for k, v in ours.items() if k not in ("by_task", "windows")}, fresh)
    out["by_task"] = _per_key_onto(base.get("by_task") or {}, ours.get("by_task") or {}, fresh.get("by_task") or {})
    dropped = "windows" in base and "windows" not in fresh  # close_on_limit dropped the ledger meanwhile (D-2225, D-2474)
    if not dropped and "windows" in ours and ours["windows"] != base.get("windows"):
        out["windows"] = _windows_onto(base.get("windows") or {}, ours["windows"], fresh.get("windows") or {})
    if not out["by_task"] and "by_task" not in fresh and "by_task" not in ours:
        out.pop("by_task")
    return out


def _windows_onto(base: dict[str, Any], ours: dict[str, Any], fresh: dict[str, Any]) -> dict[str, Any]:
    """Pacing windows ({name: {start, tokens}}) with this attempt's tokens added to the fresh ones. A
    window nobody else moved is taken from `ours`. Otherwise the result is the newer of the two windows
    (by start; a window not started is the oldest), holding the fresh tokens only when the fresh window
    is that window, plus this attempt's delta (all its tokens when its window rolled over) only when
    its window is that window: tokens of a window that has rolled over no longer count (D-630)."""
    out = copy.deepcopy(fresh)
    for name, mine in ours.items():
        before, now = base.get(name) or {}, fresh.get(name) or {}
        if mine == before:
            continue
        if now == before:
            out[name] = copy.deepcopy(mine)
            continue
        start = max(str(mine.get("start") or ""), str(now.get("start") or "")) or None
        same = mine.get("start") == before.get("start")
        delta = int(mine.get("tokens") or 0) - (int(before.get("tokens") or 0) if same else 0)
        tokens = (int(now.get("tokens") or 0) if now.get("start") == start else 0) + (delta if mine.get("start") == start else 0)
        out[name] = {"start": start, "tokens": tokens}
    return out


def _put_task(state: State, task: dict[str, Any]) -> State:
    """`state` with the task's entry replaced whole (appended when the state lacks it)."""
    tasks = [copy.deepcopy(task) if t["id"] == task["id"] else t for t in state["tasks"]]
    if not any(t["id"] == task["id"] for t in state["tasks"]):
        tasks.append(copy.deepcopy(task))
    return dict(state, tasks=tasks)


def _push_failed(cfg: Config, env: Env, base: State, ours: State, tid: str, where: tuple[str, str]) -> str:
    """A rejected branch push, with the lease released at once either way.

    `base` is the state with the review record (what is pushed onto), `ours` the same with this
    attempt's history entry and usage (finish's result laid onto it), so the attempt is on record
    whatever happens; `where` is (lane, head). Rejected as not a fast-forward (origin's task branch
    has commits the attempt did not build on): a failed attempt on the normal retry ladder, since
    the next attempt starts from origin's branch (prepare_branch, D-583). Any other rejection is a
    credential or permission problem, not the worker's: retrying would spend a whole attempt to fail
    the same way, so the task is BLOCKED (only its dependents wait) until a person fixes the cause and
    re-queues it with `--requeue` (D-513). With no head at all the push was refused before it ran,
    because git could not read the branch or main; that gets its own reason (D-551). On a lane above 1
    either is a harness-type strike toward the fall back to one lane (D-620)."""
    lane, head = where
    why = env.push_rejection()
    ours = lanes.strike(ours, lane, f"{tid}: branch push rejected ({why[:200] or 'no reason given'})", cfg.clock())
    _note_fallback(cfg, base, ours)
    if head and ("non-fast-forward" in why or "fetch first" in why):
        out = record_failure(ours, tid, PUSH_NOT_FAST_FORWARD)
    else:
        reason = f"branch push rejected ({why or 'no reason given'}); fix the push credential or permission, then {REQUEUE_HINT}"
        if not head:
            reason = f"no head to push: git could not read the task branch or main; fix that, then {REQUEUE_HINT}"
        out = st.with_task(ours, tid, status=st.BLOCKED, reason=reason[:600])
    history = [dict(h) for h in st.entry(out, tid).get("history", [])]
    if history:
        history[-1]["result"] = st.status(out, tid)  # the attempt ended here, not MERGE_PENDING
    out = st.with_lease(st.with_task(out, tid, history=history), lane, None)
    if env.push_state(out, base):
        return "push_failed"
    _drop_fallback_note(cfg)
    return "lost_race"


def requeue_refusal(state: State, tid: str, now: datetime, cfg: Config | None = None) -> str:
    """Why `python3 -m runner --requeue` must not move this task, '' when it may (D-583).

    With one lane (or no `cfg`) any live lease refuses it, as before. With two or more lanes only a
    live lease that matters refuses it (D-620): one on the task itself, or one whose task could not run
    beside it (`lanes.refusal` minus the dependency rule: overlapping owned paths, another stage, a
    cleanup task on either side), since re-queuing then could let the two meet."""
    if tid == st.FIX_MAIN:
        return _fix_main_requeue_refusal(state, now, cfg)
    if not any(t["id"] == tid for t in state.get("tasks", [])):
        return f"no task {tid} in the state"
    if st.status(state, tid) != st.BLOCKED:
        return f"{tid} is {st.status(state, tid)}, not BLOCKED"
    entry = st.entry(state, tid)
    if int(entry.get("attempts", 0)) >= MAX_ATTEMPTS:
        return (f"{tid} has used all {MAX_ATTEMPTS} attempts; it stays BLOCKED for the end-of-build list (BUILD_BRIEF.md:540) "
                "unless a logged plan fix changed its task entry or prompt: then --plan-fix D-### gives one more (D-677)")
    if not str(entry.get("reason") or "").startswith(REQUEUABLE) and not _plan_gap_blocked(entry):
        return f"{tid} is BLOCKED for its own work ({str(entry.get('reason'))[:120]}), not for a push, permission or proof"
    held = _requeue_blockers(state, tid, now, cfg)
    if held:
        return f"a live lease is held ({', '.join(held)}); try again once it ends"
    return ""


def _fix_main_requeue_refusal(state: State, now: datetime, cfg: Config | None) -> str:
    """Why `--requeue FIX-MAIN` must not move it, '' when it may (D-1099): only while main is red, only a
    BLOCKED FIX-MAIN (at the cap or for any other reason), and never under a live lease that matters."""
    if not state.get("main_red"):
        return "main is not red; FIX-MAIN is re-queued by hand only while main_red is set (D-1099)"
    if st.status(state, st.FIX_MAIN) != st.BLOCKED:
        return f"FIX-MAIN is {st.status(state, st.FIX_MAIN)}, not BLOCKED"
    held = _requeue_blockers(state, st.FIX_MAIN, now, cfg)
    return f"a live lease is held ({', '.join(held)}); try again once it ends" if held else ""


def _requeue_blockers(state: State, tid: str, now: datetime, cfg: Config | None) -> list[str]:
    """The tasks whose live lease refuses a re-queue of `tid` (see requeue_refusal)."""
    leased = [str(lease.get("task")) for lease in st.live_leases(state, now).values()]
    if cfg is None or cfg.lanes < 2:
        return leased
    target = dict(_task_def(cfg, state, tid), deps=[])
    return [other for other in leased if other == tid or lanes.refusal(target, [_task_def(cfg, state, other)], set(), cfg.locked)]


def requeue(state: State, tid: str, reason: str, now: datetime, by: str, cfg: Config | None = None) -> State | None:
    """BLOCKED to QUEUED with `reason` cleared (D-583); None when refused (requeue_refusal).

    Only a task blocked for a cause outside its own work (a rejected push, no head, a permission
    block, a missing stage proof), or BLOCKED on a plan gap its worker reported that proved mistaken
    (record_plan_gap, D-2859; that attempt already counted), with attempts left, and only while no lease that matters is live
    (any lease with one lane; with two, see requeue_refusal, D-620). `attempts` is
    left as it is, so the 3-attempt cap holds (BUILD_BRIEF.md:271, :540); the given reason is appended
    to `last_failure` as "re-queued: ...", so the retry sees both the earlier failure and why it was
    re-queued (D-584). The re-queue is kept in the task's `requeues` list (when, why, by whom, the old
    reason); `history` holds attempts only. FIX-MAIN is the exception (D-1099): a person re-queues it
    while main is red, from any block, and it starts again with `attempts` 0 and its cool-off and
    escalation marks cleared, so a later block is retried or escalated again (blocked_fix_main)."""
    if requeue_refusal(state, tid, now, cfg):
        return None
    entry = st.entry(state, tid)
    note = {"at": st.iso(now), "reason": reason, "by": by, "was": entry.get("reason"), "attempts": int(entry.get("attempts", 0))}
    earlier = str(entry.get("last_failure") or "")
    last = f"{earlier}\nre-queued: {reason}" if earlier else f"re-queued: {reason}"
    fresh = {"attempts": 0, "blocked_at": None, "escalated_at": None, "retry_after": None} if tid == st.FIX_MAIN else {}
    return st.with_task(_without_reported_gap(state, tid), tid, status=st.QUEUED, reason=None, last_failure=last,
                        requeues=[*entry.get("requeues", []), note], **fresh)


def plan_since(entry: dict[str, Any]) -> str | None:
    """The moment a capped task's plan is measured from (D-677): the start of its last attempt (the
    `started_at` of its last `history` entry), or that attempt's `ended_at` when no start was recorded.
    The start, not the end, so a plan fix merged while the final attempt ran still counts. None when the
    state has no such record."""
    history = [h for h in entry.get("history") or [] if not h.get("resync")]  # a resync resumes its attempt (D-891)
    if not history:
        return None
    last = history[-1]
    return str(last.get("started_at") or last.get("ended_at") or "") or None


def _plan_gap_blocked(entry: dict[str, Any]) -> bool:
    """Whether a task is BLOCKED by record_plan_gap (D-2859): only a plan fix lifts it."""
    return entry.get("status") == st.BLOCKED and str(entry.get("reason") or "").startswith(PLAN_GAP_REPORTED)


def plan_fix_precheck(state: State, tid: str, decision: str, now: datetime, cfg: Config | None = None) -> str:
    """The state-only half of plan_fix_refusal (D-677): '' when main is worth reading. A task with attempts
    left passes only when it is BLOCKED on a plan gap its worker reported (_plan_gap_blocked, D-2859) or over
    budget (_over_budget_blocked, D-6028)."""
    if tid == st.FIX_MAIN:
        return "FIX-MAIN takes no --plan-fix; while main is red use --requeue FIX-MAIN --reason (D-1099)"
    if not any(t["id"] == tid for t in state.get("tasks", [])):
        return f"no task {tid} in the state"
    if st.status(state, tid) != st.BLOCKED:
        return f"{tid} is {st.status(state, tid)}, not BLOCKED"
    if not PLAN_FIX_ID.match(decision):
        return f"--plan-fix needs a decision number like D-677, not {decision[:40]!r}"
    entry = st.entry(state, tid)
    used = int(entry.get("attempts", 0))
    if used < MAX_ATTEMPTS and not (_plan_gap_blocked(entry) or _over_budget_blocked(entry)):
        return f"{tid} has attempts left ({used} of {MAX_ATTEMPTS} used); --plan-fix is only for a task that used them all"
    if any(r.get("plan_fix") == decision for r in entry.get("requeues") or []):
        return f"{tid} was already re-queued once for {decision}; a plan fix gives exactly one more attempt"
    if not plan_since(entry):
        return f"no record of when {tid}'s last attempt started or ended"
    held = _requeue_blockers(state, tid, now, cfg)
    return f"a live lease is held ({', '.join(held)}); try again once it ends" if held else ""


def plan_fix_refusal(
    state: State, tid: str, decision: str, evidence: dict[str, Any] | None, now: datetime, cfg: Config | None = None
) -> str:
    """Why `python3 -m runner --requeue T### --plan-fix D-###` must not move this task, '' when it may (D-677).

    BUILD_BRIEF.md:271 and :540 keep a task that used all its attempts BLOCKED for the end-of-build
    list, with one exception: a logged plan fix gives it exactly one more attempt. That needs the task
    BLOCKED with every attempt used, no earlier plan-fix re-queue for this decision, no lease that
    matters live (as for `--requeue`), and, on main (`evidence`, GitHubEnv.plan_evidence read for
    `plan_since`, the start of the task's last attempt), the checks of _plan_fix_main_refusal."""
    first = plan_fix_precheck(state, tid, decision, now, cfg)
    if first:
        return first
    if evidence is None:
        return f"git could not read main at the start of {tid}'s last attempt; nothing was re-queued"
    since = plan_since(st.entry(state, tid))
    if evidence.get("since") != since:
        return f"main was read for {evidence.get('since')}, but {tid}'s last attempt started at {since}; try again"
    return _plan_fix_main_refusal(tid, decision, evidence)


def _plan_fix_main_refusal(tid: str, decision: str, evidence: dict[str, Any]) -> str:
    """D-677 on main, then (main's commit at `plan_since`) against now: the decision is in docs/decisions.md
    and in the task's own `decisions` list in kit/tasks.json now and in neither then, and the task's plan
    (its kit/tasks.json entry and prompt file, verify.plan_fingerprint) changed. The list check keeps an
    unrelated decision, after a regeneration of every prompt for example, from freeing a capped task."""
    since, base, number = evidence.get("since"), str(evidence.get("base"))[:12], int(decision[2:])
    if number not in evidence.get("decisions_now", []):
        return f"{decision} is not in docs/decisions.md on main"
    if number in evidence.get("decisions_then", []):
        return f"{decision} was already on main when {tid}'s last attempt started (main {base}); name the plan fix's own decision"
    if decision not in evidence.get("task_decisions_now", []):
        return f"{decision} is not in {tid}'s decisions list in kit/tasks.json on main; the plan fix must list it there"
    if decision in evidence.get("task_decisions_then", []):
        return f"{decision} was already in {tid}'s decisions list when its last attempt started (main {base})"
    then, later = evidence.get("plan_then"), evidence.get("plan_now")
    if not then or not later:
        return f"kit/tasks.json could not be read on main (then {base} or now); nothing was re-queued"
    if then == later:
        return (f"{tid}'s kit/tasks.json entry and prompt file are unchanged on main since its last attempt started at "
                f"{since} (main {base}); a plan fix must change one of them")
    return ""


def requeue_plan_fix(
    state: State, tid: str, reason: str, decision: str, evidence: dict[str, Any] | None, now: datetime, by: str,
    cfg: Config | None = None,
) -> State | None:
    """BLOCKED to QUEUED for exactly one more attempt after a plan fix (D-677); None when refused
    (plan_fix_refusal). `attempts` stays as it is, so attempt_model keeps the attempt on Opus and its
    failure blocks the task again (record_failure); the re-queue is kept in `requeues` with the decision,
    the moment measured from (`plan_since`), main's commit then and now, and both plan fingerprints, so
    anyone can check it. A task BLOCKED on a plan gap its worker reported (record_plan_gap, D-2859) comes
    back the same way with the attempts it has left; its failures then count as usual (record_failure)."""
    if evidence is None or plan_fix_refusal(state, tid, decision, evidence, now, cfg):
        return None
    entry = st.entry(state, tid)
    note = {"at": st.iso(now), "reason": reason, "by": by, "was": entry.get("reason"), "attempts": int(entry.get("attempts", 0)),
            "plan_fix": decision, "plan_since": evidence["since"], "plan_base": evidence["base"], "plan_head": evidence["head"],
            "plan_then": evidence["plan_then"], "plan_now": evidence["plan_now"]}
    earlier = str(entry.get("last_failure") or "")
    line = f"re-queued after plan fix {decision}: {reason}"
    return st.with_task(_without_reported_gap(state, tid), tid, status=st.QUEUED, reason=None, last_failure=f"{earlier}\n{line}" if earlier else line,
                        requeues=[*entry.get("requeues", []), note])


def session_lease(state: State, session: str, now: datetime) -> dict[str, Any] | None:
    """The live lease this session holds, on any numbered lane or "fix", or None (D-620)."""
    return next((lease for lease in st.live_leases(state, now).values() if lease.get("session") == session), None)


def after_handoff(cfg: Config, env: Env, res_for: Callable[[dict[str, Any]], WorkerResult],
                  hold: Callable[[WorkerResult], str] = lambda res: "", own_models: bool = False) -> str:
    """`python3 -m runner --after`: finish the task this session holds the lease on, on whichever lane.
    When `hold` answers a result for the hand-in (the pre-hand-in gate was red and the session still has
    a fix round, D-1300), nothing is finished and kit/state.json is not written: the lease stays held and the
    task IN_PROGRESS (runner/__main__.py still pushes its runner_log.jsonl row). `own_models` (a model
    window fallback, D-2225) judges the attempt on the task's own models even if its mark could not be removed."""
    state = env.read_state()
    lease = session_lease(state, cfg.session, cfg.clock())
    if lease is None:
        return "not_lease_holder"
    tid = str(lease["task"])
    graph_def = next((t for t in cfg.graph if t["id"] == tid), {})
    task = {**st.entry(state, tid), **graph_def}
    if own_models:
        task.pop(model_window.MARK, None)
    if st.status(state, tid) != st.IN_PROGRESS:
        return f"{tid} is {st.status(state, tid)}"
    model = worker_model(task, int(st.entry(state, tid).get("attempts", 0)), cfg.models)
    res = res_for(task)
    return hold(res) or finish(cfg, env, state, task, res, model, cfg.clock())


# ---- the model window's fallback and its end at the limit (D-2225)


def close_window_on_limit(cfg: Config, state: State, now: datetime) -> State:
    """Before a claim: an `end_on_limit` window whose limit now shows in the state is recorded as ended, with the
    outbox item `model-window-ended`, in the write the claim or the pacer makes; the state is unchanged otherwise."""
    closed, why = model_window.close_on_limit(state, cfg.model_window, now)
    if why and cfg.model_window is not None:
        title, body = model_window.ended_note(cfg.model_window, why)
        outbox.write_outbox(cfg.outbox_dir, model_window.ENDED_OUTBOX_ID, title, "info", body)
        print(f"runner: model window: {cfg.model_window['model']} ended at the usage limit ({why})")
    return closed


def model_fallback(cfg: Config, env: Env, why: str) -> str:
    """`--after --model-fallback WHY`: the session found the window's model refused (an unknown model or
    alias) and ran this attempt on the task's own models. Before the hand-in is judged, the task's
    `window_model` mark is removed, so `--after` checks the evidence against the task's own models, and the
    window is recorded as refused (`model_window_refused`) with an outbox item, so later claims change no
    model; no attempt is counted for it. WHY must read as a model refusal (`model_window.is_refusal`); any other
    text changes nothing, and the attempt is judged as usual. Returns the log line ('' when this session holds
    no lease). An attempt claimed outside a window whose model is Fable falls back to Opus (`_fable_fallback`)."""
    if not model_window.is_refusal(why):
        return f"model window: not a model refusal, nothing recorded: {' '.join(why.split())[:160]}"
    now = cfg.clock()
    state = env.read_state()
    lease = session_lease(state, cfg.session, now)
    if lease is None:
        return ""
    tid = str(lease["task"])
    mark = model_window.mark_of(st.entry(state, tid))
    window = cfg.model_window
    if mark is None:
        return _fable_fallback(cfg, env, state, tid, why, now)
    if window is None or window["model"] != mark["model"]:
        done = env.update_state(lambda fresh: model_window.unmark(fresh, tid))
        return f"model window: {tid} falls back from {mark['model']} to its own models" + ("" if done else " (not recorded: lost race)")
    title, body = model_window.refusal_note(window, why, f"worker or reviewer of {tid}")
    outbox.write_outbox(cfg.outbox_dir, model_window.OUTBOX_ID, title, "info", body)
    if env.update_state(lambda fresh: model_window.record_refusal(fresh, window, why, now, tid)) is None:
        (cfg.outbox_dir / f"{model_window.OUTBOX_ID}.md").unlink(missing_ok=True)
        return f"model window: {window['model']} refused for {tid}; the refusal was not recorded (lost race)"
    return f"model window: {window['model']} refused for {tid} ({' '.join(why.split())[:160]}); {tid} is judged on its own models"


def _fable_fallback(cfg: Config, env: Env, state: State, tid: str, why: str, now: datetime) -> str:
    """`--model-fallback` for an attempt outside a model window whose worker or reviewer is on Fable (D-4761,
    D-4769): FABLE_OFF is recorded, so `--after` judges this attempt's worker and reviewer on Opus (the session
    re-ran the refused one there) and later attempts run on Opus; no attempt is counted. Any other attempt has
    nothing to fall back from."""
    task = {**st.entry(state, tid), **next((t for t in cfg.graph if t["id"] == tid), {})}
    fable = cfg.models.get(FABLE)
    on_fable = fable and task.get("model") and fable in (
        worker_model(task, int(task.get("attempts", 0)), cfg.models), reviewer_model(task))
    if not on_fable:
        return f"model window: {tid} was not claimed inside a window; nothing to fall back from"
    if env.update_state(lambda fresh: fable_off(fresh, tid, f"refused: {why}", now, cfg.models)) is None:
        return f"fable: {fable} refused for {tid}; the fallback was not recorded (lost race)"
    return f"fable: {fable} refused for {tid}; it runs on {cfg.models['opus']} from now on, no attempt counted (D-4761)"
