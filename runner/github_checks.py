"""Inspect checks and pull requests, retry eligible checks, and coordinate merging."""

from __future__ import annotations

import json
import os
import tempfile
import time
import uuid
from pathlib import Path
from typing import Any
from runner import chance_rerun, state as st, status, verify
from runner.outbox import write_outbox

from runner.github_commands import (
    STATE_FILE, PUSH_RETRIES, RUNNER_FILES, HEAD_POLLS, HEAD_POLL_SECONDS, FAILED_CONCLUSIONS,
    LOG_RETRY_SECONDS, TOKEN_LIKE, BEST_EFFORT_ERRORS, RERUN_FRESH, RUNNER_WORKFLOW,
)
from runner.smoke_process import _actions_run
from runner.github_reporting import log_excerpt, fit_failure_log, annotation_lines, _run_of, _job_id


class PullRequests:
    """Inspect checks and pull requests, retry eligible checks, and coordinate merging."""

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
