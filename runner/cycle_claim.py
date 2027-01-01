"""Check task ownership, plan health and branch preparation before starting work."""

from __future__ import annotations

from collections.abc import Callable
from datetime import datetime
from typing import Any
from runner import state as st
from runner.state import State

from runner.cycle_types import WorkerResult, Env, Config
from runner.cycle_attempts import with_fable_off, worker_model, with_claim_mark, _without
from runner.cycle_health import _task_def
from runner.cycle_finish import _wip_offer, _wip_claim, finish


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
