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

from runner.github_commands import (
    Runner, STATE_FILE, LEASE_FILE, NIGHTLY_FILE, RUNNER_LOG, ANSWERS_FILE, DECISIONS_FILE, TASKS_FILE,
    PUSH_RETRIES, SMOKE_TIMEOUT, SMOKE_TARGET, SMOKE_TREE, SMOKE_MTIMES, SMOKE_RAN, WARM_TIMEOUT,
    PRE_SMOKE_TIMEOUT, SMOKE_PRE, SMOKE_PRE_LOG, PRE_SESSION, SMOKE_BACKGROUND, PRE_SMOKE_HEAD, PRE_SMOKE_STATE,
    PRE_SMOKE_NIGHTLY, PRE_SMOKE_BASE, PLAN_HALF, SMOKE_BG, SMOKE_BG_LOG, BACKGROUND, SMOKE_BG_CHILD,
    SMOKE_POLL, SMOKE_WAIT, SMOKE_STOP_WAIT, SHA, TRAIN_REF, _BACKGROUND, WARM_COMMANDS, WARM_SAVE_SECONDS,
    TOOLCHAIN, PREHANDIN, PREHANDIN_TIMEOUT, PREHANDIN_RED, PREHANDIN_LINES, PREHANDIN_CAP, AFTER_SMOKE_PENDING,
    AFTER_SMOKE_RED, UPDATE_ATTEMPTS, UPDATE_ERRORS, RUNNER_FILES, HEARTBEAT_SECONDS, HEAD_POLLS,
    HEAD_POLL_SECONDS, ALIASES, FAILED_CONCLUSIONS, FAILURE_LOG_CAP, EXCERPT_LINES, EXCERPT_WIDTH,
    LOG_RETRY_SECONDS, JOB_URL, RUN_URL, TOKEN_LIKE, BEST_EFFORT_ERRORS, NOT_BUILT_ON, JOB_TOKEN_READS,
    TWIN_TREE_READS, RUN_STATUS_READ, RERUN_POST, RERUN_FRESH, PLAN_MERGE, RUNNER_WORKFLOW, AUTO_MERGE_NOTE,
    CONFLICT_NOTE, _gate_call, _gate_env, _timeout_for, _pii_patterns, GATE_REDACT, _redact_gate_row,
    SMOKE_DROPPED_ENV, ENV_ASSIGN, MAIN_UNREAD, MAIN_REREAD_WAITS, MAIN_REREADS, MAIN_FETCH_TIMEOUT,
    HANDIN_FETCH, REMOTE_GIT, WIP_GIT, _long_token_args, _job_token_read, _job_token_call, _rerun_post,
    _long_token_env, _env_for, _push_env, _wip_call, _wip_push, _wip_git_env, _locked_git_env, _job_git_env,
    _git_token_env,
)
from runner.smoke_process import (
    _smoke_env, _actions_run, smoke_target_dir, smoke_tree_dir, pin_smoke_mtimes, _mark_smoke_ran, run_warm,
    run_pre_smoke, _note_child, job_id, start_background_smoke, process_alive, stop_background_smoke,
    _signal_groups, _read_json, write_pre_smoke, _write_json, _utc_now, _pre_result, _pinned_base,
    _plan_half_line, SMOKE_RED_CAP, CARGO_PANIC, CARGO_FAILED_TEST, CARGO_RERUN, PANIC_LINES, _panic_end,
    _failures_end, _cargo_failure_rows, _smoke_tail, warm_commands, stamp_tree_now, ARTIFACT, SEED_DIRS,
    SEED_MARGIN, seed_files, copy_seed, _tree_size, _smoke_entries, _member_names, _read_mtimes,
)
from runner.github_reporting import (
    parse_inbox_file, log_excerpt, fit_failure_log, annotation_lines, _run_of, _job_id, state_diff,
    _stage_counts, _waits_for, _plan_gap_line, _owned_gap_line, _attention, _running, Board, _redact, _safe,
    _day_sections, _needs_attention, render_status, new_answers, alias_for, wait_with_heartbeat,
    read_transcripts, role_reading, AGENT_ID, agent_id_list, find_transcripts,
)
from runner.github_smoke import SmokeChecks
from runner.github_checks import PullRequests
from runner.github_branches import TaskBranches
from runner.github_handoff import WorkerHandoff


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


def _run(args: list[str], stdin: str | None, cwd: Path, env: dict[str, str] | None, timeout: float = 600) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, input=stdin, capture_output=True, text=True, cwd=cwd, timeout=timeout, check=False, env=env)


class GitHubEnv(SmokeChecks, PullRequests, TaskBranches, WorkerHandoff):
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
        name = self.git("config", "user.name", check=False) or "Laftly runner"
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
