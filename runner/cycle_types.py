"""Runner policy constants, worker results, environment protocol and cycle configuration."""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, Protocol
from runner import state as st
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
