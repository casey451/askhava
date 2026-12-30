"""Compare queued task goals with their base revisions before enforcing the length cap."""

from __future__ import annotations

import json
import subprocess
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


TASKS_FILE = Path("kit/tasks.json")
GOAL_CAP_CHARS = 5500  # the 90th percentile of the QUEUED goals on main 1063164 (D-6020)
STATE_REF = "origin/claude/kit-state"  # as scripts/plan_health.py STATE_REF, read only
BASE_REF = "origin/main"
QUEUED = "QUEUED"


@dataclass
class GoalCap:
    """What the goal cap judges against (D-6055): task statuses and base goals, None when unreadable."""

    statuses: dict[str, str] | None
    base_goals: dict[str, str] | None

    def queued(self, task_id: str) -> bool:
        """QUEUED in the state; a task the state does not list yet (a new plan task) counts as QUEUED."""
        return (self.statuses or {}).get(task_id, QUEUED) == QUEUED


def git_json(root: Path, ref: str, path: str) -> Any:
    """A JSON file at `ref`, read only with `git show`; None when it cannot be read."""
    try:
        out = subprocess.run(["git", "-C", str(root), "show", f"{ref}:{path}"],
                             check=True, capture_output=True, text=True).stdout
        return json.loads(out)
    except (OSError, subprocess.CalledProcessError, ValueError):
        return None


def merge_base(root: Path) -> str | None:
    """The merge base of HEAD and BASE_REF (D-6056): only this branch's own goal edits count; None when unknown."""
    try:
        return subprocess.run(["git", "-C", str(root), "merge-base", "HEAD", BASE_REF],
                              check=True, capture_output=True, text=True).stdout.strip() or None
    except (OSError, subprocess.CalledProcessError):
        return None


def task_field(plan: dict[str, Any], field: str, default: str | None) -> dict[str, str]:
    """Each listed task's id mapped to `field`; an entry without an id is skipped, never a KeyError."""
    tasks = plan.get("tasks")
    entries = [t for t in tasks if isinstance(t, dict) and "id" in t] if isinstance(tasks, list) else []
    return {str(t["id"]): str(t.get(field, default)) for t in entries}


def load_goal_cap(root: Path, base: str | None, state_path: Path | None) -> GoalCap:
    """Read the state (claude/kit-state or --state) and the base plan (default: merge base, D-6056)."""
    base = base or merge_base(root)
    if state_path is None:
        state = git_json(root, STATE_REF, "kit/state.json")
    else:
        try:
            state = json.loads(state_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            state = None
    base_plan = git_json(root, base, str(TASKS_FILE)) if base else None
    if not isinstance(state, dict) or not isinstance(base_plan, dict):
        return GoalCap(None, None)
    return GoalCap(task_field(state, "status", None), task_field(base_plan, "goal", ""))


def goal_cap_problems(tasks: list[dict[str, Any]], cap: GoalCap) -> list[str]:
    """Problems for grown over-cap QUEUED goals; WARN lines are printed for the rest (D-6055)."""
    problems: list[str] = []
    for task in tasks:
        size = len(task["goal"])
        if size <= GOAL_CAP_CHARS:
            continue
        if cap.statuses is None or cap.base_goals is None:
            print(f"WARN {task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap (state or base unread)")
            continue
        if not cap.queued(task["id"]):
            continue
        before = len(cap.base_goals.get(task["id"], ""))
        if size > before:
            problems.append(f"{task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap and grown from"
                            f" {before}; cite earlier decisions by D-id instead of restating them")
        else:
            print(f"WARN {task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap (not grown)")
    return problems
