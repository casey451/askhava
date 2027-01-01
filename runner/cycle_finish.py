"""Persist and merge worker results, retaining recoverable work between attempts."""

from __future__ import annotations

import copy
from collections.abc import Callable
from datetime import datetime
from pathlib import Path
from typing import Any, cast
from runner import api_death, lanes, state as st, verify, wip
from runner.state import State

from runner.cycle_types import (
    PUSH_NOT_FAST_FORWARD, REQUEUE_HINT, PLAN_GAP, REVIEW_FAILED, OVER_BUDGET, SUITES_FAILED, WIP_TAMPER,
    WIP_KINDS, WIP_PLAN_FIXED, SAFETY_HAND_IN, WorkerResult, Env, Config,
)
from runner.cycle_attempts import (
    reviewer_model, record_failure, _over_budget_blocked, _ending_outbox, _after_worker, _note_fallback,
    _drop_fallback_note, _main_red_for, _without,
)
from runner.cycle_merges import _adopt_update, _resolve_empty, _auto_merge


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
