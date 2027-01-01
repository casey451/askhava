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

from runner.cycle_types import (
    MAX_ATTEMPTS, HOURLY, FABLE, FABLE_OFF, WAIT_RESULTS, RESYNC, RESYNC_LIMIT, UPDATE_CONFLICT, RESYNC_CLOSE,
    UPDATE_PUSH_LIMIT, UPDATE_WAIT, MERGE_LINE_STUCK, MERGE_LINE_TURN_LIMIT, MERGE_LINE_TURN_CAP,
    TRAIN_DEPTH_MAX, TRAIN_MAX_AGE, RULESET_ONLY_CHECKS, UPDATE_STUCK, UPDATE_CLOSE, NO_FREE_LANE, NO_CHANGES,
    PUSH_NOT_FAST_FORWARD, REQUEUE_HINT, UNREVIEWED_MERGE, UNREVIEWED_HEAD, UPDATED_HEAD, UNREVIEWED_CLOSE,
    HEAD_UNPLACED, HEAD_CHECK_WAIT, ACTIONS_SESSION, DEAD_RUN_GRACE, DROP_MARKER, REQUEUABLE, PLAN_FIX_ID,
    PLAN_GAP, PLAN_GAP_MARKER, PLAN_GAP_PHRASES, PLAN_GAP_HEDGES, PLAN_GAP_SENTENCE_END, PLAN_GAP_REPORTED,
    OUTSIDE_OWNERSHIP, REVIEW_FAILED, OVER_BUDGET, OVER_BUDGET_REASON, SUITES_FAILED, WIP_TAMPER, WIP_KINDS,
    WIP_PLAN_FIXED, SAFETY_HAND_IN, PLAN_GAP_KEPT, WorkerResult, Env, Config, OWNER_HOURS, ARIZONA,
)
from runner.cycle_attempts import (
    needs_owner, owner_hours, _by_day, attempt_model, fable_is_off, with_fable_off, fable_off, fable_limited,
    _fable_limit, worker_model, reviewer_model, with_claim_mark, known_models, record_failure, session_outcome,
    record_plan_gap, record_over_budget, _over_budget_blocked, _earlier_over_budget, _ending_outbox,
    _over_budget_outbox, _gap_paths, _without_reported_gap, _plan_gap_outbox, NOT_OWNED, plan_gap_failure,
    _outage, _api_death, _after_worker, _review_problems, _close_history, _note_fallback, _drop_fallback_note,
    _main_red_for, _without,
)
from runner.cycle_train import (
    _resolve_merges, train_depth, _train_cars, _train_pass, _build_cars, _build_train, _train_live,
    _train_stale, _train_spent, _resolve_line_task, _line_place, _ruleset_red, _mark_turn, _turn_end,
    _turn_spent, _merge_line, _line_key, _handed_in_at, _line_stuck, MERGES_RESOLVED, NO_MERGED, resolve_merged,
)
from runner.cycle_merges import (
    _current_pr, _resolve_one, _resolve_pr, _EarlyEnv, _close_merged, _lane_outcome, _unjudged_hand_in, FAILED,
    _earlier_of_failed, _earlier_pr, _head_reviewed, _earlier_reviewed, _open_pr_step, _unreviewed_step,
    _drop_auto_merge, _adopt_update, _update_step, _head_checks, _conflict_step, _held_open, _update_failed,
    _update_wait, _unplaced_merge, _merged, _mark_done, _without_pr, _resolve_empty, EMPTY_WAIT, _green_on_main,
    _empty_since, _empty_failed, PROOF_MISSING, _proof_ok, record_proofs, _note_proof_waits, release_proven,
    _auto_merge,
)
from runner.cycle_smoke import (
    _fix_main_fields, set_main_red, offending_merge, _smoke, _smoke_pending, SMOKE_PENDING, _start_smoke,
    _keep_ancestor_smoke, _reuse_stands, _ancestor_qualifies, _record_ancestor_run, _same_result,
    _yield_own_smoke, _ancestry_reuse, _own_smoke_for, _head_doubted, _smoke_timed_out,
    SMOKE_TIMEOUTS_BEFORE_NOTE, _smoke_timeouts, _nightly_red_on_head, clear_main_red, DECISIONS_LOG,
    fix_main_reverted, _red_main_step, FIX_MAIN_ROUNDS, FIX_MAIN_COOL_OFF, FIX_MAIN_BLOCKED, ROUNDS_MARK,
    REVERT_LANDED, fresh_rounds, blocked_fix_main, rearm_fix_main, escalate_fix_main, revert_landed_red,
    _red_id, _goal_with_rounds, _fix_main_report, _false_smoke_red, clear_false_red, SMOKE_ENV_STRIKES,
    _smoke_env_strikes, _note_smoke_env,
)
from runner.cycle_health import (
    PLAN_GAP_PROBLEMS_KEPT, plan_health_pass, _plan_keep, _health, _mark_plan_gap, OWNED_GAP_TITLE,
    ROUTES_HEADING, owned_problems, _owns, _present, _unwired_routes, mark_owned_gap, _kept, recheck_owned_gaps,
    _task_def,
)
from runner.cycle_claim import (
    _paced_pick, _work, _resync_gate, _resync_cleared, RESYNC_LOG, resync_log, _prepare_branch, _branch_record,
)
from runner.cycle_finish import (
    _wip_on, _wip_offer, _plan_fixed_after, _wip_claim, _wip_row, _wip_kind, _ending_kind, _safety_hand_in,
    _wip_descent, _wip_refusal, _last_row, _keep_wip, _wip_record, drop_closed_wips, wip_sweep, _history_entry,
    _free_marks, _record_usage, finish, _lost_writes, record_strike, _review_record, _hand_in_merge,
    UPDATE_KEYS, _release_onto, _ours_onto, _per_key_onto, _usage_onto, _windows_onto, _put_task, _push_failed,
)
from runner.cycle_requeue import (
    requeue_refusal, _fix_main_requeue_refusal, _requeue_blockers, requeue, plan_since, _plan_gap_blocked,
    plan_fix_precheck, plan_fix_refusal, _plan_fix_main_refusal, requeue_plan_fix, session_lease, after_handoff,
    close_window_on_limit, model_fallback, _fable_fallback,
)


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
