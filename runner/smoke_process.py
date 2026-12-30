"""Prepare cached smoke worktrees and manage background smoke processes."""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from runner.github_commands import (
    SMOKE_TARGET, SMOKE_TREE, SMOKE_RAN, SMOKE_PRE, SMOKE_PRE_LOG, PRE_SMOKE_HEAD, PRE_SMOKE_NIGHTLY,
    PRE_SMOKE_BASE, SMOKE_BG, SMOKE_BG_LOG, SMOKE_BG_CHILD, SMOKE_STOP_WAIT, SHA, _BACKGROUND, WARM_COMMANDS,
    TOOLCHAIN, PREHANDIN_LINES, PREHANDIN_CAP, EXCERPT_WIDTH, _redact_gate_row, SMOKE_DROPPED_ENV,
)


def _smoke_env() -> dict[str, str]:
    """The smoke test's environment: CARGO_TARGET_DIR is the smoke's own target dir (`smoke_target_dir`), and
    CARGO_INCREMENTAL is 0 as in `Ci`, since the cache keeps that dir and rustc's incremental data was about a
    third of it (4.7 of 15 GB measured, D-1890). The job's tokens (SMOKE_DROPPED_ENV) are left out: smoke.sh
    needs none, and it runs plan scripts, third-party build scripts and npm (D-3156); so are the live job's nightly
    and plan-half base (PRE_SMOKE_NIGHTLY, PRE_SMOKE_BASE), which smoke.sh's `pytest tests` must never see (D-5682)."""
    kept = {k: v for k, v in os.environ.items() if k not in (*SMOKE_DROPPED_ENV, PRE_SMOKE_NIGHTLY, PRE_SMOKE_BASE)}
    return {**kept, "CARGO_TARGET_DIR": str(smoke_target_dir()), "CARGO_INCREMENTAL": "0"}


def _actions_run(run: Any) -> bool:
    """A check run GitHub Actions made (`app.slug` "github-actions"), the only kind `green_twin_tree` counts (D-3156)."""
    app = run.get("app") if isinstance(run, dict) else None
    return isinstance(app, dict) and app.get("slug") == "github-actions"


def smoke_target_dir() -> Path:
    """The smoke's own target dir, `smoke` inside the checkout's `target` (or inside an explicit
    CARGO_TARGET_DIR), so the job's Rust cache keeps it (D-1178) but the worker's builds never share it
    (D-1890): a member artifact built in the smoke worktree has that worktree's path compiled in through
    `env!("CARGO_MANIFEST_DIR")`, which is why D-1451 cleaned the members after every smoke."""
    base = os.environ.get("CARGO_TARGET_DIR") or str(Path(os.environ.get("GITHUB_WORKSPACE") or Path.cwd()) / "target")
    return Path(base) / SMOKE_TARGET


def smoke_tree_dir() -> Path:
    """The smoke worktree's path: SMOKE_TREE under RUNNER_TEMP (the system temp dir outside Actions). It is
    the same every run, so the paths compiled into the smoke's cached artifacts stay true (D-1890)."""
    return Path(os.environ.get("RUNNER_TEMP") or tempfile.gettempdir()) / SMOKE_TREE


def pin_smoke_mtimes(tree: Path, index: str, manifest: Path, now_ns: int) -> int:
    """Give every tracked file of the smoke worktree, and every folder holding one, a modification time Cargo
    can trust (D-1890); returns how many got the run's time.

    Cargo calls a workspace member's artifact fresh when no source file (nor any entry of a folder a build
    script watches, such as `laftly-core`'s `migrations`) is newer than its last build, and a fresh checkout
    makes everything new, so every smoke rebuilt every member. `manifest` keeps, per path, what it last held
    (a file's blob; a folder's `/`-suffixed key, the hash of its entry names) and the time it was given: an
    unchanged one keeps that time, which predates every build that read it; a new or changed one gets the
    run's time, later than `now_ns` and every recorded time, so after every build so far even with a clock
    that stepped back. A changed existing file under `.sqlx/` (offline query data no dep-info lists) gives
    every path the run's time; an added or removed one does not (D-1911): a new query file comes with the
    source change that names it, which rebuilds that crate, and a removed one is read by no build. The manifest is deleted before the first change and written back only when every
    path is pinned, so a failure part-way (see `stamp_tree_now`) or a red or timed-out run never leaves a
    record the tree does not match; an unreadable one makes everything new (a full rebuild). `index` is
    `git ls-files -s -z`."""
    old = _read_mtimes(manifest)
    manifest.unlink(missing_ok=True)
    held = _smoke_entries(tree, index)
    run_ns = max([now_ns, *(v[1] + 1 for v in old.values())])
    changed = {k for k, v in held.items() if old.get(k, [None])[0] != v} | (set(old) - set(held))
    query_data = any(".sqlx" in k.split("/") and not k.endswith("/") and k in old and k in held for k in changed)
    new = {}
    for path, what in held.items():
        stamp = run_ns if query_data or path in changed else old[path][1]
        os.utime(tree / path.rstrip("/") if path != "/" else tree, ns=(stamp, stamp))
        new[path] = [what, stamp]
    manifest.parent.mkdir(parents=True, exist_ok=True)
    part = manifest.with_suffix(".part")
    part.write_text(json.dumps(new), encoding="utf-8")
    part.replace(manifest)
    return sum(1 for v in new.values() if v[1] == run_ns)


def _mark_smoke_ran() -> None:
    """Leave SMOKE_RAN beside the smoke's target dir (outside every cache entry), so backup-runner.yml saves
    the smoke cache only from a job that ran the smoke (D-1911); best effort."""
    try:
        (smoke_target_dir().parent / SMOKE_RAN).write_text(time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), encoding="utf-8")
    except OSError:
        return


def run_warm(args: list[str], cwd: Path, timeout: float) -> int:
    """One `--warm-smoke` command (D-2007) in the smoke's environment (`_smoke_env`) plus smoke.sh's
    `SQLX_OFFLINE=true`, its output going to the job log. Past `timeout` its whole process group is killed, so no
    rustc is left writing into the smoke target while the session's smoke builds there, and TimeoutExpired is
    raised; returns the exit code."""
    proc = subprocess.Popen(args, cwd=cwd, env={**_smoke_env(), "SQLX_OFFLINE": "true"}, start_new_session=True)
    try:
        return proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()
        raise


def run_pre_smoke(args: list[str], cwd: Path, timeout: float, out: Path) -> int:
    """`--pre-smoke`'s scripts/smoke.sh (D-2028) in the smoke's environment (`_smoke_env`, as `run_command` gives
    the in-session smoke), its output going to the file `out` (no pipe a left-over child could hold open). Past
    `timeout` its whole process group is killed, as `run_warm`'s, and TimeoutExpired is raised; returns the exit code."""
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("wb") as sink:
        proc = subprocess.Popen(args, cwd=cwd, env=_smoke_env(), stdin=subprocess.DEVNULL, stdout=sink,
                                stderr=subprocess.STDOUT, start_new_session=True)
        if os.environ.get(PRE_SMOKE_HEAD):  # a background smoke: say where smoke.sh's group is, so it can be stopped
            _note_child(proc.pid)
        try:
            return proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
            raise


def _note_child(pid: int) -> None:
    """Write SMOKE_BG_CHILD (a background smoke's smoke.sh pid, D-2560); best effort, never failing the smoke."""
    try:
        smoke_target_dir().parent.mkdir(parents=True, exist_ok=True)
        (smoke_target_dir().parent / SMOKE_BG_CHILD).write_text(str(pid), encoding="utf-8")
    except OSError:
        pass


def job_id() -> str:
    """This Actions job's run, `<GITHUB_RUN_ID>-<GITHUB_RUN_ATTEMPT>`, or "" outside Actions: the pre-session
    smoke's result is used only by the job that wrote it (D-2028; one `backup` job per run)."""
    run = os.environ.get("GITHUB_RUN_ID", "")
    return f"{run}-{os.environ.get('GITHUB_RUN_ATTEMPT', '')}" if run else ""


def start_background_smoke(head: str, root: Path) -> int:
    """Start `python3 -m runner --pre-smoke` for `head` (PRE_SMOKE_HEAD) detached from this process (its own session,
    so neither the end of the runner call nor of the session's Bash call stops it), its output to SMOKE_BG_LOG;
    returns its pid (D-2560). It writes SMOKE_PRE for this job and head as the pre-session step does."""
    log = smoke_target_dir().parent / SMOKE_BG_LOG
    log.parent.mkdir(parents=True, exist_ok=True)
    with log.open("wb") as sink:
        proc = subprocess.Popen([sys.executable, "-m", "runner", "--pre-smoke"], cwd=root,
                                env={**os.environ, PRE_SMOKE_HEAD: head}, stdin=subprocess.DEVNULL, stdout=sink,
                                stderr=subprocess.STDOUT, start_new_session=True)
    _BACKGROUND.append(proc)
    return proc.pid


def process_alive(pid: int) -> bool:
    """Whether process `pid` still runs: a finished child of this process is reaped first, and a zombie (state Z
    in /proc/<pid>/stat, a finished process nobody reaped yet) is dead; a process of another user counts as
    alive (D-2560)."""
    try:
        if os.waitpid(pid, os.WNOHANG)[0] == pid:
            return False
    except ChildProcessError:
        pass
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    try:
        return Path(f"/proc/{pid}/stat").read_text(encoding="utf-8").rsplit(")", 1)[-1].split()[0] != "Z"
    except (OSError, IndexError):
        return True


def stop_background_smoke(alive: Callable[[int], bool] = process_alive, sleep: Callable[[float], None] = time.sleep) -> str:
    """Stop this job's background smoke (SMOKE_BG), if it still runs: SIGTERM to its process group and to its
    smoke.sh's (SMOKE_BG_CHILD), up to SMOKE_STOP_WAIT seconds for both leaders to end, then SIGKILL to every
    recorded group whatever the wait saw (a test binary or a smoke.sh that ignores SIGTERM, or a group whose leader
    already left, still goes); the record goes. Returns "stopped" or "none" (D-2560). Used for a smoke of a head
    main has left and before the cache save."""
    base = smoke_target_dir().parent
    bg = _read_json(base / SMOKE_BG) or {}
    pid = bg.get("pid") if bg.get("job") == job_id() and isinstance(bg.get("pid"), int) else None
    if pid is None or not alive(pid):
        return "none"
    try:
        groups = [pid, int((base / SMOKE_BG_CHILD).read_text(encoding="utf-8").strip())]
    except (OSError, ValueError):
        groups = [pid]
    _signal_groups(groups, signal.SIGTERM)
    for _ in range(SMOKE_STOP_WAIT):
        if not any(alive(group) for group in groups):
            break
        sleep(1)
    _signal_groups(groups, signal.SIGKILL)
    for name in (SMOKE_BG, SMOKE_BG_CHILD):
        (base / name).unlink(missing_ok=True)
    return "stopped"


def _signal_groups(groups: list[int], sig: signal.Signals) -> None:
    """Send `sig` to each process group in `groups`; a group already gone (or not ours) is skipped."""
    for group in groups:
        try:
            os.killpg(group, sig)
        except (ProcessLookupError, PermissionError):
            pass


def _read_json(path: Path) -> dict[str, Any] | None:
    """A JSON object from `path`, or None when it is missing, unreadable or not an object."""
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return doc if isinstance(doc, dict) else None


def write_pre_smoke(result: dict[str, Any]) -> None:
    """Write SMOKE_PRE beside the smoke's target dir (outside every cache entry) whole or not at all (D-2028)."""
    _write_json(smoke_target_dir().parent / SMOKE_PRE, result)


def _write_json(path: Path, doc: dict[str, Any]) -> None:
    """Write `doc` to `path` whole or not at all (a `.part` file renamed into place)."""
    part = path.with_name(path.name + ".part")
    path.parent.mkdir(parents=True, exist_ok=True)
    part.write_text(json.dumps(doc), encoding="utf-8")
    part.replace(path)


def _utc_now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def _pre_result(head: str) -> tuple[dict[str, Any] | None, str]:
    """SMOKE_PRE when it is a result for `head` written by this very job (`job_id`), else None and why not (D-2028)."""
    job, pre = job_id(), _read_json(smoke_target_dir().parent / SMOKE_PRE)
    if pre is None or not isinstance(pre.get("exit"), int) or isinstance(pre.get("exit"), bool):
        return None, "no pre-session smoke result"
    if not job or pre.get("job") != job:
        return None, "the pre-session smoke result is from another job"
    if pre.get("sha") != head:
        return None, f"the pre-session smoke ran on {str(pre.get('sha'))[:12]}, main is now {head[:12]}"
    return pre, ""


def _pinned_base() -> tuple[str, str, list[str] | None] | None:
    """A background `--pre-smoke`'s plan-half base from PRE_SMOKE_BASE, "<40-hex SHA> <at>" (D-5682), else None."""
    parts = os.environ.get(PRE_SMOKE_BASE, "").split()
    return (parts[0], parts[1], None) if len(parts) == 2 and SHA.match(parts[0]) else None


def _plan_half_line(base: str, head: str, paths: list[str], code: int, last: str, seconds: int | None) -> str:
    """The one log line of a used plan-half smoke (D-5682)."""
    shown = ", ".join(paths[:5]) + (", …" if len(paths) > 5 else "")
    return (f"smoke reused from {base[:12]}: {head[:12]} changes only plan and docs paths since ({len(paths)} paths: "
            f"{shown}); plan half: exit {code}; {last}; {seconds} s")


SMOKE_RED_CAP = 8000  # a red smoke's kept output in all: its cargo failure lines, then the tail (D-7447)
CARGO_PANIC = re.compile(r"panicked at ")  # a panic's first line; its message follows up to `left:`/`right:`
CARGO_FAILED_TEST = re.compile(r"^test \S.* \.\.\. FAILED\b|^---- \S.* std(out|err) ----$")  # a failing test's name
CARGO_RERUN = re.compile(r"^error: test failed, to rerun pass ")  # names the failing test binary
PANIC_LINES = 20  # at most this many message lines kept after one `panicked at` line


def _panic_end(rows: list[str], i: int) -> int:
    """The index just past the panic message starting at `rows[i]`: its lines up to and including a `right:` line,
    ending early at a blank line, a `note:` line, another panic or after PANIC_LINES lines (D-7447)."""
    end = i + 1
    while end < len(rows) and end <= i + PANIC_LINES:
        row = rows[end].strip()
        if not row or row.startswith("note:") or CARGO_PANIC.search(row):
            break
        end += 1
        if row.startswith("right:"):
            break
    return end


def _failures_end(rows: list[str], i: int) -> int:
    """The index just past the `failures:` block starting at `rows[i]`: the blank lines right after it and the
    indented test names that follow, up to the next blank or unindented line (D-7447)."""
    end = i + 1
    while end < len(rows) and not rows[end].strip():
        end += 1
    while end < len(rows) and rows[end].strip() and rows[end][:1].isspace():
        end += 1
    return end


def _cargo_failure_rows(rows: list[str]) -> list[int]:
    """The indexes of `rows` a red smoke keeps whatever their place (D-7447): each panic message, each failing
    test's name, each `failures:` block and each `error: test failed, to rerun pass ...` line, in log order."""
    kept: list[int] = []
    i = 0
    while i < len(rows):
        row = rows[i]
        if CARGO_PANIC.search(row):
            end = _panic_end(rows, i)
        elif row.strip() == "failures:":
            end = _failures_end(rows, i)
        else:
            end = i + 1 if CARGO_FAILED_TEST.search(row) or CARGO_RERUN.search(row) else i
        kept.extend(range(i, end))
        i = max(end, i + 1)
    return kept


def _smoke_tail(pre: dict[str, Any]) -> str:
    """A finished background smoke's output for `after_smoke` (D-3530): SMOKE_PRE_LOG's last PREHANDIN_LINES rows,
    each redacted (`_redact_gate_row`) and cut to EXCERPT_WIDTH, at most PREHANDIN_CAP characters (the end kept);
    the result's `last` line when the log is gone. A red smoke (exit not 0) also keeps, before that tail, every
    cargo failure line the tail does not already show (`_cargo_failure_rows`), redacted and cut the same way, the
    whole at most SMOKE_RED_CAP characters with the oldest kept lines dropped first (D-7447)."""
    try:
        rows = (smoke_target_dir().parent / SMOKE_PRE_LOG).read_text(encoding="utf-8", errors="replace").strip().splitlines()
    except OSError:
        rows = []
    shown = [_redact_gate_row(r)[:EXCERPT_WIDTH] for r in rows] or [_redact_gate_row(str(pre.get("last") or ""))[:EXCERPT_WIDTH]]
    joined = "\n".join(shown[-PREHANDIN_LINES:])
    tail = joined[-PREHANDIN_CAP:]
    if pre.get("exit") in (0, "0", None):
        return tail
    whole = len(shown) - tail.count("\n") - (tail == joined)  # the first row the tail shows whole
    kept = [shown[i] for i in _cargo_failure_rows(rows) if i < whole]
    room = SMOKE_RED_CAP - len(tail)
    while kept and sum(len(k) + 1 for k in kept) > room:
        kept.pop(0)
    return "\n".join([*kept, tail])


def warm_commands(tree: Path) -> list[list[str]]:
    """What `--warm-smoke` runs in the smoke tree (D-2007): smoke.sh's toolchain install for the channel in
    `rust-toolchain.toml` (when it names one), then WARM_COMMANDS; nothing without a `Cargo.toml`."""
    if not (tree / "Cargo.toml").is_file():
        return []
    try:
        found = TOOLCHAIN.search((tree / "rust-toolchain.toml").read_text(encoding="utf-8"))
    except OSError:
        found = None
    install = [["rustup", "toolchain", "install", found.group(1), "--profile", "minimal", "-c", "clippy", "-c", "rustfmt"]] if found else []
    return [*install, *(list(cmd) for cmd in WARM_COMMANDS)]


def stamp_tree_now(tree: Path, manifest: Path) -> None:
    """After a failed pin (D-1890): no manifest, and every file and folder of the tree at the current time, so
    nothing a half-done pin set back in time can make an old artifact look fresh (a full rebuild)."""
    manifest.unlink(missing_ok=True)
    stamp = time.time_ns()
    for top, dirs, files in os.walk(tree):
        for name in [*files, *dirs]:
            if not os.path.islink(os.path.join(top, name)):
                os.utime(os.path.join(top, name), ns=(stamp, stamp))
    os.utime(tree, ns=(stamp, stamp))


ARTIFACT = re.compile(r"^(.+?)-[0-9a-f]{16}(\..*)?$")  # a target-dir entry: a unit's name, its hash, an extension
SEED_DIRS = ("deps", "build", ".fingerprint")  # the folders of `debug` that hold dependency artifacts
SEED_MARGIN = 5 * 1024**3  # bytes of disk left free beyond the copy, or the smoke target is not seeded


def seed_files(debug: Path, members: set[str]) -> list[Path]:
    """The worker build's dependency artifacts under `debug` (its `debug` folder): every entry of SEED_DIRS
    whose unit name is not a workspace package or target (`members`, with `-` and `_` spellings; `lib`
    prefixes stripped). Member artifacts and anything unrecognised stay out: they only rebuild (D-1890)."""
    names = members | {m.replace("-", "_") for m in members}
    out: list[Path] = []
    for folder in SEED_DIRS:
        for entry in sorted((debug / folder).glob("*")) if (debug / folder).is_dir() else []:
            match = ARTIFACT.match(entry.name)
            unit = match.group(1) if match else ""
            if unit and unit not in names and not (unit.startswith("lib") and unit[3:] in names):
                out.append(entry)
    return out


def copy_seed(debug: Path, into: Path, entries: list[Path]) -> None:
    """Copy `entries` (real copies, never hard links: Cargo rewrites fingerprint and dep-info files in place,
    and a shared one would let the smoke's writes reach the worker's build, the T057 failure, D-1451)."""
    for entry in entries:
        dest = into / entry.relative_to(debug)
        dest.parent.mkdir(parents=True, exist_ok=True)
        if entry.is_dir():
            shutil.copytree(entry, dest, symlinks=True, dirs_exist_ok=True)
        else:
            shutil.copy2(entry, dest)


def _tree_size(entries: list[Path]) -> int:
    """The bytes under `entries` (files and folders, links not followed)."""
    total = 0
    for entry in entries:
        if entry.is_file():
            total += entry.stat().st_size
            continue
        for top, _, files in os.walk(entry):
            total += sum(os.lstat(os.path.join(top, f)).st_size for f in files)
    return total


def _smoke_entries(tree: Path, index: str) -> dict[str, str]:
    """What each tracked regular file holds (its blob) and, under its path plus `/` (the root as `/`), what
    each folder above one holds (a hash of its tracked entry names), files first and the deepest folder
    first. Submodules and links are left out: Cargo reads the file a link points at."""
    files: dict[str, str] = {}
    folders: dict[str, set[str]] = {}
    for row in filter(None, index.split("\0")):
        meta, _, path = row.partition("\t")
        mode, blob = (meta.split() + ["", ""])[:2]
        if mode == "160000" or (tree / path).is_symlink() or not (tree / path).is_file():
            continue
        files[path] = blob
        parts = path.split("/")
        for depth in range(len(parts)):
            folders.setdefault("/".join(parts[:depth]) + "/", set()).add(parts[depth])
    held = {k: hashlib.sha256("\n".join(sorted(v)).encode()).hexdigest() for k, v in folders.items()}
    ordered = sorted(held, key=lambda k: -k.count("/"))
    return {**files, **{k: held[k] for k in ordered}}


def _member_names(metadata: dict[str, Any]) -> set[str]:
    """Every workspace package's name and each of its targets' names, from `cargo metadata --no-deps`."""
    names: set[str] = set()
    for package in metadata["packages"]:
        names.add(package["name"])
        names.update(target["name"] for target in package["targets"])
    return names


def _read_mtimes(manifest: Path) -> dict[str, list[Any]]:
    """The smoke's mtime manifest, or {} when it is missing or unreadable (every file then counts as new)."""
    try:
        data = json.loads(manifest.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(data, dict):
        return {}
    return {k: v for k, v in data.items() if isinstance(v, list) and len(v) == 2 and isinstance(v[1], int)}
