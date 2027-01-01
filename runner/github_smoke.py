"""Select and run smoke checks for a repository revision."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import time
from pathlib import Path
from typing import Any
from runner import state as st
from runner.state import State

from runner.github_commands import (
    STATE_FILE, SMOKE_TIMEOUT, SMOKE_MTIMES, WARM_TIMEOUT, PRE_SMOKE_TIMEOUT, SMOKE_PRE, SMOKE_PRE_LOG,
    PRE_SESSION, PRE_SMOKE_HEAD, PRE_SMOKE_STATE, PRE_SMOKE_NIGHTLY, PRE_SMOKE_BASE, PLAN_HALF, SMOKE_BG,
    BACKGROUND, SMOKE_BG_CHILD, SMOKE_POLL, SHA, WARM_SAVE_SECONDS, _redact_gate_row,
)
from runner.smoke_process import (
    smoke_target_dir, smoke_tree_dir, pin_smoke_mtimes, _mark_smoke_ran, job_id, _read_json, write_pre_smoke,
    _write_json, _utc_now, _pre_result, _pinned_base, _plan_half_line, warm_commands, stamp_tree_now,
    SEED_MARGIN, seed_files, copy_seed, _tree_size, _member_names, _read_mtimes,
)


class SmokeChecks:
    """Select and run smoke checks for a repository revision."""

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
