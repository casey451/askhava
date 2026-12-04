"""One re-run of a chance red: whether a failed required check names only tests the task never touched (D-6074, D-6086).

Pure, standard library only. `runner/github_env.py` `pr_for` reads the evidence (check runs, the Actions jobs and
their whole logs, the pull request's files) and asks `decide`; this module never calls git or the API.

- `clean(row)`: one raw job-log row as `log_excerpt` reads it (colour codes, controls and the timestamp dropped).
- `locations(log)`: the repo-relative paths in Rust `panicked at <path>:<line>:<col>` rows of the failed step: from
  the last `##[group]Run ` row before the job's first `##[error]` row to the next `##[group]Run ` row or the end,
  group bodies (the step's command and `env:` block) skipped (D-6103 F12). A pytest or Playwright red names none.
- `decide(jobs, changed, owns, complete=..., exists=...)`: the paths to report when the run may be re-run once, else
  [] (no re-run, judged as today). Every rule must hold; anything missing, unreadable or unknown answers [].
"""

from __future__ import annotations

import re
from collections.abc import Callable, Iterable
from typing import Any

LOG_STAMP = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z ")
# CSI sequences (private ones with `?` included), OSC strings (hyperlinks, titles) and two-byte
# escapes; then the C0 controls other than tab (D-582, D-1398: a log reaches the retry's prompt).
ANSI = re.compile(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\-_])")
CONTROL = re.compile(r"[\x00-\x08\x0b-\x1f\x7f]")
PANIC = re.compile(r"panicked at (\S+?):\d+:\d+")
COMPILE_ERRORS = ("error[E", "could not compile")
SUMMARY = "Ci"  # the Ci workflow's summary job, red when any leaf failed or was skipped (ci.yml:883 to :901)
WINDOWS_ROOT = re.compile(r"^[A-Za-z]:")


def clean(row: str) -> str:
    """A raw log row without colour codes, control characters and its leading timestamp (as `log_excerpt`)."""
    return LOG_STAMP.sub("", CONTROL.sub("", ANSI.sub("", row)))


def _stamp(row: str) -> str:
    """The row's timestamp to the second (`YYYY-MM-DDTHH:MM:SS`), "" when it has none."""
    found = LOG_STAMP.match(CONTROL.sub("", ANSI.sub("", row)))
    return found.group(0)[:19] if found else ""


def _window(rows: list[str]) -> tuple[int, int] | None:
    """(start, end) of the failed step: the last `##[group]Run ` before the first `##[error]` to the next one."""
    first = next((i for i, row in enumerate(rows) if row.startswith("##[error]")), None)
    if first is None:
        return None
    start = max((i for i in range(first) if rows[i].startswith("##[group]Run ")), default=None)
    if start is None:
        return None
    end = next((i for i in range(first, len(rows)) if rows[i].startswith("##[group]Run ")), len(rows))
    return start, end


def locations(log: str) -> list[str]:
    """The paths of the Rust panics in the failed step's rows, group bodies skipped; [] when there is none (D-6086)."""
    rows = [clean(row) for row in log.splitlines()]
    span = _window(rows)
    if span is None:
        return []
    found: list[str] = []
    depth = 0  # a counter, not a toggle: a group opened inside a group never ends the outer one early
    for row in rows[span[0]:span[1]]:
        if row.startswith(("##[group]", "##[endgroup]")):
            depth = depth + 1 if row.startswith("##[group]") else max(depth - 1, 0)
            continue
        if not depth:
            found += [m.group(1) for m in PANIC.finditer(row)]
    return found


def marks(log: str) -> tuple[str, list[str]] | None:
    """(the failed step's `##[group]Run ` timestamp, every `##[error]` row's timestamp), to the second; None
    without a window or a timestamp, so `decide` can tie the window and every error to the API's failed step."""
    raw = log.splitlines()
    rows = [clean(row) for row in raw]
    span = _window(rows)
    if span is None:
        return None
    stamps = [_stamp(raw[span[0]])] + [_stamp(raw[i]) for i, row in enumerate(rows) if row.startswith("##[error]")]
    return (stamps[0], stamps[1:]) if all(stamps) else None


def _safe(path: str, changed: set[str], owns: Iterable[str], exists: Callable[[str], bool]) -> bool:
    """A relative path with no `..`, a file in the repo, not in the diff and not equal to or under an owned path."""
    if not path or path.startswith(("/", "\\")) or WINDOWS_ROOT.match(path) or ".." in re.split(r"[/\\]", path):
        return False
    if path in changed or any(path == o.rstrip("/") or path.startswith(o.rstrip("/") + "/") for o in owns if o):
        return False
    return exists(path)


def _leaf_paths(job: dict[str, Any]) -> list[str] | None:
    """The locations of one failed leaf job, or None unless it has exactly one failed step, a readable log with no
    compile error and every `##[error]` row (and the window's start) inside that step's time span (D-6103 F12)."""
    steps = job.get("steps")
    failed = [s for s in steps if isinstance(s, dict) and s.get("conclusion") not in ("success", "skipped", None)] \
        if isinstance(steps, list) else []
    log = job.get("log")
    if len(failed) != 1 or failed[0].get("conclusion") != "failure" or not isinstance(log, str):
        return None
    if any(marker in clean(row) for row in log.splitlines() for marker in COMPILE_ERRORS):
        return None
    times, begin, end = marks(log), str(failed[0].get("started_at") or "")[:19], str(failed[0].get("completed_at") or "")[:19]
    if times is None or not begin or not end or not all(begin <= t <= end for t in [times[0], *times[1]]):
        return None
    return locations(log) or None


def decide(jobs: Any, changed: set[str] | None, owns: Iterable[str], *, complete: bool,
           exists: Callable[[str], bool]) -> list[str]:
    """The sorted test paths when the failed run may be re-run once, else [] (D-6074, D-6086).

    `jobs`: one dict per failed check run (`name`, `conclusion`, `run_id`, `attempt`, `steps`, `log`); `changed`:
    the pull request's paths (old names of renames included), None when unread; `complete`: the check-run list was
    read whole; `exists`: whether a path is a file in the repo at the tested head."""
    if not complete or changed is None or not isinstance(jobs, list) or not jobs:
        return []
    if not all(isinstance(j, dict) for j in jobs) or all(j.get("name") == SUMMARY for j in jobs):
        return []
    runs = {(j.get("run_id"), j.get("attempt")) for j in jobs}
    run_id, attempt = next(iter(runs))
    if len(runs) != 1 or not isinstance(run_id, int) or attempt != 1:
        return []
    if any(j.get("conclusion") != "failure" for j in jobs):
        return []
    paths: list[str] = []
    for job in (j for j in jobs if j.get("name") != SUMMARY):
        found = _leaf_paths(job)
        if found is None:
            return []
        paths += found
    owned = list(owns)
    return sorted(set(paths)) if all(_safe(p, changed, owned, exists) for p in paths) else []
