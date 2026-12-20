"""The runner's real outside world: git plus the GitHub REST API through `gh api` (D-486, BUILD_BRIEF.md:205-292).

GraphQL is blocked from sessions (BUILD_BRIEF.md:255), so every GitHub call here is REST, with one
fallback: `enable_auto_merge` tries the ccr REST route first and, only if that route is absent, `gh pr
merge --auto`, which GitHub serves over GraphQL; under the Actions runner that fallback is reachable,
in a session it fails closed and the cycle reports it.

Where things live:
  - `claude/kit-state`: kit/state.json, STATUS.md, PROGRESS.md, outbox/, inbox/, kit/nightly.json and
    kit/owner_answers.jsonl (governance section 8);
  - `claude/lease`: one file, lease.json = {"lease": {task, session, expires} | null, "leases": {lane:
    {task, session, expires, lane} | null}, "seq": n}; `lease` is lane "1" (runner/state.py, D-515) and a
    file without `leases` (written before D-515) reads as lane "1" holding `lease`. Every
    state push writes a new lease commit and pushes both refs with `git push --atomic`, so the lease
    ref is the lock (BUILD_BRIEF.md:221): notify, inbox and nightly push only to claude/kit-state and
    never race it. When the atomic push is rejected, the runner fetches; if the lease ref and
    kit/state.json are unchanged (only inbox/outbox/nightly files moved), it rebuilds its commit on the
    new head and retries; otherwise it lost the race (K0 review N2).

Commits are built with git plumbing (a private index, `commit-tree`), so the working tree on `main`
is never touched. Every state commit carries `runner_sha` and `starter` in kit/state.json and as
trailers (BUILD_BRIEF.md:216-217).

The worker hook (`run_worker`): if RUNNER_WORKER_CMD is unset the runner hands the claimed task to
the session that started it (outcome `handed_off`; the session works it and calls
`python3 -m runner --after`). If it is set, it is run as a command (split like a shell, no shell)
with these variables:
  RUNNER_TASK_FILE    JSON of the task (kit/tasks.json entry merged with its state entry, plus
                      `gate_answers`: {gate id: "yes"|"no"} for each cleared conditional gate it
                      depends on, T170)
  RUNNER_MODEL        the full model ID the attempt must run on
  RUNNER_MODEL_ALIAS  haiku | sonnet | opus (the worker call takes only the alias, D-170), or the model
                      window's alias for an attempt claimed inside the window (D-2225)
  RUNNER_LOG_FILE     the previous attempt's failure log (may be empty)
  RUNNER_BRANCH       the task branch to commit to (local; the runner pushes it after review)
  RUNNER_RESULT_FILE  where the command writes JSON: {"outcome": ..., "transcripts": [paths],
                      "reviewer_transcripts": [paths], "reset_at": ISO | null, "log": str}
The runner takes only the outcome, reset time, log and transcript paths from that file. Changed
paths come from `git diff --no-renames`, the head from `git rev-parse`, and model evidence and token
usage from the transcripts themselves (D-170: ~/.claude/projects/<proj>/<session>/subagents/agent-<id>.jsonl).
"""

from __future__ import annotations

import contextvars
import dataclasses
import functools
import glob
import hashlib
import importlib.util
import json
import os
import random
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid
from collections.abc import Callable, Iterable
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from runner import chance_rerun, keeper, model_window, review_proof, state as st, status, verify, wip
from runner.chance_rerun import ANSI, CONTROL
from runner.cycle import DROP_MARKER, WorkerResult
from runner.outbox import write_outbox
from runner.update_merge import UpdateMerge
from runner.state import State

Runner = Callable[[list[str], str | None, Path], tuple[int, str, str]]
STATE_FILE = "kit/state.json"
LEASE_FILE = "lease.json"
NIGHTLY_FILE = "kit/nightly.json"
RUNNER_LOG = "kit/runner_log.jsonl"  # one JSON line per cycle, the last 200 kept (D-499)
ANSWERS_FILE = "kit/owner_answers.jsonl"
DECISIONS_FILE = "docs/decisions.md"  # read from main to reserve decision numbers (D-530)
TASKS_FILE = "kit/tasks.json"  # read from main for a plan-fix re-queue (D-677)
PUSH_RETRIES = 3
SMOKE_TIMEOUT = 540  # seconds for scripts/smoke.sh, under the session's 600-second Bash call so the runner answers first (D-1178)
SMOKE_TARGET = "smoke"  # the smoke's own CARGO_TARGET_DIR, a folder of the cached `target` (D-1890)
SMOKE_TREE = "askhava-smoke"  # the smoke worktree's fixed folder under RUNNER_TEMP, the same every run (D-1890)
SMOKE_MTIMES = "smoke-mtimes.json"  # in the smoke's target dir: each tracked file's blob and the mtime it gets (D-1890)
SMOKE_RAN = "smoke-ran"  # beside the smoke's target dir: this job ran the smoke, so backup-runner.yml saves its cache (D-1911)
WARM_TIMEOUT = 1200  # seconds for `--warm-smoke`, a workflow step before the session with no 600-second Bash call (D-2007)
PRE_SMOKE_TIMEOUT = 3000  # seconds for `--pre-smoke`'s scripts/smoke.sh, the start-routine smoke run before the session (D-2028, D-5682, D-7306)
SMOKE_PRE = "smoke-pre.json"  # beside the smoke's target dir: the pre-session smoke's result for `smoke_main` (D-2028)
SMOKE_PRE_LOG = "smoke-pre.log"  # beside it too: that smoke's output, printed to the step's job log (D-2028)
PRE_SESSION = "pre-session"  # `smoke_source` when smoke_main used the pre-session result; added to the run's `why` (D-2028)
# The session's own smoke when the pre-session result is for an older head (main moved during the ~10 minutes of
# warm-up and pre-session smoke, which is what made every in-session smoke of Nov 10 time out at 540 s): with
# RUNNER_SMOKE_BACKGROUND=1 it runs as a detached `--pre-smoke` for main's new head, within PRE_SMOKE_TIMEOUT, and
# each runner call waits for it up to SMOKE_WAIT, so no 600-second Bash call cuts it off (D-2560).
SMOKE_BACKGROUND = "RUNNER_SMOKE_BACKGROUND"  # "1" in the backup job's session step: run the session's smoke detached
PRE_SMOKE_HEAD = "RUNNER_PRE_SMOKE_HEAD"  # the head a background `--pre-smoke` smokes instead of the checkout's main
PRE_SMOKE_STATE = "RUNNER_PRE_SMOKE_STATE"  # kit/state.json as the step read it: a reusable green skips the step
PRE_SMOKE_NIGHTLY = "RUNNER_PRE_SMOKE_NIGHTLY"  # kit/nightly.json as the step read it, for the plan-half check (D-5682)
PRE_SMOKE_BASE = "RUNNER_PRE_SMOKE_BASE"  # "<base SHA> <its real green at>": a background `--pre-smoke` runs the plan half
PLAN_HALF = "plan half of"  # added to `smoke_source` for a plan-half result: state.PLAN_HALF_MARK in the run's `why`
SMOKE_BG = "smoke-bg.json"  # beside the smoke's target dir: the background smoke this job started {sha, job, pid, at}
SMOKE_BG_LOG = "smoke-bg.log"  # beside it too: that smoke's output
BACKGROUND = "background"  # `smoke_source` (and the result's `source`) of a background smoke; added to the run's `why`
SMOKE_BG_CHILD = "smoke-bg-child"  # beside it too: the pid (and process group) of that smoke's smoke.sh
SMOKE_POLL = 5  # seconds between looks at the background smoke's result
SMOKE_WAIT = 450  # seconds one runner call waits for it: room for the cycle's own work inside the 600-second Bash call
SMOKE_STOP_WAIT = 30  # seconds a stopped background smoke gets to end on SIGTERM before SIGKILL
SHA = re.compile(r"^[0-9a-f]{40}$")
TRAIN_REF = re.compile(r"claude/train/(T[0-9]+[A-Za-z]?)-([0-9a-f]{12})", re.ASCII)  # a merge-train ref (D-4281)
_BACKGROUND: list[subprocess.Popen[bytes]] = []  # the background smokes this process started, kept so none is reaped early
# The Rust compile steps of scripts/smoke.sh word for word, `cargo test` with `--no-run`: the same flags and
# environment build the same artifacts, so the session's smoke finds them fresh (D-2007; the keeper tests hold
# each one to smoke.sh's text). `cargo sqlx prepare --check` is left out: it forces its own rebuild every run.
WARM_COMMANDS = (
    ("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings", "-F", "clippy::allow_attributes_without_reason"),
    ("cargo", "build", "-p", "askhava-server", "--locked"),
    ("cargo", "test", "--workspace", "--locked", "--no-run"),
)
# Seconds of cargo compile time below which a warm-up counts as having built nothing (a head already built):
# it then leaves no SMOKE_RAN, so an idle or paced job saves no new multi-GB smoke entry that would evict the
# `rust-*` entry under GitHub's 10 GB cache limit (D-2007 review).
WARM_SAVE_SECONDS = 60
TOOLCHAIN = re.compile(r'^channel *= *"(.*)"', re.MULTILINE)  # smoke.sh's `sed` over rust-toolchain.toml
PREHANDIN = "scripts/prehandin.sh"  # the pre-hand-in gate; main's copy runs on a submitted head at --after (D-1300)
PREHANDIN_TIMEOUT = 240  # seconds for its --quick part (about 20 s measured), well inside --after's 600-second Bash call
PREHANDIN_RED = "pre-hand-in gate red"  # how a gate failure's log starts; runner/__main__.py `after` holds on it (D-1300)
PREHANDIN_LINES = 30  # the gate output's last lines kept in the failure log, each cut to EXCERPT_WIDTH,
PREHANDIN_CAP = 3000  # and at most this many characters of them (the end kept), so last_failure stays small
# A fix round's head (D-3530): `--after` runs the full scripts/smoke.sh on it itself, in the background as D-2560's
# `--pre-smoke` (PRE_SMOKE_HEAD), keyed to the head in the local hand-off file; runner/__main__.py holds on these.
AFTER_SMOKE_PENDING = "runner smoke pending"  # how a still-running run's log starts
AFTER_SMOKE_RED = "runner smoke red"  # how a red run's log starts: any finished exit but 0 or 124, not timed out (D-6089)
UPDATE_ATTEMPTS = 5  # update_state's read-transform-push tries (D-515)
UPDATE_ERRORS = (RuntimeError, ValueError, OSError, subprocess.SubprocessError)  # a failed read or push: one lost try
RUNNER_FILES = (STATE_FILE, NIGHTLY_FILE, ANSWERS_FILE, RUNNER_LOG, "STATUS.md", "PROGRESS.md", "inbox", "outbox")
HEARTBEAT_SECONDS = 60
HEAD_POLLS, HEAD_POLL_SECONDS = 6, 5.0  # enable_auto_merge waits up to 30 s for the PR to show a just-pushed head (D-620)
ALIASES = {"haiku": "haiku", "sonnet": "sonnet", "opus": "opus"}
FAILED_CONCLUSIONS = ("failure", "cancelled", "timed_out")
# The retry worker's failure log (D-582): at most this many characters in all, and per failed job the
# last EXCERPT_LINES lines of its failed step, each cut to EXCERPT_WIDTH characters.
FAILURE_LOG_CAP = 1500
EXCERPT_LINES = 15
EXCERPT_WIDTH = 200
LOG_RETRY_SECONDS = 10  # the wait before the one retry of a refused job-log download (D-1263)
JOB_URL = re.compile(r"/actions/runs/\d+/job/(\d+)")
# ANSI, CONTROL and the timestamp rule (the log-row cleaning, D-582, D-1398) live in runner/chance_rerun.py, which reads
# a job log's rows exactly as `log_excerpt` does (D-6103 F12); they are imported above.
RUN_URL = re.compile(r"/actions/runs/(\d+)/job/\d+")  # the Actions run behind a check run (D-6074)
# Defence in depth only: Actions already masks secrets as *** and gitleaks runs with --redact.
TOKEN_LIKE = re.compile(r"gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|x-access-token:[^@\s]+@")
# A best-effort read or write (a failure detail, the branch preparation) that fails is left out, never raised.
BEST_EFFORT_ERRORS = (RuntimeError, ValueError, TypeError, AttributeError, KeyError, OSError, subprocess.SubprocessError)
NOT_BUILT_ON = ("the hand-in does not build on origin/{branch}: the remote task branch has commits this attempt "
                "did not build on, so its push cannot fast-forward (D-583)")
JOB_TOKEN_READS = ("/check-runs", "/actions/jobs/")  # REST reads that need the job token (D-502, D-582)
# The reads of `green_twin_tree` (D-3156): a commit's pulls and a git commit object, by full SHA. The job token reads
# them so the pre-session step, which has no other token, can prove a merge too; the job has pull-requests and contents.
TWIN_TREE_READS = re.compile(r"^repos/[^/]+/[^/]+/(?:commits/[0-9a-f]{40}/pulls|git/commits/[0-9a-f]{40})$")
# The read of `run_status` (D-3417): one Actions run by id, in exactly the form `run_status` asks for it. The job token
# reads it (`actions: write` includes the read); this exact match routes nothing else under `actions/runs/`.
RUN_STATUS_READ = re.compile(r"^repos/[^/]+/[^/]+/actions/runs/\d+\?exclude_pull_requests=true$")
# The one POST the job token makes (D-6074): a chance re-run of one Actions run's failed jobs, exactly this form.
RERUN_POST = re.compile(r"^repos/[^/]+/[^/]+/actions/runs/\d+/rerun-failed-jobs$")
RERUN_FRESH = 600  # seconds a chance re-run's outbox item keeps its checks pending after its first commit (D-6074)
PLAN_MERGE = re.compile(r"^\S+ (?:[Pp]lan|[Hh]arness):")  # plan and harness merge subjects (D-1462)
RUNNER_WORKFLOW = "backup-runner.yml"  # the workflow a refill run is dispatched on, one run per lane (D-723)
# The comments on a pull request the runner closes while preparing a retry's branch (D-583). They are
# posted only once the pull request is closed. The marker lets a later attempt recognise a pull request
# the runner closed to drop auto-merge even when recording its number in the state failed (DROP_MARKER, in
# runner/cycle.py, which also puts it on a pull request closed for an unreviewed head; D-584).
AUTO_MERGE_NOTE = ("Closed by the runner before the next attempt: auto-merge was on for `{branch}`, so a push of "
                   "unreviewed work could have merged. The attempt continues on this branch; the runner opens a "
                   "fresh pull request after its review (D-583).\n\n" + DROP_MARKER)
CONFLICT_NOTE = ("Closed by the runner: merging main into `{branch}` conflicted, so the next attempt starts fresh "
                 "from main on `{new}` (D-583). This branch is kept for evidence.")


def run_command(args: list[str], stdin: str | None, cwd: Path) -> tuple[int, str, str]:
    """subprocess.run without a shell; returns (exit code, stdout, stderr).

    Remote git and gh calls go first with the long-lived token (D-519) and, if that is refused, once
    more exactly as before with the session's own credentials, so the change can never do worse."""
    kind = _wip_call(args)
    if kind:
        # A WIP call runs once in a locked-down env, a push only with the job token, never retried in this
        # process's own env (D-4720, D-4801).
        wip_env = _wip_git_env(push=kind == "push")
        if wip_env is None:
            return 1, "", "no job token for a claude/wip push (D-4720)"
        done = _run(args, stdin, cwd, wip_env)
        return done.returncode, done.stdout, done.stderr
    long_args = _long_token_args(args)
    if long_args is not None:
        done = _run(long_args, stdin, cwd, _long_token_env(long_args), _timeout_for(long_args))
        if done.returncode == 0:
            return done.returncode, done.stdout, done.stderr
    smoke = args[:2] == ["bash", "scripts/smoke.sh"]
    env = _smoke_env() if smoke else _gate_env() if _gate_call(args) else _env_for(args)
    done = _run(args, stdin, cwd, env, _timeout_for(args))
    return done.returncode, done.stdout, done.stderr


def _gate_call(args: list[str]) -> bool:
    """Whether `args` runs the pre-hand-in gate (D-1300): `bash <path ending /prehandin.sh>` after an optional
    `env K=V...` prefix, so a `git show <sha>:scripts/prehandin.sh` is not one; one test for its timeout and its
    environment (D-6089, D-6103)."""
    i = 0
    if args[:1] == ["env"]:
        i = 1
        while i < len(args) and ENV_ASSIGN.match(args[i]):
            i += 1
    return args[i:i + 1] == ["bash"] and len(args) > i + 1 and (args[i + 1].endswith("/prehandin.sh") or args[i + 1] == PREHANDIN)


def _gate_env() -> dict[str, str]:
    """The pre-hand-in gate's environment: the session's, without the job's tokens (SMOKE_DROPPED_ENV); the gate
    always gets `--base`, so it fetches nothing and needs none (D-6089)."""
    return {k: v for k, v in os.environ.items() if k not in SMOKE_DROPPED_ENV}


def _timeout_for(args: list[str]) -> float:
    """SMOKE_TIMEOUT for scripts/smoke.sh (D-1178), PREHANDIN_TIMEOUT for the pre-hand-in gate (D-1300), what is
    left of HANDIN_FETCH's deadline for a `git fetch` inside a hand-in's main read (both token tries share it, and
    none starts once it is spent: TimeoutExpired, D-6103), else 600."""
    if args[:2] == ["bash", "scripts/smoke.sh"]:
        return SMOKE_TIMEOUT
    deadline = HANDIN_FETCH.get()
    if deadline is not None and args[:2] == ["git", "fetch"]:
        left = deadline - time.monotonic()
        if left <= 0:
            raise subprocess.TimeoutExpired(args[:2], MAIN_FETCH_TIMEOUT)
        return left
    return PREHANDIN_TIMEOUT if _gate_call(args) else 600


def _pii_patterns() -> tuple[re.Pattern[str], ...]:
    """scripts/pii_scan.py's key, phone and email patterns (standard library only, loaded by path), or ()
    when it cannot be loaded, so a missing scanner never stops a hand-in (D-1300)."""
    spec = importlib.util.spec_from_file_location("pii_scan_patterns", Path(__file__).resolve().parent.parent / "scripts" / "pii_scan.py")
    if spec is None or spec.loader is None:
        return ()
    try:
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return (*mod.KEY_PATTERNS.values(), mod.PHONE, mod.PHONE_PLUS, mod.EMAIL)
    except (OSError, AttributeError, SyntaxError, ImportError):
        return ()


GATE_REDACT = _pii_patterns()


def _redact_gate_row(row: str) -> str:
    """One line of the gate's output for the failure log: ANSI removed, GitHub tokens (TOKEN_LIKE) and every
    key, phone and email shape scripts/pii_scan.py knows (GATE_REDACT) replaced, so a check that echoes what
    it found never carries it into kit/state.json (D-1300)."""
    row = TOKEN_LIKE.sub("[redacted]", ANSI.sub("", row))
    for pattern in GATE_REDACT:
        row = pattern.sub("[redacted]", row)
    return row


SMOKE_DROPPED_ENV = (
    "RUNNER_CHECKS_TOKEN", "RUNNER_PUSH_TOKEN", "GH_TOKEN", "GITHUB_TOKEN",
    "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY",
)  # never in smoke.sh (D-3156) or the pre-hand-in gate (D-6089); neither needs a Claude credential (D-6103)
ENV_ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")  # one `K=V` of an `env` prefix (`_gate_call`)
MAIN_UNREAD = "hand-in held: main could not be read (D-6089)"
MAIN_REREAD_WAITS = (10, 20, 40)  # seconds before each extra read of a hand-in's unread main (D-6103)
MAIN_REREADS = len(MAIN_REREAD_WAITS)  # a hand-in's extra reads of an unread main before the outage hold (D-6089)
MAIN_FETCH_TIMEOUT = 30  # seconds for one hand-in read's fetch of main, both token tries together (D-6103)
# The monotonic deadline of the hand-in main read under way (`GitHubEnv._read_main`), else None (D-6103).
HANDIN_FETCH: contextvars.ContextVar[float | None] = contextvars.ContextVar("handin_fetch", default=None)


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
    script watches, such as `askhava-core`'s `migrations`) is newer than its last build, and a fresh checkout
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


def _run(args: list[str], stdin: str | None, cwd: Path, env: dict[str, str] | None, timeout: float = 600) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, input=stdin, capture_output=True, text=True, cwd=cwd, timeout=timeout, check=False, env=env)


REMOTE_GIT = ("fetch", "push", "ls-remote")
# The prefix of every WIP remote git call; run_command runs such a call only in `_wip_git_env` (D-4801).
WIP_GIT = ("git", "-c", f"core.hooksPath={os.devnull}")


def _long_token_args(args: list[str]) -> list[str] | None:
    """The call to make with RUNNER_PUSH_TOKEN, or None when it does not apply (D-519).

    The Claude App's token lasts one hour, so a session whose worker runs longer could no longer
    fetch, push or call the API at hand-in (T005, October 29, 2026). Remote git calls name the
    repository URL instead of `origin` so the credential helper, not the action's header, answers;
    gh calls other than the job-token calls (check runs and Actions jobs, RUNNER_CHECKS_TOKEN, D-502,
    D-582, the run_status read, D-3417, and the refill dispatch, D-723) use the token as GH_TOKEN."""
    token, repo = os.environ.get("RUNNER_PUSH_TOKEN", ""), os.environ.get("GITHUB_REPOSITORY", "")
    if not token or not repo:
        return None
    if args[:1] == ["git"] and len(args) > 1 and args[1] in REMOTE_GIT:
        url = f"https://github.com/{repo}.git"
        return [url if a == "origin" else a for a in args]
    if args[:1] == ["gh"] and not _job_token_call(args):
        return list(args)
    return None


def _job_token_read(args: list[str]) -> bool:
    """A `gh api` read of check runs (D-502), of an Actions job and its log (D-582), one of `green_twin_tree`'s
    reads of a commit's pulls and tree (D-3156), or `run_status`'s read of one Actions run (D-3417)."""
    if args[:2] != ["gh", "api"]:
        return False
    path = args[-1]
    return any(part in path for part in JOB_TOKEN_READS) or bool(TWIN_TREE_READS.match(path) or RUN_STATUS_READ.match(path))


def _job_token_call(args: list[str]) -> bool:
    """A call made with the job token: a job-token read, or a `gh workflow run` of the runner's own
    workflow, which the job token may start (`actions: write`, as the workflow's chain step does, D-723)."""
    return _job_token_read(args) or args[:4] == ["gh", "workflow", "run", RUNNER_WORKFLOW] or _rerun_post(args)


def _rerun_post(args: list[str]) -> bool:
    """`gh api -X POST repos/<o>/<r>/actions/runs/<id>/rerun-failed-jobs`, exactly: the chance re-run (D-6074)."""
    return len(args) == 5 and args[:4] == ["gh", "api", "-X", "POST"] and bool(RERUN_POST.match(args[4]))


def _long_token_env(args: list[str]) -> dict[str, str]:
    if args[:1] == ["gh"]:
        return dict(os.environ, GH_TOKEN=os.environ["RUNNER_PUSH_TOKEN"])
    return _git_token_env()


def _env_for(args: list[str]) -> dict[str, str] | None:
    """Check-run and Actions-job reads use the job's own token (D-502, D-582).

    Inside the Claude Code action, GH_TOKEN is the Claude GitHub App's token, which has no Checks
    permission, so `commits/<sha>/check-runs` answers 403. The workflow passes the job token (which has
    `checks: read`, and `actions: write`, which includes the read of a job and its log) as
    RUNNER_CHECKS_TOKEN; it is used only for those reads and the refill dispatch (D-723), and never put
    in argv.
    """
    token = os.environ.get("RUNNER_CHECKS_TOKEN", "")
    if token and _job_token_call(args):
        return dict(os.environ, GH_TOKEN=token)
    return _push_env(args)


def _push_env(args: list[str]) -> dict[str, str] | None:
    """Task-branch pushes use RUNNER_PUSH_TOKEN when it is set (D-509).

    The Claude App's token cannot create or update files under `.github/workflows/`, so a task that
    owns one (T056, T074, T138, T169, T172, T173) could never be pushed. The workflow passes a
    repository-scoped token with Contents and Workflows write as RUNNER_PUSH_TOKEN; it reaches git
    through a credential helper reading the environment, so it is never in argv or a config file, and
    the action's own auth header is reset for this one command.
    """
    if not os.environ.get("RUNNER_PUSH_TOKEN") or args[:2] != ["git", "push"]:
        return None
    if not any(a.startswith("https://github.com/") for a in args):
        return None
    return _git_token_env()


def _wip_call(args: list[str]) -> str:
    """'push' for a WIP push (`_wip_push`, or any push under WIP_GIT), 'read' for any other call under WIP_GIT,
    else '' (D-4801)."""
    wip_git = args[:len(WIP_GIT)] == list(WIP_GIT)
    if _wip_push(args) or (wip_git and args[len(WIP_GIT):len(WIP_GIT) + 1] == ["push"]):
        return "push"
    return "read" if wip_git else ""


def _wip_push(args: list[str]) -> bool:
    """A `git push` whose last argument is a refspec to a `claude/wip/` ref (a create or a delete, D-4720)."""
    return args[:2] == ["git", "push"] and len(args) > 3 and args[-1].partition(":")[2].startswith("refs/heads/claude/wip/")


def _wip_git_env(push: bool) -> dict[str, str] | None:
    """The env of every WIP git call (D-4801): `_job_git_env()` when this is the Actions runner with the job
    token; else, for a read only, `wip.git_env()` (no system or global config, no hooks), with a credential
    helper for RUNNER_PUSH_TOKEN when that is set; None for a push without the job token."""
    job = _job_git_env()
    if job is not None or push:
        return job
    token = os.environ.get("RUNNER_PUSH_TOKEN", "")
    return _locked_git_env("RUNNER_PUSH_TOKEN", token) if token else wip.git_env()


def _locked_git_env(name: str, token: str) -> dict[str, str]:
    """`wip.git_env()` plus a credential helper that answers only https://github.com with the token in `name`
    (put back in the env for the helper alone, never in argv or a file; D-4799, D-4801)."""
    helper = f'!f() {{ echo username=x-access-token; echo "password=${name}"; }}; f'
    pairs = [*wip.SAFE_GIT_CONFIG, ("http.https://github.com/.extraheader", ""), ("credential.helper", ""),
             ("credential.https://github.com.helper", helper)]
    env = {**wip.git_env(), name: token, "GIT_CONFIG_COUNT": str(len(pairs))}
    for i, (key, value) in enumerate(pairs):
        env[f"GIT_CONFIG_KEY_{i}"], env[f"GIT_CONFIG_VALUE_{i}"] = key, value
    return env


def _job_git_env() -> dict[str, str] | None:
    """git config, through the environment only, that answers credentials with the job token RUNNER_CHECKS_TOKEN
    (the backup job's GITHUB_TOKEN: its pushes start no workflow, and it cannot push a workflow change); None
    unless this is the Actions runner (GITHUB_ACTIONS true, RUNNER_STARTER actions) with that token set (D-4720).
    The call's environment is `wip.git_env()` (no token, no `GIT_*`, no system or global config, no hooks, D-4799)
    plus RUNNER_CHECKS_TOKEN for the helper, which answers only for https://github.com."""
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_STARTER") != "actions":
        return None
    token = os.environ.get("RUNNER_CHECKS_TOKEN", "")
    return _locked_git_env("RUNNER_CHECKS_TOKEN", token) if token else None


def _git_token_env() -> dict[str, str]:
    """git config, through the environment only, that answers credentials with RUNNER_PUSH_TOKEN."""
    helper = '!f() { echo username=x-access-token; echo "password=$RUNNER_PUSH_TOKEN"; }; f'
    pairs = [("http.https://github.com/.extraheader", ""), ("credential.helper", ""), ("credential.helper", helper)]
    env = dict(os.environ, GIT_CONFIG_COUNT=str(len(pairs)))
    for i, (key, value) in enumerate(pairs):
        env[f"GIT_CONFIG_KEY_{i}"], env[f"GIT_CONFIG_VALUE_{i}"] = key, value
    return env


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
        "# Ask Hava build status", "", f"Updated {st.iso(now)} by runner {str(state.get('runner_sha', ''))[:12]} ({state.get('starter', '')}).",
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


class GitHubEnv:
    """runner.cycle.Env over git and `gh api` (see the module docstring for the contract)."""

    def __init__(
        self, root: Path, graph: list[dict[str, Any]], outbox_dir: Path, *, repo: str, starter: str,
        runner_sha: str, state_ref: str = "claude/kit-state", lease_ref: str = "claude/lease",
        dry_run: bool = False, run: Runner = run_command, clock: Callable[[], datetime] | None = None,
        pacing_line: Callable[[State], str] | None = None,
    ) -> None:
        self.pacing_line = pacing_line
        self.root, self.graph, self.outbox_dir, self.repo = root, graph, outbox_dir, repo
        self.starter, self.runner_sha, self.dry_run, self._run = starter, runner_sha, dry_run, run
        self.state_ref, self.lease_ref = state_ref, lease_ref
        self.clock = clock or (lambda: datetime.now(timezone.utc))
        self.state_head: str | None = None
        self.lease_head: str | None = None
        self.state_blob = ""
        self.first_state: State | None = None
        self.last_state: State | None = None
        self.log: list[str] = []
        self._progress: dict[str, str] = {}
        self._strict: tuple[str, ...] | None = None  # strict_check's result, once per process (D-1462)
        self.sleep: Callable[[float], None] = time.sleep  # update_state's wait between tries; tests replace it
        self.prepared: dict[str, Any] = {}  # what prepare_branch made for this attempt, for the hand-off (D-583)
        self.last_rejection = ""  # the last rejected branch push's git output (push_rejection, D-583)
        self.updates = UpdateMerge(self._run, self.root, self._identity)  # stage C's update merge (D-620)
        self.warm_run: Callable[[list[str], Path, float], int] = run_warm  # `--warm-smoke`'s cargo runs; tests replace it (D-2007)
        self.pre_run: Callable[[list[str], Path, float, Path], int] = run_pre_smoke  # `--pre-smoke`'s smoke.sh; tests replace it (D-2028)
        self.smoke_timed_out = False  # the last smoke_main outran its budget (D-1178)
        self.smoke_source = ""  # PRE_SESSION when the last smoke_main used the pre-session result, else "" (D-2028)
        self.smoke_seconds: int | None = None  # how long the last smoke_main's smoke.sh ran, wherever it ran (D-2028)
        self.smoke_pending = False  # the last smoke_main left the smoke running in the background (D-2560)
        self.smoke_at = ""  # the own result's `at` the last collect_own_smoke used, "" when none (D-4180)
        self.smoke_background = os.environ.get(SMOKE_BACKGROUND) == "1"  # run the session's smoke detached (D-2560)
        self.smoke_wait: float = SMOKE_WAIT  # how long one smoke_main waits for the background smoke (D-2560)
        self.monotonic: Callable[[], float] = time.monotonic  # the wait's clock; tests replace it (D-2560)
        self.wait_from = time.monotonic()  # the background wait's start: one SMOKE_WAIT per runner call, retries included
        self.bg_stop: Callable[[], str] = lambda: stop_background_smoke(self.bg_alive, self.sleep)  # tests replace it
        self.bg_start: Callable[[str, Path], int] = start_background_smoke  # tests replace it (D-2560)
        self.bg_alive: Callable[[int], bool] = process_alive  # tests replace it (D-2560)
        self.smoke_ancestry = 0  # kit/runner.json "smoke_ancestry_reuse", set by runner/__main__.py (D-3058); 0 off

    # ---- git plumbing

    def git(self, *args: str, stdin: str | None = None, check: bool = True, env: dict[str, str] | None = None) -> str:
        cmd = ["git", *args]
        if env:
            cmd = ["env", *[f"{k}={v}" for k, v in env.items()], *cmd]
        code, out, err = self._run(cmd, stdin, self.root)
        if check and code != 0:
            raise RuntimeError(f"git {' '.join(args[:3])} failed: {err.strip()[:300]}")
        return out.strip() if code == 0 else ""

    def _fetch(self, ref: str) -> str | None:
        local = f"refs/runner/{ref.replace('/', '-')}"
        code, _, _ = self._run(["git", "fetch", "--quiet", "origin", f"+refs/heads/{ref}:{local}"], None, self.root)
        return self.git("rev-parse", local) if code == 0 else None

    def _show(self, commit: str | None, path: str) -> str | None:
        if not commit:
            return None
        code, out, _ = self._run(["git", "show", f"{commit}:{path}"], None, self.root)
        return out if code == 0 else None

    def _commit(self, parent: str | None, writes: dict[str, str], removes: Iterable[str], message: str) -> str:
        """A commit of parent's tree with files written and removed, built in a private index."""
        with tempfile.TemporaryDirectory() as tmp:
            env = {"GIT_INDEX_FILE": str(Path(tmp) / "index"), **self._identity()}
            self.git("read-tree", *([parent] if parent else ["--empty"]), env=env)
            for path, text in sorted(writes.items()):
                blob = self.git("hash-object", "-w", "--stdin", stdin=text)
                self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}", env=env)
            for path in removes:
                self.git("update-index", "--force-remove", path, env=env)
            tree = self.git("write-tree", env=env)
            parents = ["-p", parent] if parent else []
            return self.git("commit-tree", tree, *parents, "-m", message, env=env)

    def _identity(self) -> dict[str, str]:
        name = self.git("config", "user.name", check=False) or "Ask Hava runner"
        email = self.git("config", "user.email", check=False) or "runner@users.noreply.github.com"
        return {"GIT_AUTHOR_NAME": name, "GIT_AUTHOR_EMAIL": email, "GIT_COMMITTER_NAME": name, "GIT_COMMITTER_EMAIL": email}

    # ---- state and lease

    def read_state(self) -> State:
        """kit/state.json from claude/kit-state, with the lease taken from claude/lease once that ref exists."""
        self.state_head = self._fetch(self.state_ref)
        self.lease_head = self._fetch(self.lease_ref)
        raw = self._show(self.state_head, STATE_FILE)
        if raw is None:
            raise RuntimeError(f"{STATE_FILE} not found on {self.state_ref}")
        self.state_blob = self.git("rev-parse", f"{self.state_head}:{STATE_FILE}")
        state: State = json.loads(raw)
        lease_raw = self._show(self.lease_head, LEASE_FILE)
        if lease_raw is not None:
            doc = json.loads(lease_raw)
            state["lease"] = doc.get("lease")
            state["leases"] = doc.get("leases") if isinstance(doc.get("leases"), dict) else {}
        state.pop("lease_on", None)
        state = st.with_leases_map(state)  # `leases` always present, lane "1" taken from `lease` (D-515)
        self.first_state = self.first_state or json.loads(json.dumps(state))
        self.last_state = state
        return state

    def _lease_seq(self) -> int:
        raw = self._show(self.lease_head, LEASE_FILE)
        return int(json.loads(raw).get("seq", 0)) if raw else 0

    def _state_files(self, new: State, base: State) -> tuple[dict[str, str], list[str]]:
        now = self.clock()
        stamped = dict(new, runner_sha=self.runner_sha, starter=self.starter, updated_at=st.iso(now), lease=None, lease_on=self.lease_ref)
        stamped.pop("leases", None)  # the lanes live in lease.json only, like the lease (D-515)
        pace = self.pacing_line(new) if self.pacing_line else ""
        status = render_status(stamped | {"lease": new.get("lease"), "leases": st.leases_of(new)}, self.progress_markdown(new), now, pace,
                               self.board(now, new))
        writes = {STATE_FILE: json.dumps(stamped, indent=1) + "\n", "STATUS.md": status}
        progress = self._show(self.state_head, "PROGRESS.md") or "# Progress\n"
        line = f"- {st.iso(now)} runner {self.runner_sha[:12]} ({self.starter}): {json.dumps(state_diff(base, new)['tasks'])}"
        paced = (new.get("pacing") or {}).get("last")
        line += (f"; {paced}" if paced and paced != (base.get("pacing") or {}).get("last") else "") + "\n"
        writes["PROGRESS.md"] = progress.rstrip("\n") + "\n" + line
        answers = new_answers(base, new)
        if answers:
            old = self._show(self.state_head, ANSWERS_FILE) or ""
            writes[ANSWERS_FILE] = old + "".join(json.dumps(a, sort_keys=True) + "\n" for a in answers)
        for path in sorted(self.outbox_dir.glob("*.md")) if self.outbox_dir.exists() else []:
            writes[f"outbox/{path.name}"] = path.read_text(encoding="utf-8")
        return writes, []

    def board(self, now: datetime, state: State | None = None) -> Board:
        """The dashboard's readings beside the state (D-1462); each one best effort, never raised."""
        stopped = self.claims_stopped(state, now) if state is not None else ""
        return Board(tuple(self.graph), self._last_run(), self.strict_check(), self._plan_merges(now), stopped)

    def claims_stopped(self, state: State, now: datetime) -> str:
        """`keeper.claims_stopped` over this graph, the recorded nightly, main's head and git's ancestry answer,
        so the keeper and STATUS.md judge with one gate (D-5568); '' without a graph or on any failure."""
        if not self.graph:
            return ""

        def ancestor(older: str, newer: str) -> bool | None:
            return {0: True, 1: False}.get(self._run(["git", "merge-base", "--is-ancestor", older, newer], None, self.root)[0])

        try:
            return keeper.claims_stopped(state, now, keeper.World(list(self.graph), self.read_nightly(), self.main_head(), ancestor))
        except Exception:  # noqa: BLE001  # reason: a dashboard line never stops a state push (D-1462)
            return ""

    def _last_run(self) -> datetime | None:
        """The time of the last kit/runner_log.jsonl line on the state branch (the last cycle that ended)."""
        try:
            lines = (self._show(self.state_head, RUNNER_LOG) or "").strip().splitlines()
            return st.parse(json.loads(lines[-1])["at"]) if lines else None
        except (*BEST_EFFORT_ERRORS, json.JSONDecodeError):
            return None

    def strict_check(self) -> tuple[str, ...]:
        """`gen_prompts.py --check --strict` (about 1.3 s), run once per runner process, which is every
        cycle and every --after: its problem lines when red, () when green or when it could not run (no
        script, a crash). STATUS.md judges them against the state (`status.strict_line`)."""
        if self._strict is None:
            code, out, _ = self._run(["python3", "scripts/gen_prompts.py", "--check", "--strict"], None, self.root)
            problems = tuple(line[6:] for line in out.splitlines() if line.startswith("ERROR "))
            self._strict = problems if code == 1 else ()
        return self._strict

    def _plan_merges(self, now: datetime) -> tuple[str, ...]:
        """Subjects of plan and harness merges on main in the last 24 hours (decision ids in brackets)."""
        since = st.iso(now - status.DAY)
        out = self.git("log", f"--since={since}", "--date=format-local:%H:%MZ", "--format=%cd %s", "refs/runner/main",
                       check=False, env={"TZ": "UTC"})
        return tuple(line[:160] for line in out.splitlines() if PLAN_MERGE.search(line))

    def _trailers(self, what: str) -> str:
        return f"runner: {what}\n\nRunner-Sha: {self.runner_sha}\nRunner-Starter: {self.starter}\n"

    def push_state(self, new: State, base: State) -> bool:
        """Atomic push of claude/kit-state and claude/lease; retry only when nothing but inbox/outbox moved."""
        for _ in range(PUSH_RETRIES):
            writes, removes = self._state_files(new, base)
            state_commit = self._commit(self.state_head, writes, removes, self._trailers("state"))
            lease_doc = {"lease": new.get("lease"), "leases": st.leases_of(new), "seq": self._lease_seq() + 1,
                         "runner_sha": self.runner_sha, "starter": self.starter}
            lease_commit = self._commit(self.lease_head, {LEASE_FILE: json.dumps(lease_doc, indent=1) + "\n"}, [], self._trailers("lease"))
            if self._push_atomic(state_commit, lease_commit):
                self.state_head, self.lease_head = state_commit, lease_commit
                self.state_blob = self.git("rev-parse", f"{state_commit}:{STATE_FILE}")
                self._clear_outbox()
                self.last_state = json.loads(json.dumps(new))
                return True
            if not self._only_side_files_moved():
                return False
        return False

    def update_state(self, transform: Callable[[State], State | None]) -> State | None:
        """Read fresh, transform, push atomically; on a lost race wait a moment and do it again (D-515).

        Up to UPDATE_ATTEMPTS tries with a short random wait between them, so two writers that collide
        do not collide again in step. `transform` gets a fresh copy each time and must re-check its own
        preconditions on it; None from it stops at once. Returns the state pushed (the fresh state when
        the transform changed nothing, with nothing pushed) or None.

        A failed read or push (a fetch or git error) counts as a lost try, never escapes. Unless it
        pushes, it puts the refs it read from back as they were (state and lease heads, blob, last
        state), so a later push_state against an older base is still rejected as a lost race; an
        exception from `transform` (LeaseError) is raised after that restore.
        """
        saved = (self.state_head, self.lease_head, self.state_blob, self.last_state)
        keep = False
        try:
            for attempt in range(UPDATE_ATTEMPTS):
                if attempt:
                    self.sleep(random.uniform(0.5, 2.0) * attempt)
                done, result = self._update_once(transform, attempt)
                if done:
                    keep = result is not None
                    return result
            return None
        finally:
            if not keep:
                self.state_head, self.lease_head, self.state_blob, self.last_state = saved

    def _update_once(self, transform: Callable[[State], State | None], attempt: int) -> tuple[bool, State | None]:
        """One update_state try: (True, pushed state or None) when finished, (False, None) to try again."""
        try:
            fresh = self.read_state()
        except UPDATE_ERRORS as exc:
            self.log.append(f"update_state: read failed on try {attempt + 1} of {UPDATE_ATTEMPTS}: {str(exc)[:200]}")
            return False, None
        new = transform(json.loads(json.dumps(fresh)))
        if new is None:
            return True, None
        if new == fresh:
            return True, fresh
        try:
            if self.push_state(new, fresh):
                return True, new
        except UPDATE_ERRORS as exc:
            self.log.append(f"update_state: push failed on try {attempt + 1} of {UPDATE_ATTEMPTS}: {str(exc)[:200]}")
            return False, None
        self.log.append(f"update_state: lost race {attempt + 1} of {UPDATE_ATTEMPTS}")
        return False, None

    def _push_atomic(self, state_commit: str, lease_commit: str) -> bool:
        if self.dry_run:
            self.log.append(f"dry-run: would push {state_commit[:12]} and {lease_commit[:12]}")
            return True
        refs = [f"{state_commit}:refs/heads/{self.state_ref}", f"{lease_commit}:refs/heads/{self.lease_ref}"]
        code, _, err = self._run(["git", "push", "--atomic", "--porcelain", "origin", *refs], None, self.root)
        if code != 0:
            self.log.append(f"push rejected: {err.strip()[:200]}")
        return code == 0

    def state_refs(self) -> tuple[str | None, str | None]:
        """origin's claude/kit-state and claude/lease heads, fetched now (None for one that cannot be fetched).
        `cycle_with_retries` compares them across a lost-race storm: refs that never moved mean the pushes
        failed for another reason (a token, a rule, the network), which is a strike, not contention (D-3269)."""
        return self._fetch(self.state_ref), self._fetch(self.lease_ref)

    def _only_side_files_moved(self) -> bool:
        """After a rejected push: True (rebase and retry) only if the lease ref and kit/state.json held still."""
        old_lease = self.lease_head
        new_state = self._fetch(self.state_ref)
        if self._fetch(self.lease_ref) != old_lease or new_state is None:
            return False
        if self.git("rev-parse", f"{new_state}:{STATE_FILE}", check=False) != self.state_blob:
            return False
        self.state_head = new_state
        return True

    def _clear_outbox(self) -> None:
        if self.dry_run or not self.outbox_dir.exists():
            return
        for path in self.outbox_dir.glob("*.md"):
            path.unlink()

    def progress_markdown(self, state: State) -> str:
        """`python3 scripts/progress.py --markdown` over this state and kit/nightly.json (governance 6)."""
        nightly = self.read_nightly() or {}
        key = json.dumps([[t.get("id"), t.get("status"), t.get("merged_sha")] for t in state.get("tasks", [])] + [nightly], sort_keys=True)
        if key not in self._progress:
            self._progress[key] = self._run_progress(state, nightly)
        return self._progress[key]

    def _run_progress(self, state: State, nightly: dict[str, Any]) -> str:
        with tempfile.TemporaryDirectory() as tmp:
            state_path, nightly_path = Path(tmp) / "state.json", Path(tmp) / "nightly.json"
            state_path.write_text(json.dumps(state), encoding="utf-8")
            nightly_path.write_text(json.dumps(nightly), encoding="utf-8")
            args = ["python3", "scripts/progress.py", "--state", str(state_path), "--nightly", str(nightly_path), "--markdown"]
            code, out, err = self._run(args, None, self.root)
        tail = (err or out).strip().splitlines()
        return out if code == 0 else f"Progress unavailable: {tail[-1] if tail else f'exit {code}'}"

    # ---- inbox

    def read_inbox(self) -> list[tuple[str, str, str]]:
        listing = self.git("ls-tree", "--name-only", f"{self.state_head}", "inbox/", check=False) if self.state_head else ""
        items = []
        for path in sorted(p for p in listing.splitlines() if p.endswith(".md")):
            outbox_id, text = parse_inbox_file(self._show(self.state_head, path) or "")
            items.append((path.rsplit("/", 1)[-1], outbox_id, text))
        return items

    def ack_inbox(self, file_ids: list[str]) -> None:
        """Move answered files to inbox/done/ on claude/kit-state only (never touches the lease ref)."""
        if not file_ids or self.dry_run:
            return
        for _ in range(PUSH_RETRIES):
            present = [f for f in file_ids if self._show(self.state_head, f"inbox/{f}") is not None]
            if not present:
                return
            writes = {f"inbox/done/{f}": self._show(self.state_head, f"inbox/{f}") or "" for f in present}
            commit = self._commit(self.state_head, writes, [f"inbox/{f}" for f in present], self._trailers("inbox read"))
            code, _, _ = self._run(["git", "push", "--porcelain", "origin", f"{commit}:refs/heads/{self.state_ref}"], None, self.root)
            if code == 0:
                self.state_head = commit
                return
            self.state_head = self._fetch(self.state_ref)

    def read_cycle_log(self) -> list[dict[str, Any]]:
        """kit/runner_log.jsonl's rows at the state head this run last read or wrote; a line that is not a
        JSON object is skipped. `runner/__main__.py` `job_row` reads this job's rows from it (D-3140)."""
        rows = []
        for line in (self._show(self.state_head, RUNNER_LOG) or "").splitlines():
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if isinstance(row, dict):
                rows.append(row)
        return rows

    def write_cycle_log(self, report: dict[str, Any]) -> None:
        """Append the cycle's report (result, log lines, changes) to kit/runner_log.jsonl on
        claude/kit-state, keeping the last 200 lines, so a cycle run where nobody watches the
        session's output (the Actions runner) can still be read afterwards (D-499)."""
        if self.dry_run:
            return
        line = json.dumps({"at": self.clock().isoformat(timespec="seconds"), **report}, sort_keys=True)
        for _ in range(PUSH_RETRIES):
            old = (self._show(self.state_head, RUNNER_LOG) or "").splitlines()
            text = "\n".join([*old[-199:], line]) + "\n"
            commit = self._commit(self.state_head, {RUNNER_LOG: text}, [], self._trailers("cycle log"))
            code, _, _ = self._run(["git", "push", "--porcelain", "origin", f"{commit}:refs/heads/{self.state_ref}"], None, self.root)
            if code == 0:
                self.state_head = commit
                return
            self.state_head = self._fetch(self.state_ref)

    # ---- main, nightly, smoke

    def read_nightly(self) -> dict[str, Any] | None:
        raw = self._show(self.state_head, NIGHTLY_FILE)
        return json.loads(raw) if raw else None

    def main_head(self) -> str:
        return self._fetch("main") or ""

    def in_main(self, sha: str) -> bool | None:
        """Whether the commit is main's head or one of its ancestors (`git merge-base --is-ancestor`, after a
        fresh fetch of main); None when git cannot say, as for a commit this clone does not have (D-551)."""
        main = self.main_head()
        if not main or not sha:
            return None
        code, _, _ = self._run(["git", "merge-base", "--is-ancestor", sha, main], None, self.root)
        return {0: True, 1: False}.get(code)

    def text_at(self, sha: str, path: str) -> str | None:
        """The file's text at that commit, None when no such file is there; raises RuntimeError when this
        clone cannot read the commit, so the owned-files check takes no evidence from it (D-1869)."""
        self.git("cat-file", "-e", f"{sha}^{{commit}}")
        return self._show(sha, path)

    def files_at(self, sha: str, path: str) -> list[str]:
        """The files at or under `path` at that commit, [] when none; raises RuntimeError when this clone
        cannot read the commit (D-1869)."""
        self.git("cat-file", "-e", f"{sha}^{{commit}}")
        return self.git("ls-tree", "-r", "--name-only", sha, "--", path).splitlines()

    def decision_numbers(self) -> set[int] | None:
        """The D-numbers on main's docs/decisions.md (fetched fresh), plus those on the head of every open
        pull request from a `claude/` branch that is not a task branch (a plan or harness change waiting
        to merge, D-1144); claims reserve decision numbers above them all (D-530). None when main's file
        cannot be read or holds no entry, so a bad read never makes a claim hand out D-001 to D-005."""
        numbers = set(st.decision_numbers(self._show(self.main_head() or None, DECISIONS_FILE) or ""))
        return (numbers | self.open_plan_decision_numbers()) if numbers else None

    def open_plan_decision_numbers(self) -> set[int]:
        """D-numbers on the heads of open plan and harness pull requests (`claude/` branches that are not
        task branches), read through the contents API; a request that fails contributes nothing (D-1144).
        T047's claim on October 31 took the block D-1127 to D-1131 while two such pull requests held
        D-1127 and D-1128, numbered above the counter as the interim rule asked; main's highest entry,
        not the counter, set the block, so a plan number only becomes safe once its pull request is open."""
        try:
            pulls = self.gh_json(f"repos/{self.repo}/pulls?state=open&per_page=100")
        except (RuntimeError, ValueError):
            return set()
        found: set[int] = set()
        for pull in pulls if isinstance(pulls, list) else []:
            ref = str((pull.get("head") or {}).get("ref") or "")
            sha = str((pull.get("head") or {}).get("sha") or "")
            if not ref.startswith("claude/") or verify.TASK_BRANCH.match(ref) or not sha:
                continue
            code, out, _ = self._run(["gh", "api", "-H", "Accept: application/vnd.github.raw",
                                      f"repos/{self.repo}/contents/{DECISIONS_FILE}?ref={sha}"], None, self.root)
            if code == 0:
                found |= set(st.decision_numbers(out or ""))
        return found

    def plan_evidence(self, task_id: str, prompt: str, since: str) -> dict[str, Any] | None:
        """What `--requeue --plan-fix` checks on main (D-677): main's head (fetched fresh) and main's
        commit at `since`, the start of the task's last attempt (cycle.plan_since; `git rev-list -1
        --first-parent --before`), with, at each, the task's plan fingerprint (verify.plan_fingerprint),
        the task's own `decisions` list (verify.task_decisions) and the D-numbers of docs/decisions.md.
        None when git cannot read main or finds no commit of main by then."""
        head = self.main_head()
        if not head:
            return None
        code, out, _ = self._run(["git", "rev-list", "-1", "--first-parent", f"--before={since}", head], None, self.root)
        base = out.strip() if code == 0 else ""
        if not base:
            return None
        then, now = self._plan_at(base, task_id, prompt), self._plan_at(head, task_id, prompt)
        return {"since": since, "base": base, "head": head, **{f"{k}_then": v for k, v in then.items()},
                **{f"{k}_now": v for k, v in now.items()}}

    def _plan_at(self, commit: str, task_id: str, prompt: str) -> dict[str, Any]:
        """At one commit of main (D-677): the task's plan fingerprint (`plan`), its `decisions` list in
        kit/tasks.json (`task_decisions`) and the D-numbers of docs/decisions.md (`decisions`)."""
        tasks = self._show(commit, TASKS_FILE)
        return {"plan": verify.plan_fingerprint(tasks, self._show(commit, prompt), task_id),
                "task_decisions": verify.task_decisions(tasks, task_id),
                "decisions": sorted(set(st.decision_numbers(self._show(commit, DECISIONS_FILE) or "")))}

    def smoke_main(self) -> tuple[bool, str]:
        """bash scripts/smoke.sh in a detached worktree of main's head (the runner's own tool run), at the
        fixed `smoke_tree_dir` and building into `smoke_target_dir` with pinned mtimes (D-1890). When this job's
        `--pre-smoke` step already ran it on this very head, its result is the smoke's instead (D-2028). Otherwise,
        in an Actions job with SMOKE_BACKGROUND set, the smoke runs detached (`_background_smoke`, D-2560)."""
        head = self.main_head()
        if self.dry_run:
            self.log.append(f"dry-run: smoke test not run on {head[:12]}")
            return True, head
        self.smoke_timed_out, self.smoke_source, self.smoke_seconds, self.smoke_pending = False, "", None, False
        pre, paths = self._pre_smoke_for(head)
        if pre is not None:
            return self._use_pre_smoke(pre, head, paths)
        if self.smoke_background and job_id():
            return self._background_smoke(head)
        tree, began = smoke_tree_dir(), time.monotonic()  # before the try: a seed or pin timeout still has a start
        self._drop_smoke_tree(tree)
        self.git("worktree", "add", "--detach", str(tree), head)
        try:
            self._seed_smoke_target(tree)
            self._pin_smoke_tree(tree)
            code, out, err = self._run(["bash", "scripts/smoke.sh"], None, tree)
        except subprocess.TimeoutExpired:
            # A smoke test that outruns the budget is not a crash and not a verdict on main: the
            # cycle notes it (never a D-498 strike) and the next run tries again (D-1178).
            code, out, err = 124, "", f"smoke timed out after {SMOKE_TIMEOUT} seconds"
            self.smoke_timed_out = True
        finally:
            self._drop_smoke_tree(tree)
            _mark_smoke_ran()
        self.smoke_seconds = round(time.monotonic() - began)
        tail = (out + err).strip().splitlines()
        self.log.append(f"smoke on {head[:12]}: exit {code}; {tail[-1] if tail else ''}")
        return code == 0, head

    def _pre_smoke_for(self, head: str) -> tuple[dict[str, Any] | None, list[str] | None]:
        """The pre-session smoke's result (SMOKE_PRE, D-2028) when it is for `head` and was written by this very
        job (`job_id`, never "" here), else None and, inside Actions, a log line saying why the smoke runs here.
        A plan-half result comes with its plan-only paths once `_plan_half_check` accepts it at use; a discarded
        one is None, so `smoke_main` goes on to the full smoke (D-5682, D-5793)."""
        pre, why = _pre_result(head)
        if pre is None and job_id():
            self.log.append(f"{why}: the smoke runs here")
        if pre is None or "plan_half_of" not in pre:
            return pre, None
        paths = self._plan_half_check(pre, head)
        return (pre, paths) if paths is not None else (None, None)

    def own_smoke_for(self, head: str) -> bool:
        """Whether this job has its own smoke to judge `head` by (D-2560): a pre-session or background result for
        `head` from this job (`_pre_result`), or a background smoke of this job still running, for any head. The
        start routine then never reuses a green recorded elsewhere: a red of its own is judged, and a running smoke
        is collected or stopped (`_background_smoke`) before anything is claimed beside it."""
        if self.dry_run or not job_id():
            return False
        bg = _read_json(smoke_target_dir().parent / SMOKE_BG) or {}
        alive = bg.get("job") == job_id() and isinstance(bg.get("pid"), int) and self.bg_alive(bg["pid"])
        return _pre_result(head)[0] is not None or alive  # alive first: a smoke that writes and ends between is seen

    def yield_own_smoke(self, head: str) -> bool:
        """Stop this job's background smoke of `head` while it still runs with no result, because a green another lane
        recorded on `head` passes the reuse in full (the caller, `cycle._start_smoke`, judged that first; D-3058): True
        when stopped, its record gone. False, and nothing stopped or kept from judgment, when there is no such smoke or
        it has a result, also one written while it was being stopped: a finished own result is always judged."""
        if self.dry_run or not job_id():
            return False
        base = smoke_target_dir().parent
        bg = _read_json(base / SMOKE_BG) or {}
        pid = bg.get("pid")
        if bg.get("job") != job_id() or bg.get("sha") != head or not isinstance(pid, int) or not self.bg_alive(pid):
            return False
        if _pre_result(head)[0] is not None:
            return False
        how = self.bg_stop()
        if _pre_result(head)[0] is not None:
            return False
        for name in (SMOKE_BG, SMOKE_BG_CHILD):
            (base / name).unlink(missing_ok=True)
        self.log.append(f"the background smoke of {head[:12]} {how}: a green smoke another lane recorded on it stands (D-3058)")
        return True

    def own_smoke_state(self, head: str) -> dict[str, Any] | None:
        """This job's own smoke whatever its SHA (D-4180), or None when there is none or this job already has a result
        for `head` itself (`_pre_result`, judged by the start routine as before): {sha, pid, alive, result}. `sha` is
        its background smoke's (SMOKE_BG, this job's) when recorded, else its pre-session result's; `pid` that
        background smoke's or None; `alive` whether it still runs (read first, so a smoke that writes and ends
        between is seen); `result` its finished result (SMOKE_PRE: `_pre_result`'s job check, the SHA check only
        against `sha`) or None. `cycle._start_smoke` keeps it when its SHA is a qualifying ancestor of `head`."""
        if self.dry_run or not job_id() or _pre_result(head)[0] is not None:
            return None
        bg = _read_json(smoke_target_dir().parent / SMOKE_BG) or {}
        pid = bg.get("pid") if bg.get("job") == job_id() and isinstance(bg.get("pid"), int) else None
        alive = pid is not None and self.bg_alive(pid)
        pre = _read_json(smoke_target_dir().parent / SMOKE_PRE) or {}
        sha = str(bg.get("sha") or "") if pid is not None else str(pre.get("sha") or "")
        result = _pre_result(sha)[0] if sha else None
        if not sha or (pid is None and result is None):
            return None
        return {"sha": sha, "pid": pid, "alive": alive, "result": result}

    def collect_own_smoke(self, own: dict[str, Any]) -> tuple[bool, str]:
        """The verdict of this job's own smoke of an ancestor (`own_smoke_state`, D-4180), with `smoke_main`'s flags:
        its finished result is used as `_use_pre_smoke` does; one still running is waited for by
        `_await_background` itself (`smoke_pending` while it runs on past this call's wait); one that ended with no
        result is `_background_lost`. `smoke_at` is the used result's own `at`, else ""."""
        sha, pid, result = str(own["sha"]), own.get("pid"), own.get("result")
        self.smoke_timed_out, self.smoke_source, self.smoke_seconds, self.smoke_pending = False, "", None, False
        if result is None and isinstance(pid, int) and own.get("alive"):
            ok, _ = self._await_background(sha, pid)
            result = None if self.smoke_pending else _pre_result(sha)[0]
        elif result is not None:
            ok, _ = self._use_pre_smoke(result, sha)
        else:
            ok, _ = self._background_lost(sha)
        self.smoke_at = str(result.get("at") or "") if result is not None else ""
        return ok, sha

    def main_first_parents(self, head: str, count: int) -> list[str] | None:
        """`main`'s first-parent history from `head`, at most `count` commits, newest first (`git rev-list
        --first-parent`; the commits must be local, as after `main_head`); None when git cannot say (D-3058)."""
        code, out, _ = self._run(["git", "rev-list", "--first-parent", f"--max-count={count}", head], None, self.root)
        rows = out.split() if code == 0 else []
        return rows if rows and rows[0] == head else None

    def settle_background_smoke(self, head: str) -> None:
        """Stop this job's background smoke when it runs for another head than `head` (`bg_stop`), before the start
        routine judges a reuse (D-2560): a green another lane recorded on `head` can then stand, and nothing is
        ever claimed beside a running smoke, since a smoke for `head` itself still makes `own_smoke_for` true.
        D-4180: `cycle._start_smoke` keeps a smoke of a qualifying ancestor by returning before it calls this."""
        if self.dry_run or not job_id():
            return
        bg = _read_json(smoke_target_dir().parent / SMOKE_BG) or {}
        pid = bg.get("pid")
        if bg.get("job") == job_id() and bg.get("sha") != head and isinstance(pid, int) and self.bg_alive(pid):
            self.log.append(f"the background smoke of {str(bg.get('sha'))[:12]} {self.bg_stop()}: main is now {head[:12]}")

    def _background_smoke(self, head: str) -> tuple[bool, str]:
        """The session's smoke of `head`, detached (D-2560): this job's background smoke for `head` (SMOKE_BG) if it
        still runs, else a new one (`bg_start`, which also marks SMOKE_RAN so the cache is saved); then wait up to
        `smoke_wait` for its result. A result is used as a pre-session one is (source BACKGROUND); still running is
        `smoke_pending` (no verdict, nothing recorded, the session calls the runner again); one for an older head
        still running is stopped first (`bg_stop`), never run beside the new one in the one smoke tree and database;
        one that ended with no result is `smoke_timed_out` (no verdict, as D-1178). A smoke of a qualifying ancestor
        never reaches this stop: `cycle._start_smoke` collects it first (`collect_own_smoke`, D-4180)."""
        bg = _read_json(smoke_target_dir().parent / SMOKE_BG) or {}
        pid = bg.get("pid") if bg.get("job") == job_id() and isinstance(bg.get("pid"), int) else None
        alive = pid is not None and self.bg_alive(pid)
        if alive and bg.get("sha") != head:
            self.log.append(f"the background smoke of {str(bg.get('sha'))[:12]} {self.bg_stop()}: main is now {head[:12]}")
            bg, alive = {}, False
        if not alive and bg.get("sha") == head and pid is not None:
            pre, _ = _pre_result(head)  # it may have written its result just before it ended
            return self._use_pre_smoke(pre, head) if pre is not None else self._background_lost(head)
        if pid is None or not alive:
            (smoke_target_dir().parent / SMOKE_BG_CHILD).unlink(missing_ok=True)
            pid = self._start_background(head)
            _write_json(smoke_target_dir().parent / SMOKE_BG, {"sha": head, "job": job_id(), "pid": pid, "at": _utc_now()})
            _mark_smoke_ran()
            self.log.append(f"smoke on {head[:12]}: started in the background (pid {pid})")
        return self._await_background(head, pid)

    def _await_background(self, head: str, pid: int) -> tuple[bool, str]:
        """Wait for the background smoke's result for `head` until `smoke_wait` after `wait_from` (when this env, one
        runner call, began), so a lost-race retry in the same call never waits a second time (D-2560)."""
        deadline = self.wait_from + self.smoke_wait
        while True:
            alive = self.bg_alive(pid)
            pre, _ = _pre_result(head)
            if pre is not None:
                return self._use_pre_smoke(pre, head)
            if not alive:
                return self._background_lost(head)
            if self.monotonic() >= deadline:
                self.smoke_pending = True
                self.log.append(f"smoke on {head[:12]}: still running in the background ({round(self.smoke_wait)} s per runner call)")
                return False, head
            self.sleep(min(SMOKE_POLL, max(0.0, deadline - self.monotonic())))

    def _background_lost(self, head: str) -> tuple[bool, str]:
        """The background smoke of `head` ended without a result: no verdict, recorded as a timeout (D-1178, D-2560)."""
        self.smoke_timed_out = True
        (smoke_target_dir().parent / SMOKE_BG).unlink(missing_ok=True)
        self.log.append(f"smoke on {head[:12]}: exit 124; the background smoke ended without a result")
        return False, head

    def _use_pre_smoke(self, pre: dict[str, Any], head: str, paths: list[str] | None = None) -> tuple[bool, str]:
        """smoke_main's verdict from the pre-session result (D-2028): green only on exit 0; a timeout at its
        PRE_SMOKE_TIMEOUT sets `smoke_timed_out` as an in-session one does (D-1178, D-1970). Its `last` line is
        redacted again (`_redact_gate_row`) before it reaches the log. A plan-half result (`plan_half_of`, D-5682)
        is used only once `_plan_half_check` accepts it (`paths` when the caller already did), and `smoke_source`
        then adds "plan half of <base>"; a discarded one is `smoke_pending`: no verdict, nothing recorded (D-5793)."""
        if "plan_half_of" in pre and paths is None:
            paths = self._plan_half_check(pre, head)
            if paths is None:
                self.smoke_pending = True
                return False, head
        code, timed_out, seconds = int(pre["exit"]), pre.get("timed_out") is True, pre.get("seconds")
        source = BACKGROUND if pre.get("source") == BACKGROUND else PRE_SESSION
        where = "this job's --pre-smoke step" if source == PRE_SESSION else "this session's background smoke"
        half = str(pre["plan_half_of"]) if paths is not None else ""
        self.smoke_timed_out, self.smoke_source = timed_out, f"{source}, {PLAN_HALF} {half}" if half else source
        self.smoke_seconds = seconds if isinstance(seconds, int) and not isinstance(seconds, bool) else None
        last = _redact_gate_row(str(pre.get("last") or ""))[:300]
        self.log.append(_plan_half_line(half, head, paths or [], code, last, self.smoke_seconds) if half else
                        f"smoke on {head[:12]}: exit {code}; {last} ({source}, {self.smoke_seconds} s, {where})")
        return code == 0 and not timed_out, head

    def pre_smoke(self) -> str:
        """`python3 -m runner --pre-smoke` (D-2028): the start routine's smoke itself, before the session where no
        600-second Bash call caps it: `_drop_smoke_tree`, the fixed `smoke_tree_dir` at main's head (the checkout's
        `origin/main`, as `warm_smoke`), `_seed_smoke_target`, `_pin_smoke_tree`, then `bash scripts/smoke.sh`
        through `pre_run` within PRE_SMOKE_TIMEOUT. Any old result is removed first; the new one (`write_pre_smoke`:
        sha, ok, timed_out, exit, seconds, at, job, last) is what `smoke_main` uses for the same head and job.
        Its output goes to SMOKE_PRE_LOG. Leaves SMOKE_RAN only on a timeout (the warm-up step before it judges
        a finished build, D-2007); writes no state, lease or log on claude/kit-state; returns the line to print.
        Started by `_background_smoke` (PRE_SMOKE_HEAD set) it smokes that head and marks its result BACKGROUND;
        in the step, when kit/state.json as read into PRE_SMOKE_STATE already records a green run the start routine
        may reuse for the head (`st.reusable_smoke`), it runs nothing and writes no result (D-2560). D-5682: when
        `plan_half_for` finds a base (the step: the state and PRE_SMOKE_NIGHTLY's nightly; a background start: its
        PRE_SMOKE_BASE) it runs `smoke.sh --plan-half` instead and the result carries `plan_half_of` and `plan_half_at`."""
        pinned = os.environ.get(PRE_SMOKE_HEAD, "")
        head = pinned if SHA.match(pinned) else self._checkout_main()
        if self.dry_run or not head or not job_id():
            why = "dry-run" if self.dry_run else "no main head" if not head else "no Actions job to tie it to"
            return f"pre-session smoke not run on {head[:12]}: {why}"
        tree, out = smoke_tree_dir(), smoke_target_dir().parent / SMOKE_PRE_LOG
        for old in (smoke_target_dir().parent / SMOKE_PRE, out):
            old.unlink(missing_ok=True)
        reused = "" if pinned else self._reusable_line(head)
        if reused:
            return reused
        half = _pinned_base() if pinned else self._step_plan_half(head)
        self._drop_smoke_tree(tree)
        self.git("worktree", "add", "--detach", str(tree), head)
        try:
            self._seed_smoke_target(tree)
            self._pin_smoke_tree(tree)
            code, timed_out, seconds = self._pre_smoke_run(tree, out, half is not None)
        finally:
            self._drop_smoke_tree(tree)
        return self._record_pre_smoke(head, code, timed_out, seconds, out, BACKGROUND if pinned else "", half)

    def _reusable_line(self, head: str) -> str:
        """The step's line when the state it read (PRE_SMOKE_STATE) records a green smoke on `head` that the start
        routine may reuse (`st.reusable_smoke`, D-2560) or a real green on an ancestor it may stand on
        (`_ancestry_line`, D-3058), else "" (no file, an unreadable one, nothing reusable)."""
        path = os.environ.get(PRE_SMOKE_STATE, "")
        state = _read_json(Path(path)) if path else None
        kept = st.reusable_smoke(state, head, self.clock()) if state is not None else None
        if kept is None:
            return self._ancestry_line(state, head) if state is not None else ""
        since = str(kept.get("reused") or kept.get("at"))
        return f"pre-session smoke skipped on {head[:12]}: a green smoke of this head is recorded ({since}); the session reuses it"

    def _warm_reuse_line(self, head: str) -> str:
        """`_reusable_line` for the warm-up (D-4281): any error reading the state, such as a JSON object whose field
        has the wrong type, gives "" so the warm-up builds exactly as it did before it read the state (D-4301)."""
        try:
            return self._reusable_line(head)
        except Exception:  # noqa: BLE001  # reason: a bad state file must never stop the warm-up (D-4301)
            return ""

    def _ancestry_line(self, state: State, head: str) -> str:
        """The step's line when `st.ancestry_smoke` finds a real green on an ancestor of `head` at most `smoke_ancestry`
        first-parent commits back with only DONE tasks' squash merges (D-3058) or merges whose identical tree passed
        `Ci`, `Twin` and `Ally` (`green_twin_tree`, D-3156) since, else "" (off, git, the API or the state unreadable,
        nothing found). The session's start routine still checks the nightly and `main`'s checks."""
        if self.smoke_ancestry < 1:
            return ""
        try:
            chain = self.main_first_parents(head, self.smoke_ancestry + 1) or []
            found = (st.ancestry_smoke(state, chain, st.done_merges(state), self.clock(), self.smoke_ancestry,
                                       self.green_twin_tree) if chain else None)
        except Exception:  # noqa: BLE001  # reason: an odd state or git failure only means the step smokes (D-3058)
            return ""
        if found is None:
            return ""
        base, run = found
        return (f"pre-session smoke skipped on {head[:12]}: the green smoke of {base[:12]} ({run.get('at')}), "
                f"{chain.index(base)} proven merge(s) back, stands for it (D-3058, D-3156); the session reuses it")

    def plan_diff(self, sha: str) -> list[str] | None:
        """A commit's first-parent diff (D-5682), `git diff --no-renames --name-only <sha>^1 <sha>`: its paths, or
        None when git cannot say (a root commit, a commit this clone does not have)."""
        code, out, _ = self._run(["git", "diff", "--no-renames", "--name-only", f"{sha}^1", sha], None, self.root)
        return [row for row in out.splitlines() if row.strip()] if code == 0 else None

    def plan_half_for(self, state: State | None, head: str,
                      nightly: dict[str, Any] | None) -> tuple[str, dict[str, Any], list[str]] | None:
        """`st.plan_half_base` for `head` (D-5682) over `main_first_parents(head, smoke_ancestry + 1)`, `done_merges`,
        `green_twin_tree` and `plan_diff` at `clock()`, refused when `nightly` is for a commit from the head to the
        base, both included, and not a success, or `main_checks_green` is False on one (`cycle._head_doubted`'s
        rule). None, the full smoke, for no state, no nightly (None: unreadable), `smoke_ancestry` 0, a doubt or any
        error."""
        if self.smoke_ancestry < 1 or state is None or nightly is None:
            return None
        try:
            chain = self.main_first_parents(head, self.smoke_ancestry + 1) or []
            found = (st.plan_half_base(state, chain, st.done_merges(state), self.clock(), self.smoke_ancestry,
                                       self.green_twin_tree, self.plan_diff) if chain else None)
            if found is None:
                return None
            doubted = any((nightly.get("sha") == c and nightly.get("conclusion") != "success")
                          or self.main_checks_green(c) is False for c in chain[: chain.index(found[0]) + 1])
        except Exception:  # noqa: BLE001  # reason: an odd state, git or API failure only means the full smoke (D-5682)
            return None
        return None if doubted else found

    def _step_plan_half(self, head: str) -> tuple[str, str, list[str] | None] | None:
        """The pre-smoke step's plan-half base for `head` (D-5682): `plan_half_for` over the state it read
        (PRE_SMOKE_STATE) and the nightly (PRE_SMOKE_NIGHTLY; missing or unreadable: none, the full smoke)."""
        state_path, nightly_path = os.environ.get(PRE_SMOKE_STATE, ""), os.environ.get(PRE_SMOKE_NIGHTLY, "")
        state = _read_json(Path(state_path)) if state_path else None
        found = self.plan_half_for(state, head, _read_json(Path(nightly_path)) if nightly_path else None)
        return (found[0], str(found[1].get("at") or ""), found[2]) if found is not None else None

    def _start_background(self, head: str) -> int:
        """`bg_start` for `head` (D-2560), with the plan-half base (`_fresh_plan_half`, D-5682) in PRE_SMOKE_BASE only
        around the call, so no later `bg_start` (the hand-in's full smoke, D-3530) ever inherits it."""
        os.environ.pop(PRE_SMOKE_BASE, None)
        found = self._fresh_plan_half(head)
        if found is None:
            return self.bg_start(head, self.root)
        os.environ[PRE_SMOKE_BASE] = f"{found[0]} {found[1].get('at')}"
        try:
            pid = self.bg_start(head, self.root)
        finally:
            os.environ.pop(PRE_SMOKE_BASE, None)
        self.log.append(f"smoke on {head[:12]}: the plan half of {found[0][:12]} runs ({len(found[2])} plan and docs paths)")
        return pid

    def _fresh_plan_half(self, head: str) -> tuple[str, dict[str, Any], list[str]] | None:
        """`plan_half_for` over a fresh `read_state` and its nightly, the cached heads, blob and states put back as
        they were (as `_holds_lease` does); None when off or on any read error (D-5682)."""
        if self.smoke_ancestry < 1:
            return None
        saved = (self.state_head, self.lease_head, self.state_blob, self.last_state, self.first_state)
        try:
            state, nightly = self.read_state(), self.read_nightly() or {}
        except Exception:  # noqa: BLE001  # reason: an unreadable state only means the full smoke (D-5682)
            return None
        finally:
            self.state_head, self.lease_head, self.state_blob, self.last_state, self.first_state = saved
        return self.plan_half_for(state, head, nightly)

    def _plan_half_check(self, pre: dict[str, Any], head: str) -> list[str] | None:
        """At use (D-5793): a plan-half result's plan-only paths when `plan_half_for`, over the state at `state_head`
        (no new fetch) and `read_nightly`, still finds its base `plan_half_of` with that base's real green `at` equal
        to `plan_half_at`; else None after `_discard_plan_half`. Any error or missing field discards it."""
        base, at = pre.get("plan_half_of"), pre.get("plan_half_at")
        found = None
        if isinstance(base, str) and SHA.match(base) and isinstance(at, str) and at:
            try:
                raw = self._show(self.state_head, STATE_FILE) if self.state_head else None
                found = self.plan_half_for(json.loads(raw) if raw else None, head, self.read_nightly() or {})
            except Exception:  # noqa: BLE001  # reason: an unreadable state discards the result (D-5793)
                found = None
        if found is not None and found[0] == base and str(found[1].get("at")) == at:
            return found[2]
        self._discard_plan_half(head, str(base))
        return None

    def _discard_plan_half(self, head: str, base: str) -> None:
        """Drop a plan-half result of `head` (D-5793): stop this job's background smoke when SMOKE_BG names `head`
        (`bg_stop`; its records go), remove SMOKE_PRE and log one line. Never a verdict, never red."""
        target = smoke_target_dir().parent
        bg = _read_json(target / SMOKE_BG) or {}
        if bg.get("job") == job_id() and bg.get("sha") == head:
            self.bg_stop()
            for name in (SMOKE_BG, SMOKE_BG_CHILD):
                (target / name).unlink(missing_ok=True)
        (target / SMOKE_PRE).unlink(missing_ok=True)
        self.log.append(f"smoke on {head[:12]}: the plan-half result on {base[:12]} is discarded (its base no longer "
                        f"stands: too old, doubted, red main or unreadable); the full smoke runs")

    def _pre_smoke_run(self, tree: Path, out: Path, half: bool = False) -> tuple[int, bool, int]:
        """smoke.sh (with `--plan-half` when `half`, D-5682) through `pre_run` in `tree`: (exit, timed out, seconds);
        a timeout is exit 124 as in-session."""
        began, args = time.monotonic(), ["bash", "scripts/smoke.sh", *(["--plan-half"] if half else [])]
        try:
            code, timed_out = self.pre_run(args, tree, PRE_SMOKE_TIMEOUT, out), False
        except subprocess.TimeoutExpired:
            code, timed_out = 124, True
            _mark_smoke_ran()  # it may have been compiling: keep it, as D-2007 keeps a warm-up that timed out
        return code, timed_out, round(time.monotonic() - began)

    def _record_pre_smoke(self, head: str, code: int, timed_out: bool, seconds: int, out: Path, source: str = "",
                          half: tuple[str, str, list[str] | None] | None = None) -> str:
        """Write the pre-session result (D-2028) with the output's last line, redacted as a gate row is
        (`_redact_gate_row`, since it reaches the runner log), `source` when it is a background smoke's (D-2560)
        and, for a plan half, `plan_half_of` and `plan_half_at` (`half`: base, its real green's `at`, the plan-only
        paths when known, D-5682); return the line to print."""
        try:
            rows = out.read_text(encoding="utf-8", errors="replace").strip().splitlines()
        except OSError:
            rows = []
        last = f"smoke timed out after {PRE_SMOKE_TIMEOUT} seconds" if timed_out else _redact_gate_row(rows[-1] if rows else "")
        write_pre_smoke({"sha": head, "ok": code == 0 and not timed_out, "timed_out": timed_out, "exit": code,
                         "seconds": seconds, "at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                         "job": job_id(), "last": last[:300], **({"source": source} if source else {}),
                         **({"plan_half_of": half[0], "plan_half_at": half[1]} if half else {})})
        if half and half[2] is not None:
            return _plan_half_line(half[0], head, half[2], code, last[:300], seconds)
        return f"pre-session smoke on {head[:12]}{f' ({PLAN_HALF} {half[0][:12]})' if half else ''}: exit {code}; {last[:300]}; {seconds} s"

    def _checkout_main(self) -> str:
        """main's head as the checkout has it (`origin/main`, else HEAD), with no fetch: the steps before the
        session have no token (D-2007, D-2028)."""
        return self.git("rev-parse", "--verify", "--quiet", "origin/main^{commit}", check=False) or self.git("rev-parse", "HEAD", check=False)

    def warm_smoke(self) -> str:
        """`python3 -m runner --warm-smoke` (D-2007): the smoke's own preparation (the fixed `smoke_tree_dir` at
        main's head, `_seed_smoke_target`, `_pin_smoke_tree` with its manifest) and then only the smoke's
        compile steps (`warm_commands`), within WARM_TIMEOUT, so the session's smoke, which pins the same
        content to the same times, finds the artifacts fresh. main's head is the checkout's `origin/main`
        (no fetch: the step has no token). Leaves SMOKE_RAN, so the cache is saved, only when the compile
        made progress (`_warm_build`); writes no state, lease or log on claude/kit-state; returns the line to print.
        When the state read into PRE_SMOKE_STATE lets the pre-session step reuse a recorded smoke for the head
        (`_reusable_line`, the same rule and `smoke_ancestry` as that step) it builds nothing: no worktree, seed,
        pin, cargo or SMOKE_RAN (D-4281)."""
        head = self._checkout_main()
        if self.dry_run or not head:
            return f"dry-run: smoke warm-up not run on {head[:12]}" if self.dry_run else "smoke warm-up skipped: no main head"
        reused = self._warm_reuse_line(head)
        if reused:
            return f"smoke warm-up skipped on {head[:12]}: {reused.split(': ', 1)[-1]}"
        tree, start, built = smoke_tree_dir(), time.monotonic(), False
        self._drop_smoke_tree(tree)
        self.git("worktree", "add", "--detach", str(tree), head)
        try:
            self._seed_smoke_target(tree)
            self._pin_smoke_tree(tree)
            done, built = self._warm_build(tree, start + WARM_TIMEOUT)
        finally:
            self._drop_smoke_tree(tree)
            if built:
                _mark_smoke_ran()
        saved = "cache marked for saving" if built else "nothing new to cache"
        return f"smoke warm-up on {head[:12]}: {done or 'nothing to build'}; {round(time.monotonic() - start)} s, {saved}"

    def _warm_build(self, tree: Path, deadline: float) -> tuple[str, bool]:
        """Each of `warm_commands` in turn, a red one not stopping the next (a clippy warning must not keep
        the test build cold); the first to outrun `deadline` ends the warm-up. Returns the `<step> <exit>`
        items and whether the build is worth saving: the cargo commands took at least WARM_SAVE_SECONDS and
        one of them exited 0 or ran out of time (a timeout that compiled for that long made progress)."""
        done: list[str] = []
        cargo_s, progress = 0.0, False
        for cmd in warm_commands(tree):
            left, began = deadline - time.monotonic(), time.monotonic()
            try:
                if left <= 0:
                    raise subprocess.TimeoutExpired(cmd, 0)
                code = self.warm_run(cmd, tree, left)
                done.append(f"{cmd[1]} exit {code}")
                progress = progress or (cmd[0] == "cargo" and code == 0)
            except subprocess.TimeoutExpired:
                done.append(f"{cmd[1]} timed out (budget {WARM_TIMEOUT} s)")
                progress = progress or cmd[0] == "cargo"
                break
            finally:
                cargo_s += time.monotonic() - began if cmd[0] == "cargo" else 0.0
        return ", ".join(done), progress and cargo_s >= WARM_SAVE_SECONDS

    def _drop_smoke_tree(self, tree: Path) -> None:
        """Remove the smoke worktree, and anything a crashed run left at its fixed path, so `worktree add` works."""
        self.git("worktree", "remove", "--force", str(tree), check=False)
        shutil.rmtree(tree, ignore_errors=True)
        self.git("worktree", "prune", check=False)

    def _pin_smoke_tree(self, tree: Path) -> None:
        """`pin_smoke_mtimes` on the smoke worktree; on any failure `stamp_tree_now` (no manifest, a full build)."""
        manifest = smoke_target_dir() / SMOKE_MTIMES
        self.log.append(f"smoke mtimes: manifest {manifest}, {len(_read_mtimes(manifest))} entries loaded")
        code, index, err = self._run(["git", "ls-files", "-s", "-z"], None, tree)
        try:
            if code != 0:
                raise OSError(err.strip()[-200:] or f"git ls-files exit {code}")
            fresh = pin_smoke_mtimes(tree, index, manifest, time.time_ns())
        except (OSError, ValueError) as exc:
            self.log.append(f"smoke mtimes not pinned, all new: {exc}")
            try:
                stamp_tree_now(tree, manifest)
            except OSError as again:
                self.log.append(f"smoke tree not stamped: {again}")
            return
        self.log.append(f"smoke mtimes: {fresh} new or changed paths")

    def _seed_smoke_target(self, tree: Path) -> None:
        """When the smoke target has no dependency builds yet (the first smoke after D-1890, or a cache entry
        without it), copy the worker build's dependency artifacts into it, so the smoke compiles only the
        members and fits SMOKE_TIMEOUT. Skipped, and logged, when the disk is short; never fails the smoke."""
        smoke, debug = smoke_target_dir(), smoke_target_dir().parent / "debug"
        if any((smoke / "debug" / "deps").glob("*")) or not (debug / "deps").is_dir():
            return
        code, out, _ = self._run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline"], None, tree)
        try:
            members = _member_names(json.loads(out)) if code == 0 else set()
            entries = seed_files(debug, members) if members else []
            need, free = _tree_size(entries), shutil.disk_usage(smoke.parent).free
            self.log.append(f"smoke target seed: {len(entries)} entries, {need >> 20} MB, {free >> 20} MB free")
            if entries and free > need + SEED_MARGIN:
                (smoke / SMOKE_MTIMES).unlink(missing_ok=True)
                copy_seed(debug, smoke / "debug", entries)
        except (OSError, ValueError, KeyError, TypeError) as exc:
            self.log.append(f"smoke target not seeded: {exc}")

    def main_checks_green(self, head: str) -> bool | None:
        """True when `Ci`, `Twin` and `Ally` all concluded success for that commit of main; False when
        any of them failed; None when a required check is missing or still running (REST, read only).

        A squash commit on main carries no check runs of its own (the check workflows run on pushes to
        `claude/**` and `dependabot/**` only, D-1087), so the verdict is read from the merged pull
        request's head, which GitHub lists for the commit; a direct read of the commit comes first for a
        commit that has them."""
        verdict = self._required_checks(head)
        if verdict is not None:
            return verdict
        try:
            pulls = self.gh_json(f"repos/{self.repo}/commits/{head}/pulls")
        except RuntimeError as exc:
            self.log.append(f"pulls for {head[:12]} unreadable: {exc}")
            return None
        merged = [p for p in pulls if str(p.get("merge_commit_sha") or "") == head and p.get("merged_at")]
        if not merged:
            return None
        return self._required_checks(str(merged[0]["head"]["sha"]))

    def green_twin_tree(self, sha: str) -> bool:
        """Whether a commit on `main` is already proven green for the smoke's ancestry reuse (D-3156): exactly one
        merged pull request names `sha` as its merge commit (`commits/<sha>/pulls`), that PR's head has the identical
        tree (`git/commits/<sha>`'s `tree.sha`, both read through REST) and every run of `Ci`, `Twin` and `Ally` on that
        head, re-runs included (`filter=all`; the default `latest` hides an earlier red), made by GitHub Actions
        (`app.slug` "github-actions", so no other app's run of the same name counts), concluded success, at least
        one of each (`verify.check_done`'s rule, as for a DONE task). The check
        workflows run on pushes only, so `main`'s own commits carry no runs; an up-to-date PR's squash commit has its
        head's tree. False on anything else: no or several such PRs, a tree that differs (the PR was behind `main`),
        a missing, failed, cancelled or running check, a check-run list longer than one page, any API error."""
        try:
            head = self._merged_pr_head(sha)
            if not head:
                return False
            trees = [self._tree_sha(c) for c in (sha, head)]
            answer = self.gh_json(f"repos/{self.repo}/commits/{head}/check-runs?per_page=100&filter=all")
            runs = answer["check_runs"]
            if int(answer.get("total_count", len(runs))) > len(runs) or not all(isinstance(r, dict) for r in runs):
                return False
            checks = [{"name": r.get("name"), "sha": r.get("head_sha"), "conclusion": r.get("conclusion")}
                      for r in runs if _actions_run(r)]
        except (RuntimeError, ValueError, KeyError, TypeError, AttributeError) as exc:
            self.log.append(f"identical-tree checks for {sha[:12]} unreadable: {str(exc)[:200]}")
            return False
        pr = {"merged": True, "head_sha": head, "checks": checks}
        return not verify.check_done(pr, trees[1], trees[0])

    def _merged_pr_head(self, sha: str) -> str:
        """The head SHA of the one merged pull request whose merge commit is `sha`, else "" (D-3156)."""
        pulls = self.gh_json(f"repos/{self.repo}/commits/{sha}/pulls")
        merged = [p for p in pulls if str(p.get("merge_commit_sha") or "") == sha and p.get("merged_at")]
        return str(merged[0]["head"]["sha"] or "") if len(merged) == 1 else ""

    def _tree_sha(self, sha: str) -> str:
        """The tree SHA of a commit, read through REST so a PR head no longer on any branch is still found (D-3156)."""
        return str(self.gh_json(f"repos/{self.repo}/git/commits/{sha}")["tree"]["sha"] or "")

    def run_status(self, run_id: int) -> tuple[str, str, str] | None:
        """(status, conclusion, updated_at) of a GitHub Actions run (`actions/runs/<id>`, REST, read only, with the
        job token: RUN_STATUS_READ),
        which GitHub reports for the run's latest attempt, so a re-run shows as queued or in progress again;
        None on any API error or a missing field, which keeps the lease (`cycle.dead_sessions`, D-3417)."""
        try:
            run = self.gh_json(f"repos/{self.repo}/actions/runs/{int(run_id)}?exclude_pull_requests=true")
            return str(run["status"] or ""), str(run.get("conclusion") or ""), str(run["updated_at"] or "")
        except (RuntimeError, ValueError, KeyError, TypeError, AttributeError) as exc:
            self.log.append(f"run {run_id} unreadable: {str(exc)[:200]}")
            return None

    def checks_on(self, sha: str) -> dict[str, str] | None:
        """{check name: conclusion, or "running"} for the required checks on a commit, each from its
        latest run (REST, read only, the job token); None when the check runs cannot be read (D-630)."""
        try:
            runs = self.gh_json(f"repos/{self.repo}/commits/{sha}/check-runs?per_page=100").get("check_runs", [])
        except RuntimeError as exc:
            self.log.append(f"check-runs on {sha[:12]} unreadable: {exc}")
            return None
        latest: dict[str, str] = {}
        for run in sorted(runs, key=lambda r: str(r.get("started_at") or "")):
            done = run.get("status") == "completed"
            latest[str(run.get("name"))] = str(run.get("conclusion") or "") if done else "running"
        return {name: latest[name] for name in verify.REQUIRED_CHECKS if name in latest}

    def _required_checks(self, sha: str) -> bool | None:
        latest = self.checks_on(sha)
        if latest is None:
            return None
        verdicts = [latest.get(name) for name in verify.REQUIRED_CHECKS]
        if any(v in ("failure", "cancelled", "timed_out") for v in verdicts):
            return False
        if all(v == "success" for v in verdicts):
            return True
        return None

    def dispatch_lane(self, lane: str) -> bool:
        """Start one backup-runner run for a lane (`gh workflow run backup-runner.yml -f lane=<n>`) with
        the job token, as the chain step does, so a free lane is refilled while this run's worker is still
        busy (D-723). False, with nothing started, in a dry run, without the job token (a routine or a
        local run) or when gh fails; GitHub keeps at most one waiting job per lane, so a second start
        replaces the first rather than adding one."""
        if self.dry_run or not lane.isdigit() or not os.environ.get("RUNNER_CHECKS_TOKEN"):
            return False
        args = ["gh", "workflow", "run", RUNNER_WORKFLOW, "--ref", "main", "--repo", self.repo, "-f", f"lane={lane}"]
        code, _, err = self._run(args, None, self.root)
        why = TOKEN_LIKE.sub("[redacted]", err.strip())[:200]
        self.log.append(f"refill: run started for lane {lane}" if code == 0 else f"refill: lane {lane} not started: {why}")
        return code == 0

    # ---- pull requests (REST only)

    def gh_json(self, path: str) -> Any:
        code, out, err = self._run(["gh", "api", "-H", "Accept: application/vnd.github+json", path], None, self.root)
        if code != 0:
            raise RuntimeError(f"gh api {path} failed: {err.strip()[:200]}")
        return json.loads(out or "null")

    def branch_for(self, task_id: str) -> str:
        known = next((t.get("branch") for t in self.graph if t.get("id") == task_id), None)
        entry = st.entry(self.last_state or {"tasks": []}, task_id)
        return str(entry.get("branch") or known or f"claude/task/{task_id}")

    def pr_for(self, task_id: str) -> dict[str, Any] | None:
        """The task's latest PR as runner.verify expects it: merged, head_sha, checks, trees, files."""
        owner = self.repo.split("/")[0]
        pulls = self.gh_json(f"repos/{self.repo}/pulls?head={owner}:{self.branch_for(task_id)}&state=all&per_page=20")
        if not pulls:
            return None
        pr = max(pulls, key=lambda p: int(p["number"]))
        head = str(pr["head"]["sha"])
        answer = self.gh_json(f"repos/{self.repo}/commits/{head}/check-runs?per_page=100")
        runs = answer.get("check_runs", [])
        checks = [{"name": r.get("name"), "sha": r.get("head_sha", head), "conclusion": r.get("conclusion")} for r in runs]
        out = {"number": int(pr["number"]), "merged": bool(pr.get("merged_at")), "head_sha": head, "checks": checks,
               "auto_merge": bool(pr.get("auto_merge")), "state": str(pr.get("state") or "open")}  # state: D-584
        out["failure_log"] = self._failure_log(runs)
        if out["merged"]:
            out.update(self._merge_facts(int(pr["number"]), head, str(pr.get("merge_commit_sha") or ""), str(pr["merged_at"])))
        elif out["state"] == "open":
            self._chance(task_id, answer, out)
        return out

    # ---- a chance red re-run once (D-6074, D-6086, D-6101, D-6103)

    def _chance(self, task_id: str, answer: dict[str, Any], out: dict[str, Any]) -> None:
        """Report failed checks with no conclusion (pending) when their Actions run is in flight again, whatever the
        switch; else, when `_may_rerun`, re-run the failed jobs once (`_try_rerun`) and report them pending."""
        runs = answer.get("check_runs") or []
        failed = [i for i, r in enumerate(runs) if isinstance(r, dict) and r.get("conclusion") in FAILED_CONCLUSIONS]
        ids = {i: _run_of(runs[i]) for i in failed}
        flying = {run for run in set(ids.values()) if run is not None and self._in_flight(run)}
        mask = {i for i in failed if ids[i] in flying}
        if failed and not mask and self._may_rerun(task_id, out["head_sha"]):
            try:
                mask = set(failed) if self._try_rerun(task_id, out, answer, [runs[i] for i in failed]) else set()
            except BEST_EFFORT_ERRORS:
                mask = set()
        for i in mask:
            out["checks"][i]["conclusion"] = None

    def _run_doc(self, run_id: int) -> dict[str, Any] | None:
        """One Actions run in RUN_STATUS_READ's exact form (the job token), None on any error; never logged."""
        try:
            doc = self.gh_json(f"repos/{self.repo}/actions/runs/{int(run_id)}?exclude_pull_requests=true")
        except BEST_EFFORT_ERRORS:
            return None
        return doc if isinstance(doc, dict) else None

    def _in_flight(self, run_id: int) -> bool:
        """Whether the run (its latest attempt) reads as queued or in progress: a status that is not `completed`."""
        status = (self._run_doc(run_id) or {}).get("status")
        return isinstance(status, str) and bool(status) and status != "completed"

    def _may_rerun(self, task_id: str, head: str) -> bool:
        """Not a dry run, not FIX-MAIN, the job token set, `chance_rerun` exactly true and `_due` on the state read."""
        if self.dry_run or task_id == st.FIX_MAIN or not os.environ.get("RUNNER_CHECKS_TOKEN"):
            return False
        return self._switch("chance_rerun") and self._due(self.last_state, task_id, head)

    @staticmethod
    def _due(state: Any, task_id: str, head: str) -> bool:
        """`main` not red and the task MERGE_PENDING on its reviewed head (`reviewed_sha` or last update's `to`)."""
        if not isinstance(state, dict) or state.get("main_red") or not isinstance(state.get("tasks"), list):
            return False
        task = st.entry(state, task_id)
        updates = task.get("update_merges") or []
        tips = {str(task.get("reviewed_sha") or ""), str(updates[-1].get("to") or "") if updates else ""} - {""}
        return task.get("status") == st.MERGE_PENDING and head in tips

    def _try_rerun(self, task_id: str, out: dict[str, Any], answer: dict[str, Any], failed: list[dict[str, Any]]) -> bool:
        """Ask `chance_rerun.decide` on the failed jobs, their whole logs and the PR's files; on yes reserve the
        outbox item and POST once (`_reserve`, `_post_rerun`). True when the checks are to read pending."""
        head, number = str(out["head_sha"]), int(out["number"])
        owns = next((t.get("owns") for t in self.graph if t.get("id") == task_id), None)
        total = answer.get("total_count")
        complete = isinstance(total, int) and total <= len(answer.get("check_runs") or [])
        if not isinstance(owns, list) or not complete:
            return False
        jobs = [self._job_facts(run, head) for run in failed]
        self._run(["git", "fetch", "--quiet", "origin", f"+refs/pull/{number}/head:refs/runner/pr-{number}"], None, self.root)
        paths = chance_rerun.decide(jobs, self._pr_files(number), [str(o) for o in owns], complete=complete,
                                    exists=lambda path: self._is_file(head, path))
        if not paths:
            return False
        run_id = int(jobs[0]["run_id"])  # type: ignore[index]
        reserved = self._reserve(task_id, run_id, paths, sorted({str(run.get("name")) for run in failed}))
        if reserved != "won":
            return reserved == "fresh"
        return self._post_rerun(task_id, (number, head, run_id), paths)

    def _job_facts(self, run: dict[str, Any], head: str) -> dict[str, Any] | None:
        """`decide`'s facts of one failed check run's job (`actions/jobs/<id>`, its whole log for a leaf); None
        when unreadable or the job ran on another head."""
        job = _job_id(run)
        try:
            detail = self.gh_json(f"repos/{self.repo}/actions/jobs/{job}") if job else None
        except BEST_EFFORT_ERRORS:
            return None
        if not isinstance(detail, dict) or detail.get("head_sha") != head:
            return None
        code, log, _ = (1, "", "") if run.get("name") == chance_rerun.SUMMARY else self._job_log(str(job))
        return {"name": run.get("name"), "conclusion": run.get("conclusion"), "run_id": detail.get("run_id"),
                "attempt": detail.get("run_attempt"), "steps": detail.get("steps"), "log": log if code == 0 else None}

    def _pr_files(self, number: int) -> set[str] | None:
        """`filename` and `previous_filename` of the PR's files, pages 1 to 3 of 100; None on a page error, a
        malformed page or a full third page (the diff may be longer, D-6086)."""
        names: set[str] = set()
        for page in (1, 2, 3):
            try:
                rows = self.gh_json(f"repos/{self.repo}/pulls/{number}/files?per_page=100&page={page}")
            except BEST_EFFORT_ERRORS:
                return None
            if not isinstance(rows, list) or not all(isinstance(r, dict) and r.get("filename") for r in rows):
                return None
            names |= {str(r[k]) for r in rows for k in ("filename", "previous_filename") if r.get(k)}
            if len(rows) < 100:
                return names
        return None

    def _is_file(self, head: str, path: str) -> bool:
        """Whether `path` is a regular file at the PR head (`git ls-tree`), never a directory, link or unknown."""
        code, out, _ = self._run(["git", "ls-tree", head, "--", path], None, self.root)
        return code == 0 and out.strip().startswith(("100644 blob ", "100755 blob ")) and out.strip().endswith(f"\t{path}")

    def _reserve(self, task_id: str, run_id: int, paths: list[str], jobs: list[str]) -> str:
        """Commit `outbox/T###-chance-rerun-<run>.md` alone to the freshly fetched state branch (D-6074): "won" when
        this call's push landed; "fresh" when the item (or its `outbox/sent/` copy) was first committed at most
        RERUN_FRESH seconds ago; "no" otherwise (older, a failed read or push). Cached state pointers stay."""
        msg_id = f"{task_id}-chance-rerun-{run_id}"
        text = self._rerun_item(msg_id, run_id, paths, jobs)
        for _ in range(PUSH_RETRIES):
            parent = self._fetch(self.state_ref)
            first = self._marker_since(parent, msg_id) if parent else None
            if first is None:
                return "no"
            if first:
                return "fresh" if 0 <= self.clock().timestamp() - first <= RERUN_FRESH else "no"
            nonce = uuid.uuid4().hex  # two lanes on one parent never build the same commit (D-6103)
            commit = self._commit(parent, {f"outbox/{msg_id}.md": text}, [], self._trailers(f"chance re-run {msg_id} {nonce}"))
            code, pushed, _ = self._run(["git", "push", "--porcelain", "origin", f"{commit}:refs/heads/{self.state_ref}"], None, self.root)
            if code == 0 and any(row.startswith(" \t") and f":refs/heads/{self.state_ref}\t" in row for row in pushed.splitlines()):
                return "won"
        return "no"

    def _marker_since(self, parent: str, msg_id: str) -> int | None:
        """0 when neither `outbox/<id>.md` nor `outbox/sent/<id>.md` is at `parent`; else the epoch of the earliest
        commit touching either (D-6103 F11); None on a failed read."""
        paths = [f"outbox/{msg_id}.md", f"outbox/sent/{msg_id}.md"]
        code, found, _ = self._run(["git", "ls-tree", "--name-only", parent, "--", *paths], None, self.root)
        if code != 0:
            return None
        if not found.strip():
            return 0
        code, out, _ = self._run(["git", "log", "--reverse", "--no-renames", "--format=%ct", parent, "--", *paths], None, self.root)
        first = out.split()[0] if code == 0 and out.split() else ""
        return int(first) if first.isdigit() and int(first) > 0 else None

    def _rerun_item(self, msg_id: str, run_id: int, paths: list[str], jobs: list[str]) -> str:
        """The outbox item's text (`write_outbox`, kind info), written in a private directory and unlinked."""
        body = "\n".join([
            f"A required check failed only in tests this task never touched; run {run_id}'s failed jobs are re-run once (D-6074).",
            "", f"- Test paths: {', '.join(paths)}", f"- Jobs: {', '.join(jobs)}",
            f"- Run: https://github.com/{self.repo}/actions/runs/{run_id}", "",
            "run flake-run, D-6021; a flaky test gets a fix task first, BUILD_BRIEF.md:272"])
        with tempfile.TemporaryDirectory() as tmp:
            item = write_outbox(Path(tmp), msg_id, f"{msg_id.split('-')[0]}: chance re-run of run {run_id}", "info", body)
            text = item.read_text(encoding="utf-8")
            item.unlink()
        return text

    def _post_rerun(self, task_id: str, target: tuple[int, str, int], paths: list[str]) -> bool:
        """POST `rerun-failed-jobs` once, after `_still_due`; a refused POST reads pending only on a run in flight."""
        number, head, run_id = target
        if not self._still_due(task_id, number, head, run_id):
            return False
        try:
            code, _, _ = self._run(["gh", "api", "-X", "POST", f"repos/{self.repo}/actions/runs/{run_id}/rerun-failed-jobs"], None, self.root)
        except BEST_EFFORT_ERRORS:
            code = 1
        if code == 0:
            self.log.append(f"chance re-run: {task_id} run {run_id} failed jobs re-run once; tests {', '.join(paths)} (D-6074)")
            return True
        return self._in_flight(run_id)

    def _still_due(self, task_id: str, number: int, head: str, run_id: int) -> bool:
        """Just before the POST (D-6103 F13): the PR still open on `head`, the task `_due` on freshly fetched state
        and the run completed in attempt 1 on `head`."""
        try:
            pr = self.gh_json(f"repos/{self.repo}/pulls/{number}")
            raw = self._show(self._fetch(self.state_ref), STATE_FILE)
            state = json.loads(raw) if raw else None
        except BEST_EFFORT_ERRORS:
            return False
        run = self._run_doc(run_id) or {}
        open_on_head = isinstance(pr, dict) and pr.get("state") == "open" and (pr.get("head") or {}).get("sha") == head
        return (open_on_head and self._due(state, task_id, head) and run.get("status") == "completed"
                and run.get("run_attempt") == 1 and run.get("head_sha") == head)

    def _failure_log(self, runs: list[dict[str, Any]]) -> str:
        """What failed on a PR head, as the retry worker gets it in `last_failure` (D-582).

        First the "name: conclusion" list of every failed check run, as before. Then, once per check
        name (its latest run), the Actions job's failed step names and the tail of that step's log
        (`log_excerpt`), or, when no log line could be had, the check run's failure annotations
        (D-1263), all within FAILURE_LOG_CAP characters. A detail that cannot be read is left out, so on
        any API error the log is exactly the plain list."""
        failed = [r for r in runs if r.get("conclusion") in FAILED_CONCLUSIONS]
        base = "; ".join(f"{r.get('name')}: {r.get('conclusion')}" for r in failed)
        latest: dict[str, dict[str, Any]] = {}
        for run in sorted(failed, key=lambda r: str(r.get("started_at") or "")):
            latest[str(run.get("name"))] = run
        details = [d for d in (self._job_detail(run) for run in latest.values()) if d is not None]
        return fit_failure_log(base, details)

    def _job_detail(self, run: dict[str, Any]) -> tuple[str, list[str]] | None:
        """(header naming the failed steps, excerpt) for one failed check run, or None (D-582).

        The excerpt is the tail of the failed step's log (`_log_lines`); when that is empty, the check
        run's failure annotations stand in (`_annotation_lines`, D-1263), so the retry worker still
        learns what failed when the log download is refused."""
        job = _job_id(run)
        if job is None:
            return None
        try:
            steps = self.gh_json(f"repos/{self.repo}/actions/jobs/{job}").get("steps") or []
            names = [str(s.get("name")) for s in steps if s.get("conclusion") in FAILED_CONCLUSIONS]
            if not names:
                return None
            excerpt = self._log_lines(job)
        except BEST_EFFORT_ERRORS as exc:
            self.log.append(f"job {job} detail unreadable: {TOKEN_LIKE.sub('[redacted]', str(exc))[:200]}")
            return None
        return f"{run.get('name')} failed at step: {', '.join(names)}", excerpt or self._annotation_lines(run)

    def _log_lines(self, job: str) -> list[str]:
        """`log_excerpt` of an Actions job's log, or [] with the reason in the cycle log (D-1263).

        A refused download is tried once more after LOG_RETRY_SECONDS, since a log read right after its
        check completed may not be ready. One still refused (`gh api` exit code and the first 200
        characters of its stderr, token-shaped strings redacted) and a log with no `##[error]` line are
        both written down, so the next failure shows why the log was not used instead of failing
        silently as every one did from D-582 on."""
        # `--allow-escape-sequences`: a log that carries terminal colour codes is otherwise refused by
        # `gh api` with "the response contains terminal escape sequences", which lost the excerpt of
        # T225's Coverage failure (D-1398); `log_excerpt` strips the codes itself. A `gh` too old for
        # the flag ("unknown flag") is asked again without it, so an older host loses nothing.
        code, text, err = self._job_log(job)
        if code != 0:
            self.log.append(f"job {job} log unreadable (exit {code}): {TOKEN_LIKE.sub('[redacted]', err.strip())[:200]}")
            return []
        excerpt = log_excerpt(text)
        if not excerpt:
            self.log.append(f"job {job} log has no error line ({len(text)} characters read)")
        return excerpt

    def _job_log(self, job: str) -> tuple[int, str, str]:
        """(exit code, whole log, stderr) of an Actions job's log download, retried once (`_log_lines`)."""
        path = f"repos/{self.repo}/actions/jobs/{job}/logs"
        args = ["gh", "api", "--allow-escape-sequences", path]
        code, text, err = self._run(args, None, self.root)
        if code != 0 and "unknown flag" in err:
            args = ["gh", "api", path]
            code, text, err = self._run(args, None, self.root)
        if code != 0:
            time.sleep(LOG_RETRY_SECONDS)
            code, text, err = self._run(args, None, self.root)
        return code, text, err

    def _annotation_lines(self, run: dict[str, Any]) -> list[str]:
        """The failure annotations of a check run (`annotation_lines`), read with the job token
        (`checks: read`, D-502) and needing no log download (D-1263); [] when the run has no id or the
        read fails, with the reason in the cycle log."""
        check = run.get("id")
        if not check:
            return []
        try:
            notes = self.gh_json(f"repos/{self.repo}/check-runs/{check}/annotations?per_page=50")
        except BEST_EFFORT_ERRORS as exc:
            self.log.append(f"check run {check} annotations unreadable: {TOKEN_LIKE.sub('[redacted]', str(exc))[:200]}")
            return []
        return annotation_lines(notes)

    def _merge_facts(self, number: int, head: str, merged: str, merged_at: str) -> dict[str, Any]:
        """Trees of the tested head and the squash commit, and the merge's files (--no-renames)."""
        self._run(["git", "fetch", "--quiet", "origin", f"+refs/pull/{number}/head:refs/runner/pr-{number}", "+refs/heads/main:refs/runner/main"], None, self.root)
        files = self.git("diff-tree", "--no-commit-id", "--name-only", "-r", "--no-renames", f"{merged}^", merged, check=False)
        return {
            "merged_sha": merged, "merged_at": merged_at, "files": [f for f in files.splitlines() if f],
            "head_tree": self.git("rev-parse", f"{head}^{{tree}}", check=False),
            "merge_tree": self.git("rev-parse", f"{merged}^{{tree}}", check=False),
        }

    def _open_pr(self, branch: str) -> dict[str, Any] | None:
        """The branch's open PR, opening it through REST when auto-pr has not yet (BUILD_BRIEF.md:255)."""
        owner = self.repo.split("/")[0]
        found = self.gh_json(f"repos/{self.repo}/pulls?head={owner}:{branch}&state=open")
        if found:
            return dict(found[0])
        tid = verify.task_id_from_branch(branch)
        args = ["gh", "api", f"repos/{self.repo}/pulls", "-f", f"title={tid}: {branch.rsplit('/', 1)[-1]}",
                "-f", f"head={branch}", "-f", "base=main", "-f", f"body=Opened by the runner for {tid}."]
        code, out, _ = self._run(args, None, self.root)
        if code == 0:
            return dict(json.loads(out))
        again = self.gh_json(f"repos/{self.repo}/pulls?head={owner}:{branch}&state=open")  # auto-pr won the race
        return dict(again[0]) if again else None

    def enable_auto_merge(self, branch: str, head_sha: str) -> tuple[bool, str]:
        """Squash auto-merge as the runner's identity: the CCR route from a session, else `gh pr merge --auto`
        (the App token in Actions). Only for a PR whose head is the reviewed head."""
        if self.dry_run:
            return True, "dry-run"
        pr = self._open_pr(branch)
        for _ in range(HEAD_POLLS):  # GitHub may still list the head before a push it just took (D-620)
            if pr is None or str(pr["head"]["sha"]) == head_sha:
                break
            self.sleep(HEAD_POLL_SECONDS)
            pr = self._open_pr(branch)
        if pr is None:
            return False, "no open PR for the branch"
        if str(pr["head"]["sha"]) != head_sha:
            return False, f"PR head {str(pr['head']['sha'])[:12]} is not the reviewed head {head_sha[:12]}"
        number = str(pr["number"])
        ccr = ["gh", "api", "-X", "PUT", f"repos/{self.repo}/pulls/{number}/ccr/auto_merge", "-f", "merge_method=squash"]
        if self._run(ccr, None, self.root)[0] == 0:
            return True, f"auto-merge on #{number} (ccr route)"
        code, _, err = self._run(["gh", "pr", "merge", "--auto", "--squash", number, "--repo", self.repo], None, self.root)
        return code == 0, f"auto-merge on #{number} (gh pr merge)" if code == 0 else f"auto-merge refused: {err.strip()[:200]}"

    def merge_main(self) -> str:
        """Merge main into claude/kit-state with a normal two-parent merge commit (Appendix B, K0 step 4).

        The merged tree is main's tree plus the runner's own files from claude/kit-state (state, status,
        progress, inbox, outbox, nightly, owner answers), so workflow updates reach the branch and the
        runner's files are never overwritten. Skipped when main is already merged."""
        main, state = self._fetch("main"), self._fetch(self.state_ref)
        if not main or not state:
            return "skipped: a ref is missing"
        code, _, _ = self._run(["git", "merge-base", "--is-ancestor", main, state], None, self.root)
        if code == 0:
            return "up to date"
        commit = self._merge_commit(main, state)
        if self.dry_run:
            self.log.append(f"dry-run: would merge main {main[:12]} into {self.state_ref} as {commit[:12]}")
            return "dry-run"
        pushed = self._run(["git", "push", "--porcelain", "origin", f"{commit}:refs/heads/{self.state_ref}"], None, self.root)[0] == 0
        self.log.append(f"merge main {main[:12]} into {self.state_ref}: {'pushed' if pushed else 'rejected, next cycle retries'}")
        return "merged" if pushed else "rejected"

    def _merge_commit(self, main: str, state: str) -> str:
        with tempfile.TemporaryDirectory() as tmp:
            env = {"GIT_INDEX_FILE": str(Path(tmp) / "index"), **self._identity()}
            self.git("read-tree", main, env=env)
            for path in self.git("ls-files", "--", *RUNNER_FILES, env=env).splitlines():
                self.git("update-index", "--force-remove", path, env=env)
            entries = self.git("ls-tree", "-r", "--full-tree", state, "--", *RUNNER_FILES)
            if entries:
                self.git("update-index", "--index-info", stdin=entries + "\n", env=env)
            tree = self.git("write-tree", env=env)
            return self.git("commit-tree", tree, "-p", state, "-p", main, "-m", self._trailers(f"merge main {main[:12]}"), env=env)

    def gate_body(self, gate: dict[str, Any]) -> str:
        spec = gate.get("gate", {})
        lines = [f"**{gate.get('title') or spec.get('kind', gate['id'])}**", ""]
        lines += [f"- {step}" for step in spec.get("steps", [])]
        if spec.get("resume"):
            lines.append(f"To continue: {spec['resume']}.")
        if spec.get("conditional"):
            lines.append("Answering 'no' is a fine answer: the build then uses Twilio's test credentials and magic numbers only.")
        lines.append(f"Build status: https://github.com/{self.repo}/blob/{self.state_ref}/STATUS.md")
        return "\n".join(lines)

    # ---- worker hand-off and evidence

    def push_branch(self, branch: str, head_sha: str) -> bool:
        if not head_sha:
            self.log.append(f"branch push refused: no head for {branch}")  # `:refs/heads/x` would delete it (D-551)
            return False
        if self.dry_run:
            return True
        remote = f"https://github.com/{self.repo}.git" if os.environ.get("RUNNER_PUSH_TOKEN") else "origin"
        code, out, err = self._run(["git", "push", "--porcelain", remote, f"{head_sha}:refs/heads/{branch}"], None, self.root)
        if code != 0:
            # --porcelain puts the rejection reason on stdout; stderr only says "failed to push" (D-509).
            self.last_rejection = (out.strip() + " " + err.strip()).strip()[:400]
            self.log.append(f"branch push rejected: {self.last_rejection}")
        return code == 0

    def push_rejection(self) -> str:
        """The git output of the last rejected push_branch ('' when none), so the cycle can tell a
        non-fast-forward from a credential problem (D-583)."""
        return self.last_rejection

    # ---- the merge train (D-4281)

    def _push_remote(self) -> str:
        """Where a runner push goes: the token URL when RUNNER_PUSH_TOKEN is set, so the push starts
        workflows (as `push_branch`), else origin."""
        return f"https://github.com/{self.repo}.git" if os.environ.get("RUNNER_PUSH_TOKEN") else "origin"

    def train_depth(self) -> Any:
        """kit/runner.json "train_depth" under this Env's root, as read; None when the file or key is
        missing or unreadable. `cycle.train_depth` decides what the value means (D-4281)."""
        try:
            return json.loads((self.root / "kit" / "runner.json").read_text(encoding="utf-8")).get("train_depth")
        except (OSError, ValueError, AttributeError):
            return None

    def train_refs(self) -> list[dict[str, Any]] | None:
        """origin's `claude/train/*` refs that match TRAIN_REF (any other name under it is never touched):
        {"name", "task", "base", "sha", "at"}, `at` the commit's committer time (fetched first, None when
        unread); None when `git ls-remote` fails (D-4281)."""
        code, out, err = self._run(["git", "ls-remote", "origin", "refs/heads/claude/train/*"], None, self.root)
        if code != 0:
            self.log.append(f"merge train: refs not listed: {err.strip()[:200]}")
            return None
        refs = []
        for sha, _, ref in (line.partition("\t") for line in out.splitlines() if "\t" in line):
            name = ref.strip().removeprefix("refs/heads/")
            found = TRAIN_REF.fullmatch(name)
            if found:
                refs.append({"name": name, "task": found.group(1), "base": found.group(2), "sha": sha.strip(), "at": None})
        if refs:
            self._run(["git", "fetch", "--quiet", "--prune", "origin", "refs/heads/claude/train/*:refs/runner/train/*"], None, self.root)
        for ref in refs:
            ref["at"] = self._committed(ref["sha"])
        return refs

    def commit_at(self, sha: str, branch: str) -> str | None:
        """The committer time of `sha` (ISO), fetching `branch` first when git does not have the commit;
        None when unread. `cycle._build_train` builds no train ref on an A' over TRAIN_MAX_AGE old (D-4383)."""
        at = self._committed(sha)
        try:
            fetched = at is None and bool(branch) and self._fetch(branch) is not None
        except BEST_EFFORT_ERRORS:
            fetched = False
        return self._committed(sha) if fetched else at

    def _committed(self, sha: str) -> str | None:
        """`git show -s --format=%ct` of `sha` as an ISO time; None when git cannot read it."""
        code, out, _ = self._run(["git", "show", "-s", "--format=%ct", sha], None, self.root)
        if code == 0 and out.strip().isdigit():
            return st.iso(datetime.fromtimestamp(int(out.strip()), timezone.utc))
        return None

    def train_merge(self, name: str, task: tuple[str, str], base: tuple[str, str]) -> dict[str, Any]:
        """B's train ref (D-4281): the update merge of B's reviewed head `task` = (branch, sha) with A's head
        `base` = (A's branch, A'), built by `UpdateMerge.commit` and checked by `is_update_merge(reviewed, X)
        == (True, A')` exactly as `_built_update` builds an update merge with main, then pushed as a create of
        `refs/heads/<name>`: never to a task branch or main, never forced, no `+` refspec. "moved" when
        either branch is no longer at its head; "stale" when main is not in A'; "exists" when the create is
        rejected because the ref is there (benign); a dry run builds nothing ("current")."""
        if not isinstance(name, str) or not TRAIN_REF.fullmatch(name):
            return {"status": "error", "why": f"refused train ref name {str(name)[:80]!r}"}
        if self.dry_run:
            return {"status": "current"}
        try:
            built = self._built_train(name, task, base)
        except BEST_EFFORT_ERRORS as exc:
            built = {"status": "error", "why": str(exc)[:200]}
        if built["status"] != "built":
            return built
        sha = str(built["sha"])
        code, out, err = self._run(["git", "push", "--porcelain", self._push_remote(), f"{sha}:refs/heads/{name}"], None, self.root)
        if code == 0:
            self.log.append(f"merge train: {task[0]} on {base[1][:12]} pushed as {name} ({sha[:12]})")
            return {"status": "pushed", "sha": sha}
        rejection = (out.strip() + " " + err.strip()).strip()[:400]
        if "non-fast-forward" in rejection or "fetch first" in rejection or "already exists" in rejection:
            return {"status": "exists", "why": rejection}
        return {"status": "push_failed", "why": rejection}

    def _built_train(self, name: str, task: tuple[str, str], base: tuple[str, str]) -> dict[str, Any]:
        """`train_merge`'s commit, built and checked but not pushed. RuntimeError when git fails."""
        (branch, reviewed), (base_branch, head) = task, base
        main = self.main_head()
        if not main or self._remote_tip(branch) != reviewed or self._remote_tip(base_branch) != head:
            return {"status": "moved", "why": f"{branch} or {base_branch} is no longer at its head"}
        if not self._is_ancestor(main, head):
            return {"status": "stale", "why": f"main {main[:12]} is not in {head[:12]}"}
        if self._is_ancestor(head, reviewed):
            return {"status": "current", "why": f"{head[:12]} is already in {reviewed[:12]}"}
        sha, conflicts = self.updates.commit(reviewed, head, branch)
        if sha is None:
            return {"status": "conflict", "paths": conflicts}
        if self.updates.is_update_merge(reviewed, sha) != (True, head):
            return {"status": "error", "why": f"the train merge {sha[:12]} for {name} failed its own tree check"}
        return {"status": "built", "sha": sha}

    def delete_train_ref(self, name: str) -> bool:
        """Delete one train ref (D-4281). `push_branch` refuses deletes by design (D-551), so this is the one
        delete the runner pushes: a name that is not exactly TRAIN_REF (`claude/train/<task>-<12 hex>`) is
        refused with no git call, and the push is exactly `:refs/heads/<name>`, nothing else."""
        if not isinstance(name, str) or not TRAIN_REF.fullmatch(name):
            self.log.append(f"merge train: delete refused for {str(name)[:80]!r}")
            return False
        if self.dry_run:
            return True
        code, out, err = self._run(["git", "push", "--porcelain", self._push_remote(), f":refs/heads/{name}"], None, self.root)
        if code != 0:
            self.log.append(f"merge train: delete of {name} rejected: {(out.strip() + ' ' + err.strip()).strip()[:200]}")
        return code == 0

    # ---- a failed attempt's kept work (D-4720)

    def wip_continue(self) -> bool:
        """kit/runner.json "wip_continue" under this Env's root: True only when it is exactly `true`; a missing
        or unreadable file or key, or any other value, is off (D-4720)."""
        return self._switch("wip_continue")

    def _switch(self, key: str) -> bool:
        """kit/runner.json `key` under this Env's root is exactly `true` ("wip_continue" D-4720, "chance_rerun" D-6074)."""
        try:
            return json.loads((self.root / "kit" / "runner.json").read_text(encoding="utf-8")).get(key) is True
        except (OSError, ValueError, AttributeError):
            return False

    def wip_check(self, head: str) -> str:
        """'' when `head` may be pushed to a WIP ref, else why (D-4720): commits ahead of GitHub's main, the same
        `.github` tree as main's, no blocked or binary path in `<main>...<head>` nor in any one commit of `<main>..<head>`
        (`wip.commit_paths`; `wip.blocked_paths` against main's `protected_paths` and plan-lock list,
        `wip.binary_paths`), then `wip.scan`. Any failure is a refusal."""
        try:
            return self._wip_refusal(head)
        except Exception as exc:  # noqa: BLE001  # fail closed: an unreadable answer is never a pass (D-4720)
            return f"WIP check failed: {type(exc).__name__}: {str(exc)[:200]}"

    def _wip_refusal(self, head: str) -> str:
        why = wip.repo_refusal(self.root)  # first: every git call below trusts the clone's own git state (D-4799)
        if why:
            return why
        main = self._wip_main()
        if not main or not re.fullmatch(r"[0-9a-f]{40}", head or ""):
            return "main or the head is unreadable"
        git = functools.partial(wip.git_read, self.root)
        attr = wip.attr_source(main)  # attributes from main's tree, never the worker's working tree (D-4800)
        if int(git("rev-list", "--count", f"{main}..{head}") or "0") <= 0:
            return f"{head[:12]} has no commits ahead of main"
        if git("rev-parse", f"{head}:.github", check=False) != git("rev-parse", f"{main}:.github"):
            return f"{head[:12]} changes .github"
        protected = json.loads(git("show", f"{main}:kit/tasks.json"))["protected_paths"]
        locked = wip.locked_patterns(git("show", f"{main}:scripts/check_plan_lock.py"))
        span, flags = f"{main}...{head}", ("--no-renames", "--no-ext-diff", "--no-textconv", "-z")
        deadline = time.monotonic() + wip.WIP_SCAN_SECONDS  # one bound over the path checks and the scan (D-4801)
        names, binary = wip.commit_paths(self.root, main, head, deadline)  # every commit's paths, not the net diff
        names += wip.z_paths(git(attr, "diff", "--name-only", *flags, span, deadline=deadline))
        blocked = wip.blocked_paths(dict.fromkeys(names), protected, locked)
        if blocked:
            return f"{head[:12]} changes a protected or locked path: {', '.join(blocked[:3])[:200]}"
        binary = list(dict.fromkeys(wip.binary_paths(git(attr, "diff", "--numstat", *flags, span, deadline=deadline))
                                    + binary))
        if binary:
            return f"{head[:12]} adds a binary or an image: {', '.join(binary[:3])[:200]}"
        return wip.scan(self.root, main, head, seconds=deadline - time.monotonic())

    def _wip_url(self) -> str:
        """The repository every WIP call names: GitHub's URL for this Env's repo, never the clone's `origin`,
        whose URL the worker can point at a repository of its own (D-4800)."""
        return f"https://github.com/{self.repo}.git"

    def _wip_main(self) -> str:
        """Main's head as `_wip_url` says (`ls-remote`, no fallback to `origin`), its objects fetched by sha with no
        ref or FETCH_HEAD written; '' when either fails (D-4800)."""
        code, out, _ = self._run([*WIP_GIT, "ls-remote", self._wip_url(), "refs/heads/main"], None, self.root)
        sha = out.split("\t", 1)[0].strip() if code == 0 else ""
        if not re.fullmatch(r"[0-9a-f]{40}", sha):
            return ""
        fetch = [*WIP_GIT, "fetch", "--quiet", "--no-tags", "--no-write-fetch-head", self._wip_url(), sha]
        if self._run(fetch, None, self.root)[0] != 0:
            return ""
        return sha if wip.git_read(self.root, "cat-file", "-t", sha, check=False) == "commit" else ""

    def push_wip(self, ref: str, sha: str) -> bool:
        """Push `sha` as a create of `refs/heads/<ref>` with the job token only (D-4720): never forced, never a
        `claude/task/**` name, refused with no git call unless `ref` is exactly WIP_REF and this is the Actions
        runner with RUNNER_CHECKS_TOKEN set. A ref already on GitHub or a rejected push is False with one log line.
        The create is atomic: `--force-with-lease=refs/heads/<ref>:` (an empty expected value) makes git refuse the
        push unless the ref is absent in the same connection, so a ref made after the `ls-remote` check is never
        fast-forwarded; with nothing to overwrite it never forces anything (no `+`, no `--force`; D-4801)."""
        if not self._wip_allowed(ref, "push") or not re.fullmatch(r"[0-9a-f]{40}", str(sha)) or not self._wip_clone_ok():
            return False
        url = self._wip_url()
        if self._run([*WIP_GIT, "ls-remote", "--exit-code", url, f"refs/heads/{ref}"], None, self.root)[0] != 2:
            self.log.append(f"WIP: {ref} not pushed: it exists on GitHub or GitHub cannot be read")
            return False
        create = [*WIP_GIT, "push", "--porcelain", "--no-verify", f"--force-with-lease=refs/heads/{ref}:", url, f"{sha}:refs/heads/{ref}"]
        code, out, err = self._run(create, None, self.root)
        if code != 0:
            self.log.append(f"WIP: push of {ref} rejected: {(out.strip() + ' ' + err.strip()).strip()[:200]}")
        return code == 0

    def _wip_allowed(self, ref: str, what: str) -> bool:
        """Whether a WIP push or delete may run at all: a WIP_REF name, not a dry run, and the job token in Actions."""
        ok = isinstance(ref, str) and bool(wip.WIP_REF.fullmatch(ref)) and not self.dry_run and _job_git_env() is not None
        if not ok:
            self.log.append(f"WIP: {what} refused for {str(ref)[:80]!r} (a WIP ref name, Actions and the job token are needed)")
        return ok

    def _wip_clone_ok(self) -> bool:
        """`wip.repo_refusal` before a push with the job token or a listing: a local `url.*.insteadOf`, credential
        helper or hook could otherwise send the token elsewhere, run with it or redirect the read (D-4799,
        D-4801). A refusal logs one line."""
        why = wip.repo_refusal(self.root)
        if why:
            self.log.append(f"WIP: no call to GitHub: {why[:200]}")
        return not why

    def wip_refs(self) -> dict[str, str] | None:
        """GitHub's `claude/wip/*` refs (`_wip_url`, never `origin`, D-4800) that match WIP_REF, name -> sha; None
        when the listing fails or the clone's config could redirect it (`_wip_clone_ok`, D-4720, D-4801)."""
        if not self._wip_clone_ok():
            return None
        code, out, err = self._run([*WIP_GIT, "ls-remote", self._wip_url(), "refs/heads/claude/wip/*"], None, self.root)
        if code != 0:
            self.log.append(f"WIP: refs not listed: {err.strip()[:200]}")
            return None
        refs = {}
        for sha, _, ref in (line.partition("\t") for line in out.split("\n") if "\t" in line):  # "\n" only (D-4801)
            name = ref.removeprefix("refs/heads/")  # never stripped: only an exact WIP_REF name counts
            if wip.WIP_REF.fullmatch(name) and re.fullmatch(r"[0-9a-f]{40}", sha):
                refs[name] = sha
        return refs

    def delete_wip_ref(self, name: str) -> bool:
        """Delete one WIP ref with the job token (D-4720): exactly `:refs/heads/<name>`, a WIP_REF name only."""
        if not self._wip_allowed(name, "delete") or not self._wip_clone_ok():
            return False
        code, out, err = self._run([*WIP_GIT, "push", "--porcelain", "--no-verify", self._wip_url(), f":refs/heads/{name}"], None, self.root)
        if code != 0:
            self.log.append(f"WIP: delete of {name} rejected: {(out.strip() + ' ' + err.strip()).strip()[:200]}")
        return code == 0

    # ---- the branch an attempt works on (D-583)

    def prepare_branch(self, task: dict[str, Any], attempt: int, session: str) -> dict[str, Any]:
        """Make the local task branch before the worker starts, so a retry builds on what an earlier
        attempt pushed and its push fast-forwards (the runner never force-pushes, BUILD_BRIEF.md:303).

        - origin has no task branch: the branch starts at main; but when the task carries `wip_continue`
          {"ref", "sha"} and origin's tip of that WIP ref is that sha, at its head with main merged in
          ({"base": "wip", "continued_from": ref}; else `wip_dropped` says why the usual path ran, D-4720);
        - origin has it and its latest pull request is open, absent, or one the runner closed itself to
          drop auto-merge: the branch starts at origin's tip with main merged in (a normal merge commit;
          none when main is already in it); but when the task carries `wip_continue`, is no resync, origin's
          tip of that WIP ref is the recorded sha and origin's task-branch tip is an ancestor of it, at the
          WIP head with main merged in ({"base": "wip", "continued_from": ref}, `remote_sha` still origin's
          tip, so the next push fast-forwards it; else `wip_dropped` says why, D-6020). An open pull request with auto-merge on is closed with a
          comment first, so no push of unreviewed work can merge; the runner opens a fresh one after
          review (`_open_pr`), and the closed number is recorded in the task's `runner_closed_prs`;
          when that branch's docs/decisions.md has new entries filed before its base's last entry, a
          runner commit moves them to the end first (`_decisions_in_order`, D-1029);
        - a resync (the task's `resync`, D-891) whose reviewed head is still origin's tip, with a pull
          request that is open or one the runner closed: the branch starts at that head and main is NOT
          merged in, since the worker merges it and resolves the conflict itself ("resync": True);
        - its pull request was merged or closed by someone, its pull requests cannot be read, the
          auto-merge one cannot be closed, or merging main conflicts: a fresh branch from main under a
          new name (`<branch>-a<attempt>`); on a conflict the open pull request is closed with a
          comment, and the old branch stays for evidence.
        A pull request is closed only while `session` holds the task's live lease. Returns {"branch",
        "branch_ready": True, "base", "base_sha", ...}, also kept as `prepared` for the hand-off; {} in a
        dry run or when git fails (the attempt then goes on as before, and collect_result still refuses
        a hand-in that does not build on origin's branch)."""
        self.prepared = {}
        if self.dry_run:
            return {}
        branch = self.branch_for(task["id"])
        try:
            self.prepared = self._prepare(task, branch, attempt, session)
        except BEST_EFFORT_ERRORS as exc:
            self.log.append(f"branch {branch} not prepared: {str(exc)[:200]}")
        if task.get("wip_continue") and self.prepared and "continued_from" not in self.prepared:
            self.prepared.setdefault("wip_dropped", "a resync never continues a WIP" if task.get("resync") else "origin has the task branch")
        return self.prepared

    def _wip_tip(self, record: Any) -> tuple[str, str | None, str]:
        """(ref, tip, why) for a `wip_continue` record (D-4720): origin's tip of the WIP ref when it is the recorded
        sha, else None and why not (the ref is gone, moved or could not be fetched)."""
        ref, sha = (record.get("ref"), record.get("sha")) if isinstance(record, dict) else (None, None)
        try:
            why, tip = "", self._remote_tip(ref) if isinstance(ref, str) and wip.WIP_REF.fullmatch(ref) else None
        except BEST_EFFORT_ERRORS as exc:
            why, tip = f"{ref} could not be fetched: {str(exc)[:160]}", None
        if tip is None or tip != sha:
            return str(ref), None, why or (f"{str(ref)[:80]} is not on origin" if tip is None else f"{ref} is at {tip[:12]}, not {str(sha)[:12]}")
        return str(ref), tip, ""

    def _wip_start(self, branch: str, main: str, ref: str, tip: str) -> dict[str, Any] | None:
        """The continuation fields for a WIP head with main merged in (D-4720), None when merging main conflicts."""
        start = tip if self._is_ancestor(main, tip) else self._merge_main(branch, tip, main)
        if start is None:
            return None
        self.log.append(f"WIP: {branch} continues from {ref} ({tip[:12]})")
        return {"base": "wip", "base_sha": start, "continued_from": ref, "wip_sha": tip}

    def _continue_wip(self, branch: str, main: str, record: Any) -> dict[str, Any]:
        """The task branch at a WIP ref's head with main merged in (D-4720) when origin's tip of that ref is the
        recorded sha; else the usual fresh branch from main with `wip_dropped` saying why."""
        ref, tip, why = self._wip_tip(record)
        got = self._wip_start(branch, main, ref, tip) if tip else None
        if got is None:
            return self._fresh(branch, main, wip_dropped=why or f"merging main into {ref} conflicted")
        self.git("branch", "-f", branch, got["base_sha"])
        return {"branch": branch, "branch_ready": True, **got}

    def _over_origin(self, task: dict[str, Any], branch: str, remote: str, main: str) -> tuple[str | None, dict[str, Any]]:
        """(start, extra) for a retry over origin's task branch: a kept WIP head that descends from origin's tip,
        with main merged in, when the task carries `wip_continue` and no resync (D-6020); else origin's tip with
        entries filed early moved to the end (D-1029) and main merged in, None on a conflict, with `wip_dropped`
        saying why an offered WIP was not continued (a resync's reason comes from prepare_branch)."""
        record, extra = task.get("wip_continue"), {}
        if record and not task.get("resync"):
            ref, tip, why = self._wip_tip(record)
            if tip and not self._is_ancestor(remote, tip):
                why = f"{ref} at {tip[:12]} does not descend from origin/{branch} at {remote[:12]}"
            elif tip:
                got = self._wip_start(branch, main, ref, tip)
                if got is not None:
                    return got["base_sha"], got
                why = f"merging main into {ref} conflicted"
            extra = {"wip_dropped": why}
        start = self._decisions_in_order(branch, remote, main) or remote
        return (start if self._is_ancestor(main, start) else self._merge_main(branch, start, main)), extra

    def _prepare(self, task: dict[str, Any], branch: str, attempt: int, session: str) -> dict[str, Any]:
        main = self.main_head()
        if not main:
            raise RuntimeError("main is unreadable")
        remote = self._remote_tip(branch)
        if remote is None and task.get("wip_continue"):
            return self._continue_wip(branch, main, task["wip_continue"])
        if remote is None:
            return self._fresh(branch, main)
        pr = self._latest_pr(branch)
        gone = "unreadable" if pr is None else self._pr_end(pr, task["id"])
        if gone:
            return self._fresh(self._new_name(task, attempt), main, renamed_from=branch, why=f"its pull request was {gone}")
        resync = task.get("resync") or {}
        extra: dict[str, Any] = {}
        if resync and remote == resync.get("from"):
            # A resync (D-891): the worker merges main into the reviewed head itself, so it is not merged here.
            tip: str | None = remote
            extra = {"resync": True, "main": main, "paths": [str(p) for p in resync.get("paths") or []]}
        else:
            tip, extra = self._over_origin(task, branch, remote, main)
        if tip is None:
            new = self._new_name(task, attempt)
            closed = self._close_open_pr(branch, CONFLICT_NOTE.format(branch=branch, new=new), task["id"], session)
            return self._fresh(new, main, renamed_from=branch, why="merging main into it conflicted", closed_pr=closed, **extra)
        if pr and pr.get("state") == "open" and pr.get("auto_merge"):
            dropped = self._close_open_pr(branch, AUTO_MERGE_NOTE.format(branch=branch), task["id"], session)
            if dropped is None:
                why = "its open pull request has auto-merge on and could not be closed"
                return self._fresh(self._new_name(task, attempt), main, renamed_from=branch, why=why)
            extra["dropped_pr"] = dropped
        self.git("branch", "-f", branch, tip)
        return {"branch": branch, "branch_ready": True, "base": f"origin/{branch}", "base_sha": tip, "remote_sha": remote, **extra}

    def _remote_has(self, branch: str) -> bool:
        """Whether origin has the branch (`git ls-remote --exit-code`: 0 yes, 2 no). Any other answer
        raises, so a branch git could not see is never taken for absent or for a free name (D-583)."""
        code, _, err = self._run(["git", "ls-remote", "--exit-code", "origin", f"refs/heads/{branch}"], None, self.root)
        if code not in (0, 2):
            raise RuntimeError(f"git ls-remote for {branch} failed (exit {code}): {err.strip()[:200]}")
        return code == 0

    def _remote_tip(self, branch: str) -> str | None:
        """origin's tip of the branch, fetched so git can merge it; None only when origin lacks it."""
        if not self._remote_has(branch):
            return None
        tip = self._fetch(branch)
        if tip is None:
            raise RuntimeError(f"git fetch of {branch} failed")
        return tip

    def remote_tip_now(self, branch: str) -> str | None:
        """origin's tip of `branch` now: its SHA, '' when origin has no such branch, None when git cannot say
        (`--after --outcome api_error`, D-3443)."""
        try:
            return self._remote_tip(branch) or ""
        except RuntimeError:
            return None

    def _runner_closed(self, task_id: str) -> list[int]:
        """The pull requests the runner closed itself to drop auto-merge (`runner_closed_prs`, D-583)."""
        return [int(n) for n in st.entry(self.last_state or {"tasks": []}, task_id).get("runner_closed_prs") or []]

    def _pr_end(self, pr: dict[str, Any], task_id: str) -> str:
        """'merged' or 'closed' when the branch's latest pull request ended it, '' when the branch can be
        continued: no pull request, an open one, or one the runner closed itself to drop auto-merge,
        known from the task's `runner_closed_prs` or, when that record was lost, from the marker in the
        runner's closing comment (D-583, D-584)."""
        if pr.get("merged_at"):
            return "merged"
        if pr.get("state") != "closed":
            return ""
        number = int(pr.get("number", 0))
        return "" if number in self._runner_closed(task_id) or self._closed_by_runner(number) else "closed"

    def _closed_by_runner(self, number: int) -> bool:
        """Whether the pull request carries the runner's auto-merge closing comment (DROP_MARKER)."""
        try:
            comments = self.gh_json(f"repos/{self.repo}/issues/{number}/comments?per_page=100")
        except (RuntimeError, ValueError):
            return False  # unknown: the attempt starts a fresh branch, which is always safe
        return isinstance(comments, list) and any(DROP_MARKER in str(c.get("body", "")) for c in comments if isinstance(c, dict))

    def _holds_lease(self, task_id: str, session: str) -> bool:
        """Whether, on a fresh read, `session` holds a live lease on the task. The read leaves the cached
        heads, blob and states as they were (like update_state), so a later push_state still pushes onto
        the state this attempt read, and a race is still caught (D-584)."""
        saved = (self.state_head, self.lease_head, self.state_blob, self.last_state, self.first_state)
        try:
            fresh = self.read_state()
        finally:
            self.state_head, self.lease_head, self.state_blob, self.last_state, self.first_state = saved
        return any(l.get("task") == task_id and l.get("session") == session for l in st.live_leases(fresh, self.clock()).values())

    def _fresh(self, name: str, main: str, **extra: Any) -> dict[str, Any]:
        self.git("branch", "-f", name, main)
        return {"branch": name, "branch_ready": True, "base": "main", "base_sha": main, **extra}

    def _is_ancestor(self, older: str, newer: str) -> bool:
        return self._run(["git", "merge-base", "--is-ancestor", older, newer], None, self.root)[0] == 0

    def _merge_main(self, branch: str, remote: str, main: str) -> str | None:
        """The merge commit of main into origin's task branch, built without a working tree; None on a
        conflict. Its tree is the update merge's (`UpdateMerge.tree`, D-620), so a retry's branch also
        keeps main's docs/decisions.md entries first and a plan lock both sides rewrote is recomputed."""
        tree, _ = self.updates.tree(remote, main)
        if tree is None:
            return None
        message = f"Merge main into {branch} for the next attempt (D-583)"
        return self.git("commit-tree", tree, "-p", remote, "-p", main, "-m", message, env=self._identity())

    def _latest_pr(self, branch: str) -> dict[str, Any] | None:
        """The branch's latest pull request ({} when it has none); None when the API cannot say."""
        owner = self.repo.split("/")[0]
        try:
            pulls = self.gh_json(f"repos/{self.repo}/pulls?head={owner}:{branch}&state=all&per_page=20")
        except (RuntimeError, ValueError) as exc:
            self.log.append(f"pull requests for {branch} unreadable: {str(exc)[:200]}")
            return None
        return dict(max(pulls, key=lambda p: int(p["number"]))) if pulls else {}

    def _new_name(self, task: dict[str, Any], attempt: int) -> str:
        """`<the task's branch>-a<n>` for the first n from the attempt number that origin does not have."""
        known = next((t.get("branch") for t in self.graph if t.get("id") == task["id"]), None)
        base = str(known or f"claude/task/{task['id']}")
        first = max(attempt, 2)
        for n in range(first, first + 10):
            if not self._remote_has(f"{base}-a{n}"):
                return f"{base}-a{n}"
        raise RuntimeError(f"no free branch name up to {base}-a{first + 9}")

    def _close_open_pr(self, branch: str, body: str, task_id: str, session: str) -> int | None:
        """Close the branch's open pull request (REST), only while `session` still holds the task's live
        lease, and then comment on it; its number, or None when there was none or it could not be closed.
        The comment goes only on a pull request that did close, so it never says what did not happen (D-584)."""
        owner = self.repo.split("/")[0]
        try:
            pulls = self.gh_json(f"repos/{self.repo}/pulls?head={owner}:{branch}&state=open")
        except (RuntimeError, ValueError):
            return None
        if not pulls:
            return None
        number = int(pulls[0]["number"])
        if not self._holds_lease(task_id, session):
            self.log.append(f"pull request #{number} left open: {session} no longer holds the lease on {task_id}")
            return None
        return number if self.close_pr(number, body) else None

    def close_pr(self, number: int, body: str) -> bool:
        """Close a pull request through REST, then comment on it; the comment goes only on one that did
        close, so it never says what did not happen (D-584). Closing also clears its auto-merge."""
        closed = self._run(["gh", "api", "-X", "PATCH", f"repos/{self.repo}/pulls/{number}", "-f", "state=closed"], None, self.root)
        if closed[0] != 0:
            self.log.append(f"pull request #{number} not closed: {closed[2].strip()[:200]}")
            return False
        self._run(["gh", "api", f"repos/{self.repo}/issues/{number}/comments", "-f", f"body={body}"], None, self.root)
        return True

    def reviewed_plus_main(self, reviewed: str, head: str, number: int) -> bool | None:
        """Whether `head` holds exactly the reviewed work combined with main: its tree equals the clean
        automatic merge (`git merge-tree --write-tree`) of `reviewed` with the main commit `head` is based
        on (their merge base), as the runner's own update merge builds it (`UpdateMerge.tree`, D-620).
        That accepts the runner's update merge and GitHub's "Update branch" whether it merges main in or
        rebases onto it, and rejects a new commit, a merge of anything else, and a merge that adds content of its
        own (an "evil merge"). That base must be at or after the reviewed commit's fork point from main,
        so a head crafted on an older main commit is never trusted. The reviewed commit and the pull
        request's head are fetched first, since a fresh checkout may lack them; None when git still
        cannot say (D-584)."""
        if number:
            self._run(["git", "fetch", "--quiet", "origin", f"+refs/pull/{number}/head:refs/runner/pr-{number}"], None, self.root)
        if not self._has_commit(reviewed):
            self._run(["git", "fetch", "--quiet", "origin", reviewed], None, self.root)
        main = self.main_head()
        if not main or not self._has_commit(reviewed) or not self._has_commit(head):
            return None
        code, base, _ = self._run(["git", "merge-base", head, main], None, self.root)
        if code != 0:
            return False if code == 1 else None  # 1: no common history with main
        fresh = self._not_older_than_fork(reviewed, base.strip(), main)
        if fresh is not True:
            return fresh
        try:
            # The update merge's own tree (D-620): git's merge, with docs/decisions.md as main's entries then
            # the branch's, and kit/plan.lock recomputed when both sides rewrote it; None means a conflict.
            tree, _ = self.updates.tree(reviewed, base.strip())
        except RuntimeError:
            return None
        return tree is not None and tree == self.git("rev-parse", f"{head}^{{tree}}", check=False)

    def update_branch(self, branch: str, reviewed: str) -> dict[str, Any]:
        """Merge main into a task branch whose head is the reviewed head (stage C, D-620).

        {"status": "current"} when main is already in it; "moved" when origin's branch is not the
        reviewed head (someone pushed: the next cycle judges the new head); "conflict" with `paths`
        when a path other than docs/decisions.md and a lock both sides kept true conflicts (never
        resolved here); "pushed" with `sha` and `main` once the merge commit, checked against
        `UpdateMerge.tree` first, was pushed as a fast-forward (never forced); "push_failed" with the
        rejection; "error" when git cannot say. A dry run builds nothing."""
        if self.dry_run:
            return {"status": "current"}
        try:
            return self._update_branch(branch, reviewed)
        except BEST_EFFORT_ERRORS as exc:
            self.log.append(f"update merge of {branch} not made: {str(exc)[:200]}")
            return {"status": "error", "why": str(exc)[:200]}

    def _update_branch(self, branch: str, reviewed: str) -> dict[str, Any]:
        main = self.main_head()
        remote = self._remote_tip(branch) if main else None
        if not main or remote != reviewed:
            return {"status": "moved", "why": f"origin/{branch} is {str(remote)[:12]}, not the reviewed head {reviewed[:12]}"}
        built = self._built_update(branch, reviewed, main)
        if built["status"] != "built":
            return built
        sha = str(built["sha"])
        if not self.push_branch(branch, sha):
            return {"status": "push_failed", "why": self.last_rejection, "main": main}
        self.log.append(f"update merge: main {main[:12]} merged into {branch} as {sha[:12]}")
        return {"status": "pushed", "sha": sha, "main": main}

    def _built_update(self, branch: str, reviewed: str, main: str) -> dict[str, Any]:
        """The update merge of the main commit `main` into `reviewed`, built and checked but not pushed: the
        one rule both stage C (`_update_branch`, D-620) and the hand-in (`hand_in_merge`, D-2798) use.
        {"status": "current"} when main is already in it; "conflict" with `paths` and `main`; "error" when
        the commit fails its own tree check (`is_update_merge` against exactly `reviewed` and `main`);
        "built" with `sha` and `main`. RuntimeError when git fails."""
        if self._is_ancestor(main, reviewed):
            return {"status": "current"}
        sha, conflicts = self.updates.commit(reviewed, main, branch)
        if sha is None:
            return {"status": "conflict", "paths": conflicts, "main": main}
        if self.updates.is_update_merge(reviewed, sha) != (True, main):
            return {"status": "error", "why": f"the update merge {sha[:12]} failed its own tree check"}
        return {"status": "built", "sha": sha, "main": main}

    def hand_in_merge(self, branch: str, reviewed: str) -> dict[str, Any]:
        """The update merge of main into a reviewed head that is already behind main at hand-in, built
        before the push so the one push carries the reviewed head and this merge and only the merged
        head's checks run (D-2798). It is `_built_update`, the very commit stage C would build and check
        later (same tree, parents, message, identity and dates), so the cycle adopts it as "the reviewed
        work plus main" exactly as it adopts a stage-C merge. Nothing is pushed here. A conflict, a
        failed tree check or a git error is logged, and the cycle then pushes the reviewed head unmerged
        as before, for stage C to handle. A dry run builds nothing ("current")."""
        if self.dry_run:
            return {"status": "current"}
        try:
            main = self.main_head()
            built = self._built_update(branch, reviewed, main) if main else {"status": "error", "why": "main is unreadable"}
        except BEST_EFFORT_ERRORS as exc:
            built = {"status": "error", "why": str(exc)[:200]}
        if built["status"] == "built":
            self.log.append(f"hand-in merge: main {built['main'][:12]} merged into {branch} as {built['sha'][:12]} before the push (D-2798)")
        elif built["status"] != "current":
            why = ", ".join(built.get("paths") or []) or str(built.get("why") or "")
            self.log.append(f"hand-in merge of {branch} not made ({built['status']}: {why[:200]}); the reviewed head is pushed unmerged")
        return built

    def update_merge_of(self, reviewed: str, head: str, number: int) -> bool | None:
        """Whether `head` is an update merge of the reviewed head: its parents are exactly the reviewed
        commit and a commit on main, and its tree is `UpdateMerge.tree` of the two (D-620). The runner's
        own update merge whose record was lost, or GitHub's "Update branch" by merge. None when git
        cannot say."""
        if number:
            self._run(["git", "fetch", "--quiet", "origin", f"+refs/pull/{number}/head:refs/runner/pr-{number}"], None, self.root)
        tip = self.main_head()
        if not tip or not self._has_commit(reviewed) or not self._has_commit(head):
            return None
        try:
            merged, main = self.updates.is_update_merge(reviewed, head)
        except RuntimeError:
            return None
        if not merged or self.in_main(main) is not True:
            return False
        return self._not_older_than_fork(reviewed, main, tip)  # as reviewed_plus_main checks its base (D-584)

    def _not_older_than_fork(self, reviewed: str, base: str, main: str) -> bool | None:
        """Whether `base` (the main commit a head was built on) is at or after the reviewed commit's own
        fork point from main: a head built on an older main commit could carry back a change main has
        since reverted (D-584). None when git cannot say."""
        code, fork, _ = self._run(["git", "merge-base", reviewed, main], None, self.root)
        if code != 0:
            return False if code == 1 else None
        return self._is_ancestor(fork.strip(), base)

    def _has_commit(self, sha: str) -> bool:
        return bool(sha) and self._run(["git", "cat-file", "-e", f"{sha}^{{commit}}"], None, self.root)[0] == 0

    def collect_result(
        self, task: dict[str, Any], outcome: str, transcripts: list[str], reviewer_transcripts: list[str],
        log: str = "", reset_at: datetime | None = None, proof: review_proof.Proof | None = None,
        smoke: dict[str, Any] | None = None,
    ) -> WorkerResult:
        """A WorkerResult from what the runner reads itself: git diff --no-renames and the transcripts.
        With a `proof` (`--after` passes one), a submitted head must first pass `review_proof.check` on the
        worker's own head, or the hand-in fails with its REVIEW_MISSING log before any runner commit, gate
        or push (D-3728); without one nothing is checked. A submitted head whose docs/decisions.md has new
        entries filed before its base's last entry gets a runner commit on top that moves them to the end
        (`_hand_in_in_order`, D-1029). With `smoke` (a fix round's hand-off record, `--after` passes one) a head
        that passed the gate also gets the runner's own full smoke (`after_smoke`, D-3530). A submitted hand-in
        whose main stays unread (`_handin_main`) is a `vendor_outage`: nothing pushed, attempts unchanged, usage
        kept (D-6089)."""
        branch = self.branch_for(task["id"])
        base = self._read_main()
        head = self.git("rev-parse", f"refs/heads/{branch}", check=False)
        if outcome == "submitted" and not head:
            # No task branch: work left on a detached HEAD or another branch must never pass as an empty
            # hand-in that certifies main, so the attempt fails (D-551).
            return WorkerResult("tests_failed", log=f"no task branch {branch} to hand in", branch=branch)
        base = self._handin_main(base) if outcome == "submitted" else base
        if outcome == "submitted" and not base:
            self.log.append(MAIN_UNREAD)
            return self._read_result("vendor_outage", [], reset_at, MAIN_UNREAD, branch, head, transcripts, reviewer_transcripts, None)
        remote = self._fetch(branch) if outcome == "submitted" else None
        if remote and not self._is_ancestor(remote, head):
            # The push would be rejected as a non-fast-forward, and the runner never force-pushes (D-583).
            return WorkerResult("tests_failed", log=NOT_BUILT_ON.format(branch=branch), branch=branch, head_sha=head)
        refused = review_proof.check(task, branch, head, base, proof, self._git_out, self.log) if proof and outcome == "submitted" else ""
        outcome, log = ("tests_failed", refused) if refused else (outcome, log)
        if outcome == "submitted" and base:
            head = self._hand_in_in_order(branch, head, base)
            red = self.prehandin(branch, head, base)  # a red gate fails the hand-in before any review record or push (D-1300)
            red = red or (self.after_smoke(head, smoke) if smoke is not None else "")  # a fix round's head (D-3530)
            outcome, log = ("tests_failed", red) if red else (outcome, log)
        changed = self.git("diff", "--no-renames", "--name-only", f"{base}...{head}", check=False) if head else ""
        return self._read_result(outcome, [p for p in changed.splitlines() if p], reset_at, log, branch, head, transcripts,
                                 reviewer_transcripts, self._commits_ahead(base, head))

    def _read_result(
        self, outcome: str, changed: list[str], reset_at: datetime | None, log: str, branch: str, head: str,
        transcripts: list[str], reviewer_transcripts: list[str], ahead: int | None,
    ) -> WorkerResult:
        """`collect_result`'s WorkerResult with the transcripts' evidence and usage, worker and reviewer both
        counted for pacing, so an outage hold keeps the attempt's spend too (D-6089)."""
        evidence, usage = read_transcripts(transcripts)
        review, review_usage = read_transcripts(reviewer_transcripts)
        split = {"worker": role_reading(transcripts, usage), "reviewer": role_reading(reviewer_transcripts, review_usage)}
        usage = {k: usage.get(k, 0) + review_usage.get(k, 0) for k in {*usage, *review_usage}}  # both count (pacing)
        return WorkerResult(outcome, changed, evidence, reset_at, log, branch, head, review, usage, ahead, split)

    def _handin_main(self, base: str) -> str:
        """main's head for a submitted hand-in: `base` (the first read), else main read again after each of
        MAIN_REREAD_WAITS, with no wait after the read that worked; '' when every read failed (D-6089, D-6103)."""
        for wait in MAIN_REREAD_WAITS:
            if base:
                break
            self.sleep(wait)
            base = self._read_main()
        return base

    def _read_main(self) -> str:
        """One hand-in read of main's head: its fetch within MAIN_FETCH_TIMEOUT (HANDIN_FETCH); '' when it fails,
        times out or raises RuntimeError, an unread main (D-6103)."""
        token = HANDIN_FETCH.set(time.monotonic() + MAIN_FETCH_TIMEOUT)
        try:
            return self.main_head()
        except (subprocess.TimeoutExpired, RuntimeError):
            return ""
        finally:
            HANDIN_FETCH.reset(token)

    def _git_out(self, *args: str) -> str | None:
        """`git <args>` on the checkout: its stripped stdout, or None when git exits non-zero."""
        code, out, _ = self._run(["git", *args], None, self.root)
        return out.strip() if code == 0 else None

    def prehandin(self, branch: str, head: str, main: str) -> str:
        """'' when main's scripts/prehandin.sh --quick passes on `head` against `main`, else the failure log
        (PREHANDIN_RED, then the gate's last lines, redacted) (D-1300).

        Main's copy of the gate runs (a task branch cannot weaken it) in a detached worktree of the head,
        so the checks run over exactly the tree that would be pushed, with the head's own scripts as `Ci`
        runs them. Only exit status 1 is red: a gate main does not have yet, a dry run, a worktree git
        cannot make, a timeout or any other exit (3 is the gate's own "cannot check": no base, no merge
        base) is logged and lets the hand-in through, so the gate never fails an attempt for a reason that
        is not the work's. A check script main added after the head was made is skipped by the gate."""
        script = self._show(main, PREHANDIN) if main and head and not self.dry_run else None
        if not script:
            return ""
        with tempfile.TemporaryDirectory() as tmp:
            tree, gate = Path(tmp) / "head", Path(tmp) / "prehandin.sh"
            gate.write_text(script, encoding="utf-8")
            if self._run(["git", "worktree", "add", "--detach", str(tree), head], None, self.root)[0] != 0:
                self.log.append(f"pre-hand-in gate not run: no worktree of {head[:12]}")
                return ""
            try:
                code, out, err = self._run(["env", f"PREHANDIN_ROOT={tree}", "bash", str(gate), "--quick", "--base", main,
                                            "--branch", branch], None, tree)
            except subprocess.TimeoutExpired:
                code, out, err = 124, "", f"timed out after {PREHANDIN_TIMEOUT} seconds"
            finally:
                self.git("worktree", "remove", "--force", str(tree), check=False)
        return self._gate_verdict(head, code, out + err)

    def _gate_verdict(self, head: str, code: int, output: str) -> str:
        """The gate's exit status and output as prehandin's answer, with one cycle-log line (D-1300)."""
        rows = [_redact_gate_row(r)[:EXCERPT_WIDTH] for r in output.strip().splitlines()]
        last = rows[-1] if rows else ""
        if code != 1:
            self.log.append(f"pre-hand-in gate on {head[:12]}: exit {code}; {last}" + ("" if code == 0 else " (not a verdict: let through)"))
            return ""
        self.log.append(f"pre-hand-in gate on {head[:12]}: red; {last}")
        tail = "\n".join(rows[-PREHANDIN_LINES:])[-PREHANDIN_CAP:]
        return f"{PREHANDIN_RED} on {head[:12]} (bash scripts/prehandin.sh, D-1300):\n{tail}"

    def after_smoke(self, head: str, run: dict[str, Any]) -> str:
        """The runner's own full smoke of a fix round's head, outside the model (D-3530): '' lets the hand-in
        through (green, or no verdict: a dry run, no Actions job, a head git cannot check out, a timeout (124 or
        `timed_out`), a run that ended without a result, each logged as `prehandin` does); AFTER_SMOKE_PENDING
        while it runs; AFTER_SMOKE_RED with its last lines (redacted, capped) on any other finished exit but 0,
        a signal too, since smoke.sh runs `set -euo pipefail` (D-6089, amending D-3774 (3)). `run` is the hand-off's
        record {sha, job, pid, then exit, timed_out, output}, updated in place: a call on the same head takes its
        result or waits for the same run, a new head stops the old run and starts a new one. The run is
        `--pre-smoke` for the head started detached (`bg_start`, PRE_SMOKE_HEAD): the smoke's own tree, seed,
        pinned mtimes and environment (D-1890, D-2028), waited for up to `smoke_wait` per runner call (D-2560)."""
        why = "dry-run" if self.dry_run else "" if job_id() else "no Actions job"
        if not why and run.get("sha") != head and not self._has_commit(head):
            why = f"no worktree of {head[:12]}"
        if why:
            self.log.append(f"runner smoke on {head[:12]}: not run ({why}; let through)")
            return ""
        if run.get("sha") != head or ("exit" not in run and run.get("job") != job_id()):
            self._start_after_smoke(head, run)
        if "exit" not in run:
            self._await_after_smoke(head, run)
        return self._after_smoke_verdict(head, run)

    def _start_after_smoke(self, head: str, run: dict[str, Any]) -> None:
        """Stop this job's background smoke while one still runs (an earlier head's), then start `--pre-smoke` for
        `head` detached and record it in SMOKE_BG, as `_background_smoke` does, and in `run` (D-3530, D-2560)."""
        base = smoke_target_dir().parent
        bg = _read_json(base / SMOKE_BG) or {}
        if bg.get("job") == job_id() and isinstance(bg.get("pid"), int) and self.bg_alive(bg["pid"]):
            self.log.append(f"the background smoke of {str(bg.get('sha'))[:12]} {self.bg_stop()}: the hand-in's head is now {head[:12]}")
        (base / SMOKE_BG_CHILD).unlink(missing_ok=True)
        pid = self.bg_start(head, self.root)
        _write_json(base / SMOKE_BG, {"sha": head, "job": job_id(), "pid": pid, "at": _utc_now()})
        _mark_smoke_ran()
        run.clear()
        run.update(sha=head, job=job_id(), pid=pid)
        self.log.append(f"runner smoke on {head[:12]}: started in the background (pid {pid}, D-3530)")

    def _await_after_smoke(self, head: str, run: dict[str, Any]) -> None:
        """Wait for the run's result until `smoke_wait` after `wait_from` (D-2560) and put it in `run`: exit,
        timed_out and output (`_smoke_tail`); a run that ended without a result is exit 124, no verdict."""
        pid, deadline = run.get("pid"), self.wait_from + self.smoke_wait
        while True:
            alive = isinstance(pid, int) and self.bg_alive(pid)
            pre, _ = _pre_result(head)
            if pre is not None and "plan_half_of" not in pre:  # the hand-in smoke is always the full one (D-5682)
                run.update(exit=int(pre["exit"]), timed_out=pre.get("timed_out") is True, output=_smoke_tail(pre))
                return
            if not alive:
                run.update(exit=124, timed_out=False, output="the background smoke ended without a result")
                return
            if self.monotonic() >= deadline:
                return
            self.sleep(min(SMOKE_POLL, max(0.0, deadline - self.monotonic())))

    def _after_smoke_verdict(self, head: str, run: dict[str, Any]) -> str:
        """`after_smoke`'s answer from `run`, with one cycle-log line (D-3530)."""
        if "exit" not in run:
            self.log.append(f"runner smoke on {head[:12]}: still running in the background ({round(self.smoke_wait)} s per runner call)")
            return f"{AFTER_SMOKE_PENDING} on {head[:12]} (bash scripts/smoke.sh, D-3530)"
        code, output = run.get("exit"), str(run.get("output") or "")
        last = output.strip().splitlines()[-1] if output.strip() else ""
        if code not in (0, 124) and run.get("timed_out") is not True:
            self.log.append(f"runner smoke on {head[:12]}: red; {last}")
            return f"{AFTER_SMOKE_RED} on {head[:12]} (bash scripts/smoke.sh, D-3530):\n{output}"
        self.log.append(f"runner smoke on {head[:12]}: exit {code}; {last}" + ("" if code == 0 else " (not a verdict: let through)"))
        return ""

    def _decisions_in_order(self, branch: str, head: str, main: str) -> str | None:
        """`UpdateMerge.in_order` of `head`: a commit on top of it whose docs/decisions.md has the new
        entries after main's last entry, or None when there is nothing to fix, nothing safe to do (a
        changed or removed entry stays a real failure for scripts/check_pr_change.py) or git fails (D-1029)."""
        try:
            fixed = self.updates.in_order(head, main, branch)
        except RuntimeError as exc:
            self.log.append(f"decision entries of {branch} not re-ordered: {str(exc)[:200]}")
            return None
        if fixed:
            self.log.append(f"decision entries of {branch} moved after main's last entry as {fixed[:12]} (D-1029)")
        return fixed

    def _hand_in_in_order(self, branch: str, head: str, main: str) -> str:
        """The hand-in's head after `_decisions_in_order`: the local task branch moves to the fixing commit
        (a fast-forward of the checkout when the branch is checked out, so the working tree follows; the
        old head when that fails), and the push that follows carries it (D-1029)."""
        fixed = self._decisions_in_order(branch, head, main)
        if not fixed:
            return head
        if self.git("symbolic-ref", "-q", "HEAD", check=False) == f"refs/heads/{branch}":
            code, _, err = self._run(["git", "merge", "--ff-only", "--quiet", fixed], None, self.root)
        else:
            code, _, err = self._run(["git", "update-ref", f"refs/heads/{branch}", fixed, head], None, self.root)
        if code != 0:
            self.log.append(f"decision entries of {branch} not re-ordered: {err.strip()[:200]}")
            return head
        return fixed

    def _commits_ahead(self, base: str, head: str) -> int | None:
        """The head's commits that main lacks (`git rev-list --count base..head`); 0 is an empty hand-in
        (only ever for a task branch that exists), None when git cannot say (D-551)."""
        out = self.git("rev-list", "--count", f"{base}..{head}", check=False) if base and head else ""
        return int(out) if out.isdigit() else None

    def run_worker(self, task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> WorkerResult:
        command = os.environ.get("RUNNER_WORKER_CMD", "")
        if self.dry_run or not command:
            return WorkerResult("handed_off")
        with tempfile.TemporaryDirectory() as tmp:
            files = {name: Path(tmp) / name for name in ("task.json", "log.txt", "result.json")}
            files["task.json"].write_text(json.dumps(task), encoding="utf-8")
            files["log.txt"].write_text(log, encoding="utf-8")
            mark = model_window.mark_of(task)
            alias = mark["alias"] if mark and mark["model"] == model else alias_for(model)
            env = dict(os.environ, RUNNER_TASK_FILE=str(files["task.json"]), RUNNER_MODEL=model,
                       RUNNER_MODEL_ALIAS=alias, RUNNER_LOG_FILE=str(files["log.txt"]),
                       RUNNER_BRANCH=self.branch_for(task["id"]), RUNNER_RESULT_FILE=str(files["result.json"]))
            code = wait_with_heartbeat(subprocess.Popen(shlex.split(command), cwd=self.root, env=env), heartbeat)
            report = json.loads(files["result.json"].read_text(encoding="utf-8")) if files["result.json"].exists() else {}
        if not report:
            return WorkerResult("tests_failed", log=f"worker command exited {code} without a result file")
        reset = st.parse(report["reset_at"]) if report.get("reset_at") else None
        return self.collect_result(task, str(report.get("outcome", "tests_failed")), list(report.get("transcripts", [])),
                                   list(report.get("reviewer_transcripts", [])), str(report.get("log", "")), reset)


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
