"""Task state, the lease and eligibility, over the real kit/state.json shape (BUILD_BRIEF.md:215-224, 234).

The state is a dict as kept on claude/kit-state:
    {"schema": 1, "lease": {"task", "session", "expires"} | None, "build_hold": str | None,
     "leases": {"1": {"task", "session", "expires", "lane"} | None, "2": ..., "fix": ...},
     "tasks": [{"id", "deps", "status", "attempts", ...}, ...], ...other keys kept as they are}
Lanes (D-515): `leases` holds one lease per lane ("1", "2", ... and "fix", reserved for FIX-MAIN).
Lane "1" is also kept in the old top-level `lease` key, without its "lane" field, so every reader
that knows only `lease` keeps working; `lease` is what lane "1" reads, and every writer goes
through `with_lease`, which keeps the two in step. A state without `leases` (written before D-515)
reads as lane "1" holding `lease`, and stays in that old shape while only lane "1" is written.
The lane count is `lanes` in kit/runner.json (1 unless a logged plan change sets more; 7 since D-3269, BUILD_BRIEF.md:209). A task in
flight occupies its lane: a live lease, or MERGE_PENDING on the task's own `lane` (D-620, in_flight).
Times are UTC ISO strings ending in "Z". Every function returns a new state; nothing mutates
its argument. Keys this runner adds (D-486, kit/state_schema.json): `main_red` (falsy, or the failing
check, SHA and offending merge: docs/governance.md section 5), `stage_proofs`, `smoke_runs`,
`deviations`, `usage.by_task`, `runner_sha`/`starter`, and per task `history`, `reviewed_sha`.
Decision numbers (D-530): `next_decision` is the next D-number the runner may hand out, and each
claimed task carries `decision_ids`, the block of DECISION_BLOCK numbers its worker numbers new
docs/decisions.md entries from, so parallel work never takes the same number twice. A change made
outside the runner (a plan change, a human fix) takes ONE number the same way, through
`python3 -m runner --reserve-decision --reason TEXT` (reserve_plan_number, D-1058): it is kept in the
top-level `plan_reservations` list ({number, at, reason, session}) and counts as reserved (_reserved).
"""

from __future__ import annotations

import copy
import re
from collections.abc import Callable
from datetime import datetime, timedelta, timezone
from typing import Any

State = dict[str, Any]
Task = dict[str, Any]

QUEUED = "QUEUED"
IN_PROGRESS = "IN_PROGRESS"
MERGE_PENDING = "MERGE_PENDING"
DONE = "DONE"
BLOCKED = "BLOCKED"
RETRY_AFTER_RESET = "RETRY_AFTER_RESET"
RETRY_LATER = "RETRY_LATER"
WAITING_FOR_OWNER = "WAITING_FOR_OWNER"
SKIPPED = "SKIPPED"

LEASE_HOURS = 3  # BUILD_BRIEF.md:218
RENEW_MINUTES = 30  # BUILD_BRIEF.md:218
FIX_MAIN = "FIX-MAIN"  # the only task while main is red (BUILD_BRIEF.md:240)
RETRYABLE = (QUEUED, RETRY_AFTER_RESET, RETRY_LATER)
SATISFIED = (DONE, SKIPPED)
BUILD_TASK = re.compile(r"^T\d+$")  # the tasks Gate P holds
DECISION_BLOCK = 5  # D-numbers reserved per claimed task (D-530)
DECISION_ENTRY = re.compile(r"^- \*\*D-(\d+)\*\*", re.M)  # an entry line of docs/decisions.md
PROOF_MISSING = "stage proof missing"  # the BLOCKED reason of a cleanup task waiting only for its stage proof


class LeaseError(Exception):
    """A claim or renewal that must not go ahead; the runner exits."""


def new_state() -> State:
    """An empty state in the pre-D-515 shape; `leases` is added by the first write that needs it."""
    return {"schema": 1, "lease": None, "build_hold": None, "tasks": []}


def iso(moment: datetime) -> str:
    return moment.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse(stamp: str) -> datetime:
    """An ISO time; a stamp without a zone (or a bare date) is read as UTC."""
    moment = datetime.fromisoformat(stamp.replace("Z", "+00:00"))
    return moment if moment.tzinfo else moment.replace(tzinfo=timezone.utc)


def entry(state: State, task_id: str) -> Task:
    for task in state["tasks"]:
        if task["id"] == task_id:
            found: Task = task
            return found
    return {}


def status(state: State, task_id: str) -> str:
    return str(entry(state, task_id).get("status", QUEUED))


def with_task(state: State, task_id: str, **fields: Any) -> State:
    out = copy.deepcopy(state)
    found = next((t for t in out["tasks"] if t["id"] == task_id), None)
    if found is None:
        found = {"id": task_id, "deps": [], "status": QUEUED, "attempts": 0}
        out["tasks"].append(found)
    found.update(fields)
    return out


def sync_graph(state: State, graph: list[Task]) -> State:
    """Add graph tasks (kit/tasks.json) that the state does not hold yet, as QUEUED, and copy a
    changed `deps` list onto every entry not yet DONE or SKIPPED (D-1126).
    Copy a changed `type` onto those same unfinished entries (D-6607); a finished entry keeps
    the type it ran with, and a retyped cleanup no longer waits for its former stage proof.

    A task's `stage` is copied too (also onto entries that lack it), because eligibility gates
    each stage on the previous stage's exit test (docs/governance.md section 6, D-486); a changed
    stage is copied onto every entry not DONE or SKIPPED, as `deps` is, so a plan change that
    re-stages a queued task takes effect (D-3796); a finished entry keeps its stage. A plan
    change may add or move a dependency after the entry exists (D-1030 gave T156 one); `eligible`
    reads the entry's `deps` and `lanes.refusal` the graph's, so a stale entry looked claimable
    while every lane refused it.
    """
    out = state
    for task in graph:
        found = entry(out, task["id"])
        if not found:
            extra = {"stage": task["stage"]} if "stage" in task else {}
            out = with_task(out, task["id"], slug=task.get("slug"), type=task.get("type"), deps=list(task["deps"]), **extra)
            continue
        restaged = found.get("status") not in SATISFIED and found.get("stage") != task.get("stage")
        if "stage" in task and ("stage" not in found or restaged):
            out = with_task(out, task["id"], stage=task["stage"])
        if found.get("status") not in SATISFIED and list(found.get("deps", [])) != list(task["deps"]):
            out = with_task(out, task["id"], deps=list(task["deps"]))
        if found.get("status") not in SATISFIED and found.get("type") != task.get("type"):
            out = with_task(out, task["id"], type=task.get("type"))
    return out


LANE_ONE = "1"  # the lane mirrored by the top-level `lease` key (D-515)
FIX_LANE = "fix"  # reserved for FIX-MAIN; never counted against `lanes` (D-515)


def lane_ok(lane: str) -> bool:
    """A lane name is "fix" or a whole number from 1."""
    return lane == FIX_LANE or (lane.isdigit() and int(lane) >= 1)


def leases_of(state: State) -> dict[str, Task | None]:
    """Every lane's lease as {lane: {task, session, expires, lane} | None}; lane "1" always first.

    Lane "1" is read from `lease`, so a state written before D-515 (no `leases`) loads as lane "1"
    holding its lease, and a stray `leases["1"]` can never disagree with what old readers see.
    """
    lease = state.get("lease")
    out: dict[str, Task | None] = {LANE_ONE: dict(lease, lane=LANE_ONE) if lease else None}
    stored = state.get("leases")
    for lane, held in stored.items() if isinstance(stored, dict) else ():
        if str(lane) != LANE_ONE:
            out[str(lane)] = copy.deepcopy(held) if held else None
    return out


def lease_in(state: State, lane: str = LANE_ONE) -> Task | None:
    """The lease stored for one lane, live or not; lane "1" is the `lease` value itself."""
    if lane == LANE_ONE:
        held: Task | None = state.get("lease")
        return held
    return leases_of(state).get(lane)


def with_lease(state: State, lane: str, lease: Task | None) -> State:
    """A copy with `lane` holding `lease` (None frees it) and `lease` kept as the mirror of lane "1".

    A state without `leases` keeps its old shape while only lane "1" is written; the first write
    to another lane adds the map (the real Env adds it on every read, runner/github_env.py).
    """
    if not lane_ok(lane):
        raise LeaseError(f"{lane!r} is not a lane")
    out = copy.deepcopy(state)
    value = dict(lease, lane=lane) if lease else None
    if lane == LANE_ONE:
        out["lease"] = {k: v for k, v in value.items() if k != "lane"} if value else None
    if "leases" in state or lane != LANE_ONE:
        out["leases"] = {**leases_of(state), lane: value}
    return out


def with_leases_map(state: State) -> State:
    """A copy that carries `leases` (derived from `lease` when missing), the shape the real Env loads."""
    out = copy.deepcopy(state)
    out["leases"] = leases_of(state)
    return out


def live_lease(state: State, now: datetime, lane: str = LANE_ONE) -> Task | None:
    """The lane's lease while it has not expired; for lane "1" the `lease` value itself."""
    lease = lease_in(state, lane)
    if lease and parse(lease["expires"]) > now:
        held: Task = lease
        return held
    return None


def live_leases(state: State, now: datetime) -> dict[str, Task]:
    """{lane: lease} for every lane whose lease has not expired, lane "1" first."""
    return {lane: lease for lane, lease in leases_of(state).items() if lease and parse(lease["expires"]) > now}


def free_lanes(state: State, now: datetime, lanes: int) -> list[str]:
    """The numbered lanes "1" to `lanes` with no live lease, in order; "fix" is never one of them."""
    held = live_leases(state, now)
    return [str(n) for n in range(1, max(lanes, 0) + 1) if str(n) not in held]


def lane_of(state: State, task_id: str) -> str | None:
    """The lane whose lease (live or not) names the task, or None."""
    return next((lane for lane, lease in leases_of(state).items() if lease and lease.get("task") == task_id), None)


def _lease_for(task_id: str, session: str, now: datetime) -> Task:
    return {"task": task_id, "session": session, "expires": iso(now + timedelta(hours=LEASE_HOURS))}


def task_lane(task: Task) -> str:
    """The lane a task was last claimed on: its `lane` field, lane "1" when it has none (D-620)."""
    return str(task.get("lane") or LANE_ONE)


def in_flight(state: State, now: datetime) -> dict[str, str]:
    """{task: lane} for every task in flight (D-620): a live lease on a numbered lane, or MERGE_PENDING
    (its lease was released at hand-in, so its lane is the task's own `lane`). A lane with a task in
    flight is busy: nothing new is claimed on it until that task's pull request resolves. The "fix"
    lane is never a numbered lane, so FIX-MAIN on it (lease or MERGE_PENDING) takes no capacity (D-630)."""
    out = {str(lease["task"]): lane for lane, lease in live_leases(state, now).items() if lane != FIX_LANE}
    for task in state["tasks"]:
        if task.get("status") == MERGE_PENDING and task["id"] not in out and task_lane(task) != FIX_LANE:
            out[task["id"]] = task_lane(task)
    return out


def run_lane(state: State, now: datetime, lanes: int, task_id: str = "", merged: bool = False) -> str:
    """The lane a backup-runner run serves (its concurrency group and RUNNER_LANE, D-620).

    A merged pull request's run (`merged`) serves its task's own lane whenever that lane holds no live
    lease: the task's MERGE_PENDING is what keeps the lane busy, this run resolves it and can then
    claim there, and another lane that only looks free may be one whose run is about to claim, behind
    which this run would wait a whole session (D-723). Otherwise first a lane with no task in flight
    (`in_flight`), so the run can claim: the event's task's own lane when it is free, else the first
    free lane. When none is free, a lane with no live lease (a MERGE_PENDING task's, whose merge any
    run resolves): the event's task's lane first, else the first such lane; else lane "1" (the run
    then queues behind lane 1's run, as before lanes). While `lanes_fallback` is set only lane "1" is
    in use, so no run is started for another lane."""
    count = 1 if state.get("lanes_fallback") else max(lanes, 1)
    numbered = [str(n) for n in range(1, count + 1)]
    busy, held = set(in_flight(state, now).values()), live_leases(state, now)
    task = entry(state, task_id) if task_id else {}
    mine = lane_of(state, task_id) or (task_lane(task) if task else "")
    if merged and mine in numbered and mine not in held:
        return mine
    for usable in ([n for n in numbered if n not in busy], [n for n in numbered if n not in held]):
        if usable:
            return mine if mine in usable else usable[0]
    return LANE_ONE


def _claim_refusal(state: State, task_id: str, now: datetime, lane: str) -> str:
    """Why a claim of the task on this lane must not go ahead; '' when it may. A MERGE_PENDING task
    keeps its own lane busy (D-620); with one lane that is the old rule: nothing new while any is."""
    held = live_lease(state, now, lane)
    if held is not None:
        return f"lease on {held['task']} is live"
    other = next((n for n, lease in live_leases(state, now).items() if lease.get("task") == task_id), None)
    if other is not None:
        return f"{task_id} already holds lane {other}"
    for task in state["tasks"]:
        if task.get("status") == MERGE_PENDING and task_lane(task) == lane:
            return f"{task['id']} is MERGE_PENDING on lane {lane}; nothing new is claimed there"
    if status(state, task_id) not in RETRYABLE:
        return f"{task_id} is {status(state, task_id)}, not claimable"
    return ""


def decision_numbers(text: str) -> list[int]:
    """The D-numbers of docs/decisions.md's entry lines (`- **D-###** ...`), in file order, repeats kept."""
    return [int(n) for n in DECISION_ENTRY.findall(text)]


def _reserved(state: State) -> list[int]:
    """Every D-number a task of the state holds in `decision_ids`, and every number a plan change took
    from the counter (`plan_reservations`, D-1058), so no block is ever handed out over one."""
    held = [n for t in state["tasks"] for n in t.get("decision_ids") or []]
    return held + [int(r["number"]) for r in state.get("plan_reservations") or []]


def reserve_decisions(state: State, task_id: str, taken: set[int]) -> State:
    """Give the task a block of DECISION_BLOCK D-numbers and advance `next_decision` (D-530).

    `taken` is every D-number on main's docs/decisions.md. A task that already holds a block keeps
    it (a re-claim) unless one of its numbers is on main by now. A new block starts above main's
    highest entry, above every block already handed out and at `next_decision` or later, so the
    counter starts lazily from main's file and never hands out a number main already uses."""
    held = list(entry(state, task_id).get("decision_ids") or [])
    if held and not set(held) & taken:
        return state
    start = max([int(state.get("next_decision") or 1), max(taken, default=0) + 1, max(_reserved(state), default=0) + 1])
    out = with_task(state, task_id, decision_ids=list(range(start, start + DECISION_BLOCK)))
    out["next_decision"] = start + DECISION_BLOCK
    return out


def reserve_plan_number(state: State, taken: set[int], reason: str, session: str, now: datetime) -> tuple[State, int]:
    """Take ONE D-number from the live counter for a change made outside the runner (D-1058).

    `taken` is every D-number on main's docs/decisions.md. The number is the first at or above
    `next_decision`, above main's highest entry and above every number already reserved (a task's
    block or an earlier plan reservation), so it is free by construction. It is recorded in the
    top-level `plan_reservations` list ({number, at, reason, session}) and `next_decision` moves past
    it, in one state write, so the next claim's block starts above it (docs/governance.md section 3.6)."""
    number = max([int(state.get("next_decision") or 1), max(taken, default=0) + 1, max(_reserved(state), default=0) + 1])
    out = copy.deepcopy(state)
    note = {"number": number, "at": iso(now), "reason": reason, "session": session}
    out["plan_reservations"] = [*(out.get("plan_reservations") or []), note]
    out["next_decision"] = number + 1
    return out, number


def claim(
    state: State, task_id: str, session: str, now: datetime, lane: str = LANE_ONE, taken: set[int] | None = None
) -> State:
    """Claim a task on a lane. At most `lanes` tasks are in flight, one per lane; with one lane, one at a
    time (BUILD_BRIEF.md:209, BUILD_BRIEF.md:224).

    With `taken` (the D-numbers on main's docs/decisions.md) the same write reserves the task's
    decision numbers (reserve_decisions, D-530); without it the claim reserves none."""
    refusal = _claim_refusal(state, task_id, now, lane)
    if refusal:
        raise LeaseError(refusal)
    # The task remembers its lane, so a MERGE_PENDING task keeps that lane busy after its lease is
    # released (D-620); lane "1" is the default and is not written, so a one-lane state is unchanged.
    placed = {"lane": lane} if lane != LANE_ONE or "lane" in entry(state, task_id) else {}
    # A new attempt starts with no progress notes (D-5988); a task that never had any gets no key.
    placed |= {"progress": []} if "progress" in entry(state, task_id) else {}
    out = with_task(state, task_id, status=IN_PROGRESS, attempt_started_at=iso(now), **placed)
    out = with_lease(out, lane, _lease_for(task_id, session, now))
    out["current"] = task_id
    return out if taken is None else reserve_decisions(out, task_id, taken)


def renew(state: State, task_id: str, session: str, now: datetime, lane: str = LANE_ONE) -> State:
    """Set the lane's lease to three hours from now, only for the session that holds it."""
    lease = lease_in(state, lane)
    if not lease or lease["task"] != task_id or lease["session"] != session:
        raise LeaseError(f"{session} does not hold the lease on {task_id}")
    if parse(lease["expires"]) <= now:
        raise LeaseError("lease already expired; the task went back to the queue")
    return with_lease(state, lane, _lease_for(task_id, session, now))


PROGRESS_KEEP = 6  # progress notes kept per task, newest last (D-5988)
NOTE_CHARS = 200  # a progress note's length cap (D-5988)


def with_progress(state: State, task_id: str, note: str, now: datetime) -> State:
    """Append one already-cleaned progress note `{"at", "attempt", "note"}` to the task's `progress`, keeping
    the last PROGRESS_KEEP (D-5988: the worker's short update, sent with `--renew --note`); `attempt` is the
    one in flight (failed attempts so far, plus one). A claim starts the list empty."""
    task = entry(state, task_id)
    note_row = {"at": iso(now), "attempt": int(task.get("attempts", 0)) + 1, "note": note[:NOTE_CHARS]}
    kept = list(task.get("progress", [])) + [note_row]
    return with_task(state, task_id, progress=kept[-PROGRESS_KEEP:])


def renewal_due(state: State, now: datetime, lane: str = LANE_ONE) -> bool:
    """True once 30 minutes have passed since the lease was last set (it lasts 3 hours)."""
    lease = lease_in(state, lane)
    if not lease:
        return False
    renewed = parse(lease["expires"]) - timedelta(hours=LEASE_HOURS)
    return now - renewed >= timedelta(minutes=RENEW_MINUTES)


def _release_lane(state: State, lane: str, lease: Task) -> State:
    """Free one lane; its task, if still IN_PROGRESS, goes back to the queue with the lease kept as evidence."""
    task_id = lease["task"]
    stale = list(entry(state, task_id).get("stale_leases", [])) + [lease]
    out = state
    if status(state, task_id) == IN_PROGRESS:
        out = with_task(state, task_id, status=QUEUED, stale_leases=stale)
    return with_lease(out, lane, None)


def release_expired(state: State, now: datetime) -> State:
    """Each lane whose lease expired with no PR: back to the queue, branch kept (BUILD_BRIEF.md:271)."""
    out = state
    for lane in leases_of(state):
        lease = lease_in(state, lane)
        if lease and parse(lease["expires"]) <= now:
            out = _release_lane(out, lane, lease)
    return out


def release_dead(state: State, dead: set[str]) -> State:
    """Each lane whose lease is held by a session in `dead` (its worker's GitHub Actions run ended without
    handing in, `runner.cycle.dead_sessions`, D-3417): freed before its 3 hours are up, through the same
    `_release_lane` as an expired lease, so `attempts` stays as it is, the lease is kept in `stale_leases`
    and a task that is no longer IN_PROGRESS (MERGE_PENDING) keeps its status."""
    out = state
    for lane in leases_of(state):
        lease = lease_in(state, lane)
        if lease and lease.get("session") in dead:
            out = _release_lane(out, lane, lease)
    return out


def backoff_minutes(attempt: int) -> int:
    """RETRY_LATER backoff for vendor outages: 15 minutes doubling to a 6 hour cap."""
    return int(min(15 * 2 ** max(attempt, 0), 360))


def _ready(state: State, task_id: str, now: datetime) -> bool:
    task = entry(state, task_id)
    if task.get("status", QUEUED) not in RETRYABLE:
        return False
    after = task.get("retry_after")
    return after is None or parse(after) <= now


def _numeric_stage(stage: Any) -> float | None:
    try:
        return float(stage)
    except (TypeError, ValueError):
        return None


def previous_stage(state: State, stage: Any) -> str | None:
    """The numeric stage just before `stage` among the state's tasks, or None for the first.

    Stages are compared as numbers; "checkpoint" and "0.5" (gates only) are never a previous stage
    of a build stage, so stage 6 follows stage 5 (docs/build-readiness.md section 3).
    """
    mine = _numeric_stage(stage)
    if mine is None:
        return None
    earlier = {str(t["stage"]) for t in state["tasks"] if (n := _numeric_stage(t.get("stage"))) is not None and n < mine}
    earlier.discard("0.5")
    return max(earlier, key=float) if earlier else None


def _stage_open(state: State, task: Task, passed: set[str] | None) -> bool:
    """A task may start only once the previous stage passed scripts/stage_exit.py (D-486, governance 6)."""
    if passed is None:
        return True
    before = previous_stage(state, task.get("stage"))
    return before is None or before in passed


def _fix_main_ids(state: State) -> list[str]:
    """While main is red only FIX-MAIN is eligible, and only while it can be claimed (governance 5.1)."""
    fix = entry(state, FIX_MAIN)
    return [FIX_MAIN] if not fix or fix.get("status", QUEUED) in RETRYABLE else []


def awaits_proof(task: Task) -> bool:
    """A cleanup task that merged (or handed in nothing to merge) and is BLOCKED only for its stage's
    named proof (runner.cycle, docs/governance.md section 6)."""
    return task.get("type") == "cleanup" and task.get("status") == BLOCKED and task.get("reason") == PROOF_MISSING


def _deps_met(task: Task, done: set[str], early: dict[str, str]) -> bool:
    """Every dependency DONE or SKIPPED, or a proof-waiting cleanup task of this task's own stage (D-551)."""
    stage = str(task.get("stage"))
    return all(dep in done or early.get(dep) == stage for dep in task.get("deps", []))


def eligible(
    state: State, now: datetime, passed: set[str] | None = None, proof_stages: frozenset[str] = frozenset()
) -> list[str]:
    """IDs claimable now, in state order; a BLOCKED task holds only its dependents.

    While `build_hold` is set (Gate P) the T### build tasks wait; kit tasks do not. With `passed`
    (the stages whose exit test passed) a task of stage N waits for stage N-1's exit test, not for
    every task of stage N-1 through a dependency chain (D-486). In a stage of `proof_stages` (those
    whose proof the runner records itself from the whole stage's results, runner/proof.py) a cleanup
    task waiting only for that proof does not hold the later tasks of its own stage, whose work the
    proof needs; tasks of later stages still wait for the stage exit test (D-551).
    """
    if state.get("main_red"):
        return _fix_main_ids(state)
    done = {t["id"] for t in state["tasks"] if t.get("status") in SATISFIED}
    early = {t["id"]: str(t.get("stage")) for t in state["tasks"] if awaits_proof(t) and str(t.get("stage")) in proof_stages}
    held = bool(state.get("build_hold"))
    return [
        t["id"]
        for t in state["tasks"]
        if t.get("type") != "gate"
        and t["id"] != FIX_MAIN
        and not (held and BUILD_TASK.match(t["id"]))
        and _deps_met(t, done, early)
        and _stage_open(state, t, passed)
        and _ready(state, t["id"], now)
    ]


def next_gate(state: State, skip: tuple[str, ...] = ()) -> Task | None:
    """A gate with all its dependencies satisfied that has not been opened yet."""
    done = {t["id"] for t in state["tasks"] if t.get("status") in SATISFIED}
    for task in state["tasks"]:
        if task.get("type") == "gate" and task["id"] not in skip and task.get("status") == QUEUED:
            if set(task.get("deps", [])) <= done:
                found: Task = task
                return found
    return None


def open_deviations(state: State, now: datetime) -> list[Task]:
    """Entries of the open-deviations register (id, rule, decision, expiry, owner) not yet expired."""
    out: list[Task] = []
    for dev in state.get("deviations", []):
        expiry = dev.get("expiry")
        if not expiry or parse(str(expiry)) > now:
            out.append(dev)
    return out


SMOKE_REUSE_MAX_AGE = timedelta(hours=6)  # how long one green smoke on a head may stand for later start routines (D-2560)


PLAN_HALF_MARK = "plan half of "  # in a run's `why`: the run is `smoke.sh --plan-half` standing on that base (D-5682)
PLAN_HALF_BASE = re.compile(r"plan half of ([0-9a-f]{40})(?![0-9a-f])")
# The paths a plan-only commit may touch (D-5682): full-match patterns; nothing read by a Rust, TypeScript or build
# rule apart from kit/tasks.json, which the plan half's two Rust tests read at run time.
PLAN_HALF_PATHS = tuple(re.compile(p) for p in (
    r"kit/tasks\.json", r"kit/plan\.lock", r"kit/prompts/T[0-9]+\.md", r"kit/prompts/TEMPLATE\.md",
    r"docs/decisions\.md", r"docs/for-casey-review\.md", r"docs/test-design\.md",
    r"docs/spec/[^/]+\.md", r"docs/handoff/[^/]+\.md",
))


def plan_only(paths: list[str] | None) -> bool:
    """Whether a commit's first-parent diff `paths` is non-empty and every path matches PLAN_HALF_PATHS (D-5682)."""
    return bool(paths) and all(any(p.fullmatch(path) for p in PLAN_HALF_PATHS) for path in paths or [])


def _plan_half_mark(run: Task) -> bool:
    """Whether `run` is a plan-half run (its `why` names PLAN_HALF_MARK, D-5682)."""
    return PLAN_HALF_MARK in str(run.get("why") or "")


def _plan_half_green(state: State, run: Task) -> Task | None:
    """The base's last real green run a plan-half `run` stands on (D-5682), or None: the marker's base must be 40 hex,
    a real green of it still recorded in `smoke_runs` and nothing doubting it (`_clean_commit`)."""
    found = PLAN_HALF_BASE.search(str(run.get("why") or ""))
    if found is None or not _clean_commit(state, found.group(1)):
        return None
    real = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict) and r.get("sha") == found.group(1) and _real_green(r)]
    return real[-1] if real else None


def _clean_since_done(state: State, chain: Callable[[], list[str] | None] | None) -> bool:
    """Whether every first-parent commit from the head (`chain()[0]`) back to the last DONE merge, both included,
    passes `_clean_commit` (D-5876); False when the chain cannot be read or holds no DONE merge."""
    try:
        commits = chain() if chain is not None else None
    except Exception:  # noqa: BLE001  # reason: an unreadable chain only means no reuse (D-5876)
        return False
    merged = done_merges(state)
    for sha in commits or []:
        if not _clean_commit(state, sha):
            return False
        if sha in merged:
            return True
    return False


def _plan_half_reuse(state: State, runs: list[Task], chain: Callable[[], list[str] | None] | None) -> Task | None:
    """The last run on a head as `reusable_smoke` may reuse it with plan-half runs in mind (D-5682, D-5793, D-5876),
    or None: a plan-half run comes back as a copy whose `reused` is its base's real green `at`; a reuse record on a
    head with a plan-half run is one unless its `reused` is an unmarked real green's `at` there (then the base's
    real green must still stand); a reuse record whose `reused` matches no run left there needs `_clean_since_done`."""
    last = runs[-1]
    marked = [r for r in runs if _plan_half_mark(r)]
    if _plan_half_mark(last):
        base = _plan_half_green(state, last)
        return dict(last, reused=base["at"]) if base is not None and base.get("at") else None
    if not last.get("reused"):
        return last
    if marked and not any(_real_green(r) and not _plan_half_mark(r) and r.get("at") == last["reused"] for r in runs):
        return last if _plan_half_green(state, marked[-1]) is not None else None
    if not any(r.get("at") == last["reused"] for r in runs):
        return last if _clean_since_done(state, chain) else None
    return last


def reusable_smoke(state: State, head: str, now: datetime,
                   chain: Callable[[], list[str] | None] | None = None) -> Task | None:
    """The recorded green smoke run that a start routine on main's `head` may reuse instead of running the smoke
    again (D-2560), or None. Only when `main` is not red, `head` was never the SHA of a red `main` (`main_red_history`),
    the LAST run recorded for `head` in `smoke_runs` is green and finished (a later red or timed-out run on the same
    head ends the reuse), no finished run on `head` was ever red and no D-498 strike names it (`smoke_env_problems`:
    a head with any red of its own is always smoked afresh), and the green run it stands on (`reused`, else its own `at`) is at most
    SMOKE_REUSE_MAX_AGE old: the same commit gives the same verdict, but the job's image and services drift. The
    caller adds what this state cannot tell (the nightly and `main`'s own checks on the head, `cycle._start_smoke`);
    clearing a red `main` never reuses (docs/governance.md 5.3). A last run that is itself an ancestry reuse (it names
    a `base`, D-3058) is not reused here: `ancestry_smoke` judges the commits between again. D-5682: a plan-half run,
    or a reuse that stands on one, ages from its base's real green and needs that green still recorded
    (`_plan_half_reuse`); `chain`, when given, reads `main`'s first-parent commits from `head` for a reuse record
    whose own green has left `smoke_runs` (none given: no such reuse)."""
    if not head or state.get("main_red"):
        return None
    if any(isinstance(r, dict) and r.get("sha") == head for r in state.get("main_red_history") or []):
        return None
    if any(isinstance(n, dict) and n.get("sha") == head for n in state.get("smoke_env_problems") or []):
        return None
    runs = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict) and r.get("sha") == head]
    if not runs or runs[-1].get("ok") is not True or runs[-1].get("timed_out") or runs[-1].get("base"):
        return None
    if any(r.get("ok") is not True and not r.get("timed_out") for r in runs):
        return None
    last = _plan_half_reuse(state, runs, chain)
    if last is None:
        return None
    try:
        since = parse(str(last.get("reused") or last.get("at") or ""))
    except ValueError:
        return None
    return last if timedelta(0) <= now - since <= SMOKE_REUSE_MAX_AGE else None


def done_merges(state: State) -> set[str]:
    """The squash SHAs on `main` the runner recorded for DONE tasks (`merged_sha`, written when `verify.check_done`
    found Ci, Twin and Ally green on a head whose tree equals the squash commit): never FIX-MAIN's revert and never an
    empty hand-in's (its `merged_sha` is another task's merge, D-551). What an ancestry reuse may step over (D-3058)."""
    return {
        str(t["merged_sha"]) for t in state.get("tasks", [])
        if t.get("status") == DONE and t.get("merged_sha") and t.get("id") != FIX_MAIN and not t.get("empty_handin")
    }


def _real_green(run: Task) -> bool:
    """A finished green full run the runner smoked itself: not a reuse of any kind (`reused`, `base`), not timed out,
    not a plan half (D-5682)."""
    return (run.get("ok") is True and not run.get("timed_out") and not run.get("reused") and not run.get("base")
            and not _plan_half_mark(run))


def _clean_commit(state: State, sha: str) -> bool:
    """Nothing in the state doubts `sha` (D-3058): it was never a red `main`'s SHA, no D-498 strike names it and no
    run recorded on it is red or timed out."""
    if any(isinstance(r, dict) and r.get("sha") == sha for r in state.get("main_red_history") or []):
        return False
    if any(isinstance(n, dict) and n.get("sha") == sha for n in state.get("smoke_env_problems") or []):
        return False
    runs = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict) and r.get("sha") == sha]
    return all(r.get("ok") is True and not r.get("timed_out") for r in runs)


def ancestry_smoke(state: State, chain: list[str], merged: set[str], now: datetime, limit: int,
                   proven: Callable[[str], bool] | None = None) -> tuple[str, Task] | None:
    """The base of an ancestry reuse (D-3058): (the ancestor's SHA, its real green run), or None. `chain` is `main`'s
    first-parent history from its head (`chain[0]`), `merged` the DONE tasks' squash SHAs (`done_merges`), `limit`
    kit/runner.json "smoke_ancestry_reuse" (0 turns it off). The base is the nearest ancestor at most `limit` commits
    back with a real green run (`_real_green`: never itself a reuse); it must pass `reusable_smoke` and its real run be
    at most SMOKE_REUSE_MAX_AGE old. Every commit after it, the head included, must have nothing doubting it
    (`_clean_commit`), no real run of its own (a head with one is `reusable_smoke`'s alone) and be either a DONE
    task's squash commit or, D-3156, a commit `proven` says has an identical tree with `Ci`, `Twin` and `Ally` all
    green (the env's `green_twin_tree`, asked only after the cheaper tests; None: only DONE merges count, as before).
    Never while `main` is red. The caller adds the nightly and `main`'s checks on those commits (`cycle._start_smoke`);
    an exception from `proven` reaches the caller, which runs the smoke."""
    distance = _ancestry_walk(state, chain, merged, limit, proven)
    if distance is None:
        return None
    sha = chain[distance]
    real = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict) and r.get("sha") == sha and _real_green(r)]
    return _ancestry_base(state, sha, real[-1], now)


def ancestry_pending(state: State, chain: list[str], sha: str, merged: set[str], limit: int,
                     proven: Callable[[str], bool] | None = None) -> bool:
    """Whether `sha`, the commit this job's own smoke still runs or ran on, would be `ancestry_smoke`'s base for
    `chain[0]` the moment a fresh real green is recorded on it (D-4180): `main` not red, `limit` >= 1, `sha` is
    `chain[d]` for some 1 <= d <= `limit`, nothing doubts `sha` (`_clean_commit`) and every commit `chain[0:d]`, the
    head included, passes the very per-commit tests `ancestry_smoke` applies (`_ancestry_walk`: no real run of its
    own, `_clean_commit`, a DONE task's squash merge or `proven`). The caller (`cycle._start_smoke`) adds the
    nightly and `main`'s checks on `chain[0:d+1]`; an exception from `proven` reaches it."""
    if not sha or not _clean_commit(state, sha):
        return False
    return _ancestry_walk(state, chain, merged, limit, proven, sha) is not None


def _ancestry_walk(state: State, chain: list[str], merged: set[str], limit: int,
                   proven: Callable[[str], bool] | None, target: str = "") -> int | None:
    """The per-commit loop of an ancestry reuse (D-3058, D-3156, D-4180): the distance of the first commit 1 to
    `limit` back that is `target` (when given) or has a real green run (when not), provided every commit before
    it, the head included, has no real green run, passes `_clean_commit` and is in `merged` or `proven` says
    exactly True (asked last); else None. Never while `main` is red or with `limit` below 1."""
    if limit < 1 or not chain or state.get("main_red"):
        return None
    runs = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict)]
    for distance, sha in enumerate(chain[: limit + 1]):
        real = any(r.get("sha") == sha and _real_green(r) for r in runs)
        if distance and (sha == target if target else real):
            return distance
        if real or distance >= limit or not _clean_commit(state, sha):
            return None
        if sha not in merged and not (proven is not None and proven(sha) is True):
            return None
    return None


def _ancestry_base(state: State, sha: str, real: Task, now: datetime) -> tuple[str, Task] | None:
    """(sha, real) when `sha` passes `reusable_smoke` and its real green run is at most SMOKE_REUSE_MAX_AGE old."""
    if reusable_smoke(state, sha, now) is None:
        return None
    try:
        since = parse(str(real.get("at") or ""))
    except ValueError:
        return None
    return (sha, real) if timedelta(0) <= now - since <= SMOKE_REUSE_MAX_AGE else None


def plan_half_base(state: State, chain: list[str], merged: set[str], now: datetime, limit: int,
                   proven: Callable[[str], bool] | None, paths: Callable[[str], list[str] | None]
                   ) -> tuple[str, Task, list[str]] | None:
    """The base of a plan-half smoke (D-5682): (the ancestor's SHA, its real green run, the plan-only commits'
    paths), or None. `_ancestry_walk`'s walk over `chain` (`main`'s first parents from its head), except that each
    commit after the base, the head included, may also qualify by being plan-only (`plan_only` of `paths(sha)`, the
    env's first-parent diff reader, asked last) and at least one must; the base is a real full green
    (`_real_green`, so never a plan-half run) that passes `_ancestry_base`. Never while `main` is red or with `limit`
    below 1. The caller adds the nightly and `main`'s checks; an exception from `proven` or `paths` reaches it."""
    if limit < 1 or not chain or state.get("main_red"):
        return None
    runs = [r for r in state.get("smoke_runs") or [] if isinstance(r, dict)]
    found: list[str] = []
    plan = False
    for distance, sha in enumerate(chain[: limit + 1]):
        real = [r for r in runs if r.get("sha") == sha and _real_green(r)]
        if distance and real:
            based = _ancestry_base(state, sha, real[-1], now) if plan else None
            return (based[0], based[1], found) if based is not None else None
        if real or distance >= limit or not _clean_commit(state, sha):
            return None
        if sha in merged or (proven is not None and proven(sha) is True):
            continue
        changed = paths(sha)
        if not plan_only(changed):
            return None
        plan = True
        found.extend(p for p in changed or [] if p not in found)
    return None
