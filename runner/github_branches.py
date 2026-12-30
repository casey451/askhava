"""Prepare branches, update merges, work in progress and train refs."""

from __future__ import annotations

import functools
import json
import re
import time
from datetime import datetime, timezone
from typing import Any
from runner import state as st, wip
from runner.cycle import DROP_MARKER

from runner.github_commands import (
    TRAIN_REF, BEST_EFFORT_ERRORS, AUTO_MERGE_NOTE, CONFLICT_NOTE, WIP_GIT, _job_git_env,
)


class TaskBranches:
    """Prepare branches, update merges, work in progress and train refs."""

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
