"""Command policy, scoped environments, and gate log redaction."""

from __future__ import annotations

import contextvars
import importlib.util
import os
import re
import subprocess
import time
from collections.abc import Callable
from pathlib import Path
from runner import wip
from runner.chance_rerun import ANSI
from runner.cycle import DROP_MARKER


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
SMOKE_TREE = "laftly-smoke"  # the smoke worktree's fixed folder under RUNNER_TEMP, the same every run (D-1890)
SMOKE_MTIMES = "smoke-mtimes.json"  # in the smoke's target dir: each tracked file's blob and the mtime it gets (D-1890)
SMOKE_RAN = "smoke-ran"  # beside the smoke's target dir: this job ran the smoke, so backup-runner.yml saves its cache (D-1911)
WARM_TIMEOUT = 1200  # seconds for `--warm-smoke`, a workflow step before the session with no 600-second Bash call (D-2007)
PRE_SMOKE_TIMEOUT = 5400  # seconds for `--pre-smoke`'s scripts/smoke.sh, the start-routine smoke run before the session (D-2028, D-5682, D-7306, D-7736)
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
    ("cargo", "build", "-p", "laftly-server", "--locked"),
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
