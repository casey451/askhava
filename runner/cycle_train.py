"""Resolve competing merge candidates in lane order and maintain the merge train."""

from __future__ import annotations

from datetime import datetime
from typing import Any, cast
from runner import state as st, verify
from runner.state import State

from runner.cycle_types import (
    MERGE_LINE_STUCK, MERGE_LINE_TURN_LIMIT, MERGE_LINE_TURN_CAP, TRAIN_DEPTH_MAX, TRAIN_MAX_AGE,
    RULESET_ONLY_CHECKS, Env, Config,
)
from runner.cycle_attempts import _note_fallback, _drop_fallback_note, _main_red_for
from runner.cycle_merges import _current_pr, _resolve_one, _EarlyEnv, _close_merged, _lane_outcome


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


MERGES_RESOLVED = "merges_resolved"  # `--resolve-merges` closed at least one merged task (D-3141)
NO_MERGED = "no_merged"  # `--resolve-merges` found nothing merged to close; it writes no log row (D-3141)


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
