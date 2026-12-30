"""Validate owned paths and plan health at claim and completion."""

from __future__ import annotations

import json
from collections.abc import Callable
from datetime import datetime
from typing import Any
from runner import outbox, state as st
from runner.state import State

from runner.cycle_types import Env, Config
from runner.cycle_attempts import _without


PLAN_GAP_PROBLEMS_KEPT = 10  # problems stored per task; the rest are counted, not listed


def plan_health_pass(cfg: Config, state: State, ids: list[str], now: datetime) -> tuple[list[str], State]:
    """Run the plan-health check (scripts/plan_health.py) on the candidates in order, before any claim
    (A+ plan item 3, D-1350). A task with problems stays QUEUED with its `attempts` untouched and gets a
    `plan_gap` mark ({at, problems}) that STATUS.md lists, and drops out of the list, so the claim goes
    to the next sound candidate. Every candidate is checked, since the pacer may pass over the first sound
    one; a sound task's stale mark is cleared, so a plan fixed on main frees the task by itself. A mark is
    judged only while its task is a candidate: one that stops being eligible (a dependency reopened, a
    stage held) keeps its last mark, which STATUS.md still lists, until its next turn as a candidate;
    that is kept on purpose, since the plan problem it names usually still stands. FIX-MAIN is never
    checked: it is not in the plan."""
    if cfg.plan_health is None:
        return ids, state
    sound: list[str] = []
    for tid in ids:
        problems = [] if tid == st.FIX_MAIN else _health(cfg.plan_health, state, tid)
        state = state if problems is None else _mark_plan_gap(state, tid, problems, now)
        sound += [] if problems else [tid]
    return sound, state


def _plan_keep(cfg: Config, state: State) -> Callable[[str], bool]:
    """Refill's read-only plan-health verdict (D-3812), asked only for the ids that reach it, each checked at
    most once: False only for a task whose entry already carries a `plan_gap` mark (a claim refused it) and
    which the check still refuses. True with no check set, for FIX-MAIN (never checked), for an unmarked task
    (refill's checkout may predate main, so only a claim's own refusal counts), and when the check itself
    fails (None: fail open, as the claim does, D-1350)."""
    check, seen = cfg.plan_health, dict[str, bool]()
    if check is None:
        return lambda _tid: True

    def keep(tid: str) -> bool:
        if tid not in seen:
            marked = tid != st.FIX_MAIN and "plan_gap" in st.entry(state, tid)
            seen[tid] = not (marked and _health(check, state, tid))
        return seen[tid]

    return keep


def _health(check: Callable[[State, str], list[str]], state: State, tid: str) -> list[str] | None:
    """The check's problems, or None when the check itself fails: the task may be claimed as before D-1350
    and its entry, any mark included, is left as it is (an error is no evidence the plan was fixed)."""
    try:
        return list(check(state, tid))
    except Exception as exc:  # noqa: BLE001  # reason: a broken plan-health check must never stop the build (D-1350)
        print(f"runner: plan-health check failed for {tid}: {str(exc)[:200]}")
        return None


def _mark_plan_gap(state: State, tid: str, problems: list[str], now: datetime) -> State:
    """Set, refresh or clear one task's `plan_gap` mark; an unchanged list writes nothing (no churn), and a
    changed one keeps the first `at`, so STATUS.md's "since" is when the hold began."""
    entry = st.entry(state, tid)
    if not problems:
        return _without(state, tid, "plan_gap") if "plan_gap" in entry else state
    kept = problems[:PLAN_GAP_PROBLEMS_KEPT]
    if len(problems) > len(kept):
        kept.append(f"and {len(problems) - len(kept)} more (python3 scripts/plan_health.py {tid})")
    held = entry.get("plan_gap") or {}
    if held.get("problems") == kept:
        return state
    return st.with_task(state, tid, plan_gap={"at": held.get("at") or st.iso(now), "problems": kept})


# ---- owned files and routes at a task's close (T285, D-1869)

OWNED_GAP_TITLE = "{tid}: owned file missing at close"
ROUTES_HEADING = "## 13. Routes"  # docs/architecture.md section 13, T284's route table (D-1868)


def owned_problems(env: Env, tid: str, sha: str, plan_sha: str) -> list[str] | None:
    """What of `tid`'s plan is missing at commit `sha`: each path it owns in `kit/tasks.json` at `plan_sha`
    (a path ending in `/` must be a non-empty folder) and each route row in docs/architecture.md section 13
    whose Wired cell still names it. None when git cannot say or the Env cannot read commits (D-1869)."""
    show, ls = getattr(env, "text_at", None), getattr(env, "files_at", None)
    if show is None or ls is None or not sha or not plan_sha:
        return None
    try:
        plan = show(plan_sha, "kit/tasks.json")
        if plan is None:
            return None
        owns = _owns(plan, tid)
        missing = [p for p in owns if not _present(p, list(ls(sha, p)))]
        rows = _unwired_routes(show(sha, "docs/architecture.md") or "", tid)
    except Exception as exc:  # noqa: BLE001  # reason: a failed git read is no evidence either way (D-1350, D-1869)
        print(f"runner: owned-files check failed for {tid}: {str(exc)[:200]}")
        return None
    return [f"{tid}: {p} missing on main" for p in missing] + [
        f"{tid}: route {r} still reads Wired {tid} in docs/architecture.md section 13" for r in rows]


def _owns(plan_text: str, tid: str) -> list[str]:
    """The `owns` list of `tid` in a kit/tasks.json text ([] when the task is not in it), without the files
    it lists under `deletes`: its goal removes them from main, so their absence is no gap (D-2922); nor the folder of an owned
    `.rs` file, which only gives a file at its ceiling room to grow (D-7627)."""
    tasks = json.loads(plan_text).get("tasks", [])
    found = next((t for t in tasks if t.get("id") == tid), {})
    gone = set(found.get("deletes") or []) | {f"{str(p)[:-3]}/" for p in found.get("owns") or [] if str(p).endswith(".rs")}
    return [str(p) for p in found.get("owns") or [] if p not in gone]


def _present(path: str, files: list[str]) -> bool:
    """A folder path (ending in `/`) has a file under it; a file path is itself a file."""
    return bool(files) if path.endswith("/") else path in files


def _unwired_routes(arch: str, tid: str) -> list[str]:
    """`METHOD path` of every section-13 row whose Wired cell is `tid`."""
    section = arch.split(ROUTES_HEADING, 1)[1].split("\n## ", 1)[0] if ROUTES_HEADING in arch else ""
    rows = [[c.strip() for c in line.strip().strip("|").split("|")] for line in section.splitlines() if line.startswith("|")]
    return [f"{r[0]} {r[1]}" for r in rows if len(r) == 4 and r[3] == tid]


def mark_owned_gap(state: State, env: Env, cfg: Config, tid: str, now: datetime) -> State:
    """At a close that made the task DONE (not an empty hand-in, not FIX-MAIN), check its plan at the merge.
    A miss never un-merges and never holds the lane: the task stays DONE with an `owned_gap` mark ({at,
    problems}) and one outbox item, so the overseer hears of it in the same cycle (D-1869)."""
    entry = st.entry(state, tid)
    if entry.get("status") != st.DONE or entry.get("empty_handin") or tid == st.FIX_MAIN:
        return state
    merge = str(entry.get("merged_sha") or "")
    problems = owned_problems(env, tid, merge, merge)
    if not problems:
        return state
    kept = _kept(problems)
    body = ("The task merged and is DONE, but its plan is not all on main:\n\n" + "\n".join(f"- {p}" for p in kept) +
            "\n\nA later task or a plan change must add or move these; the mark clears by itself once main has them (D-1869).")
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-owned-gap", OWNED_GAP_TITLE.format(tid=tid), "blocked", body)
    return st.with_task(state, tid, owned_gap={"at": st.iso(now), "problems": kept})


def _kept(problems: list[str]) -> list[str]:
    """At most PLAN_GAP_PROBLEMS_KEPT problems, then one line counting the rest."""
    kept = problems[:PLAN_GAP_PROBLEMS_KEPT]
    return kept + ([f"and {len(problems) - len(kept)} more"] if len(problems) > len(kept) else [])


def recheck_owned_gaps(state: State, env: Env) -> State:
    """Each cycle, judge every DONE task's `owned_gap` mark against main's head and main's kit/tasks.json:
    it clears once nothing is missing (the file arrived, a plan change moved it, the row reads `yes` or names
    another task) and narrows to what is still missing; a git error leaves it as it is (D-1350, D-1869).
    No mark, no git read."""
    marked = [t["id"] for t in state["tasks"] if t.get("owned_gap") and t.get("status") == st.DONE]
    head = env.main_head() if marked else ""
    for tid in marked:
        problems = owned_problems(env, tid, head, head)
        held = st.entry(state, tid)["owned_gap"]
        if problems == []:
            state = _without(state, tid, "owned_gap")
        elif problems is not None and _kept(problems) != held.get("problems"):
            state = st.with_task(state, tid, owned_gap={"at": held.get("at"), "problems": _kept(problems)})
    return state


def _task_def(cfg: Config, state: State, tid: str) -> dict[str, Any]:
    graph_def = next((t for t in cfg.graph if t["id"] == tid), {})
    return {**st.entry(state, tid), **graph_def}
