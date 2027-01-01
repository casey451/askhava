"""Collect worker results and run the hand-in gates."""

from __future__ import annotations

import json
import os
import shlex
import subprocess
import tempfile
import time
from collections.abc import Callable
from datetime import datetime
from pathlib import Path
from typing import Any
from runner import model_window, review_proof, state as st
from runner.cycle import WorkerResult

from runner.github_commands import (
    SMOKE_BG, SMOKE_BG_CHILD, SMOKE_POLL, PREHANDIN, PREHANDIN_TIMEOUT, PREHANDIN_RED, PREHANDIN_LINES,
    PREHANDIN_CAP, AFTER_SMOKE_PENDING, AFTER_SMOKE_RED, EXCERPT_WIDTH, NOT_BUILT_ON, _redact_gate_row,
    MAIN_UNREAD, MAIN_REREAD_WAITS, MAIN_FETCH_TIMEOUT, HANDIN_FETCH,
)
from runner.smoke_process import (
    smoke_target_dir, _mark_smoke_ran, job_id, _read_json, _write_json, _utc_now, _pre_result, _smoke_tail,
)
from runner.github_reporting import alias_for, wait_with_heartbeat, read_transcripts, role_reading


class WorkerHandoff:
    """Collect worker results and run the hand-in gates."""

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
