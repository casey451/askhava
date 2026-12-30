"""Evaluate pull request progress, hand-in checks and completion proofs."""

from __future__ import annotations

from collections.abc import Callable
from datetime import datetime, timedelta
from typing import Any
from runner import lanes, outbox, proof, state as st, verify
from runner.state import State

from runner.cycle_types import (
    RESYNC, RESYNC_LIMIT, UPDATE_CONFLICT, RESYNC_CLOSE, UPDATE_PUSH_LIMIT, UPDATE_WAIT, UPDATE_STUCK,
    UPDATE_CLOSE, NO_CHANGES, UNREVIEWED_MERGE, UNREVIEWED_HEAD, UPDATED_HEAD, UNREVIEWED_CLOSE, HEAD_UNPLACED,
    HEAD_CHECK_WAIT, DROP_MARKER, Env, Config,
)
from runner.cycle_attempts import record_failure, _close_history
from runner.cycle_smoke import set_main_red
from runner.cycle_health import mark_owned_gap


def _current_pr(env: Env, task: dict[str, Any]) -> dict[str, Any] | None:
    """The task's pull request for this attempt, or None when it has none yet or the branch's latest
    is an earlier attempt's beside an empty hand-in already on main (D-584)."""
    pr = env.pr_for(task["id"])
    return None if pr is not None and _earlier_pr(task, pr, env) else pr


def _resolve_one(state: State, env: Env, cfg: Config, now: datetime, task: dict[str, Any],
                 pr: dict[str, Any] | None, may_update: bool) -> tuple[State, str]:
    """One MERGE_PENDING task with its `_current_pr`: merged (DONE or a red main), still open, or absent;
    `may_update` is whether it may bring its branch up to date with main (the merge line, D-3418)."""
    if pr is None:
        return _without_pr(state, env, task, now)
    return _resolve_pr(state, env, cfg, now, task["id"], pr, may_update)


def _resolve_pr(state: State, env: Env, cfg: Config, now: datetime, tid: str, pr: dict[str, Any],
                may_update: bool = True) -> tuple[State, str]:
    """A MERGE_PENDING task whose pull request exists: merged (DONE or a red main) or still open. The one rule
    by which both the cycle and `resolve_merged` (D-3141) close a merge; `may_update` (the merge line's
    turn, D-3418) only matters to an open pull request."""
    reviewed = _head_reviewed(state, env, tid, pr)
    if reviewed is not None and st.entry(state, tid).get("head_check_since"):
        state = st.with_task(state, tid, head_check_since=None)  # the head was placed: the wait is over (D-584)
    if not pr.get("merged"):
        return _open_pr_step(state, env, tid, pr, reviewed, now, may_update)
    if verify.checks_state(pr) == "pending":
        return state, "merge_pending"
    if reviewed is None:
        return _unplaced_merge(state, cfg, tid, pr, now)
    state, result = _merged(state, tid, pr, cfg, now, reviewed)
    return mark_owned_gap(state, env, cfg, tid, now), result


class _EarlyEnv:
    """The Env of `resolve_merged`'s merge-line pass (D-4180): every call goes to the real Env, but
    `_auto_merge` leaves `auto_merge` as read. In the early step `gh pr merge --auto` may fall back to the
    job's own `github.token` (D-502), and a merge that token turned auto-merge on for starts no workflow
    (D-500, D-505), so turning auto-merge on stays the session's cycle's."""

    def __init__(self, env: Env) -> None:
        self._env = env

    def __getattr__(self, name: str) -> Any:
        return getattr(self._env, name)


def _close_merged(base: State, env: Env, cfg: Config, now: datetime) -> tuple[State, bool]:
    """`resolve_merged`'s close (D-3141): every MERGE_PENDING task whose pull request merged with all checks
    finished, by `_resolve_pr` (DONE only from `verify.check_done`, i.e. Ci, Twin and Ally green on the merged
    head, the squash tree equal to it and a reviewed head; otherwise BLOCKED and a red main, as in the
    cycle), each outcome through `_lane_outcome`; (state, whether any was closed)."""
    state, closed = base, False
    for task in [t for t in base["tasks"] if t.get("status") == st.MERGE_PENDING]:
        tid, pr = task["id"], env.pr_for(task["id"])
        if pr is None or not pr.get("merged") or verify.checks_state(pr) == "pending" or _earlier_pr(task, pr, env):
            continue
        if not _proof_ok(state, tid):
            continue  # a cleanup task whose stage proof the cycle records first (`record_proofs`, D-551)
        resolved, result = _resolve_pr(state, env, cfg, now, tid, pr)
        if result == "merge_pending":
            continue  # a merged head not placed yet: its wait is the cycle's to start (D-584)
        state, closed = _lane_outcome(resolved, tid, st.task_lane(task), result, now, env.checks_on), True
    return state, closed


def _lane_outcome(state: State, tid: str, lane: str, result: str, now: datetime,
                  reread: Callable[[str], dict[str, str] | None] = lambda sha: None) -> State:
    """Strikes for the lane fall back (D-620), only for an attempt that ended: a task on the lane DONE
    clears them; a required check that failed on an update merge after the same check passed on the
    reviewed head before it (main's change broke it, `_earlier_of_failed`, which reads a check that was
    still running at the update again through `reread`), or an update merge that conflicted or could
    not be pushed for good, is a strike; any other failed check is the task's own and clears them. A
    merge still waiting never strikes, and neither does a failed check on a hand-in merge, which also leaves
    the strikes as they are (`_unjudged_hand_in`, D-2798), nor one whose earlier results hold no `success`
    and at least one `cancelled` (a run cancelled on a superseded head, D-5554). Lane "1" and the "fix"
    lane never strike."""
    if lane in (st.LANE_ONE, st.FIX_LANE):
        return state
    if result == "check_failed" and _unjudged_hand_in(st.entry(state, tid)):
        return state  # no earlier round to tell main's change from the task's: neither strike nor clear (D-2798)
    earlier = _earlier_of_failed(st.entry(state, tid), reread) if result == "check_failed" else []
    if "success" not in earlier and "cancelled" in earlier:
        return state  # a cancelled earlier run judges nothing: neither strike nor clear (D-5554)
    if result == "done" or (result == "check_failed" and "success" not in earlier):
        return lanes.clear_strikes(state, lane)
    if result in ("check_failed", "update_conflict", "update_push_failed"):
        why = str(st.entry(state, tid).get("last_failure") or st.entry(state, tid).get("reason") or result)
        return lanes.strike(state, lane, f"{tid} {result}: {why[:200]}", now)
    return state


def _unjudged_hand_in(task: dict[str, Any]) -> bool:
    """Whether the attempt's last update merge is a hand-in merge with no checks kept (D-2798): the reviewed
    head never ran a round of its own, so a check that failed on the merge cannot be told apart from one
    main brought in, and `_lane_outcome` neither strikes the lane nor clears its strikes."""
    updates = task.get("update_merges") or []
    return bool(updates) and updates[-1].get("how") == "hand-in" and not updates[-1].get("checks")


FAILED = ("failure", "cancelled", "timed_out")


def _earlier_of_failed(task: dict[str, Any], reread: Callable[[str], dict[str, str] | None]) -> list[str]:
    """The conclusions, on the reviewed head the last update merge started from, of each check that failed
    on the attempt's last head: a `success` among them means main's change broke it (D-620). A check that
    had not finished when the update was recorded is read again now (`reread`, the Env's `checks_on` of
    that head), so it is judged on its final conclusion (D-630); no update or history gives none."""
    updates, history = task.get("update_merges") or [], task.get("history") or []
    if not updates or not history:
        return []
    failed = {str(c.get("name")) for c in history[-1].get("checks") or [] if c.get("conclusion") in FAILED}
    before = dict(updates[-1].get("checks") or {})
    if any(before.get(name) in (None, "None") for name in failed) and updates[-1].get("from"):
        before.update({k: v for k, v in (reread(str(updates[-1]["from"])) or {}).items() if before.get(k) in (None, "None")})
    return [str(before.get(name)) for name in sorted(failed)]


def _earlier_pr(task: dict[str, Any], pr: dict[str, Any], env: Env) -> bool:
    """Whether the branch's latest PR is not this attempt's: the task's reviewed head is already on main
    (an empty hand-in, for which GitHub opens no PR) and the PR carries another head, so the hand-in is
    resolved by _without_pr and never judged by an old merge (D-584)."""
    reviewed = str(task.get("reviewed_sha") or "")
    return bool(reviewed) and pr.get("head_sha") != reviewed and env.in_main(reviewed) is True


def _head_reviewed(state: State, env: Env, tid: str, pr: dict[str, Any]) -> bool | None:
    """Whether the PR's head is the task's `reviewed_sha`, or holds exactly that work combined with main
    (GitHub's "Update branch", by merge or rebase); True when the task has no `reviewed_sha` to compare
    with; None when git cannot say (D-583, D-584)."""
    reviewed, head = str(st.entry(state, tid).get("reviewed_sha") or ""), str(pr.get("head_sha") or "")
    if not reviewed or head == reviewed or head in _earlier_reviewed(st.entry(state, tid)):
        return True
    return env.reviewed_plus_main(reviewed, head, int(pr.get("number") or 0))


def _earlier_reviewed(task: dict[str, Any]) -> set[str]:
    """The task's reviewed heads before its update merges (D-620): reviewed work on an older main. A PR
    still showing one just after an update merge was pushed is GitHub catching up, not new work."""
    return {str(u.get("from")) for u in task.get("update_merges") or [] if u.get("from")}


def _open_pr_step(state: State, env: Env, tid: str, pr: dict[str, Any], reviewed: bool | None, now: datetime,
                  may_update: bool = True) -> tuple[State, str]:
    """An unmerged PR (D-584). A head nobody reviewed (or one git cannot place) is a failed attempt,
    never a wait for an auto-merge the runner refuses; if auto-merge is on, the PR is closed first so
    GitHub cannot merge that head, and if the close fails the task stays MERGE_PENDING so `_merged`
    still judges whatever merges. Red checks fail the attempt. An update merge of the reviewed head
    (the runner's own whose record was lost, or GitHub's "Update branch" by merge) becomes the reviewed
    head, and a reviewed head that fell behind main is brought up to date (`_update_step`, D-620), only
    while `may_update` (the merge line's turn, D-3418).
    Another reviewed head updated from main merges only if auto-merge is already on; with it off the
    runner cannot turn it on for that head, so that too is a failed attempt. Otherwise auto-merge is
    turned on."""
    head, task = str(pr.get("head_sha") or ""), st.entry(state, tid)
    if not reviewed:
        return _unreviewed_step(state, env, tid, pr, head)
    if verify.checks_state(pr) == "failed":
        reason = pr.get("failure_log") or "required check failed on head"
        return _close_history(record_failure(state, tid, reason), tid, pr, "check_failed"), "check_failed"
    if state.get("main_red") and tid != st.FIX_MAIN:
        return state, "merge_pending"  # while main is red only FIX-MAIN moves: no update merge, no auto-merge (D-620)
    sha = str(task.get("reviewed_sha") or "")
    if sha and head != sha and head in _earlier_reviewed(task):
        return _update_wait(state, env, tid, pr, f"the pull request still shows {head[:12]}, the head before the update merge {sha[:12]}", now)
    if sha and head != sha and env.update_merge_of(sha, head, int(pr.get("number") or 0)) is True:
        state, sha = _adopt_update(state, tid, {"from": sha, "to": head, "how": "adopted"}, now), head
    if sha and head == sha and may_update:
        state, stepped = _update_step(state, env, tid, pr, now)
        if stepped:
            return state, stepped
    if pr.get("auto_merge"):
        return state, "merge_pending"
    if sha and head != sha:
        why = UPDATED_HEAD.format(head=head[:12], reviewed=sha[:12])
        return _close_history(record_failure(state, tid, why), tid, pr, "unreviewed_head"), "unreviewed_head"
    return _auto_merge(state, env, tid, head), "merge_pending"


def _unreviewed_step(state: State, env: Env, tid: str, pr: dict[str, Any], head: str) -> tuple[State, str]:
    """A PR head nobody reviewed: close it first when auto-merge is on, then fail the attempt (D-584)."""
    task = st.entry(state, tid)
    state, closed = _drop_auto_merge(state, env, tid, pr, UNREVIEWED_CLOSE.format(head=head[:12]))
    if not closed:
        why = f"PR head {head[:12]} is not the reviewed head and its auto-merge could not be turned off in time; waiting so any merge is judged"
        return st.with_task(state, tid, auto_merge={"enabled": True, "why": why, "head": head}), "merge_pending"
    why = UNREVIEWED_HEAD.format(head=head[:12], reviewed=str(task.get("reviewed_sha"))[:12])
    return _close_history(record_failure(state, tid, why), tid, pr, "unreviewed_head"), "unreviewed_head"


def _drop_auto_merge(state: State, env: Env, tid: str, pr: dict[str, Any], body: str) -> tuple[State, bool]:
    """Close a PR whose auto-merge is on (closing clears it), with the DROP_MARKER comment, and record it
    in `runner_closed_prs` so the retry continues the branch (D-584). (state, False) when the close
    failed or GitHub merged it just before (a close of a merged PR can still answer 200): the task then
    stays MERGE_PENDING so `_merged` judges whatever merged. A PR without auto-merge is left open."""
    if not pr.get("auto_merge"):
        return state, True
    closed = env.close_pr(int(pr.get("number") or 0), body + "\n\n" + DROP_MARKER)
    if not closed or (env.pr_for(tid) or {}).get("merged"):
        return state, False
    known = st.entry(state, tid).get("runner_closed_prs") or []
    return st.with_task(state, tid, runner_closed_prs=[*known, pr.get("number")]), True


def _adopt_update(state: State, tid: str, note: dict[str, Any], now: datetime) -> State:
    """The update merge `note["to"]` of the reviewed head `note["from"]` becomes the task's `reviewed_sha`:
    it holds exactly the reviewed work plus main (checked by the caller against `UpdateMerge.tree`), so
    `_merged`, the unreviewed-head path and auto-merge treat it as reviewed (D-584, D-620)."""
    task = st.entry(state, tid)
    record = {**note, "at": st.iso(now)}
    return st.with_task(state, tid, reviewed_sha=note["to"], update_merges=[*(task.get("update_merges") or []), record][-10:],
                        update_waiting_since=None, update_push_failures=None)


def _update_step(state: State, env: Env, tid: str, pr: dict[str, Any], now: datetime) -> tuple[State, str]:
    """Keep the reviewed head current with main (stage C, D-620); the result is '' when it already is.

    A clean merge is pushed by `env.update_branch` and becomes the reviewed head, and auto-merge stays
    on (or is turned on) for it. A real conflict goes to a resync worker on the same attempt
    (`_conflict_step`, D-891). A rejected push that is not a race counts toward UPDATE_PUSH_LIMIT; a
    merge git cannot make waits at most UPDATE_WAIT."""
    task = st.entry(state, tid)
    done = env.update_branch(str(task.get("branch") or ""), str(task.get("reviewed_sha") or ""))
    status, why = done.get("status"), str(done.get("why") or "")
    if status == "current":
        return (st.with_task(state, tid, update_waiting_since=None) if task.get("update_waiting_since") else state), ""
    if status == "pushed":
        note = {"from": task.get("reviewed_sha"), "to": done["sha"], "main": done.get("main"), "how": "runner", "checks": _head_checks(pr)}
        state = _adopt_update(state, tid, note, now)
        return (state if pr.get("auto_merge") else _auto_merge(state, env, tid, str(done["sha"]))), "branch_updated"
    if status == "conflict":
        return _conflict_step(state, env, tid, pr, done, now)
    if status == "push_failed" and not ("non-fast-forward" in why or "fetch first" in why):
        count = int(task.get("update_push_failures") or 0) + 1
        if count >= UPDATE_PUSH_LIMIT:
            return _update_failed(state, env, tid, pr, f"the update merge could not be pushed {count} times: {why[:300]} (D-620)", "update_push_failed")
        return st.with_task(state, tid, update_push_failures=count), "merge_pending"  # not a strike until the attempt fails
    return _update_wait(state, env, tid, pr, why or str(status), now)


def _head_checks(pr: dict[str, Any]) -> dict[str, str]:
    """{check name: conclusion} of the required checks on the PR's head, kept with an update merge so a
    later failure can be told apart from one main brought in (`_earlier_of_failed`, D-620)."""
    head = pr.get("head_sha")
    # Only finished checks: one still running is left out, and _earlier_of_failed reads it again later (D-630).
    return {str(c.get("name")): str(c.get("conclusion")) for c in pr.get("checks", [])
            if c.get("sha") == head and c.get("name") in verify.REQUIRED_CHECKS and c.get("conclusion")}


def _conflict_step(state: State, env: Env, tid: str, pr: dict[str, Any], done: dict[str, Any], now: datetime) -> tuple[State, str]:
    """A real conflict merging main into the reviewed head (D-891). Within RESYNC_LIMIT resyncs of this
    attempt the task goes back to QUEUED with `resync` set and its `attempts` unchanged, after a PR with
    auto-merge on is closed (a failed close keeps it MERGE_PENDING, so any merge is judged); the next
    claim runs a worker that merges main in on the same branch (`_next_step` takes it first), and its
    hand-in is reviewed and pushed like any other. Past the limit the attempt fails (`_update_failed`)."""
    task, paths = st.entry(state, tid), [str(p) for p in done.get("paths") or ["?"]]
    attempt = int(task.get("attempts", 0)) + 1
    if len([r for r in task.get("resyncs") or [] if r.get("attempt") == attempt]) >= RESYNC_LIMIT:
        return _update_failed(state, env, tid, pr, UPDATE_CONFLICT.format(paths=", ".join(paths), limit=RESYNC_LIMIT), "update_conflict")
    state, closed = _drop_auto_merge(state, env, tid, pr, RESYNC_CLOSE.format(paths=", ".join(paths)))
    if not closed:
        return _held_open(state, tid, pr, f"merging main into the task branch conflicts in {', '.join(paths)}"), "merge_pending"
    note = {"attempt": attempt, "from": str(task.get("reviewed_sha") or ""), "main": str(done.get("main") or ""),
            "paths": paths, "at": st.iso(now)}
    why = f"merging main into the reviewed head conflicts in {', '.join(paths)}; a resync merges it in on this attempt (D-891)"
    queued = st.with_task(state, tid, status=st.QUEUED, resync=note, resyncs=[*(task.get("resyncs") or []), note][-10:],
                          last_failure=why, update_waiting_since=None, update_push_failures=None)
    return _close_history(queued, tid, pr, RESYNC), RESYNC


def _held_open(state: State, tid: str, pr: dict[str, Any], reason: str) -> State:
    """A PR whose auto-merge could not be turned off: the task stays MERGE_PENDING so any merge is judged."""
    why = f"{reason[:300]}; its auto-merge could not be turned off in time, so it waits and any merge is judged"
    return st.with_task(state, tid, auto_merge={"enabled": True, "why": why, "head": str(pr.get("head_sha") or "")})


def _update_failed(state: State, env: Env, tid: str, pr: dict[str, Any], reason: str, result: str) -> tuple[State, str]:
    """The update merge failed for good: close the PR first when its auto-merge is on (so nothing merges
    while the task is back in the queue), then fail the attempt; a failed close keeps it MERGE_PENDING."""
    state, closed = _drop_auto_merge(state, env, tid, pr, UPDATE_CLOSE.format(why=reason[:300]))
    if not closed:
        return _held_open(state, tid, pr, reason), "merge_pending"
    failed = st.with_task(record_failure(state, tid, reason), tid, update_waiting_since=None, update_push_failures=None)
    return _close_history(failed, tid, pr, result), result


def _update_wait(state: State, env: Env, tid: str, pr: dict[str, Any], why: str, now: datetime) -> tuple[State, str]:
    """An update merge git could not make or push for a passing reason (origin moved, a push race, a git
    error): wait, saying why, for at most UPDATE_WAIT; a behind branch can never merge, so after that the
    attempt fails instead of stalling the build."""
    since = str(st.entry(state, tid).get("update_waiting_since") or st.iso(now))
    if now - st.parse(since) >= UPDATE_WAIT:
        return _update_failed(state, env, tid, pr, UPDATE_STUCK.format(wait=UPDATE_WAIT, why=why[:300]), "update_push_failed")
    return st.with_task(state, tid, update_waiting_since=since), "merge_pending"


def _unplaced_merge(state: State, cfg: Config, tid: str, pr: dict[str, Any], now: datetime) -> tuple[State, str]:
    """A merged head git cannot place against the reviewed head (D-584): never a red main on a guess,
    and never a wait without end. It waits up to HEAD_CHECK_WAIT, saying why; then the task is BLOCKED
    with the reason and an outbox item asks a person to look at that merge."""
    head = str(pr.get("head_sha") or "")
    since = str(st.entry(state, tid).get("head_check_since") or st.iso(now))
    if now - st.parse(since) < HEAD_CHECK_WAIT:
        return st.with_task(state, tid, head_check_since=since), "merge_pending"
    reason = HEAD_UNPLACED.format(head=head[:12], merge=str(pr.get("merged_sha", ""))[:12], wait=HEAD_CHECK_WAIT)
    body = f"{reason}\n\nLook at that merge on main: revert it if it holds work nobody reviewed, then re-queue the task."
    outbox.write_outbox(cfg.outbox_dir, f"{tid}-merged-head", f"{tid}: a merged head the runner could not check", "blocked", body)
    return _close_history(st.with_task(state, tid, status=st.BLOCKED, reason=reason), tid, pr, "not_done"), "not_done"


def _merged(state: State, tid: str, pr: dict[str, Any], cfg: Config, now: datetime, reviewed: bool = True) -> tuple[State, str]:
    """A merged PR: DONE only from check_done and a reviewed head; otherwise main is red (governance
    section 5). A merged head nobody reviewed (work pushed after the review that merged on its own) is
    treated like a tree mismatch: the task is BLOCKED and main is red with check "review", so FIX-MAIN
    reverts the merge and the task then returns to the queue with its attempt counted (D-583, D-584)."""
    problems = verify.check_done(pr, pr.get("head_tree", ""), pr.get("merge_tree", ""))
    if not reviewed:
        entry_sha = str(st.entry(state, tid).get("reviewed_sha") or "")
        problems = [UNREVIEWED_MERGE.format(head=str(pr.get("head_sha"))[:12], reviewed=entry_sha[:12]), *problems]
    if problems and tid == st.FIX_MAIN:
        return _close_history(record_failure(state, tid, "; ".join(problems)), tid, pr, "not_done"), "not_done"
    if problems:
        out = st.with_task(state, tid, status=st.BLOCKED, reason="; ".join(problems))
        merge = str(pr.get("merged_sha", ""))
        out = set_main_red(out, cfg, "tree" if reviewed else "review", merge, (tid, merge, list(pr.get("files", []))), now)
        return _close_history(out, tid, pr, "not_done"), "not_done"
    facts = {
        "merged_sha": pr.get("merged_sha", ""),
        "merged_at": pr.get("merged_at", ""),  # read by scripts/progress.py (D-479)
        "files": list(pr.get("files", [])),  # what FIX-MAIN may touch if this merge turns main red
    }
    return _mark_done(state, tid, pr, facts)


def _mark_done(state: State, tid: str, pr: dict[str, Any], facts: dict[str, Any]) -> tuple[State, str]:
    """DONE with the merge facts, or BLOCKED for a cleanup task whose stage proof is not recorded yet."""
    if not _proof_ok(state, tid):
        blocked = st.with_task(state, tid, status=st.BLOCKED, reason=PROOF_MISSING, **facts)
        return _close_history(blocked, tid, pr, "proof_missing"), "done"
    return _close_history(st.with_task(state, tid, status=st.DONE, **facts), tid, pr, "done"), "done"


def _without_pr(state: State, env: Env, task: dict[str, Any], now: datetime) -> tuple[State, str]:
    """MERGE_PENDING with no pull request. A reviewed head that main already contains is an empty
    hand-in, for which GitHub opens no pull request, so it is resolved here instead of waiting
    forever (T008 on October 30 stalled the build this way, D-551): a cleanup task's is resolved
    by _resolve_empty, any other task's is a failed attempt. Otherwise the pull request is still to come."""
    tid, head = task["id"], str(task.get("reviewed_sha") or "")
    if not head or env.in_main(head) is not True:
        return state, "merge_pending"
    if task.get("type") != "cleanup":
        failed = record_failure(state, tid, NO_CHANGES)
        return _close_history(failed, tid, {"head_sha": head}, "no_changes"), "no_changes"
    return _resolve_empty(state, env, tid, head, now)


def _resolve_empty(state: State, env: Env, tid: str, head: str, now: datetime) -> tuple[State, str]:
    """A cleanup task that found nothing to change certifies main as it was at hand-in, `head` (D-551).

    Nothing merges, so `merged_sha` is that commit and no files move. It counts as DONE (or BLOCKED
    for its stage proof, like any cleanup merge) once `Ci`, `Twin` and `Ally` are known green on it:
    either it is a merge the runner already marked DONE from its pull request's green checks and equal
    trees, or main's own checks say so (BUILD_BRIEF.md:261-263). A check that failed on it is a failed
    attempt (the next one runs on the newer main); while the checks are unknown it waits, saying why,
    for at most EMPTY_WAIT after the attempt ended, then that too is a failed attempt, so it never
    stalls the build the way the missing pull request did."""
    green = _green_on_main(state, env, head)
    if green is False:
        return _empty_failed(state, tid, head, f"empty hand-in: Ci, Twin or Ally failed on main {head[:12]}")
    if green is None:
        since = _empty_since(state, tid, now)
        if now - st.parse(since) >= EMPTY_WAIT:
            return _empty_failed(state, tid, head, f"empty hand-in: Ci, Twin and Ally still unknown on main {head[:12]} after {EMPTY_WAIT}")
        why = f"empty hand-in, nothing to merge; waiting for Ci, Twin and Ally green on main {head[:12]}"
        return st.with_task(state, tid, auto_merge={"enabled": False, "why": why, "head": head}, empty_since=since), "merge_pending"
    facts = {"merged_sha": head, "merged_at": st.iso(now), "files": [], "empty_handin": True}
    return _mark_done(state, tid, {"head_sha": head}, facts)


EMPTY_WAIT = timedelta(hours=4)  # how long an empty hand-in waits for main's checks to be known (D-551)


def _green_on_main(state: State, env: Env, head: str) -> bool | None:
    """True for a merge the runner marked DONE (not an empty hand-in), else main's checks on it (None: unknown)."""
    merges = {t.get("merged_sha") for t in state["tasks"] if t.get("status") == st.DONE and not t.get("empty_handin")}
    return True if head in merges else env.main_checks_green(head)


def _empty_since(state: State, tid: str, now: datetime) -> str:
    """When the empty hand-in started waiting: kept on the task, else its attempt's end, else now."""
    task = st.entry(state, tid)
    history = task.get("history") or [{}]
    return str(task.get("empty_since") or history[-1].get("ended_at") or st.iso(now))


def _empty_failed(state: State, tid: str, head: str, reason: str) -> tuple[State, str]:
    failed = st.with_task(record_failure(state, tid, reason), tid, empty_since=None)
    return _close_history(failed, tid, {"head_sha": head}, "check_failed"), "check_failed"


PROOF_MISSING = st.PROOF_MISSING


def _proof_ok(state: State, tid: str) -> bool:
    """A cleanup task is DONE only with its stage's named proof recorded (governance section 6)."""
    task = st.entry(state, tid)
    if task.get("type") != "cleanup":
        return True
    proof = (state.get("stage_proofs") or {}).get(str(task.get("stage"))) or {}
    return bool(str(proof.get("evidence", "")).strip())


def record_proofs(cfg: Config, state: State, now: datetime) -> State:
    """For each cleanup task waiting for its stage proof in a stage the runner proves itself
    (cfg.proof_stages, runner/proof.py): record `stage_proofs[N]` once the check finds the evidence
    true, else note on the task what the proof still waits for (`proof_waits_for`, shown in STATUS.md).
    In a stage proved by hand (proof.HAND_RECORDED) the note is the reason and the command (D-1473).
    Nothing is ever recorded that the check did not find true (D-551)."""
    out = state
    for task in state["tasks"]:
        stage = str(task.get("stage"))
        if not st.awaits_proof(task) or _proof_ok(out, task["id"]):
            continue
        if stage in proof.HAND_RECORDED:
            out = _note_proof_waits(out, task, [proof.hand_reason(stage)])
            continue
        if cfg.stage_proof is None or stage not in cfg.proof_stages:
            continue
        try:
            record, missing = cfg.stage_proof(out, stage)
        except Exception as exc:  # noqa: BLE001  # reason: an unreadable nightly or git error must not stop the cycle (D-551)
            record, missing = None, [f"the proof check failed: {str(exc)[:200]}"]
        if record:
            proofs = dict(out.get("stage_proofs") or {}, **{stage: dict(record, at=st.iso(now))})
            out = st.with_task(dict(out, stage_proofs=proofs), task["id"], proof_waits_for=None)
        else:
            out = _note_proof_waits(out, task, missing)
    return out


def _note_proof_waits(state: State, task: dict[str, Any], missing: list[str]) -> State:
    """Set `proof_waits_for` only when it changed, so an unchanged note writes nothing."""
    return state if task.get("proof_waits_for") == missing else st.with_task(state, task["id"], proof_waits_for=missing)


def release_proven(state: State) -> State:
    """A cleanup task blocked only for its missing proof becomes DONE once the proof is recorded."""
    out = state
    for task in state["tasks"]:
        if task.get("status") == st.BLOCKED and task.get("reason") == PROOF_MISSING and _proof_ok(state, task["id"]):
            out = st.with_task(out, task["id"], status=st.DONE, reason=None)
    return out


def _auto_merge(state: State, env: Env, tid: str, head: str) -> State:
    """Turn on auto-merge only for the reviewed head under the task's lease (D-486); record the outcome.
    The early step's pass (`_EarlyEnv`, D-4180) leaves it, and the state, to the session's cycle."""
    if isinstance(env, _EarlyEnv):
        return state
    task = st.entry(state, tid)
    reason = verify.auto_merge_reason(state, str(task.get("branch", "")), head, st.leases_of(state))
    if reason:
        return st.with_task(state, tid, auto_merge={"enabled": False, "why": reason, "head": head})
    done, how = env.enable_auto_merge(str(task.get("branch", "")), head)
    return st.with_task(state, tid, auto_merge={"enabled": done, "why": how, "head": head})


# ---- red main (docs/governance.md section 5)
