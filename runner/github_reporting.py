"""Read inbox answers and format run results, transcripts and status reports."""

from __future__ import annotations

import dataclasses
import glob
import json
import re
import subprocess
from collections.abc import Callable, Iterable
from datetime import datetime
from pathlib import Path
from typing import Any
from runner import chance_rerun, state as st, status, verify
from runner.chance_rerun import ANSI, CONTROL
from runner.state import State

from runner.github_commands import (
    HEARTBEAT_SECONDS, ALIASES, FAILURE_LOG_CAP, EXCERPT_LINES, EXCERPT_WIDTH, JOB_URL, RUN_URL, TOKEN_LIKE,
    _redact_gate_row,
)


def parse_inbox_file(text: str) -> tuple[str, str]:
    """(outbox id, answer text) from an inbox file written by inbox.yml (kit/outbox_format.md)."""
    if not text.startswith("---\n"):
        return "", text.strip()
    head, _, body = text[4:].partition("\n---\n")
    outbox_id = ""
    for line in head.splitlines():
        key, _, value = line.partition(":")
        if key.strip() == "outbox_id" and value.strip() not in ("", "null"):
            outbox_id = str(json.loads(value.strip())) if value.strip().startswith('"') else value.strip()
    return outbox_id, body.strip()


def log_excerpt(text: str, lines: int = EXCERPT_LINES) -> list[str]:
    """The last lines of a job log's failed step, up to and including its first `##[error]` line (D-582).

    Timestamps and colour codes are dropped. Everything between `##[group]` and `##[endgroup]` is
    left out: that is where Actions prints the step's command and its `env:` block, so no environment
    dump reaches the excerpt. Token-shaped strings are replaced as a second guard. [] when the log
    holds no error line."""
    rows = [chance_rerun.clean(row) for row in text.splitlines()]
    end = next((i for i, row in enumerate(rows) if row.startswith("##[error]")), None)
    if end is None:
        return []
    start = max((i for i in range(end) if rows[i].startswith("##[group]Run ")), default=0)
    kept: list[str] = []
    depth = 0  # a counter, not a toggle: a group opened inside a group never ends the outer one early
    for row in rows[start:end + 1]:
        if row.startswith(("##[group]", "##[endgroup]")):
            depth = depth + 1 if row.startswith("##[group]") else max(depth - 1, 0)
            continue
        if not depth and row.strip():
            kept.append(TOKEN_LIKE.sub("[redacted]", row)[:EXCERPT_WIDTH])
    return kept[-lines:]


def fit_failure_log(base: str, details: list[tuple[str, list[str]]], cap: int = FAILURE_LOG_CAP) -> str:
    """`base` (the "name: conclusion" list) and, per failed job, its header line and log excerpt, in at
    most `cap` characters (D-582). An excerpt that does not fit loses its oldest lines first, so the
    error line at its end survives longest."""
    parts = [base[:cap]]
    for header, excerpt in details:
        left = cap - len("\n".join(parts)) - 1
        if left <= 0:
            break
        rows = list(excerpt)
        while rows and len("\n".join([header, *rows])) > left:
            rows.pop(0)
        parts.append("\n".join([header, *rows])[:left])
    return "\n".join(parts)


def annotation_lines(notes: Any, lines: int = EXCERPT_LINES) -> list[str]:
    """The failure-level check-run annotations as excerpt lines, the last `lines` kept (D-1263).

    Each message line becomes one row, led by `path:start_line: ` (`path: ` without a start line) when
    the annotation names a file
    (not the bare `.github` that Actions gives its own "Process completed with exit code 1."). Rows
    are cut to EXCERPT_WIDTH and token-shaped strings replaced, as in `log_excerpt`. [] for anything
    that is not a list of annotations."""
    kept: list[str] = []
    for note in notes if isinstance(notes, list) else []:
        if not isinstance(note, dict) or note.get("annotation_level") != "failure":
            continue
        path = str(note.get("path") or "")
        line = note.get("start_line")
        where = (f"{path}:{line}: " if line is not None else f"{path}: ") if path and path != ".github" else ""
        for row in str(note.get("message") or "").splitlines():
            if row.strip():
                kept.append(TOKEN_LIKE.sub("[redacted]", where + row)[:EXCERPT_WIDTH])
    return kept[-lines:]


def _run_of(run: dict[str, Any]) -> int | None:
    """The Actions run behind a check run, from its details URL (RUN_URL); None for a check from another app."""
    found = RUN_URL.search(str(run.get("details_url") or ""))
    return int(found.group(1)) if found else None


def _job_id(run: dict[str, Any]) -> str | None:
    """The Actions job behind a check run, from its details URL; None for a check from another app."""
    found = JOB_URL.search(str(run.get("details_url") or ""))
    return found.group(1) if found else None


def state_diff(before: State, after: State) -> dict[str, Any]:
    """What a cycle changed: task status moves and top-level keys (printed by `python3 -m runner`)."""
    old = {t["id"]: t.get("status") for t in before.get("tasks", [])}
    moves = {t["id"]: f"{old.get(t['id'])} -> {t.get('status')}" for t in after.get("tasks", []) if old.get(t["id"]) != t.get("status")}
    skip = {"tasks", "updated_at", "runner_sha", "starter"}
    keys = sorted(k for k in set(before) | set(after) if k not in skip and before.get(k) != after.get(k))
    return {"tasks": moves, "keys": {k: after.get(k) for k in keys}}


def _stage_counts(state: State) -> list[str]:
    stages: dict[str, list[int]] = {}
    for task in state.get("tasks", []):
        counts = stages.setdefault(str(task.get("stage", "kit")), [0, 0])
        counts[0] += task.get("status") == st.DONE
        counts[1] += 1
    return [f"- stage {s}: {d} of {n} done" for s, (d, n) in sorted(stages.items())]


def _waits_for(task: dict[str, Any]) -> str:
    """What a cleanup task's stage proof still waits for (runner.cycle.record_proofs, D-551), or ''."""
    waits = task.get("proof_waits_for") or []
    return f" (the proof waits for: {'; '.join(str(w) for w in waits)})" if waits else ""


def _plan_gap_line(task: dict[str, Any]) -> str:
    """A task held before its claim by the plan-health check (runner.cycle.plan_health_pass, D-1350)."""
    gap = task.get("plan_gap") or {}
    problems = "; ".join(str(p) for p in gap.get("problems") or [])
    return f"- PLAN GAP {task['id']} (since {gap.get('at')}, no attempt used; a plan change fixes it): {problems}"


def _owned_gap_line(task: dict[str, Any]) -> str:
    """A DONE task whose owned file or route was missing on main at its close (runner.cycle.mark_owned_gap,
    D-1869); listed until main has it or a plan change moves it."""
    gap = task.get("owned_gap") or {}
    problems = "; ".join(str(p) for p in gap.get("problems") or [])
    return f"- OWNED GAP {task['id']} (DONE, since {gap.get('at')}; a later task or plan change must add it): {problems}"


def _attention(state: State, now: datetime) -> list[str]:
    lines = [f"- BLOCKED {t['id']}: {t.get('reason', '')}{_waits_for(t)}" for t in state.get("tasks", []) if t.get("status") == st.BLOCKED]
    lines += [f"- Waiting for Casey: {t['id']}" for t in state.get("tasks", []) if t.get("status") == st.WAITING_FOR_OWNER]
    lines += [_plan_gap_line(t) for t in state.get("tasks", []) if t.get("plan_gap") and t.get("status") not in st.SATISFIED]
    lines += [_owned_gap_line(t) for t in state.get("tasks", []) if t.get("owned_gap")]
    lines += [f"- Deviation {d.get('id')}: {d.get('rule')} ({d.get('owner')}, until {d.get('expiry')})" for d in st.open_deviations(state, now)]
    red = state.get("main_red")
    if red:
        lines.insert(0, f"- MAIN IS RED: {red.get('check') if isinstance(red, dict) else red}; only FIX-MAIN runs")
    return lines or ["- nothing"]


def _running(state: State) -> list[str]:
    """The "Running" lines: lane 1's lease as before, then every other lane's lease, named (D-620)."""
    lease = state.get("lease") or {}
    lines = [f"- {lease.get('task', 'nothing')}" + (f" (lease until {lease['expires']})" if lease else "")]
    for lane, held in sorted(st.leases_of(state).items()):
        if lane != st.LANE_ONE and held:
            lines.append(f"- lane {lane}: {held.get('task')} (lease until {held.get('expires')})")
    if state.get("lanes_fallback"):
        lines.append(f"- one lane only since {state['lanes_fallback'].get('at')} (lane fall back; `python3 -m runner --restore-lanes`)")
    return lines


@dataclasses.dataclass(frozen=True)
class Board:
    """What the owner's dashboard reads beside the state (runner/status.py, D-1462): the task graph, the
    time of the last cycle-log line, the strict plan check's problem lines (empty when green or not run)
    and recent plan and harness merges on `main` (subject lines), and the `CLAIMS STOPPED` reason (D-5568)."""

    graph: tuple[dict[str, Any], ...] = ()
    last_run: datetime | None = None
    strict: tuple[str, ...] = ()
    merges: tuple[str, ...] = ()
    stopped: str = ""


def _redact(text: str) -> str:
    """A failure text for STATUS.md: as `_redact_gate_row` (tokens and every key, phone and email shape the
    PII scanner knows), with control characters removed too."""
    return _redact_gate_row(CONTROL.sub("", ANSI.sub("", text)))


def _safe(render: Callable[[], list[str]], what: str) -> list[str]:
    """A dashboard section, or one line naming the error: a malformed state field never stops a cycle (D-1462)."""
    try:
        return render()
    except Exception as exc:  # noqa: BLE001  # reason: STATUS.md is a view; any error in it must not fail the state push
        return [f"- {what} unavailable: {type(exc).__name__}"]


def _day_sections(state: State, board: Board, now: datetime) -> list[str]:
    merges = [f"- {m}" for m in board.merges] or ["- none"]
    rows = _safe(lambda: status.last_day(state, list(board.graph), now, _redact), "last 24 hours")
    return ["## Last 24 hours", *rows, "", "### Plan and harness merges on main", *merges, ""]


def _needs_attention(state: State, board: Board, now: datetime) -> list[str]:
    lines = [f"- {board.stopped}"] if board.stopped else []
    lines += [line for line in _safe(lambda: _attention(state, now), "attention list") if line != "- nothing"]
    lines += _safe(lambda: status.attention_extra(state, board.strict), "plan check flags")
    return lines or ["- nothing"]


def render_status(state: State, progress_md: str, now: datetime, pacing: str = "", board: Board | None = None) -> str:
    """STATUS.md: the owner's dashboard (runner/status.py, D-1462: verdict, done count, stage, lane, week,
    last run, keeper; the last 24 hours), then progress in verified requirements (governance 6), the
    pacing line (scripts/pacing.py), then BUILD_BRIEF.md:276-281. Each dashboard section that fails to
    render becomes one "unavailable" line instead."""
    board = board or Board()
    usage = (state.get("usage") or {}).get("last_reading")
    parts = [
        "# Laftly build status", "", f"Updated {st.iso(now)} by runner {str(state.get('runner_sha', ''))[:12]} ({state.get('starter', '')}).",
        "", *_safe(lambda: status.dashboard(state, list(board.graph), now, board.last_run), "dashboard"),
        "", "## Needs attention", *_needs_attention(state, board, now), "", *_day_sections(state, board, now),
        "## Progress (requirements verified)", "", progress_md.strip() or "Progress unavailable.", "", "## Pacing", f"- {pacing or 'no reading yet'}",
        "", "## Tasks done (throughput)", *_safe(lambda: _stage_counts(state), "throughput"),
        "", "## Running", *_safe(lambda: _running(state), "running list"),
        "", "## Last usage reading", f"- {json.dumps(usage) if usage else 'none yet'}", "",
    ]
    return "\n".join(parts)


def new_answers(base: State, new: State) -> list[dict[str, Any]]:
    """Owner answers recorded since base, for kit/owner_answers.jsonl."""
    seen = base.get("owner_answers", [])
    return [a for a in new.get("owner_answers", []) if a not in seen]


def alias_for(model: str) -> str:
    """claude-sonnet-5-5 -> sonnet: the worker call accepts only the alias (D-170)."""
    return next((a for a in ALIASES if f"-{a}-" in f"-{model}-"), model)


def wait_with_heartbeat(proc: subprocess.Popen[bytes], heartbeat: Callable[[], None]) -> int:
    """Wait for the worker, calling heartbeat every minute so the lease is renewed when due."""
    while True:
        try:
            return proc.wait(timeout=HEARTBEAT_SECONDS)
        except subprocess.TimeoutExpired:
            heartbeat()


def read_transcripts(paths: Iterable[str]) -> tuple[list[str], dict[str, int]]:
    """Models (verify.models_in_transcript) and token totals (verify.usage_in_transcript) over transcripts."""
    models: list[str] = []
    totals: dict[str, int] = {}
    for path in paths:
        lines = Path(path).read_text(encoding="utf-8").splitlines()
        models += verify.models_in_transcript(lines)
        for key, value in verify.usage_in_transcript(lines).items():
            totals[key] = totals.get(key, 0) + value
    return models, totals


def role_reading(paths: Iterable[str], usage: dict[str, int]) -> dict[str, int]:
    """One role's share of an attempt (D-3305): its token total, counted as `usage` counts them, and its
    model calls (verify.turns_in_transcript) over its transcripts; zeros when it has none."""
    turns = sum(verify.turns_in_transcript(Path(p).read_text(encoding="utf-8").splitlines()) for p in paths)
    return {"tokens": sum(int(v) for v in usage.values()), "turns": turns}


AGENT_ID = re.compile(r"^[0-9a-z]+$")


def agent_id_list(agent_ids: Iterable[str]) -> list[str]:
    """The agent IDs named by `--worker-agent` and `--reviewer-agent` values, one per flag or several
    joined by commas or spaces in one flag, each without an `agent-` prefix (D-1328: T241's first
    attempt passed `--worker-agent a,b`, no transcript matched, and a finished hand-in failed for lack
    of evidence). A value that is not a plain id is reported and dropped, never put in a glob."""
    ids: list[str] = []
    for value in agent_ids:
        for part in value.replace(",", " ").split():
            agent = part[len("agent-"):] if part.startswith("agent-") else part
            if not AGENT_ID.match(agent):
                print(f"runner: not an agent id, ignored: {part}")
            elif agent not in ids:
                ids.append(agent)
    return ids


def find_transcripts(agent_ids: Iterable[str], home: Path | None = None) -> list[str]:
    """Paths of subagent transcripts by agent ID (D-170 layout); an id with no transcript is
    reported in the job log, so a slip in the hand-in command shows up (D-1328)."""
    base = home or Path.home()
    found: list[str] = []
    for agent in agent_id_list(agent_ids):
        paths = sorted(glob.glob(str(base / ".claude" / "projects" / "*" / "*" / "subagents" / f"agent-{agent}.jsonl")))
        if not paths:
            print(f"runner: no transcript for agent {agent}")
        found += paths
    return found
