"""Track model selection, worker results, budget and plan gap reports."""

from __future__ import annotations

import copy
from datetime import datetime, timedelta
from typing import Any
from runner import api_death, lanes, model_window, outbox, state as st, verify
from runner.state import State

from runner.cycle_types import (
    MAX_ATTEMPTS, HOURLY, FABLE, FABLE_OFF, NO_CHANGES, PLAN_GAP, PLAN_GAP_MARKER, PLAN_GAP_PHRASES,
    PLAN_GAP_HEDGES, PLAN_GAP_SENTENCE_END, PLAN_GAP_REPORTED, OUTSIDE_OWNERSHIP, OVER_BUDGET,
    OVER_BUDGET_REASON, PLAN_GAP_KEPT, WorkerResult, Config, OWNER_HOURS, ARIZONA,
)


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


def _note_fallback(cfg: Config, before: State, after: State) -> None:
    """The write that sets `lanes_fallback` tells Casey why, through the outbox (D-620)."""
    if lanes.fell_back(before, after):
        outbox.write_outbox(cfg.outbox_dir, "lanes-fallback", "Runner: back to one lane", "info", lanes.fallback_note(after))


def _drop_fallback_note(cfg: Config) -> None:
    """Remove a fall-back outbox item whose state write was lost (D-620): it must not reach Casey later
    with a state that never fell back."""
    (cfg.outbox_dir / "lanes-fallback.md").unlink(missing_ok=True)


def _main_red_for(state: State, tid: str) -> bool:
    """Whether `main` is red for this task: every task but FIX-MAIN gets no update merge then (D-620)."""
    return bool(state.get("main_red")) and tid != st.FIX_MAIN


def _without(state: State, tid: str, *keys: str) -> State:
    """The state with those keys removed from the task's entry (absent keys are fine)."""
    out = copy.deepcopy(state)
    for task in out["tasks"]:
        if task["id"] == tid:
            for key in keys:
                task.pop(key, None)
    return out
