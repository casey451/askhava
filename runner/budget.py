"""The worker budget of one attempt, measured by the runner from the job's subagent transcripts (D-6028).

The cap is flat and worker-only: soft at SOFT_TOKENS or SOFT_TURNS (the worker finishes its step, commits and
starts no new scope), hard at HARD_TOKENS or HARD_TURNS (it commits, writes its progress note and returns; the
session starts no further worker and ends the attempt `over_budget`). A task may carry a higher
`budget.attempt_tokens` or `budget.attempt_turns`: that sets the hard cap and soft is
`max(default soft, hard * 2 // 3)` (D-6103); a bool, non-positive or not-above-default value is ignored.

`python3 -m runner --renew` prints `budget: ok|wrap_up|stop <tokens>/<turns>` from `reading`: every subagent
transcript under `~/.claude/projects/*/*/subagents/` (the layout `github_env.find_transcripts` globs; one session
per job, so the claim's own) not present at the claim and not a reviewer's. A reviewer's transcript is the one
whose assistant Bash call ran `python3 -m runner --renew --role reviewer` (D-6035). Each read starts from
scratch and counts only finished lines, so a transcript still being written is counted as far as it is
flushed and its later lines on the next read. Tokens and turns are counted as `github_env.role_reading` counts
them (`verify.usage_in_transcript`'s four USAGE_FIELDS, `verify.turns_in_transcript`). Standard library only."""

from __future__ import annotations

import glob
import json
import shlex
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from runner import verify

SOFT_TOKENS, HARD_TOKENS = 8_000_000, 12_000_000
SOFT_TURNS, HARD_TURNS = 80, 110
OK, WRAP_UP, STOP, UNKNOWN = "ok", "wrap_up", "stop", "unknown"
PREFIX = "agent-"


@dataclass
class Reading:
    """One `--renew`'s count: worker tokens and turns, and the ids of the reviewer and worker transcripts."""

    tokens: int
    turns: int
    reviewers: list[str]
    workers: list[str]


def limits(value: object, soft: int, hard: int) -> tuple[int, int]:
    """(soft, hard) for one dimension: a task's `budget.attempt_*` int above the default hard cap sets the hard
    cap and soft becomes `max(default soft, value * 2 // 3)` (D-6103); anything else keeps the defaults."""
    if type(value) is int and value > hard:
        return max(soft, value * 2 // 3), value
    return soft, hard


def verdict(tokens: int, turns: int, task_budget: dict[str, Any]) -> str:
    """STOP at either hard cap, else WRAP_UP at either soft cap, else OK (D-6028); tokens and turns apart."""
    soft_t, hard_t = limits(task_budget.get("attempt_tokens"), SOFT_TOKENS, HARD_TOKENS)
    soft_n, hard_n = limits(task_budget.get("attempt_turns"), SOFT_TURNS, HARD_TURNS)
    if tokens >= hard_t or turns >= hard_n:
        return STOP
    return WRAP_UP if tokens >= soft_t or turns >= soft_n else OK


def transcripts(home: Path | None = None) -> dict[str, Path]:
    """Every subagent transcript of this machine's sessions by agent id (`agent-<id>.jsonl`)."""
    base = home or Path.home()
    pattern = str(base / ".claude" / "projects" / "*" / "*" / "subagents" / f"{PREFIX}*.jsonl")
    return {Path(p).stem[len(PREFIX):]: Path(p) for p in sorted(glob.glob(pattern))}


def complete_lines(path: Path) -> list[str]:
    """The transcript's finished lines; a last line still being written (no newline yet) waits for the next read."""
    raw = path.read_bytes()
    return raw[: raw.rfind(b"\n") + 1].decode("utf-8", errors="replace").splitlines()


def renews_as_reviewer(command: str) -> bool:
    """Whether a shell command runs `python3 -m runner --renew --role reviewer` (by shlex tokens, D-6035).

    Shell operators are their own words, so `reviewer;`, `reviewer&&` and `reviewer|` still match (D-6111)."""
    lexer = shlex.shlex(command, posix=True, punctuation_chars=True)
    lexer.whitespace_split = True
    try:
        words = list(lexer)
    except ValueError:
        return False
    pairs = set(zip(words, words[1:]))
    return ("-m", "runner") in pairs and "--renew" in words and (("--role", "reviewer") in pairs or "--role=reviewer" in words)


def is_reviewer(lines: Iterable[str]) -> bool:
    """Whether an assistant Bash call in the transcript ran the reviewer's renew; prose quoting it never counts."""
    for line in lines:
        try:
            record = json.loads(line)
        except ValueError:
            continue
        message = record.get("message") if isinstance(record, dict) else None
        if not isinstance(message, dict) or message.get("role") != "assistant" or not isinstance(message.get("content"), list):
            continue
        for block in message["content"]:
            if isinstance(block, dict) and block.get("type") == "tool_use" and block.get("name") == "Bash":
                command = (block.get("input") or {}).get("command") if isinstance(block.get("input"), dict) else None
                if isinstance(command, str) and renews_as_reviewer(command):
                    return True
    return False


def reading(before: Iterable[str], reviewers: Iterable[str], home: Path | None = None) -> Reading:
    """Sum the worker transcripts started after the claim (`before`: the ids present at the claim). A transcript
    once found to be a reviewer's (`reviewers`, kept in the hand-off) stays excluded. Raises OSError when a
    transcript cannot be read; the caller prints `budget: unknown`."""
    skip, known = set(before), set(reviewers)
    tokens = turns = 0
    workers: list[str] = []
    for agent, path in transcripts(home).items():
        if agent in skip:
            continue
        lines = complete_lines(path)
        if agent in known or is_reviewer(lines):
            known.add(agent)
            continue
        workers.append(agent)
        tokens += sum(verify.usage_in_transcript(lines).values())
        turns += verify.turns_in_transcript(lines)
    return Reading(tokens, turns, sorted(known), workers)


def line(word: str, tokens: int | None = None, turns: int | None = None) -> str:
    """The `--renew` output line: `budget: <word> <tokens>/<turns>`, or `budget: unknown` without a count."""
    return f"budget: {word}" if tokens is None or turns is None else f"budget: {word} {tokens}/{turns}"
