"""Checks the runner makes itself, never on a subagent's word (BUILD_BRIEF.md:247-248, 261-263)."""

from __future__ import annotations

import hashlib
import json
import re
from collections.abc import Iterable
from typing import Any

REQUIRED_CHECKS = ("Ci", "Twin", "Ally")
NEVER_TOUCH = ("kit/state.json", "kit/nightly.json", "STATUS.md", "PROGRESS.md", "outbox/", "inbox/")


def _matches(path: str, pattern: str) -> bool:
    if pattern.endswith("/"):
        return path.startswith(pattern)
    return path == pattern


def _under(path: str, patterns: Iterable[str]) -> bool:
    return any(_matches(path, p) for p in patterns)


# D-3474: a crate's NOTES.md (one entry per line, union-merged through .gitattributes) is shared exactly when
# its CLAUDE.md is, so every task may add its lines there without a new kit/tasks.json shared path.
CRATE_NOTES = re.compile(r"^(app/[^/]+/)NOTES\.md$")


def _shared_notes(path: str, shared: tuple[str, ...]) -> bool:
    match = CRATE_NOTES.match(path)
    return bool(match) and _under(f"{match.group(1)}CLAUDE.md", shared)


def check_paths(
    changed: Iterable[str],
    task: dict[str, Any],
    protected: Iterable[str],
    shared: Iterable[str],
) -> list[str]:
    """Violations in a diff: not owned, or protected without a harness task."""
    protected = tuple(protected)
    shared = tuple(shared)
    owns = tuple(task.get("owns", []))
    problems: list[str] = []
    for path in sorted(set(changed)):
        if path.startswith("/") or ".." in path.split("/"):
            problems.append(f"{path}: not a repository-relative path")
        elif _under(path, NEVER_TOUCH):
            problems.append(f"{path}: runner state is written only by the runner")
        elif _under(path, protected) and task.get("type") != "harness":
            problems.append(f"{path}: protected path, harness tasks only")
        elif not _under(path, owns) and not _under(path, shared) and not _shared_notes(path, shared):
            problems.append(f"{path}: not owned by {task.get('id')}")
    return problems


def transcript_records(lines: Iterable[str]) -> Iterable[dict[str, Any]]:
    """Yield only decoded objects. Unreadable lines contribute no evidence or usage."""
    for line in lines:
        try:
            record = json.loads(line)
        except (ValueError, RecursionError):
            continue
        if isinstance(record, dict):
            yield record


def models_in_transcript(lines: Iterable[str]) -> list[str]:
    """Model IDs the session records itself wrote (one JSON object per line).

    The model is read from `message.model` of assistant records, the field the
    session transcript carries. Synthetic entries (no model call) are ignored.
    """
    found: list[str] = []
    for record in transcript_records(lines):
        message = record.get("message")
        model = message.get("model") if isinstance(message, dict) else None
        if isinstance(model, str) and not model.startswith("<"):
            found.append(model)
    return found


def check_model(evidence: Iterable[str], expected: str, known: Iterable[str]) -> list[str]:
    """Every model seen in the evidence must be the full ID the task names."""
    seen = sorted(set(evidence))
    if expected not in set(known):
        return [f"{expected}: not a full model ID from kit/tasks.json models"]
    if not seen:
        return ["no model evidence found; a run without evidence fails"]
    return [f"model {m} ran, task names {expected}" for m in seen if m != expected]


def check_done(pr: dict[str, Any], head_tree: str, merge_tree: str) -> list[str]:
    """Why a task cannot yet be marked DONE; empty means it can.

    pr: {"merged": bool, "head_sha": str, "checks": [{"name", "sha", "conclusion"}]}
    """
    problems: list[str] = []
    if not pr.get("merged"):
        problems.append("PR is not merged")
    head = pr.get("head_sha", "")
    for name in REQUIRED_CHECKS:
        runs = [c for c in pr.get("checks", []) if c.get("name") == name and c.get("sha") == head]
        if not runs:
            problems.append(f"{name}: no run on head {head[:7] or 'unknown'}")
        elif not all(r.get("conclusion") == "success" for r in runs):
            problems.append(f"{name}: not green on head {head[:7]}")
    if not head_tree or head_tree != merge_tree:
        problems.append("squash commit tree differs from the tested head tree")
    return problems


def checks_state(pr: dict[str, Any]) -> str:
    """'green', 'failed' or 'pending' for the three required checks on the head SHA."""
    head = pr.get("head_sha", "")
    states = []
    for name in REQUIRED_CHECKS:
        runs = [c for c in pr.get("checks", []) if c.get("name") == name and c.get("sha") == head]
        if not runs:
            states.append("pending")
        elif any(r.get("conclusion") in ("failure", "cancelled", "timed_out") for r in runs):
            states.append("failed")
        elif all(r.get("conclusion") == "success" for r in runs):
            states.append("green")
        else:
            states.append("pending")
    for wanted in ("failed", "pending"):
        if wanted in states:
            return wanted
    return "green"


USAGE_FIELDS = ("input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens")


def usage_in_transcript(lines: Iterable[str]) -> dict[str, int]:
    """Token totals from `message.usage` of a session transcript, for usage.by_task (BUILD_BRIEF.md:510).

    Each reply counts once (D-3475): Claude Code writes one line per content block of a reply, each
    repeating its `message.id` and `usage`, so the last such line of each string id gives that reply's
    usage, and a line without a string id counts once on its own. Bad JSON, non-object and usage-less
    lines count nothing. Only nonnegative integer counts are included, excluding booleans."""
    replies: dict[str, dict[str, Any]] = {}
    anonymous: list[dict[str, Any]] = []
    for record in transcript_records(lines):
        message = record.get("message")
        usage = message.get("usage") if isinstance(message, dict) else None
        if not isinstance(usage, dict):
            continue
        if isinstance(message.get("id"), str):
            replies[message["id"]] = usage
        else:
            anonymous.append(usage)
    totals = dict.fromkeys(USAGE_FIELDS, 0)
    for usage in [*replies.values(), *anonymous]:
        for key in USAGE_FIELDS:
            value = usage.get(key)
            totals[key] += value if type(value) is int and value >= 0 else 0
    return totals


def turns_in_transcript(lines: Iterable[str]) -> int:
    """Model calls in a session transcript, for usage.by_task's `*_turns` (D-3305).

    Each call re-reads the whole context, so cache reads grow with turns times context size. Claude
    Code writes one line per content block of a reply, each repeating the reply's `message.id` and
    `usage`, so a call is a distinct `message.id` among the lines with `usage`; a line without an id
    counts once on its own."""
    seen: set[str] = set()
    anonymous = 0
    for record in transcript_records(lines):
        message = record.get("message")
        if not isinstance(message, dict) or not isinstance(message.get("usage"), dict):
            continue
        if isinstance(message.get("id"), str):
            seen.add(message["id"])
        else:
            anonymous += 1
    return len(seen) + anonymous


TASK_BRANCH = re.compile(r"^claude/task/(FIX-MAIN|[A-Za-z]+\d+[A-Za-z]?)(?:-[A-Za-z0-9._-]*)?$")
LIVE_STATUSES = ("IN_PROGRESS", "MERGE_PENDING")


def task_id_from_branch(branch: str) -> str:
    """`claude/task/T012-quote-page` -> `T012`; '' for a branch that is not a task branch."""
    found = TASK_BRANCH.match(branch)
    return found.group(1) if found else ""


LEASE_KEYS = ("task", "session", "expires")


def lane_lease(lease: dict[str, Any] | None, lane: str) -> dict[str, Any] | None:
    """The lease that decides for a lane, from either format auto-pr may pass (D-515).

    `lease` is a single lease (the old `lease` of lease.json, which is lane "1") or the `leases`
    map {lane: lease | None}. A single lease is taken as it is, whatever the lane, so a caller that
    still passes the old shape decides exactly as before D-515.
    """
    if not lease:
        return None
    if any(key in lease for key in LEASE_KEYS):
        return lease
    found = lease.get(lane)
    return found if isinstance(found, dict) else None


def auto_merge_reason(state: dict[str, Any], branch: str, head_sha: str, lease: dict[str, Any] | None = None) -> str:
    """Why auto-pr must not enable auto-merge on this push; '' when it may (D-486, D-479).

    The runner writes `reviewed_sha` and `review_lease` (the lease it held) on the task in
    kit/state.json before it pushes a task branch. Auto-merge needs both to name this branch's
    task and this exact head, the task still in flight, and no other task holding the task's lane
    lease: the lane named in `review_lease` (lane "1" when it names none), read from `lease`, which
    is either a single lease or the lane map (lane_lease, D-515).
    """
    tid = task_id_from_branch(branch)
    if not tid:
        return f"{branch} is not a runner task branch"
    task = next((t for t in state.get("tasks", []) if t.get("id") == tid), None)
    if task is None:
        return f"{tid} is not in kit/state.json"
    if task.get("reviewed_sha") != head_sha:
        return f"no runner review record for {head_sha[:12] or 'this head'} (reviewed_sha {str(task.get('reviewed_sha'))[:12]})"
    review_lease = task.get("review_lease") or {}
    if review_lease.get("task") != tid:
        return f"the review record for {tid} was not written under its lease"
    if task.get("status") not in LIVE_STATUSES:
        return f"{tid} is {task.get('status')}, not in flight"
    held = lane_lease(lease, str(review_lease.get("lane") or "1"))
    if held and held.get("task") not in (None, tid):
        return f"the lease is held by {held.get('task')}"
    return ""


def auto_merge_allowed(state: dict[str, Any], branch: str, head_sha: str, lease: dict[str, Any] | None = None) -> bool:
    """True only when auto_merge_reason finds nothing (the auto-pr workflow's decision)."""
    return auto_merge_reason(state, branch, head_sha, lease) == ""


def plan_fingerprint(tasks_text: str | None, prompt_text: str | None, task_id: str) -> str | None:
    """The sha256 of one task's plan at one commit: its `kit/tasks.json` entry (canonical JSON) and its
    prompt file's text (D-677). `--requeue --plan-fix` compares the fingerprint on main at the start
    of the task's last attempt with today's, so a capped task gets its extra attempt only when its plan
    really changed. None when `kit/tasks.json` is missing or is not a task graph at that commit."""
    tasks = _graph_tasks(tasks_text)
    if tasks is None:
        return None
    entry = next((t for t in tasks if isinstance(t, dict) and t.get("id") == task_id), None)
    plan = json.dumps({"entry": entry, "prompt": prompt_text}, sort_keys=True, ensure_ascii=False)
    return hashlib.sha256(plan.encode("utf-8")).hexdigest()


def task_decisions(tasks_text: str | None, task_id: str) -> list[str]:
    """The `decisions` list of one task's `kit/tasks.json` entry at one commit (D-677): a plan fix must
    add its own decision there. Empty when the file, the task or the list is missing."""
    entry = next((t for t in _graph_tasks(tasks_text) or [] if isinstance(t, dict) and t.get("id") == task_id), {})
    found = entry.get("decisions")
    return [str(d) for d in found] if isinstance(found, list) else []


def _graph_tasks(tasks_text: str | None) -> list[Any] | None:
    """The task list of a `kit/tasks.json` text, or None when it is missing or not a task graph."""
    if tasks_text is None:
        return None
    try:
        tasks = json.loads(tasks_text).get("tasks")
    except (ValueError, AttributeError, RecursionError):
        return None
    return tasks if isinstance(tasks, list) else None
