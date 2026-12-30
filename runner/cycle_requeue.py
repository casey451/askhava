"""Requeue blocked work and handle session handoffs and model limits."""

from __future__ import annotations

from collections.abc import Callable
from datetime import datetime
from typing import Any
from runner import lanes, model_window, outbox, state as st
from runner.state import State

from runner.cycle_types import (
    MAX_ATTEMPTS, FABLE, REQUEUABLE, PLAN_FIX_ID, PLAN_GAP_REPORTED, WorkerResult, Env, Config,
)
from runner.cycle_attempts import (
    fable_off, worker_model, reviewer_model, _over_budget_blocked, _without_reported_gap,
)
from runner.cycle_health import _task_def
from runner.cycle_finish import finish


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
