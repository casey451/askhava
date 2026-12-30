"""Judge smoke results, previous green runs and red main recovery."""

from __future__ import annotations

import copy
import re
from datetime import datetime, timedelta
from typing import Any
from runner import outbox, state as st, verify
from runner.state import State

from runner.cycle_types import MAX_ATTEMPTS, Env, Config
from runner.cycle_attempts import record_failure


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
