"""Parse command line flags, kit metadata and runner policy settings."""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import re
import subprocess
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timedelta
from pathlib import Path, PurePosixPath
from typing import Any
from runner import cycle, hermes_intake, review_proof, state as st
from runner.github_env import SMOKE_PRE_LOG, GitHubEnv, _pre_result, smoke_target_dir
from runner.cli_scripts import check_code_docs, check_plan_lock, plan_health
from runner.state import State

STARTERS = ("actions", "routine", "manual")
# The task efforts kit/tasks.json allows (scripts/validate_tasks.py) and the levels the CLI takes: `claude --effort`
# and the Agent tool's `effort` parameter, Claude Code 2.1.322 (D-6168).
TASK_EFFORTS = ("low", "medium", "high")
CLI_EFFORTS = ("low", "medium", "high", "xhigh", "max")


def parse_args(argv: list[str] | None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(prog="python3 -m runner", description="One Laftly runner cycle.")
    ap.add_argument("--session")
    ap.add_argument("--after", action="store_true")
    ap.add_argument("--renew", action="store_true")
    ap.add_argument("--suites", action="store_true", help="run the runner's E2e and Ally on the hand-in head before review (D-6028)")
    ap.add_argument("--note", help="with --renew: one short progress line kept on the task's kit-state entry (D-5988)")
    ap.add_argument("--role", choices=("reviewer",), help="with --renew: the reviewer's renew, never counted as a worker (D-6035)")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--state-ref", default="claude/kit-state")
    ap.add_argument("--lease-ref", default="claude/lease")
    ap.add_argument("--outcome", default="submitted")
    ap.add_argument("--log", default="")
    ap.add_argument("--transcript", action="append", default=[])
    ap.add_argument("--worker-agent", action="append", default=[])
    ap.add_argument("--reviewer-transcript", action="append", default=[])
    ap.add_argument("--reviewer-agent", action="append", default=[])
    ap.add_argument("--record-proof")
    ap.add_argument("--evidence", default="")
    ap.add_argument("--requeue")
    ap.add_argument("--plan-fix", default="")
    ap.add_argument("--reason", default="")
    ap.add_argument("--restore-lanes", action="store_true")
    ap.add_argument("--reserve-decision", action="store_true")
    ap.add_argument("--usage-reading", type=Path)
    ap.add_argument("--keeper-armed", type=int, help="minutes until the keeper just dispatched wakes (D-1451)")
    ap.add_argument("--warm-smoke", action="store_true", help="build the smoke's cargo artifacts before the session (D-2007)")
    ap.add_argument("--pre-smoke", action="store_true", help="run the start routine's smoke before the session (D-2028)")
    ap.add_argument("--resolve-merges", action="store_true", help="close already-merged MERGE_PENDING tasks before the smoke (D-3141)")
    ap.add_argument("--model-fallback", default="", help="with --after: the window's model was refused; the error line (D-2225)")
    ap.add_argument("--effort-applied", help="with --after, when the hand-off carries `effort`: the effort step 3's worker "
                    "ran at; anything but a level the CLI takes is recorded as `unknown` (D-6060, D-6101)")
    ap.add_argument("--session-model", nargs="?", const="", default=None, metavar="STATE_FILE",
                    help="print the orchestrating session's model; STATE_FILE: kit/state.json as read from claude/kit-state (D-2225)")
    ap.add_argument("--model-refused", type=Path, help="the session's execution file: record a refused window model (D-2225)")
    args = ap.parse_args(argv)
    if args.note is not None and not args.renew:
        ap.error("--note needs --renew (D-5988)")
    if args.role is not None and not args.renew:
        ap.error("--role needs --renew (D-6035)")
    if args.effort_applied is not None and not args.after:
        ap.error("--effort-applied needs --after (D-6060)")
    if args.suites and (args.after or args.renew):
        ap.error("--suites runs alone, before --after (D-6028)")
    return args


def starter_name() -> str:
    """RUNNER_STARTER: 'actions' (backup-runner.yml) or 'routine' (Appendix A); anything else is 'manual'."""
    name = os.environ.get("RUNNER_STARTER", "manual")
    return name if name in STARTERS else "manual"


@dataclass
class RunnerConfig(cycle.Config):
    """`cycle.Config` plus the Hermes intake (D-7427): kit/runner.json "hermes_intake" and the git interface of
    runner/hermes_intake.py. A `None` interface disables the intake, whatever the switch says."""

    hermes_intake: bool = False
    hermes_git: hermes_intake.HermesGit | None = None


def hermes_switch(settings: Path) -> bool:
    """kit/runner.json "hermes_intake" (D-7427): True only when the value is JSON `true`; false when the file or key
    is missing or unreadable, so the intake stays off."""
    try:
        return json.loads(settings.read_text(encoding="utf-8")).get("hermes_intake") is True
    except (OSError, ValueError, AttributeError):
        return False


KIT_KEYS = ("tasks", "models", "protected_paths", "shared_paths")  # what `build` reads from kit/tasks.json


def main_kit(local: str, head: str, show: Callable[[str, str], str | None]) -> tuple[dict[str, Any], str | None]:
    """The parsed kit every claim reads, and why nothing may be claimed (None when claims may go on): main's
    kit/tasks.json at `head` when it differs from the checkout's `local` text, the checkout's when they are
    the same (D-3619, D-3797). Main's file unreadable or not a kit (no head, no file, bad JSON): the
    checkout's kit and a reason, which `claim_health` turns into a refusal of every claim this cycle."""
    kit = json.loads(local)
    remote = show(head, "kit/tasks.json") if head else None
    if remote is None:
        return kit, f"main's kit/tasks.json is unreadable at {head[:12] or 'no fetched head'}; no claim this cycle (D-3797)"
    if remote == local:
        return kit, None
    try:
        main = json.loads(remote)
        if not all(isinstance(main.get(key), (list, dict)) for key in KIT_KEYS):
            raise ValueError(f"lacks one of {', '.join(KIT_KEYS)}")
    except (ValueError, AttributeError) as exc:
        return kit, f"main's kit/tasks.json at {head[:12]} is not a kit ({str(exc)[:120]}); no claim this cycle (D-3797)"
    print(f"runner: kit/tasks.json differs from main's at {head[:12]}; main's plan is used (D-3797)")
    return main, None


def plan_health_checker(root: Path, kit: dict[str, Any]) -> Callable[[st.State, str], list[str]] | None:
    """scripts/plan_health.py's checker, or None (no check, claims as before) when it cannot be built: a
    plan-health problem must never stop the runner (D-1350). Eligibility already judged the dependencies'
    status (a proof-waiting cleanup dependency counts, D-551), so the check looks only at the plan itself
    and the DONE dependencies' files (`pending_ok`)."""
    try:
        return plan_health.checker(root, kit, pending_ok=True)
    except Exception as exc:  # noqa: BLE001  # reason: an unreadable spec or test design must not stop the build (D-1350)
        print(f"runner: plan health unavailable: {str(exc)[:200]}")
        return None


def lane_hint(raw: str) -> str | None:
    """RUNNER_LANE from backup-runner.yml's gate: the lane this run serves (D-620); None when unset or not a lane."""
    value = raw.strip()
    return value if value.isdigit() and int(value) >= 1 else None


def locked_path(path: str) -> bool:
    """Whether an owned path (a file, or a folder ending "/") holds a locked blueprint file
    (scripts/check_plan_lock.py's lists), so its task also rewrites kit/plan.lock (D-620)."""
    pure = PurePosixPath(path.rstrip("/"))
    if path.endswith("/"):
        return any(name.startswith(path) for name in (*check_plan_lock.LOCKED_FILES, *check_plan_lock.LOCKED_GLOBS))
    if path in check_plan_lock.LOCKED_FILES:
        return True
    return any(pure.parent == PurePosixPath(glob).parent and fnmatch.fnmatch(pure.name, PurePosixPath(glob).name)
               for glob in check_plan_lock.LOCKED_GLOBS)


def owner_review(settings: Path) -> bool:
    """False once Casey turned code-owner review off on the ruleset (D-512); true when unset."""
    if not settings.is_file():
        return True
    return bool(json.loads(settings.read_text(encoding="utf-8")).get("owner_review", True))


def lanes(settings: Path) -> int:
    """How many tasks may be in flight at once (D-515, D-620): kit/runner.json "lanes", 1 when unset or not
    a whole number of at least 1. Changing it is the whole switch to more lanes (D-620)."""
    if not settings.is_file():
        return 1
    value = json.loads(settings.read_text(encoding="utf-8")).get("lanes", 1)
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 1 else 1


def claim_first(settings: Path) -> tuple[str, ...]:
    """The task ids kit/runner.json "claim_first" lists, tried before every other claimable task, in this
    order (D-2540: Casey's "make these the next claims"). Ordering only (`cycle.claim_order`): eligibility,
    lanes, plan health, pacing and gates are unchanged. () when the file or key is missing, unreadable or
    not a list; an entry that is not a string is dropped."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("claim_first", [])
    except (OSError, ValueError, AttributeError):
        return ()
    return tuple(v for v in value if isinstance(v, str)) if isinstance(value, list) else ()


def claim_order_setting(settings: Path) -> str:
    """kit/runner.json "order" (D-2591): "critical_path" when the file says exactly that, so the cycle
    tries the claimable task with the longest chain of open dependents first (`cycle.chain_lengths`);
    "state" (the kit-state order, as before D-2591) when the file or key is missing, unreadable or any
    other value. Ordering only, after a resync and `claim_first`."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("order")
    except (OSError, ValueError, AttributeError):
        return "state"
    return cycle.CRITICAL_PATH if value == cycle.CRITICAL_PATH else "state"


def prefer_disjoint_crates(settings: Path) -> bool:
    """kit/runner.json "prefer_disjoint_crates" (D-3082): True only when the file says exactly `true`, so
    among claimable tasks of equal priority the cycle first tries one whose `app/` crates no task in flight
    shares (`lanes.crowded`); False (the order before D-3082) when the file or key is missing, unreadable
    or any other value. Ordering only, after a resync, `claim_first` and the critical path."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("prefer_disjoint_crates")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def exclusive_crates(settings: Path) -> bool:
    """kit/runner.json "exclusive_crates" (D-3269): True only when the file says exactly `true`, so the cycle
    never claims a task that writes an `app/` crate a task in flight also writes (`lanes.crate_clash`); False
    (claims as before D-3269) when the file or key is missing, unreadable or any other value."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("exclusive_crates")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def crate_cap(settings: Path) -> int:
    """kit/runner.json "crate_cap" (D-3303): with "exclusive_crates", the most tasks in flight one `app/` crate may
    hold; a whole number of at least 1, else 1 (D-3269's hard exclusion, the safer reading) when the file or key is
    missing, unreadable or any other value."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("crate_cap")
    except (OSError, ValueError, AttributeError):
        return 1
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 1 else 1


def crate_doc_full(root: Path) -> Callable[[str, int], bool]:
    """Whether `app/<crate>/CLAUDE.md` on origin's `main` (`crate_doc_text`), with `held` tasks in flight in the
    crate, would reach scripts/check_code_docs.py's limits, read at each claim. Line rule (D-3303): each task in
    flight adds at least a line, so the line count plus `held` at `MAX_CRATE_DOC_LINES` leaves no room for
    another. Byte rule (D-3474, T437): the UTF-8 bytes plus `(held + 1) * CRATE_DOC_TASK_BYTES` (one Never-break
    bullet for each task in flight and for the next one) over `MAX_CRATE_DOC_BYTES` is full too, since two such
    tasks would merge into a file the check refuses; a runner copy of the check without those two constants
    uses the line rule alone. A file that is missing or unreadable counts as full, the safer reading."""
    max_bytes = getattr(check_code_docs, "MAX_CRATE_DOC_BYTES", None)
    task_bytes = getattr(check_code_docs, "CRATE_DOC_TASK_BYTES", None)

    def full(crate: str, held: int) -> bool:
        text = crate_doc_text(root, crate)
        if text is None:
            return True
        if len(text.splitlines()) + held >= check_code_docs.MAX_CRATE_DOC_LINES:
            return True
        if max_bytes is None or task_bytes is None:
            return False
        return len(text.encode("utf-8")) + (held + 1) * task_bytes > max_bytes
    return full


def crate_doc_text(root: Path, crate: str) -> str | None:
    """A crate's `CLAUDE.md` as origin's `main` has it (`git show origin/main:app/<crate>/CLAUDE.md`), so claim
    and the end-of-run refill read the same text even when a task branch is checked out in `root` (review
    round 1, D-3303); the file in `root` when git cannot show it; None when neither can be read."""
    try:
        shown = subprocess.run(["git", "-C", str(root), "show", f"origin/main:app/{crate}/CLAUDE.md"],
                               capture_output=True, text=True, encoding="utf-8", timeout=30, check=False)
        if shown.returncode == 0:
            return shown.stdout
    except (OSError, subprocess.SubprocessError, UnicodeDecodeError):
        pass
    try:
        return (root / "app" / crate / "CLAUDE.md").read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def smoke_ancestry(settings: Path) -> int:
    """kit/runner.json "smoke_ancestry_reuse" (D-3058): how many first-parent commits of `main` back the start
    routine may stand on a real green smoke when every commit since is a DONE task's squash merge
    (`cycle._ancestry_reuse`). 0 (off) when the file or key is missing or unreadable, or the value is not a whole
    number of at least 0."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("smoke_ancestry_reuse", 0)
    except (OSError, ValueError, AttributeError):
        return 0
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 0 else 0


def delta_review(settings: Path) -> bool:
    """kit/runner.json "delta_review" (D-6060, D-6061, D-6101): on only when the value is JSON `true`; off when
    the file or key is missing or unreadable or the value is anything else. On, the hand-off carries
    `"delta_review": true` and the NEW reviewer after a findings round reviews the delta (backup-runner.yml 4c)."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("delta_review")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def effort_tasks(settings: Path) -> list[str]:
    """kit/runner.json "effort_tasks" (D-6060, D-6061): the task IDs whose first attempt's hand-off carries the
    task's `effort`. `[]` when the file or key is missing or unreadable, or the value is not a list whose every
    item is a string (one bad item rejects the whole list)."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("effort_tasks", [])
    except (OSError, ValueError, AttributeError):
        return []
    return value if isinstance(value, list) and all(isinstance(item, str) for item in value) else []


def handoff_effort(tid: str, task: dict[str, Any], resync: bool, listed: list[str]) -> str | None:
    """The task's `effort` for the hand-off (D-6060, D-6061): only for a listed task on `attempts` 0 (a free
    requeue keeps 0, so it keeps it) that is not a resync, and only a level kit/tasks.json allows; else None."""
    if tid not in listed or resync or int(task.get("attempts", 0)) != 0:
        return None
    effort = task.get("effort")
    return effort if effort in TASK_EFFORTS else None


def effort_applied(value: str | None) -> str:
    """The `effort_applied` an `--after` row records when the hand-off carries `effort` (D-6060, D-6101): the
    passed level when the CLI takes it (`claude --effort` and the Agent tool's `effort`), else `unknown`."""
    return value if value in CLI_EFFORTS else "unknown"


def owner_paths(codeowners: Path) -> tuple[str, ...]:
    """The paths in CODEOWNERS, without the leading "/" (D-511); none when the file is missing."""
    if not codeowners.is_file():
        return ()
    lines = codeowners.read_text(encoding="utf-8").splitlines()
    return tuple(line.split()[0].lstrip("/") for line in lines if line.strip() and not line.lstrip().startswith("#"))


def buried_commits(log: str) -> list[str]:
    """The 12-hex commits a `review_missing` log names under rule (b) that are not its head (the
    `review_missing on <head>` first line): an unproven commit below a later one, which only a new worker's
    fresh history can replace unless an omitted `--worker-agent` id hid its line, so `hold_review` names it in
    its one hold (D-4796, D-4908)."""
    first = re.match(rf"{review_proof.REVIEW_MISSING} on ([0-9a-f]{{12}}) ", log)
    if not first:
        return []
    named = re.findall(r"^\(b\) ([0-9a-f]{12})\b", log, re.M)
    return [sha for sha in named if sha != first.group(1)]


def reviewer_commits(log: str) -> list[str]:
    """The 12-hex commits a `review_missing` log says a reviewer made (D-7754). A row's reason follows the
    commit's subject, so only the row's end is read and a subject that quotes the reason names nothing."""
    if not log.startswith(review_proof.REVIEW_MISSING):
        return []
    reason = re.escape(f": {review_proof.REVIEWER_MADE}, ") + r"[^:\n]*$"
    return re.findall(rf"^\(b\) ([0-9a-f]{{12}})\b.*{reason}", log, re.M)


def review_advice(log: str, rules: set[str]) -> list[str]:
    """What the session does in its one hold, in order: for a reviewer's commit below the head only the line that
    ends the attempt; else each commit's own line, then the general one, which asks for a single re-run (D-7754)."""
    by_reviewer, below = reviewer_commits(log), buried_commits(log)
    swapped = "first check that no worker's id was passed as --reviewer-agent: if one was, re-run --after with the ids right"
    lost = [sha for sha in by_reviewer if sha in below]
    if lost:
        return [f"a reviewer made commit(s) {', '.join(lost)} below the branch head (rule (b)); {swapped}; if none was, they "
                "cannot be fixed in this session: start no worker or reviewer, run --after with --outcome tests_failed and this "
                "line as --log, and a NEW worker redoes the work on a fresh attempt (D-7754)"]
    lines = [f"a reviewer made commit {sha} at the branch head (rule (b)); {swapped}; if none was, before any re-run give a NEW "
             "worker on the hand-off's model that commit's diff; it checks the change, then replaces the commit with "
             "`git commit --amend -m <message>` in its own Bash call, output shown (never a reset, a rebase or a force push) "
             "(D-7754)" for sha in by_reviewer]
    if below:
        lines.append(f"commit(s) {', '.join(below)} below the branch head lack Git's commit line "
                     "(rule (b)); re-run --after naming every --worker-agent id (an omitted or mistyped id leaves its "
                     "commits unproven, D-1328); if they were all named, history cannot be rewritten, so a NEW worker must "
                     "redo that work on a fresh attempt (D-3728, D-4908)")
    return [*lines, f"hand-in held once for rule(s) {', '.join(sorted(rules))}; run a NEW reviewer subagent on "
            "the reviewer model over the head (or, for (b), have a NEW worker amend the head commit, then a NEW reviewer "
            "approve the new head), then run --after again, once, naming every worker and reviewer agent id (D-3728):"]


def branch_note(prep: dict[str, Any]) -> str:
    """What the session must do with the branch prepare_branch made (D-583), '' when it made none."""
    if not prep.get("branch_ready"):
        return ""
    name = prep["branch"]
    if prep.get("resync"):
        return (f"The runner made the local branch {name} at origin/{name}, the reviewed work, WITHOUT main merged in: this is "
                f"a resync (D-891). Run `git switch {name}`, then `git merge {str(prep.get('main') or 'origin/main')}` (a normal "
                "merge commit), resolve the conflicts keeping both sides, and commit there; never create, reset or rebase "
                "the branch, whatever step 3 of the prompt's start routine says (D-583, D-1317).")
    if prep.get("continued_from"):
        return (f"The runner made the local branch {name} from {prep['continued_from']}: an earlier attempt's unmerged work "
                "with the latest main merged in (D-4720). Its failure record is this hand-off's `last_failure`: keep what is "
                "sound and undo the rest with new commits or `git revert`, never reset, rebase or force. Run "
                f"`git switch {name}` and commit there; never create, reset or rebase it, whatever step 3 of the prompt's "
                "start routine says (D-583, D-1317).")
    where = "the latest main" if prep.get("base") == "main" else f"origin/{name} (the earlier attempt's work) with the latest main merged in"
    moved = f" The old branch {prep['renamed_from']} is kept for evidence: {prep.get('why')}." if prep.get("renamed_from") else ""
    return (f"The runner made the local branch {name} from {where}.{moved} Run `git switch {name}` and commit there; "
            "never create, reset or rebase it, whatever step 3 of the prompt's start routine says (D-583, D-1317).")


HAND_IN_MARGIN = timedelta(minutes=30)  # a worker hands in this long before the lease ends (D-1440)


def hand_in_by(lease: dict[str, Any] | None) -> str | None:
    """The lease's expiry less HAND_IN_MARGIN as an ISO time, None without a lease (D-1440).

    T154's attempts that "ended without handing in" and D-503's safety hand-in both mean a session ran
    out of time with the work unhanded: the worker is told the time by which `--after` must have run, so
    it commits, runs the gate and hands in with room to spare. A `--renew` moves the lease, not this
    time: the hand-off states the budget the worker was given."""
    if not lease or not lease.get("expires"):
        return None
    return st.iso(st.parse(str(lease["expires"])) - HAND_IN_MARGIN)


def handoff_smoke(state: dict[str, Any], env: Any) -> dict[str, str]:
    """The hand-off's `smoke` (D-6021): `sha` the head of the last `smoke_runs` entry (main's head the claim was
    judged on), `source` the env's `smoke_source`, and `log` this job's pre-session or background smoke log beside
    `smoke_target_dir` when its result (`_pre_result`) is for that very sha, else "". Each env field is read with
    getattr and a default, since the tests' stand-in envs carry none; no log path outside a real GitHubEnv."""
    runs = [run for run in state.get("smoke_runs") or [] if isinstance(run, dict)]
    sha = str(runs[-1].get("sha") or "") if runs else ""
    out = smoke_target_dir().parent / SMOKE_PRE_LOG
    own = isinstance(env, GitHubEnv) and bool(sha) and _pre_result(sha)[0] is not None and out.is_file()
    return {"sha": sha, "source": str(getattr(env, "smoke_source", "") or ""), "log": str(out) if own else ""}


# The review areas a delta re-review may serve (D-6175 item 1, D-6188): every other area of
# scripts/validate_tasks.py AREAS (money, privacy, security, recovery, licensing, compliance, the consent alias)
# and every unknown spelling keeps the full review.
DELTA_REVIEW_AREAS = frozenset({"accessibility", "docs", "harness"})


def delta_review_allowed(graph: list[dict[str, Any]], tid: str) -> bool:
    """Whether task `tid` may get the delta re-review (D-6175 item 1, D-6188): only when its record in the task
    graph (never state-only metadata) has `review_areas`, a nonempty list of strings each in DELTA_REVIEW_AREAS,
    exactly as spelled. A missing record (non-plan work), a missing, empty or malformed list, any non-string,
    excluded, unknown or differently spelled area is False, so the hand-off has no `delta_review` key."""
    record = next((t for t in graph if isinstance(t, dict) and t.get("id") == tid), None)
    areas = record.get("review_areas") if record else None
    return isinstance(areas, list) and bool(areas) and all(isinstance(a, str) and a in DELTA_REVIEW_AREAS for a in areas)
