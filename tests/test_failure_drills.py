"""Failure drills (Kit Plan K8): each one must end safely, with nothing marked DONE by mistake.

The runner's outside world is replaced by FakeEnv: a git-like state store whose push is
rejected when someone else pushed first, a scripted worker and a scripted PR.
"""

from __future__ import annotations

import argparse
import copy
import dataclasses
from collections.abc import Callable
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

import pytest

from runner import __main__ as entry, cycle, github_env as ge, state as st, verify

NOW = datetime(2026, 11, 1, 12, 0, tzinfo=timezone.utc)
MODELS = {"haiku": "claude-haiku-5-5", "sonnet": "claude-sonnet-5-5", "opus": "claude-opus-5-5"}


class Crash(Exception):
    """The runner process dies (power cut, killed session)."""


def make_task(tid: str, deps: list[str] | None = None, **extra: Any) -> dict[str, Any]:
    return {
        "id": tid,
        "deps": deps or [],
        "type": "build",
        "owns": [f"app/{tid.lower()}/"],
        "model": MODELS["sonnet"],
        **extra,
    }


def good(task: dict[str, Any], model: str) -> cycle.WorkerResult:
    return cycle.WorkerResult("submitted", [f"app/{task['id'].lower()}/x.py"], [model, model])


class FakeEnv:
    def __init__(self, worker: Callable[[dict[str, Any], str, str], cycle.WorkerResult] | None = None) -> None:
        self.store = st.new_state()
        self.worker = worker or (lambda t, m, log: good(t, m))
        self.prs: dict[str, dict[str, Any]] = {}
        self.inbox: list[tuple[str, str, str]] = []
        self.acked: list[str] = []
        self.runs: list[tuple[str, str, str]] = []
        self.pushes = 0
        self.nightly: dict[str, Any] | None = None
        self.head = "main0001"
        self.smoke_green = True
        self.checks_green: bool | None = None
        self.smokes: list[str] = []
        self.branch_pushes: list[tuple[str, str]] = []
        self.auto_merges: list[tuple[str, str]] = []
        self.main_merges = 0
        self.main_commits: set[str] = set()  # older commits of main, besides its head (D-551)
        self.rejection = ""  # the git output of a rejected branch push (D-583)
        self.prep: dict[str, Any] = {}  # what prepare_branch reports making (D-583)
        self.prepared_for: list[tuple[str, int]] = []
        self.update_merges: bool | None = False  # whether a differing PR head is only merges of main (D-584)
        self.head_checks: list[tuple[str, str]] = []
        self.closed_prs: list[tuple[int, str]] = []  # close_pr calls (D-584)
        self.close_ok = True
        self.update: dict[str, Any] = {"status": "current"}  # what update_branch reports (D-620)
        self.updates: list[tuple[str, str]] = []
        self.update_merge = False  # whether a differing head is an update merge of the reviewed one (D-620)
        self.checks_of: dict[str, dict[str, str]] = {}  # checks_on answers by commit (D-630)
        self.hand_in: dict[str, Any] = {"status": "current"}  # what hand_in_merge reports (D-2798)
        self.hand_ins: list[tuple[str, str]] = []

    def read_state(self) -> st.State:
        return copy.deepcopy(self.store)

    def push_state(self, new: st.State, base: st.State) -> bool:
        if base != self.store:
            return False
        self.store = copy.deepcopy(new)
        self.pushes += 1
        return True

    def update_state(self, transform: Callable[[st.State], st.State | None]) -> st.State | None:
        """GitHubEnv.update_state over the fake store: read fresh, transform, push; five tries (D-515)."""
        for _ in range(5):
            fresh = self.read_state()
            new = transform(copy.deepcopy(fresh))
            if new is None:
                return None
            if new == fresh or self.push_state(new, fresh):
                return new
        return None

    def read_inbox(self) -> list[tuple[str, str, str]]:
        return list(self.inbox)

    def ack_inbox(self, file_ids: list[str]) -> None:
        self.acked += file_ids
        self.inbox = [i for i in self.inbox if i[0] not in file_ids]

    def pr_for(self, task_id: str) -> dict[str, Any] | None:
        return self.prs.get(task_id)

    def gate_body(self, gate: dict[str, Any]) -> str:
        return "checklist"

    def run_worker(
        self, task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]
    ) -> cycle.WorkerResult:
        self.runs.append((task["id"], model, log))
        return self.worker(task, model, log)

    def read_nightly(self) -> dict[str, Any] | None:
        return copy.deepcopy(self.nightly)

    def main_head(self) -> str:
        return self.head

    def smoke_main(self) -> tuple[bool, str]:
        self.smokes.append(self.head)
        return self.smoke_green, self.head

    def main_checks_green(self, head: str) -> bool | None:
        return self.checks_green

    def in_main(self, sha: str) -> bool | None:
        return sha == self.head or sha in self.main_commits

    def push_branch(self, branch: str, head_sha: str) -> bool:
        self.branch_pushes.append((branch, head_sha))
        return True

    def push_rejection(self) -> str:
        return self.rejection

    def reviewed_plus_main(self, reviewed: str, head: str, number: int) -> bool | None:
        self.head_checks.append((reviewed, head))
        return self.update_merges

    def close_pr(self, number: int, body: str) -> bool:
        self.closed_prs.append((number, body))
        return self.close_ok

    def prepare_branch(self, task: dict[str, Any], attempt: int, session: str) -> dict[str, Any]:
        self.prepared_for.append((task["id"], attempt))
        return copy.deepcopy(self.prep)

    def enable_auto_merge(self, branch: str, head_sha: str) -> tuple[bool, str]:
        self.auto_merges.append((branch, head_sha))
        return True, "fake"

    def merge_main(self) -> str:
        self.main_merges += 1
        return "merged"

    def update_branch(self, branch: str, reviewed: str) -> dict[str, Any]:
        self.updates.append((branch, reviewed))
        return copy.deepcopy(self.update)

    def update_merge_of(self, reviewed: str, head: str, number: int) -> bool | None:
        return self.update_merge

    def hand_in_merge(self, branch: str, reviewed: str) -> dict[str, Any]:
        self.hand_ins.append((branch, reviewed))
        return copy.deepcopy(self.hand_in)

    def checks_on(self, sha: str) -> dict[str, str] | None:
        return copy.deepcopy(self.checks_of.get(sha))


def config(
    graph: list[dict[str, Any]], tmp_path: Path, session: str = "s1", clock: Callable[[], datetime] | None = None
) -> cycle.Config:
    protected = [".github/", "runner/", "stand_ins/", "sources/"]
    return cycle.Config(graph, MODELS, protected, ["docs/decisions.md"], tmp_path, session, clock or (lambda: NOW))


def green_pr(sha: str = "abc1234", tree: str = "t1", merged: bool = True) -> dict[str, Any]:
    checks = [{"name": n, "sha": sha, "conclusion": "success"} for n in ("Ci", "Twin", "Ally")]
    return {"merged": merged, "head_sha": sha, "head_tree": tree, "merge_tree": tree, "checks": checks}


def test_happy_path_ends_done_only_from_green_checks_and_equal_trees(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert st.status(env.store, "T001") == st.MERGE_PENDING
    env.prs["T001"] = green_pr()
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "done"
    assert st.status(env.store, "T001") == st.DONE


def test_tree_mismatch_is_never_done_and_turns_main_red(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    env.prs["T001"] = dict(green_pr(), merge_tree="other")
    assert cycle.run_cycle(cfg, env, NOW) == "not_done"
    assert st.status(env.store, "T001") == st.BLOCKED
    assert env.store["main_red"]["check"] == "tree" and env.store["main_red"]["task"] == "T001"
    assert cycle.run_cycle(cfg, env, NOW) == "fix_main"


def test_green_checks_on_a_different_sha_do_not_count(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    env.prs["T001"] = dict(green_pr(), head_sha="newer00")
    assert cycle.run_cycle(cfg, env, NOW) == "merge_pending"
    assert st.status(env.store, "T001") == st.MERGE_PENDING


def test_nothing_new_is_claimed_while_merge_pending(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001"), make_task("T002")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1))
    assert [r[0] for r in env.runs] == ["T001"]


# ---- drill 1: crash after a commit


def test_drill_crash_after_a_commit(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)

    def crashing(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        raise Crash

    env.worker = crashing
    with pytest.raises(Crash):
        cycle.run_cycle(cfg, env, NOW)
    assert st.status(env.store, "T001") == st.IN_PROGRESS
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "s2"), env, NOW + timedelta(hours=1)) == "lease_live"
    env.worker = lambda t, m, log: good(t, m)
    later = NOW + timedelta(hours=3, minutes=1)
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "s2"), env, later) == st.MERGE_PENDING
    assert st.entry(env.store, "T001")["stale_leases"][0]["session"] == "s1"
    assert st.status(env.store, "T001") != st.DONE


# ---- drill 2: duplicate trigger


def test_drill_duplicate_trigger_only_one_runner_works(tmp_path: Path) -> None:
    env = FakeEnv()
    graph = [make_task("T001")]
    base = env.read_state()
    claimed = st.claim(base, "T001", "first", NOW)
    assert env.push_state(claimed, base) is True
    assert env.push_state(st.claim(base, "T001", "second", NOW), base) is False
    assert env.store["lease"]["session"] == "first"
    assert cycle.run_cycle(config(graph, tmp_path, "second"), env, NOW + timedelta(minutes=1)) == "lease_live"
    assert env.runs == []


def test_duplicate_trigger_losing_the_push_race_exits(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path, "second")
    real_push = env.push_state

    def other_runner_wins(new: st.State, base: st.State) -> bool:
        env.push_state = real_push  # type: ignore[method-assign]  # reason: restore after simulating the race
        rival = st.claim(env.store, "T001", "first", NOW)
        real_push(rival, env.store)
        return real_push(new, base)

    env.push_state = other_runner_wins  # type: ignore[method-assign]  # reason: simulate a concurrent push
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"
    assert env.runs == []
    assert env.store["lease"]["session"] == "first"


# ---- drill 3: failed test


def test_drill_failed_test_retries_then_opus_then_blocks(tmp_path: Path) -> None:
    graph = [make_task("T001"), make_task("T002", ["T001"]), make_task("T003")]
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult("tests_failed", log="2 failed")), config(graph, tmp_path)
    for minute in range(3):
        assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=minute)) in (st.QUEUED, st.BLOCKED)
    assert [r[1] for r in env.runs] == [MODELS["sonnet"], MODELS["opus"], MODELS["opus"]]  # Opus from attempt 2 (D-2474)
    assert env.runs[1][2] == "2 failed"
    assert st.status(env.store, "T001") == st.BLOCKED
    assert st.entry(env.store, "T001")["attempts"] == 3
    assert st.eligible(env.store, NOW) == ["T003"]
    assert all(st.status(env.store, t["id"]) != st.DONE for t in graph)


def test_failed_required_check_on_open_pr_goes_back_for_a_retry(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    red = green_pr(merged=False)
    red["checks"][0]["conclusion"] = "failure"
    env.prs["T001"] = red
    assert cycle.run_cycle(cfg, env, NOW) == "check_failed"
    assert st.status(env.store, "T001") == st.QUEUED and st.entry(env.store, "T001")["attempts"] == 1


# ---- drill 4: usage limit


def test_drill_usage_limit_waits_for_reset_without_counting_a_failure(tmp_path: Path) -> None:
    reset = NOW + timedelta(hours=5)
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("usage_limit", reset_at=reset))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.RETRY_AFTER_RESET
    assert st.entry(env.store, "T001")["attempts"] == 0
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=1)) == "idle"
    assert len(env.runs) == 1
    env.worker = lambda t, m, log: good(t, m)
    assert cycle.run_cycle(cfg, env, reset) == st.MERGE_PENDING


def test_usage_limit_without_a_reset_time_retries_hourly(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("usage_limit"))
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
    assert st.entry(env.store, "T001")["retry_after"] == st.iso(NOW + timedelta(hours=1))


def test_vendor_outage_backs_off_without_counting_a_failure(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("vendor_outage"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.RETRY_LATER
    assert st.entry(env.store, "T001")["retry_after"] == st.iso(NOW + timedelta(minutes=15))
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=15)) == st.RETRY_LATER
    assert st.entry(env.store, "T001")["retry_after"] == st.iso(NOW + timedelta(minutes=45))
    assert st.entry(env.store, "T001")["attempts"] == 0


# ---- drill 5: blocked permission


def test_drill_blocked_permission_blocks_only_dependents(tmp_path: Path) -> None:
    graph = [make_task("T001"), make_task("T002", ["T001"]), make_task("T003")]

    def worker(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        if task["id"] == "T001":
            return cycle.WorkerResult("permission_blocked", log="push to main denied")
        return good(task, model)

    env, cfg = FakeEnv(worker), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.BLOCKED
    assert "push to main denied" in st.entry(env.store, "T001")["reason"]
    assert st.entry(env.store, "T001")["attempts"] == 0
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == st.MERGE_PENDING
    assert [r[0] for r in env.runs] == ["T001", "T003"]
    assert list(tmp_path.iterdir()) == []


# ---- worker handing in the wrong thing


def test_diff_outside_owned_paths_is_rejected(tmp_path: Path) -> None:
    graph = [make_task("T001")]
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("submitted", ["app/t001/x.py", ".github/workflows/ci.yml"], [m]))
    cycle.run_cycle(config(graph, tmp_path), env, NOW)
    assert st.status(env.store, "T001") == st.QUEUED
    assert ".github/workflows/ci.yml" in st.entry(env.store, "T001")["last_failure"]


def test_a_first_plan_gap_path_failure_costs_no_attempt_and_records_a_strike(tmp_path: Path) -> None:
    """D-1058: a submitted attempt whose only problem is a file the plan did not list keeps its attempts."""
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("submitted", ["app/t001/x.py", "app/other/models.rs"], [m]))
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
    task = st.entry(env.store, "T001")
    assert task["status"] == st.QUEUED and task["attempts"] == 0
    assert task["plan_gap_strikes"] == [{"at": "2026-11-01T12:00:00Z", "paths": ["app/other/models.rs"], "attempt": 1}]
    assert "app/other/models.rs: not owned by T001" in task["last_failure"] and "costs no attempt" in task["last_failure"]
    assert task["history"][-1]["path_check_ok"] is False and task["history"][-1]["plan_gap"] is True


def test_a_second_plan_gap_path_failure_counts_as_an_attempt(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("submitted", ["app/other/models.rs"], [m]))
    cfg = config([make_task("T001")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5))
    task = st.entry(env.store, "T001")
    assert task["status"] == st.QUEUED and task["attempts"] == 1 and len(task["plan_gap_strikes"]) == 1
    assert "app/other/models.rs: not owned by T001" in task["last_failure"] and "costs no attempt" not in task["last_failure"]
    assert [h["attempt"] for h in task["history"]] == [1, 1] and "plan_gap" not in task["history"][-1]


def test_a_path_failure_beside_another_failure_counts_as_an_attempt(tmp_path: Path) -> None:
    """Unowned path plus a substituted model, plus a protected path, and an unowned path on a failed
    test run: none is a pure plan gap, so each costs an attempt and records no strike."""
    for files, model in ((["app/other/models.rs"], MODELS["haiku"]), (["app/other/models.rs", ".github/x.yml"], None)):
        env = FakeEnv(lambda t, m, log, f=files, mm=model: cycle.WorkerResult("submitted", f, [mm or m]))
        cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
        task = st.entry(env.store, "T001")
        assert task["attempts"] == 1 and "plan_gap_strikes" not in task and "not owned by T001" in task["last_failure"]
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("tests_failed", ["app/other/models.rs"], [m], log="2 failed"))
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
    assert st.entry(env.store, "T001")["attempts"] == 1 and "plan_gap_strikes" not in st.entry(env.store, "T001")


def test_plan_gap_failure_rule() -> None:
    s = st.with_task(st.new_state(), "T001", attempts=2, resync={"attempt": 3, "from": "h", "paths": [], "at": "x"})
    out = cycle.plan_gap_failure(s, "T001", ["a/b.rs: not owned by T001"], NOW)
    assert out is not None and st.entry(out, "T001")["attempts"] == 2 and "resync" not in st.entry(out, "T001")
    assert st.entry(out, "T001")["plan_gap_strikes"][0]["attempt"] == 3
    assert cycle.plan_gap_failure(out, "T001", ["a/b.rs: not owned by T001"], NOW) is None
    assert cycle.plan_gap_failure(s, "T001", [], NOW) is None
    tricky = "app/x: not owned by T1.rs: protected path, harness tasks only"  # the phrase inside a file name is no plan gap
    assert cycle.plan_gap_failure(s, "T001", [tricky], NOW) is None
    assert cycle.plan_gap_failure(s, "T1", [tricky], NOW) is None
    capped = st.with_task(st.new_state(), "T001", attempts=cycle.MAX_ATTEMPTS)  # a plan-fix attempt stays exactly one (D-677)
    assert cycle.plan_gap_failure(capped, "T001", ["a/b.rs: not owned by T001"], NOW) is None
    assert cycle.plan_gap_failure(s, "T001", ["a/b.rs: not owned by T001", "no model evidence found"], NOW) is None


def test_substituted_model_fails_the_attempt(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("submitted", ["app/t001/x.py"], [MODELS["haiku"]]))
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
    assert st.status(env.store, "T001") == st.QUEUED
    assert "claude-haiku-5-5" in st.entry(env.store, "T001")["last_failure"]


def test_heartbeat_renews_only_when_due_using_the_injected_clock(tmp_path: Path) -> None:
    env = FakeEnv()
    clock = {"now": NOW}
    seen: list[str] = []

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        original = env.store["lease"]["expires"]
        clock["now"] = NOW + timedelta(minutes=29)
        pushes = env.pushes
        heartbeat()
        assert env.pushes == pushes and env.store["lease"]["expires"] == original
        clock["now"] = NOW + timedelta(minutes=31)
        heartbeat()
        seen.append(env.store["lease"]["expires"])
        assert st.parse(seen[0]) == NOW + timedelta(minutes=31, hours=3) > st.parse(original)
        return good(task, model)

    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING and seen


def test_lost_final_push_is_reported(tmp_path: Path) -> None:
    env = FakeEnv()
    real = env.push_state

    def rival_moves_state(new: st.State, base: st.State) -> bool:
        if new["tasks"][0]["status"] == st.MERGE_PENDING:
            return False
        return real(new, base)

    env.push_state = rival_moves_state  # type: ignore[method-assign]  # reason: simulate a rejected last push
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "lost_race"


def test_green_but_unmerged_stays_merge_pending_and_blocks_new_claims(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001"), make_task("T002")], tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    env.prs["T001"] = green_pr(merged=False)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert st.status(env.store, "T001") == st.MERGE_PENDING and st.status(env.store, "T002") == st.QUEUED
    assert [r[0] for r in env.runs] == ["T001"]
    env.prs["T001"]["merged"] = True
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == st.MERGE_PENDING  # T001 done, T002 claimed
    assert st.status(env.store, "T001") == st.DONE and [r[0] for r in env.runs] == ["T001", "T002"]


def test_crash_after_merge_before_merge_pending_is_adopted_not_redone(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)

    def crashing(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        # The crash comes after finish's review record (reviewed_sha under this lease) and the merge, the
        # only way a task PR merges; an unreviewed PR is never adopted (D-584, the next test).
        held = st.lease_in(env.store)
        env.store = st.with_task(env.store, "T001", reviewed_sha="abc1234", review_lease=held)
        env.prs["T001"] = dict(green_pr(sha="abc1234"), number=7, state="closed")
        raise Crash

    env.worker = crashing
    with pytest.raises(Crash):
        cycle.run_cycle(cfg, env, NOW)
    later = NOW + timedelta(hours=3, minutes=1)
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "s2"), env, later) == "done"
    assert st.status(env.store, "T001") == st.DONE and len(env.runs) == 1


@pytest.mark.parametrize("pr", [
    dict(green_pr(sha="abc1234", merged=False), number=7, state="closed"),  # closed with its checks: never adopted
    dict(green_pr(sha="late0002", merged=False), number=8, state="open"),  # pushed after the review by a dying session
    dict(green_pr(sha="abc1234", merged=False), number=6, state="open"),  # closed by the runner (runner_closed_prs)
])
def test_crash_leaves_a_pr_this_attempt_did_not_finish_for_the_retry(tmp_path: Path, pr: dict[str, Any]) -> None:
    """N1 (D-584): only an open PR whose head is the reviewed head of the attempt that died is adopted;
    anything else leaves the task QUEUED for its retry, which continues the branch and is reviewed again."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)

    def crashing(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        held = st.lease_in(env.store)
        env.store = st.with_task(env.store, "T001", reviewed_sha="abc1234", review_lease=held, runner_closed_prs=[6])
        env.prs["T001"] = pr
        raise Crash

    env.worker = crashing
    with pytest.raises(Crash):
        cycle.run_cycle(cfg, env, NOW)
    env.worker = lambda t, m, log: cycle.WorkerResult("handed_off")
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "s2"), env, NOW + timedelta(hours=3, minutes=1)) == "handed_off"
    assert len(env.runs) == 2 and st.status(env.store, "T001") == st.IN_PROGRESS  # retried, not MERGE_PENDING


def test_an_earlier_attempts_review_is_never_taken_for_the_dead_one(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)

    def crashing(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        old = {"task": "T001", "session": "s0", "expires": st.iso(NOW)}  # attempt 1's review, not this lease's
        env.store = st.with_task(env.store, "T001", reviewed_sha="abc1234", review_lease=old)
        env.prs["T001"] = dict(green_pr(sha="abc1234", merged=False), number=5, state="open")
        raise Crash

    env.worker = crashing
    with pytest.raises(Crash):
        cycle.run_cycle(cfg, env, NOW)
    env.worker = lambda t, m, log: cycle.WorkerResult("handed_off")
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "s2"), env, NOW + timedelta(hours=3, minutes=1)) == "handed_off"


# ---- inbox answers survive an early exit


def test_inbox_is_recorded_and_acked_even_when_the_lease_is_live(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path, "s2")
    env.store = st.claim(env.store, "T001", "s1", NOW)
    env.inbox = [("6-1", "T127", "hello")]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "lease_live"
    assert env.store["inbox_processed"] == ["6-1"] and env.store["owner_answers"][0]["note"] == "hello"
    assert env.acked == ["6-1"] and env.inbox == []


def test_inbox_is_not_acked_when_the_push_is_rejected(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.inbox = [("6-1", "T127", "hello")]
    env.push_state = lambda new, base: False  # type: ignore[method-assign]  # reason: simulate a lost race
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"
    assert env.acked == [] and env.inbox == [("6-1", "T127", "hello")]


def test_gate_answer_is_not_lost_when_a_worker_is_running(tmp_path: Path) -> None:
    graph = [make_task("T001"), gate_task()]
    env, cfg = FakeEnv(), config(graph, tmp_path, "s2")
    env.store = st.with_task(env.store, "T127", status=st.WAITING_FOR_OWNER, type="gate", deps=["T001"])
    env.store = st.claim(env.store, "T001", "s1", NOW)
    env.inbox = [("7-1", "T127", "accounts done")]
    assert cycle.run_cycle(cfg, env, NOW) == "lease_live"
    gate = st.entry(env.store, "T127")  # T001 still runs: the answer is held, not lost (D-7359, D-7370)
    assert gate["status"] == st.WAITING_FOR_OWNER and env.acked == ["7-1"]
    assert gate["answers"] == ["accounts done"] and gate["held_answer"] == "accounts done"


# ---- account checkpoint and Gate P


def gate_task() -> dict[str, Any]:
    return {
        "id": "T127",
        "deps": ["T001"],
        "type": "gate",
        "owns": [],
        "gate": {
            "kind": "account-checkpoint",
            "waits_on_owner": True,
            "outbox": "Your turn: set up accounts",
            "resume": "Casey comments 'accounts done' in the issue",
        },
    }


def test_account_checkpoint_writes_your_turn_and_stops(tmp_path: Path) -> None:
    graph = [make_task("T001"), gate_task(), make_task("T130", ["T127"])]
    env, cfg = FakeEnv(), config(graph, tmp_path)
    env.store = st.with_task(env.store, "T001", status=st.DONE)
    assert cycle.run_cycle(cfg, env, NOW) == "gate_open"
    assert "Your turn: set up accounts" in (tmp_path / "T127.md").read_text(encoding="utf-8")
    assert st.status(env.store, "T127") == st.WAITING_FOR_OWNER
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=1)) == "idle"
    assert env.runs == []
    env.inbox = [("f1", "T127", "not yet")]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=2)) == "idle"
    env.inbox = [("f2", "T127", "accounts done")]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=3)) == st.MERGE_PENDING
    assert [r[0] for r in env.runs] == ["T130"]


def test_gate_p_holds_the_build(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.store["build_hold"] = "Gate P"
    assert cycle.run_cycle(cfg, env, NOW) == "idle" and env.runs == []
    env.inbox = [("f3", "GATE-P", "approved to build")]
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING


def test_attempt_model_policy() -> None:
    task = make_task("T001")
    # A task named on Sonnet moves to Opus from its second attempt (D-2474); an Opus task stays on Opus.
    assert [cycle.attempt_model(task, n, MODELS) for n in range(4)] == [MODELS["sonnet"]] + [MODELS["opus"]] * 3
    opus = dict(task, model=MODELS["opus"])
    assert [cycle.attempt_model(opus, n, MODELS) for n in range(4)] == [MODELS["opus"]] * 4
    haiku = dict(task, model="claude-haiku-5-5")
    assert [cycle.attempt_model(haiku, n, MODELS) for n in range(3)] == ["claude-haiku-5-5"] + [MODELS["opus"]] * 2


# ---- Gate P (BUILD_BRIEF.md section 16) on the real state shape


def real_state_after_k8() -> st.State:
    import json

    path = Path(__file__).resolve().parent / "fixtures" / "kit_state_real_shape.json"
    state: st.State = json.loads(path.read_text(encoding="utf-8"))
    state = st.release_expired(state, datetime(2026, 10, 27, 21, 0, tzinfo=timezone.utc))
    return st.with_task(state, "K8", status=st.DONE)


def test_gate_p_opens_when_k9_is_done_and_stops_the_build(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.store = st.with_task(real_state_after_k8(), "K9", status=st.DONE)
    assert cycle.run_cycle(cfg, env, NOW) == "gate_open"
    assert "title: Gate P: your presentation is ready" in (tmp_path / "GATE-P.md").read_text(encoding="utf-8")
    assert st.status(env.store, "GATE-P") == st.WAITING_FOR_OWNER and env.store["build_hold"]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=1)) == "idle" and env.runs == []
    env.inbox = [("p1", "GATE-P", "looks nice")]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=2)) == "idle" and env.runs == []
    env.inbox = [("p2", "GATE-P", "approved to build")]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=3)) == st.MERGE_PENDING
    assert [r[0] for r in env.runs] == ["T001"] and env.store["build_hold"] is None


def test_gate_p_waits_for_k9_and_kit_work_continues_under_the_hold(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.store = real_state_after_k8()
    env.worker = lambda t, m, log: cycle.WorkerResult("submitted", [], [m], reviewer_evidence=[MODELS["opus"]])
    assert env.store["build_hold"]
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert [r[0] for r in env.runs] == ["K9"]
    assert st.status(env.store, "GATE-P") == st.QUEUED and not (tmp_path / "GATE-P.md").exists()


def test_a_set_build_hold_is_the_gate_even_without_gate_p_opening(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.store["build_hold"] = "Gate P"
    assert cycle.run_cycle(cfg, env, NOW) == "idle" and env.runs == []


# ---- D-486 drills: lease_live from code, red main, the review gate, stage gating


def reviewed(task: dict[str, Any], model: str, paths: list[str] | None = None, head: str = "head0001") -> cycle.WorkerResult:
    files = paths if paths is not None else [f"app/{task['id'].lower()}/x.py"]
    return cycle.WorkerResult("submitted", files, [model], branch=f"claude/task/{task['id']}-x", head_sha=head,
                              reviewer_evidence=[MODELS["opus"]])


def test_drill_session_holding_a_live_lease_makes_the_next_exit_lease_live(tmp_path: Path) -> None:
    """Acceptance (D-486): the first session is handed the task and holds the lease; a second exits from code."""
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("handed_off"))
    graph = [make_task("T001"), make_task("T002")]
    assert cycle.run_cycle(config(graph, tmp_path, "rehearsal-1"), env, NOW) == "handed_off"
    assert env.store["lease"]["session"] == "rehearsal-1" and st.status(env.store, "T001") == st.IN_PROGRESS
    assert cycle.run_cycle(config(graph, tmp_path, "rehearsal-2"), env, NOW + timedelta(minutes=10)) == "lease_live"
    assert [r[0] for r in env.runs] == ["T001"]


def fix_main_worker(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
    if task["id"] == st.FIX_MAIN:
        return reviewed(task, model, ["app/t001/x.py"], head="revert01")
    return reviewed(task, model)


def go_red(tmp_path: Path) -> tuple[FakeEnv, cycle.Config]:
    graph = [make_task("T001"), make_task("T002"), make_task("T003", ["T001"])]
    env, cfg = FakeEnv(fix_main_worker), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    # The merged PR's head is the reviewed head (head0001); only its trees differ (D-583 checks the head first).
    env.prs["T001"] = dict(green_pr(sha="head0001"), merge_tree="other", merged_sha="bad0001", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "not_done"
    return env, cfg


def test_drill_red_main_reverts_clears_and_continues(tmp_path: Path) -> None:
    """Governance section 5: red -> only FIX-MAIN -> revert PR -> verified green -> cleared -> back in queue."""
    env, cfg = go_red(tmp_path)
    red = env.store["main_red"]
    assert red["check"] == "tree" and red["sha"] == "bad0001" and red["task"] == "T001"
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["type"] == "harness" and fix["model"] == MODELS["sonnet"] and fix["reviewer_model"] == MODELS["opus"]
    assert fix["owns"] == ["app/t001/x.py"] and "git revert --no-edit bad0001" in fix["goal"]
    assert "git checkout origin/main -- docs/decisions.md" in fix["goal"]  # the log stays append-only (D-1088)
    assert st.eligible(env.store, NOW) == [st.FIX_MAIN]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "fix_main"
    assert env.runs[-1][:2] == (st.FIX_MAIN, MODELS["sonnet"]) and st.status(env.store, st.FIX_MAIN) == st.MERGE_PENDING
    assert st.status(env.store, "T002") == st.QUEUED  # nothing else ran while main was red
    env.prs[st.FIX_MAIN] = green_pr(sha="revert01", tree="t-revert")
    env.head = "main0002"
    env.nightly = {"conclusion": "failure", "sha": "main0001"}  # an old red nightly does not hold the new head
    env.smoke_green, env.smoke_timed_out = False, True  # a verify smoke that outran its budget is no verdict (D-1178)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=15)) == "main_red"
    assert env.store["main_red"] and st.status(env.store, st.FIX_MAIN) == st.DONE and env.store["smoke_runs"][-1]["timed_out"]
    assert not list(cfg.outbox_dir.glob("*revert*")), "revert_landed_red is not raised for a timeout"
    env.smoke_green, env.smoke_timed_out = True, False
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=20)) == "main_cleared"
    assert not env.store["main_red"] and env.store["main_red_history"][-1]["cleared_on"] == "main0002"
    assert env.store["smoke_runs"][-1] == {"sha": "main0002", "ok": True, "at": st.iso(NOW + timedelta(minutes=20)), "why": "verify FIX-MAIN"}
    assert st.status(env.store, "T001") == st.QUEUED and st.entry(env.store, "T001")["attempts"] == 1
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=30)) == st.MERGE_PENDING
    assert env.runs[-1][0] == "T001"


def test_drill_red_main_stays_red_on_a_red_smoke_run_or_a_red_nightly_on_head(tmp_path: Path) -> None:
    env, cfg = go_red(tmp_path)
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10))
    env.prs[st.FIX_MAIN] = green_pr(sha="revert01", tree="t-revert")
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=20)) == "main_red"
    # D-1099: the revert is on main, so it is not run again; FIX-MAIN stays DONE and a person is asked.
    assert env.store["main_red"] and st.status(env.store, st.FIX_MAIN) == st.DONE
    assert st.entry(env.store, st.FIX_MAIN)["escalated_at"] and env.store["smoke_runs"][-1]["ok"] is False
    assert st.status(env.store, "T001") == st.BLOCKED  # not back in the queue until main is green
    env.store = st.with_task(env.store, st.FIX_MAIN, status=st.DONE)
    env.smoke_green, env.nightly = True, {"conclusion": "failure", "sha": env.head}
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=30)) == "main_red" and env.store["main_red"]


def test_drill_a_red_nightly_on_head_turns_main_red_and_blames_the_last_merge(tmp_path: Path) -> None:
    graph = [make_task("T001"), make_task("T002")]
    env, cfg = FakeEnv(fix_main_worker), config(graph, tmp_path)
    env.store = st.with_task(env.store, "T001", status=st.DONE, merged_sha="m1", merged_at="2026-11-01T10:00:00Z", files=["app/t001/x.py"])
    env.nightly = {"conclusion": "failure", "sha": env.head}
    assert cycle.run_cycle(cfg, env, NOW) == "main_red"
    assert env.store["main_red"]["check"] == "nightly" and env.store["main_red"]["revert_sha"] == "m1"
    assert st.eligible(env.store, NOW) == [st.FIX_MAIN] and env.runs == []


def test_drill_a_red_smoke_run_before_a_claim_turns_main_red(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW) == "main_red"
    assert env.store["main_red"]["check"] == "smoke" and env.runs == []


def test_drill_push_without_a_review_record_gets_no_auto_merge(tmp_path: Path) -> None:
    """Acceptance (D-486): auto-pr's decision (runner/verify.py) refuses any head the runner did not review."""
    env, cfg = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001")), config([make_task("T001")], tmp_path)
    seen: dict[str, Any] = {}

    def push_branch(branch: str, head: str) -> bool:
        seen["at_push"] = copy.deepcopy(env.store)  # what auto-pr would read when the push lands
        return True

    env.push_branch = push_branch  # type: ignore[method-assign]  # reason: observe the order of the two pushes
    claimed = st.claim(st.sync_graph(env.store, cfg.graph), "T001", "s1", NOW)
    assert not verify.auto_merge_allowed(claimed, "claude/task/T001-x", "good0001")  # pushed by hand: no record
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    at_push = seen["at_push"]
    assert verify.auto_merge_allowed(at_push, "claude/task/T001-x", "good0001", at_push["lease"])
    assert not verify.auto_merge_allowed(at_push, "claude/task/T001-x", "other0002", at_push["lease"])
    assert not verify.auto_merge_allowed(at_push, "claude/task/T001-x", "good0001", {"task": "T002"})
    assert not verify.auto_merge_allowed(at_push, "claude/task/T002-x", "good0001")
    assert not verify.auto_merge_allowed(at_push, "feature/T001", "good0001")
    assert verify.auto_merge_allowed(env.store, "claude/task/T001-x", "good0001")  # MERGE_PENDING, lease released
    done = st.with_task(env.store, "T001", status=st.DONE)
    assert "not in flight" in verify.auto_merge_reason(done, "claude/task/T001-x", "good0001")
    forged = st.with_task(env.store, "T001", review_lease=None)
    assert "not written under its lease" in verify.auto_merge_reason(forged, "claude/task/T001-x", "good0001")


def test_drill_missing_reviewer_evidence_fails_the_attempt(tmp_path: Path) -> None:
    task = make_task("T001", reviewer_model=MODELS["opus"])
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("submitted", ["app/t001/x.py"], [m], head_sha="h"))
    assert cycle.run_cycle(config([task], tmp_path), env, NOW) == st.QUEUED
    assert "review: no model evidence" in st.entry(env.store, "T001")["last_failure"]
    assert env.branch_pushes == [] and "reviewed_sha" not in st.entry(env.store, "T001")


def test_per_attempt_history_and_usage_are_recorded(tmp_path: Path) -> None:
    def worker(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        res = reviewed(task, model)
        res.usage = {"input_tokens": 7, "output_tokens": 3}
        return res

    env = FakeEnv(worker)
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.MERGE_PENDING
    entry = st.entry(env.store, "T001")
    hist = entry["history"][-1]
    assert hist["attempt"] == 1 and hist["model"] == MODELS["sonnet"] and hist["path_check_ok"] is True
    assert hist["started_at"] == st.iso(NOW) and hist["result"] == st.MERGE_PENDING and hist["head_sha"] == "head0001"
    assert env.store["usage"]["by_task"]["T001"]["output_tokens"] == 3
    env.prs["T001"] = green_pr(sha="head0001")
    env.prs["T001"]["number"] = 12
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW + timedelta(minutes=5))
    closed = st.entry(env.store, "T001")["history"][-1]
    assert closed["pr"] == 12 and closed["result"] == "done" and len(closed["checks"]) == 3


def stage_graph() -> list[dict[str, Any]]:
    return [
        make_task("T010", stage="2"), make_task("T011", stage="2"), make_task("T012", ["T010"], stage="2"),
        make_task("T057", ["T010", "T011", "T012"], stage="2", type="cleanup"),
        make_task("T058", ["T057"], stage="3"), make_task("T059", stage="3"),
    ]


def stage_gate(env: FakeEnv, graph: list[dict[str, Any]]) -> Callable[[st.State], set[str]]:
    import stage_exit

    return lambda state: stage_exit.passed_stages(graph, state, env.nightly, {}, lambda older, newer: True)


def test_drill_stage_gating_by_the_previous_stage_exit_test(tmp_path: Path) -> None:
    """A BLOCKED mid-stage task holds only its dependents inside the stage; later-stage tasks wait for the
    stage exit test, not for a dependency chain, and become eligible once it passes (D-486)."""
    graph = stage_graph()
    env = FakeEnv()
    cfg = config(graph, tmp_path)
    cfg.stage_gate = stage_gate(env, graph)
    env.store = st.with_task(st.sync_graph(env.store, graph), "T010", status=st.BLOCKED, reason="3 attempts")
    passed = cfg.stage_gate(env.store)
    assert st.eligible(env.store, NOW, passed) == ["T011"]  # T012 waits on T010; T059 waits on stage 2's exit
    for tid in ("T010", "T011", "T012", "T057"):
        env.store = st.with_task(env.store, tid, status=st.DONE, merged_sha=f"m-{tid}")
    assert st.eligible(env.store, NOW, cfg.stage_gate(env.store)) == []  # no nightly, no proof: still closed
    env.nightly = {"conclusion": "success", "sha": "n1"}
    assert st.eligible(env.store, NOW, cfg.stage_gate(env.store)) == []  # proof missing
    env.store["stage_proofs"] = {"2": {"evidence": "reduced J1 green in Ci run 77"}}
    assert st.eligible(env.store, NOW, cfg.stage_gate(env.store)) == ["T058", "T059"]
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING and env.runs[-1][0] == "T058"


def test_previous_stage_skips_gate_only_stages() -> None:
    state = st.sync_graph(st.new_state(), [make_task("A", stage="5"), make_task("B", stage="0.5"), make_task("C", stage="6"),
                                           make_task("D", stage="checkpoint"), make_task("E", stage="1")])
    assert st.previous_stage(state, "6") == "5" and st.previous_stage(state, "1") is None
    assert st.previous_stage(state, "checkpoint") is None


# ---- D-486 additions: the runner turns on auto-merge, cleanup proofs, pacing


def test_drill_runner_enables_auto_merge_only_for_the_reviewed_head(tmp_path: Path) -> None:
    """Auto-merge comes from the runner after its review (its own identity, so pull_request.closed fires)."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001"), make_task("T002")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert env.auto_merges == [("claude/task/T001-x", "good0001")]
    assert st.entry(env.store, "T001")["auto_merge"]["enabled"] is True
    env.prs["T001"] = dict(green_pr(sha="good0001", merged=False), auto_merge=False)  # an earlier enable failed
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert env.auto_merges[-1] == ("claude/task/T001-x", "good0001")
    env.prs["T001"] = dict(green_pr(sha="hand0002", merged=False), auto_merge=False)  # someone pushed by hand
    # D-584: auto-merge is never enabled for that head, and waiting for it would stall the build forever,
    # so the attempt fails with the reason; the retry continues the branch and is reviewed again.
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "unreviewed_head"
    assert env.auto_merges == [("claude/task/T001-x", "good0001")] * 2  # never enabled for the unreviewed head
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["last_failure"].startswith("pull request head hand0002")


def test_drill_a_pr_updated_from_main_after_the_review_still_merges(tmp_path: Path) -> None:
    """N2 (D-584): GitHub's "Update branch" adds only a merge of main on top of the reviewed head; that is
    not unreviewed work, so it neither fails the attempt nor blocks the merge."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.update_merges = True
    env.prs["T001"] = dict(green_pr(sha="upd00002", merged=False), auto_merge=True)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    env.prs["T001"] = dict(green_pr(sha="upd00002"), merged_sha="m1", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "done" and st.status(env.store, "T001") == st.DONE
    assert env.head_checks[-1] == ("good0001", "upd00002") and not env.store.get("main_red")


def test_drill_an_unknown_merged_head_waits_instead_of_turning_main_red(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.update_merges = None  # git cannot place the merged head yet
    env.prs["T001"] = dict(green_pr(sha="late0002"), merged_sha="m1", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert st.status(env.store, "T001") == st.MERGE_PENDING and not env.store.get("main_red")
    # The wait has an end (D-584): after HEAD_CHECK_WAIT the task is BLOCKED and an outbox item asks a person.
    almost = NOW + timedelta(minutes=5) + cycle.HEAD_CHECK_WAIT - timedelta(minutes=1)
    assert cycle.run_cycle(cfg, env, almost) == "merge_pending" and not (tmp_path / "T001-merged-head.md").exists()
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5) + cycle.HEAD_CHECK_WAIT) == "not_done"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.BLOCKED and t1["reason"].startswith("unchecked merge: merged head late0002 (merge m1) could not be checked")
    note = (tmp_path / "T001-merged-head.md").read_text(encoding="utf-8")
    assert "kind: blocked" in note and "revert it if it holds work nobody reviewed" in note and not env.store.get("main_red")
    assert cycle.requeue_refusal(env.store, "T001", NOW) == ""  # L2: the re-queue the outbox asks for is allowed


def test_drill_a_head_placed_after_a_wait_clears_the_wait(tmp_path: Path) -> None:
    """L1 (D-584): once git can place the merged head, `head_check_since` is cleared, so a later wait starts afresh."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.update_merges = None
    env.prs["T001"] = dict(green_pr(sha="upd00002"), merged_sha="m1", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert st.entry(env.store, "T001")["head_check_since"] == st.iso(NOW + timedelta(minutes=5))
    env.update_merges = True
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "done"
    assert st.entry(env.store, "T001")["head_check_since"] is None and st.status(env.store, "T001") == st.DONE


def test_drill_a_pr_merged_just_before_the_close_is_still_judged(tmp_path: Path) -> None:
    """(b) (D-584): GitHub merged the unreviewed head between the read and the close, and closing a merged
    PR still answered success; the PR is read again, the task stays MERGE_PENDING, and the next cycle's
    `_merged` judges that merge (main red with check "review")."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.prs["T001"] = dict(green_pr(sha="hand0002", merged=False), auto_merge=True, number=41, state="open")

    def merged_meanwhile(number: int, body: str) -> bool:
        env.prs["T001"] = dict(green_pr(sha="hand0002"), merged_sha="m1", files=["app/t001/x.py"], number=41, state="closed")
        return True

    env.close_pr = merged_meanwhile  # type: ignore[method-assign]  # reason: GitHub merges between the read and the close
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.MERGE_PENDING and "runner_closed_prs" not in t1 and t1.get("attempts", 0) == 0
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "not_done"
    assert st.status(env.store, "T001") == st.BLOCKED and env.store["main_red"]["check"] == "review"


def test_drill_an_unreviewed_head_with_auto_merge_on_is_closed_before_the_attempt_fails(tmp_path: Path) -> None:
    """R1 (D-584): someone pushed hand0002 after the review while auto-merge was on (GitHub keeps it on).
    The PR is closed first, so GitHub cannot merge that head once its checks go green; then the attempt
    fails, with the PR recorded as closed by the runner so the retry continues the branch."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    pending = [{"name": n, "sha": "hand0002", "conclusion": None} for n in ("Ci", "Twin", "Ally")]
    env.prs["T001"] = {"merged": False, "head_sha": "hand0002", "checks": pending, "auto_merge": True, "number": 41, "state": "open"}
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "unreviewed_head"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["runner_closed_prs"] == [41] and t1["last_failure"].startswith("pull request head hand0002")
    number, body = env.closed_prs[0]
    assert number == 41 and cycle.DROP_MARKER in body and "hand0002" in body


def test_drill_when_the_close_fails_the_task_waits_so_any_merge_is_judged(tmp_path: Path) -> None:
    """R1 (D-584): auto-merge could not be turned off, so the task stays MERGE_PENDING; when GitHub then
    merges the unreviewed head, `_merged` judges it: BLOCKED and main red, so FIX-MAIN reverts it."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.close_ok = False
    env.prs["T001"] = dict(green_pr(sha="hand0002", merged=False), auto_merge=True, number=41, state="open")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert st.status(env.store, "T001") == st.MERGE_PENDING and "could not be turned off" in st.entry(env.store, "T001")["auto_merge"]["why"]
    env.prs["T001"] = dict(green_pr(sha="hand0002"), merged_sha="m1", files=["app/t001/x.py"], number=41)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "not_done"
    assert st.status(env.store, "T001") == st.BLOCKED and env.store["main_red"]["check"] == "review"


def test_drill_an_updated_head_without_auto_merge_fails_instead_of_waiting_forever(tmp_path: Path) -> None:
    """R3 (D-584): the head is the reviewed work plus main, but auto-merge is off, and the runner turns
    it on only for the reviewed head itself; waiting would never end, so the attempt fails and the
    retry continues the branch."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.update_merges = True
    env.prs["T001"] = dict(green_pr(sha="upd00002", merged=False), auto_merge=False, number=41, state="open")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "unreviewed_head"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["last_failure"].startswith("pull request head upd00002 is the reviewed head good0001 updated")
    assert env.auto_merges == [("claude/task/T001-x", "good0001")] and env.closed_prs == []


def test_drill_an_empty_cleanup_hand_in_ignores_the_branchs_earlier_merged_pr(tmp_path: Path) -> None:
    """D-584: the cleanup task's branch had an earlier attempt's PR merged; its empty hand-in (main's own
    head) must go through _without_pr and _resolve_empty, never be judged by that old merge."""
    graph = [make_task("T057", stage="2", type="cleanup")]
    env, cfg = FakeEnv(lambda t, m, log: empty(t, m)), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.prs["T057"] = dict(green_pr(sha="old0001", tree="t-old"), merge_tree="t-other", merged_sha="m0", files=["a"], number=3)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending"
    assert not env.store.get("main_red") and env.head_checks == []
    env.checks_green = True
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10))
    t57 = st.entry(env.store, "T057")
    assert t57["status"] == st.BLOCKED and t57["reason"] == st.PROOF_MISSING and t57["empty_handin"] is True
    assert not env.store.get("main_red")


def test_drill_cleanup_needs_its_stage_proof_to_be_done(tmp_path: Path) -> None:
    graph = [make_task("T057", stage="2", type="cleanup")]
    env, cfg = FakeEnv(lambda t, m, log: reviewed(t, m, head="c1")), config(graph, tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    env.prs["T057"] = dict(green_pr(sha="c1"), merged_sha="m57")
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5))
    entry = st.entry(env.store, "T057")
    assert entry["status"] == st.BLOCKED and entry["reason"] == "stage proof missing" and entry["merged_sha"] == "m57"
    env.store["stage_proofs"] = {"2": {"evidence": "J1 steps 1-6 green in Ci run 9"}}
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10))
    assert st.status(env.store, "T057") == st.DONE
    assert env.main_merges == 3  # main is merged into claude/kit-state every cycle


def test_drill_pacing_claims_the_next_task_that_fits_and_waits_only_when_none_does(tmp_path: Path) -> None:
    sizes = {"T001": "wait", "T002": "claim"}

    def pacer(state: st.State, task: dict[str, Any], now: datetime) -> tuple[str, str | None, st.State]:
        verdict = sizes.get(task["id"], "claim")
        until = st.iso(now + timedelta(hours=2)) if verdict == "wait" else None
        return verdict, until, dict(state, pacing={"last": f"{task['id']} {verdict}", "waiting_until": until})

    graph = [make_task("T001"), make_task("T002")]
    env, cfg = FakeEnv(lambda t, m, log: reviewed(t, m)), config(graph, tmp_path)
    cfg.pacer = pacer
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING and env.runs[-1][0] == "T002"
    assert env.store["pacing"]["last"] == "T002 claim"
    env2 = FakeEnv(lambda t, m, log: reviewed(t, m))
    sizes["T002"] = "wait"
    cfg2 = config(graph, tmp_path)
    cfg2.pacer = pacer
    assert cycle.run_cycle(cfg2, env2, NOW) == "paced" and env2.runs == []
    assert env2.store["pacing"]["waiting_until"] == st.iso(NOW + timedelta(hours=2))
    sizes.update(T001="defer", T002="wait")
    assert cycle.run_cycle(cfg2, env2, NOW + timedelta(minutes=1)) == st.MERGE_PENDING and env2.runs[-1][0] == "T001"


def test_drill_usage_limit_records_the_reset_it_reports(tmp_path: Path) -> None:
    reset = NOW + timedelta(hours=4)
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("usage_limit", reset_at=reset))
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.RETRY_AFTER_RESET
    assert env.store["usage"]["limit_hit"] == {"task": "T001", "at": st.iso(NOW), "reset_at": st.iso(reset)}


def test_usage_feeds_the_pacing_windows(tmp_path: Path) -> None:
    import pacing

    def worker(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        res = reviewed(task, model)
        res.usage = {"output_tokens": 1000, "cache_read_input_tokens": 10_000}
        return res

    env, cfg = FakeEnv(worker), config([make_task("T001")], tmp_path)
    cfg.on_usage = pacing.usage_recorder()
    cycle.run_cycle(cfg, env, NOW)
    assert env.store["usage"]["windows"]["five_hour"] == {"start": st.iso(NOW), "tokens": 2000}


def test_drill_a_red_smoke_run_with_green_checks_on_the_head_blames_nobody(tmp_path: Path) -> None:
    """D-498: Ci, Twin and Ally green on the commit the smoke failed on means the runner's own
    environment is at fault; nothing is claimed and main is not marked red."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.smoke_green, env.checks_green = False, True
    assert cycle.run_cycle(cfg, env, NOW) == "smoke_env"
    assert env.store.get("main_red") is None and env.runs == []
    assert env.store["smoke_env_problems"][-1]["sha"] == env.head
    assert not st.entry(env.store, st.FIX_MAIN)


def test_drill_a_false_smoke_red_is_withdrawn_before_fix_main_runs(tmp_path: Path) -> None:
    """D-498: a main_red that a smoke run set is withdrawn, and FIX-MAIN skipped, once the head's checks
    read green; the blamed merge is not reverted and keeps its DONE record."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW) == "main_red"
    assert st.status(env.store, st.FIX_MAIN) == st.QUEUED
    env.smoke_green, env.checks_green = True, True
    assert cycle.run_cycle(cfg, env, NOW) == "false_red_cleared"
    assert env.store.get("main_red") is None and env.store["main_red_history"][-1]["false_red"] is True
    assert st.status(env.store, st.FIX_MAIN) == st.SKIPPED and env.runs == []
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING and env.runs[0][0] == "T001"


def test_drill_three_excused_smoke_reds_on_one_head_turn_main_red(tmp_path: Path) -> None:
    """D-498: green checks excuse a smoke red twice; the third on the same head is believed."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.smoke_green, env.checks_green = False, True
    assert [cycle.run_cycle(cfg, env, NOW) for _ in range(3)] == ["smoke_env", "smoke_env", "smoke_env"]
    assert cycle.run_cycle(cfg, env, NOW) == "main_red" and env.store["main_red"]["check"] == "smoke"


def test_drill_a_smoke_timeout_is_noted_never_a_strike_and_never_red(tmp_path: Path) -> None:
    """D-1178: a smoke that outran its budget claims nothing and blames nobody, however often it repeats
    on one head; the third on a head writes one outbox note, and a later red result is still judged."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.smoke_green, env.checks_green, env.smoke_timed_out = False, True, True
    assert [cycle.run_cycle(cfg, env, NOW) for _ in range(4)] == ["smoke_timeout"] * 4
    assert env.store.get("main_red") is None and env.runs == [] and not env.store.get("smoke_env_problems")
    assert all(r.get("timed_out") for r in env.store["smoke_runs"][-4:])
    assert not st.entry(env.store, st.FIX_MAIN)
    notes = sorted(cfg.outbox_dir.glob("*smoke-timeouts*"))
    assert len(notes) == 1 and "outran their budget" in notes[0].read_text(encoding="utf-8")
    env.smoke_timed_out = False
    assert cycle.run_cycle(cfg, env, NOW) == "smoke_env", "a real red result after the timeouts is judged as before"
    env.smoke_green = True
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING and env.runs[0][0] == "T001"


def test_drill_a_handed_off_fix_main_reaches_the_session_as_handed_off(tmp_path: Path) -> None:
    """D-501: in a live session the worker is the session itself, so a claimed FIX-MAIN must come back
    as `handed_off`; reporting `fix_main` made the session stop with the revert never worked."""
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult("handed_off", [], [])), config([make_task("T001")], tmp_path)
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW) == "main_red"
    assert cycle.run_cycle(cfg, env, NOW) == "handed_off"
    assert st.status(env.store, st.FIX_MAIN) == st.IN_PROGRESS


# ---- D-1099: a FIX-MAIN BLOCKED while main is red is retried by the runner itself

REVERT_FAILS = "Governance: failure; Checks failed at step: Plan lock and change rules (docs/governance.md)"


def failing_fix_main(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
    if task["id"] == st.FIX_MAIN:
        return cycle.WorkerResult("tests_failed", log=REVERT_FAILS)
    return reviewed(task, model)


def _outbox(tmp_path: Path) -> list[str]:
    return sorted(p.name for p in tmp_path.glob("FIX-MAIN-*.md"))


def _cap(env: FakeEnv, reason: str = REVERT_FAILS) -> None:
    env.store = st.with_task(env.store, st.FIX_MAIN, status=st.BLOCKED, attempts=cycle.MAX_ATTEMPTS, reason=reason)


def _round(cfg: cycle.Config, env: FakeEnv, at: datetime) -> datetime:
    """One retry: the stamp, the cool-off, the re-arm. Returns the re-arm time."""
    assert cycle.run_cycle(cfg, env, at) == cycle.FIX_MAIN_BLOCKED
    later = at + cycle.FIX_MAIN_COOL_OFF
    assert cycle.run_cycle(cfg, env, later) == "main_red"
    return later


def test_drill_a_capped_fix_main_cools_off_then_is_re_armed_with_one_outbox_item(tmp_path: Path) -> None:
    env, cfg = go_red(tmp_path)
    env.worker = failing_fix_main
    for n in range(cycle.MAX_ATTEMPTS):  # three real failed attempts, the last on Opus
        cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10 + n))
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["status"] == st.BLOCKED and fix["attempts"] == cycle.MAX_ATTEMPTS and env.runs[-1][1] == MODELS["opus"]
    assert st.eligible(env.store, NOW) == []  # the dead end D-1099 removes: nothing claimable, main red
    capped = NOW + timedelta(minutes=20)
    assert cycle.run_cycle(cfg, env, capped) == cycle.FIX_MAIN_BLOCKED
    assert st.entry(env.store, st.FIX_MAIN)["blocked_at"] == st.iso(capped) and _outbox(tmp_path) == []
    runs = len(env.runs)
    assert cycle.run_cycle(cfg, env, capped + timedelta(minutes=29)) == cycle.FIX_MAIN_BLOCKED  # still cooling off
    assert st.status(env.store, st.FIX_MAIN) == st.BLOCKED and len(env.runs) == runs
    assert cycle.run_cycle(cfg, env, capped + cycle.FIX_MAIN_COOL_OFF) == "main_red"
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["status"] == st.QUEUED and fix["attempts"] == 0 and fix["reason"] is None and fix["blocked_at"] is None
    assert fix["owns"] == ["app/t001/x.py"] and fix["revert_sha"] == "bad0001" and fix["offending_task"] == "T001"
    rounds = [{"round": 1, "at": st.iso(capped + cycle.FIX_MAIN_COOL_OFF), "blocked_at": st.iso(capped), "reason": REVERT_FAILS}]
    assert fix["fix_main_rounds"] == rounds and env.store["main_red"]["fix_main_rounds"] == rounds
    assert REVERT_FAILS in fix["last_failure"] and "git revert --no-edit bad0001" in fix["goal"]
    assert fix["goal"].endswith(f"{cycle.ROUNDS_MARK}\n- before retry 1: {REVERT_FAILS}")
    assert _outbox(tmp_path) == ["FIX-MAIN-bad0001-retry-1.md"]
    text = (tmp_path / "FIX-MAIN-bad0001-retry-1.md").read_text()
    assert "kind: info" in text and "retry 1 of 3" in text and REVERT_FAILS in text and "`app/t001/x.py`" in text
    assert st.status(env.store, "T001") == st.BLOCKED and env.store["main_red"]  # main stays red: nothing is cleared
    assert cycle.run_cycle(cfg, env, capped + timedelta(minutes=31)) == "fix_main"  # the new round claims at once
    assert env.runs[-1][:2] == (st.FIX_MAIN, MODELS["sonnet"]) and REVERT_FAILS in env.runs[-1][2]
    assert _outbox(tmp_path) == ["FIX-MAIN-bad0001-retry-1.md"]  # one item per round, not per cycle


def test_drill_fix_main_rounds_are_bounded_then_a_person_is_asked_once(tmp_path: Path) -> None:
    env, cfg = go_red(tmp_path)
    at = NOW + timedelta(minutes=10)
    for n in range(1, cycle.FIX_MAIN_ROUNDS + 1):
        _cap(env, f"set {n} failed")
        at = _round(cfg, env, at) + timedelta(minutes=1)
    assert [r["round"] for r in st.entry(env.store, st.FIX_MAIN)["fix_main_rounds"]] == [1, 2, 3]
    goal = st.entry(env.store, st.FIX_MAIN)["goal"]
    assert goal.count(cycle.ROUNDS_MARK) == 1 and all(f"- before retry {n}: set {n} failed" in goal for n in (1, 2, 3))
    _cap(env, "set 4 failed")
    assert cycle.run_cycle(cfg, env, at) == cycle.FIX_MAIN_BLOCKED
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["status"] == st.BLOCKED and fix["escalated_at"] == st.iso(at) and len(fix["fix_main_rounds"]) == 3
    assert _outbox(tmp_path) == [*[f"FIX-MAIN-bad0001-retry-{n}.md" for n in (1, 2, 3)], "FIX-MAIN-bad0001-stuck-1.md"]
    stuck = (tmp_path / "FIX-MAIN-bad0001-stuck-1.md").read_text()
    assert "kind: blocked" in stuck and "set 4 failed" in stuck and "git revert --no-edit bad0001" in stuck
    assert "`app/t001/x.py`" in stuck and '--requeue FIX-MAIN --reason "..."' in stuck
    store, pushes = copy.deepcopy(env.store), env.pushes
    assert cycle.run_cycle(cfg, env, at + timedelta(hours=5)) == cycle.FIX_MAIN_BLOCKED  # no more rounds, no new item
    assert env.store == store and env.pushes == pushes and len(_outbox(tmp_path)) == 4
    # A person acts: --requeue FIX-MAIN starts it again with fresh attempts; a later cap asks again (stuck-2).
    out = cycle.requeue(env.store, st.FIX_MAIN, "fixed the append-only rule on main", at, "manual-1")
    assert out is not None
    fix = st.entry(out, st.FIX_MAIN)
    assert fix["status"] == st.QUEUED and fix["attempts"] == 0 and fix["escalated_at"] is None and fix["reason"] is None
    assert fix["requeues"][-1]["attempts"] == cycle.MAX_ATTEMPTS and fix["requeues"][-1]["was"] == "set 4 failed"
    assert st.eligible(out, at) == [st.FIX_MAIN]
    env.store = out
    _cap(env, "set 5 failed")
    assert cycle.run_cycle(cfg, env, at + timedelta(hours=6)) == cycle.FIX_MAIN_BLOCKED
    assert "FIX-MAIN-bad0001-stuck-2.md" in _outbox(tmp_path)


def test_fix_main_requeue_only_while_main_is_red_and_blocked_and_a_new_red_starts_afresh(tmp_path: Path) -> None:
    env, cfg = go_red(tmp_path)
    red = env.store
    assert cycle.requeue_refusal(red, st.FIX_MAIN, NOW) == "FIX-MAIN is QUEUED, not BLOCKED"
    blocked = st.with_task(red, st.FIX_MAIN, status=st.BLOCKED, attempts=1, reason="permission blocked: gh")
    assert cycle.requeue_refusal(blocked, st.FIX_MAIN, NOW) == ""
    assert st.entry(cycle.requeue(blocked, st.FIX_MAIN, "x", NOW, "m") or {}, st.FIX_MAIN)["attempts"] == 0
    lease = {"task": "T002", "session": "s9", "expires": st.iso(NOW + timedelta(hours=1))}
    held = st.with_lease(blocked, st.LANE_ONE, lease)
    assert cycle.requeue_refusal(held, st.FIX_MAIN, NOW) == "a live lease is held (T002); try again once it ends"
    assert cycle.requeue(held, st.FIX_MAIN, "x", NOW, "m") is None
    green = dict(blocked, main_red=None)
    assert cycle.requeue_refusal(green, st.FIX_MAIN, NOW).startswith("main is not red")
    assert cycle.plan_fix_precheck(blocked, st.FIX_MAIN, "D-677", NOW).startswith("FIX-MAIN takes no --plan-fix")
    _cap(env)
    _round(cfg, env, NOW + timedelta(minutes=10))
    assert len(st.entry(env.store, st.FIX_MAIN)["fix_main_rounds"]) == 1
    again = cycle.set_main_red(env.store, cfg, "nightly", "main0009", ("T002", "m2", ["app/t002/x.py"]), NOW)
    fix = st.entry(again, st.FIX_MAIN)
    assert fix["fix_main_rounds"] == [] and fix["blocked_at"] is None and fix["escalated_at"] is None
    assert cycle.ROUNDS_MARK not in fix["goal"] and fix["owns"] == ["app/t002/x.py"]


def test_drill_a_retried_fix_main_never_reopens_the_false_red_withdrawal(tmp_path: Path) -> None:
    """Review of D-1099: a smoke-set red whose FIX-MAIN was retried (attempts back at 0) or re-queued has
    started, so green checks on the head no longer withdraw it as false (D-498); only a verified run clears."""
    env, cfg = FakeEnv(failing_fix_main), config([make_task("T001"), make_task("T002")], tmp_path)
    env.store = st.with_task(env.store, "T001", status=st.DONE, merged_sha="m1", merged_at="2026-11-01T10:00:00Z",
                             files=["app/t001/x.py"])
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW) == "main_red" and env.store["main_red"]["check"] == "smoke"
    _cap(env)
    at = _round(cfg, env, NOW + timedelta(minutes=5))
    assert st.entry(env.store, st.FIX_MAIN)["attempts"] == 0 and st.status(env.store, st.FIX_MAIN) == st.QUEUED
    env.checks_green = True  # Ci, Twin and Ally green on the red head
    assert cycle.run_cycle(cfg, env, at + timedelta(minutes=1)) != "false_red_cleared"
    assert env.store["main_red"] and st.status(env.store, st.FIX_MAIN) != st.SKIPPED
    blocked = st.with_task(env.store, st.FIX_MAIN, status=st.BLOCKED, attempts=1, fix_main_rounds=[], reason="permission blocked: gh")
    requeued = cycle.requeue(blocked, st.FIX_MAIN, "the permission is fixed", at + timedelta(hours=1), "manual-1")
    assert requeued is not None and not cycle._false_smoke_red(requeued)
    old_requeue = st.with_task(requeued, st.FIX_MAIN, requeues=[{"at": "2026-10-01T00:00:00Z", "reason": "an earlier red"}])
    assert cycle._false_smoke_red(old_requeue)  # a re-queue from an earlier red does not count against this one


def test_drill_a_fix_main_blocked_for_a_permission_is_retried_too(tmp_path: Path) -> None:
    """Review of D-1099: BLOCKED for any reason while main is red takes the same bounded retry path."""
    env, cfg = go_red(tmp_path)
    env.store = st.with_task(env.store, st.FIX_MAIN, status=st.BLOCKED, attempts=1, reason="permission blocked: gh denied")
    at = _round(cfg, env, NOW + timedelta(minutes=10))
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["status"] == st.QUEUED and fix["attempts"] == 0 and fix["fix_main_rounds"][0]["reason"] == "permission blocked: gh denied"
    assert _outbox(tmp_path) == ["FIX-MAIN-bad0001-retry-1.md"] and at


def test_drill_a_red_smoke_run_after_the_revert_merged_asks_a_person_at_once(tmp_path: Path) -> None:
    """Review of D-1099: the revert is on main and smoke is still red: no retry of the revert, one outbox
    item, and main clears on its own once a later smoke run on the head is green."""
    env, cfg = go_red(tmp_path)
    cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10))
    env.prs[st.FIX_MAIN] = dict(green_pr(sha="revert01", tree="t-revert"), merged_sha="rev0001")
    env.smoke_green = False
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=20)) == "main_red"
    fix = st.entry(env.store, st.FIX_MAIN)
    assert fix["status"] == st.DONE and fix["merged_sha"] == "rev0001" and fix["attempts"] == 0
    assert fix["last_failure"] == cycle.REVERT_LANDED.format(head="main0001")
    assert _outbox(tmp_path) == ["FIX-MAIN-bad0001-revert-landed.md"]
    text = (tmp_path / "FIX-MAIN-bad0001-revert-landed.md").read_text()
    assert "kind: blocked" in text and "rev0001" in text and "`app/t001/x.py`" in text
    runs = len(env.runs)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=2)) == "main_red"  # red again: nothing new
    assert _outbox(tmp_path) == ["FIX-MAIN-bad0001-revert-landed.md"] and len(env.runs) == runs
    assert st.status(env.store, st.FIX_MAIN) == st.DONE and st.status(env.store, "T001") == st.BLOCKED
    env.smoke_green, env.head = True, "main0003"  # a person's fix reached main
    assert cycle.run_cycle(cfg, env, NOW + timedelta(hours=3)) == "main_cleared" and not env.store["main_red"]
    assert st.status(env.store, "T001") == st.QUEUED


def test_a_green_main_never_re_arms_a_blocked_fix_main(tmp_path: Path) -> None:
    """The re-arm is part of the red-main step: with main green a BLOCKED FIX-MAIN is left alone."""
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    _cap(env)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert st.status(env.store, st.FIX_MAIN) == st.BLOCKED and "blocked_at" not in st.entry(env.store, st.FIX_MAIN)
    assert _outbox(tmp_path) == []


def test_drill_a_rejected_branch_push_blocks_the_task_and_frees_the_lease(tmp_path: Path) -> None:
    """D-513: a push rejected for credentials must not hold the lease for three hours or burn retries;
    the task is BLOCKED with the reason and the build moves on to the next eligible task."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001"), make_task("T002")], tmp_path)
    env.push_branch = lambda branch, head: False  # type: ignore[method-assign]  # reason: a rejected push
    assert cycle.run_cycle(cfg, env, NOW) == "push_failed"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.BLOCKED and "push rejected" in t1["reason"]
    assert env.store["lease"] is None
    assert st.eligible(env.store, NOW) == ["T002"]


# ---- D-515 drills: safe writes (update_state) for renew and the final lease release


def _rival_records_inbox(env: FakeEnv, tmp_path: Path, at: datetime) -> None:
    """A second session's cycle while the lease is live: it records an inbox answer and exits lease_live."""
    env.inbox = [("6-1", "T127", "hello")]
    assert cycle.run_cycle(config([make_task("T001")], tmp_path, "rival"), env, at) == "lease_live"


def test_drill_a_rival_write_before_the_final_release_keeps_both_writes(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)
    real_push = env.push_branch

    def push_then_rival(branch: str, head: str) -> bool:
        _rival_records_inbox(env, tmp_path, NOW + timedelta(minutes=1))
        return real_push(branch, head)

    env.push_branch = push_then_rival  # type: ignore[method-assign]  # reason: a rival writes mid-finish
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert st.status(env.store, "T001") == st.MERGE_PENDING and env.store["lease"] is None
    assert st.entry(env.store, "T001")["reviewed_sha"] == "good0001"
    assert env.store["owner_answers"][0]["note"] == "hello" and env.store["inbox_processed"] == ["6-1"]


def test_drill_the_final_release_gives_up_when_the_lease_moved_on(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    cfg = config([make_task("T001")], tmp_path)

    def lease_taken(branch: str, head: str) -> bool:
        env.store = st.with_lease(env.store, "1", {"task": "T001", "session": "other", "expires": "2026-11-01T18:00:00Z"})
        return True

    env.push_branch = lease_taken  # type: ignore[method-assign]  # reason: another session holds the lease now
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"
    assert env.store["lease"]["session"] == "other" and st.status(env.store, "T001") == st.IN_PROGRESS


def test_drill_heartbeat_renews_on_the_fresh_state_after_a_rival_write(tmp_path: Path) -> None:
    env = FakeEnv()
    clock = {"now": NOW}

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        _rival_records_inbox(env, tmp_path, NOW + timedelta(minutes=10))
        clock["now"] = NOW + timedelta(minutes=31)
        heartbeat()
        assert env.store["lease"]["expires"] == "2026-11-01T15:31:00Z"
        return good(task, model)

    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert env.store["owner_answers"][0]["note"] == "hello" and env.store["lease"] is None


def test_drill_heartbeat_leaves_a_lost_lease_alone(tmp_path: Path) -> None:
    env = FakeEnv()
    clock = {"now": NOW}

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        env.store = st.with_lease(env.store, "1", {"task": "T001", "session": "other", "expires": "2026-11-01T18:00:00Z"})
        clock["now"] = NOW + timedelta(minutes=31)
        pushes = env.pushes
        heartbeat()
        assert env.pushes == pushes and env.store["lease"]["session"] == "other"
        return good(task, model)

    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"


STALL = NOW + timedelta(hours=3, minutes=1)  # the runner stalled past the lease's three hours


def _released_and_reclaimed(env: FakeEnv) -> None:
    """Another session's cycle after the stall: the expired lease is released and T001 claimed again."""
    env.store = st.claim(st.release_expired(env.store, STALL), "T001", "s2", STALL)


def _ends_lost_with_nothing_written(env: FakeEnv) -> None:
    assert env.store["lease"]["session"] == "s2" and st.status(env.store, "T001") == st.IN_PROGRESS
    assert "reviewed_sha" not in st.entry(env.store, "T001") and env.branch_pushes == [] and env.auto_merges == []


def test_drill_a_stalled_worker_whose_lease_was_reclaimed_writes_nothing(tmp_path: Path) -> None:
    """D-515 review, blocking: the lease expired during a stall and another session claimed the task;
    our worker then finishes without a heartbeat in between. No review record, no branch push."""
    env = FakeEnv()
    clock = {"now": NOW}

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        _released_and_reclaimed(env)
        clock["now"] = STALL + timedelta(minutes=5)
        return reviewed(task, model, head="late0001")

    env.run_worker = run  # type: ignore[method-assign]  # reason: a worker that stalls and then finishes
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"
    _ends_lost_with_nothing_written(env)


def test_drill_a_heartbeat_after_the_lease_was_reclaimed_ends_lost_with_no_push(tmp_path: Path) -> None:
    env = FakeEnv()
    clock = {"now": NOW}
    pushes: list[int] = []

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        _released_and_reclaimed(env)
        clock["now"] = STALL + timedelta(minutes=5)
        pushes.append(env.pushes)
        heartbeat()
        heartbeat()  # once lost, later beats do nothing
        return reviewed(task, model, head="late0001")

    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == "lost_race"
    assert env.pushes == pushes[0]
    _ends_lost_with_nothing_written(env)


def test_drill_a_heartbeat_never_raises_when_the_state_cannot_be_read(tmp_path: Path) -> None:
    """D-515 review, medium: a failed read inside the renewal must not crash the runner mid-worker."""
    env = FakeEnv()
    clock = {"now": NOW}

    real = env.update_state

    def unreadable(transform: Callable[[st.State], st.State | None]) -> st.State | None:
        raise RuntimeError("kit/state.json not found on claude/kit-state")

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        env.update_state = unreadable  # type: ignore[method-assign]  # reason: a fetch that fails
        clock["now"] = NOW + timedelta(minutes=31)
        heartbeat()  # must not raise, and must not count as a lost lease
        env.update_state = real  # type: ignore[method-assign]  # reason: the fetch works again
        return reviewed(task, model, head="good0001")

    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert env.branch_pushes == [("claude/task/T001-x", "good0001")]


def test_drill_one_transient_renewal_failure_then_a_good_beat_submits_normally(tmp_path: Path) -> None:
    """D-515: a fetch blip must never cost the attempt or a three-hour lease hold; the next beat renews."""
    env = FakeEnv()
    clock = {"now": NOW}
    real = env.update_state
    blips = {"left": 1}

    def flaky(transform: Callable[[st.State], st.State | None]) -> st.State | None:
        if blips["left"]:
            blips["left"] -= 1
            return None  # what GitHubEnv.update_state returns after every try failed to read or push
        return real(transform)

    def run(task: dict[str, Any], model: str, log: str, heartbeat: Callable[[], None]) -> cycle.WorkerResult:
        clock["now"] = NOW + timedelta(minutes=31)
        heartbeat()
        assert env.store["lease"]["expires"] == "2026-11-01T15:00:00Z"  # not renewed yet, not lost either
        clock["now"] = NOW + timedelta(minutes=32)
        heartbeat()
        assert env.store["lease"]["expires"] == "2026-11-01T15:32:00Z"
        return reviewed(task, model, head="good0001")

    env.update_state = flaky  # type: ignore[method-assign]  # reason: one renewal that fails transiently
    env.run_worker = run  # type: ignore[method-assign]  # reason: call the heartbeat the way a worker loop does
    cfg = config([make_task("T001")], tmp_path, clock=lambda: clock["now"])
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.MERGE_PENDING and t1["reviewed_sha"] == "good0001" and env.store["lease"] is None
    assert env.branch_pushes == [("claude/task/T001-x", "good0001")]


def _numbered(cfg: cycle.Config, main: set[int] | None) -> cycle.Config:
    """The config with main's docs/decisions.md numbers wired in, as runner/__main__.py does (D-530)."""
    return dataclasses.replace(cfg, decisions=lambda: main)


def test_drill_a_claim_reserves_decision_numbers_and_a_retry_reuses_them(tmp_path: Path) -> None:
    """D-530: the claim's own state write reserves the block; a failed attempt's retry keeps it; the next
    task's block starts above it, so work in flight never shares a number."""
    graph = [make_task("T001"), make_task("T002")]
    failing = {"left": 1}

    def worker(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        if task["id"] == "T001" and failing["left"]:
            failing["left"] -= 1
            return cycle.WorkerResult("tests_failed", log="1 failed")
        return reviewed(task, model)

    env, cfg = FakeEnv(worker), _numbered(config(graph, tmp_path), {1, 2, 521})
    assert cycle.run_cycle(cfg, env, NOW) == st.QUEUED
    assert st.entry(env.store, "T001")["decision_ids"] == [522, 523, 524, 525, 526] and env.store["next_decision"] == 527
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == st.MERGE_PENDING
    assert env.runs[-1][0] == "T001" and st.entry(env.store, "T001")["decision_ids"] == [522, 523, 524, 525, 526]
    assert env.store["next_decision"] == 527
    env.prs["T001"] = green_pr(sha="head0001")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=2)) == st.MERGE_PENDING
    assert env.runs[-1][0] == "T002" and st.entry(env.store, "T002")["decision_ids"] == [527, 528, 529, 530, 531]


def test_drill_fix_main_gets_a_block_and_unreadable_numbers_reserve_none(tmp_path: Path) -> None:
    env, cfg = go_red(tmp_path)
    assert cycle.run_cycle(_numbered(cfg, {7}), env, NOW + timedelta(minutes=10)) == "fix_main"
    assert st.entry(env.store, st.FIX_MAIN)["decision_ids"] == [8, 9, 10, 11, 12]
    env2 = FakeEnv()
    assert cycle.run_cycle(_numbered(config([make_task("T001")], tmp_path), None), env2, NOW) == st.MERGE_PENDING
    assert "decision_ids" not in st.entry(env2.store, "T001") and "next_decision" not in env2.store


# ---- D-551 drills: an empty hand-in (no commits on top of main) never waits for a pull request


def empty(task: dict[str, Any], model: str, head: str = "main0001") -> cycle.WorkerResult:
    """A hand-in whose head main already contains: GitHub opens no pull request for it."""
    return dataclasses.replace(reviewed(task, model, paths=[], head=head), commits_ahead=0)


def stage_one() -> list[dict[str, Any]]:
    """Stage 1's shape: the cleanup task T008 comes before T167, which depends on it; T009 is stage 2."""
    return [
        make_task("T007", stage="1"), make_task("T008", ["T007"], stage="1", type="cleanup"),
        make_task("T167", ["T008"], stage="1"), make_task("T009", ["T008"], stage="2"),
    ]


def proving(
    env: FakeEnv, tmp_path: Path, worker: Callable[[dict[str, Any], str, str], cycle.WorkerResult]
) -> tuple[cycle.Config, dict[str, Any]]:
    """The wiring of runner/__main__.py with a scripted proof check: the runner proves stage 1 itself."""
    graph = stage_one()
    env.worker = worker
    env.nightly = {"conclusion": "success", "sha": "n1"}
    env.store = st.with_task(st.sync_graph(env.store, graph), "T007", status=st.DONE, merged_sha="main0001")
    proof: dict[str, Any] = {"record": None, "waits": ["T167 is QUEUED"]}

    def check(state: st.State, stage: str) -> tuple[dict[str, Any] | None, list[str]]:
        return proof["record"], [] if proof["record"] else list(proof["waits"])

    cfg = dataclasses.replace(config(graph, tmp_path), proof_stages=frozenset({"1"}), stage_proof=check)
    cfg.stage_gate = stage_gate(env, graph)
    return cfg, proof


def test_drill_an_empty_cleanup_hand_in_resolves_without_a_pr_and_the_runner_records_its_proof(tmp_path: Path) -> None:
    """The cleanup task finds nothing to change: no branch push, no auto-merge, no wait for a PR. It is
    BLOCKED only for its stage proof, which does not hold its own stage's later task (T167), while the
    next stage (T009) waits for the stage exit test; once the runner's check finds the proof true it is
    recorded, the cleanup task is DONE and stage 2 opens."""
    env = FakeEnv()
    cfg, proof = proving(env, tmp_path, lambda t, m, log: empty(t, m) if t["id"] == "T008" else reviewed(t, m, head="h167"))
    assert cycle.run_cycle(cfg, env, NOW) == st.BLOCKED
    entry = st.entry(env.store, "T008")
    assert entry["reason"] == "stage proof missing" and entry["merged_sha"] == "main0001" and entry["files"] == []
    assert entry["empty_handin"] is True and entry["history"][-1]["result"] == "proof_missing"
    assert env.branch_pushes == [] and env.auto_merges == [] and env.store["lease"] is None
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == st.MERGE_PENDING and env.runs[-1][0] == "T167"
    assert st.entry(env.store, "T008")["proof_waits_for"] == ["T167 is QUEUED"]
    env.prs["T167"] = dict(green_pr(sha="h167"), merged_sha="m167")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=2)) == "done"
    assert "T009" not in [r[0] for r in env.runs] and "stage_proofs" not in env.store
    proof["record"] = {"evidence": "nightly n1 green with every stage-1 merge", "main_sha": "n1", "by": "runner"}
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=3)) == st.MERGE_PENDING and env.runs[-1][0] == "T009"
    assert env.store["stage_proofs"]["1"]["evidence"].startswith("nightly n1") and env.store["stage_proofs"]["1"]["at"]
    assert st.status(env.store, "T008") == st.DONE and st.entry(env.store, "T008")["proof_waits_for"] is None


def test_drill_a_hand_proved_stage_cleanup_says_why_and_how_its_proof_is_recorded(tmp_path: Path) -> None:
    """D-1473: a cleanup task of a stage the runner does not prove (proof.HAND_RECORDED) is not left at a
    bare "stage proof missing": the cycle notes the reason and the `--record-proof` command, once."""
    graph = [make_task("T074", stage="3"), make_task("T075", ["T074"], stage="3", type="cleanup")]
    state = st.with_task(st.sync_graph(st.new_state(), graph), "T074", status=st.DONE, merged_sha="m74")
    state = st.with_task(state, "T075", status=st.BLOCKED, reason=st.PROOF_MISSING, merged_sha="m75")
    cfg = dataclasses.replace(config(graph, tmp_path), proof_stages=frozenset({"1", "2", "4"}),
                              stage_proof=lambda s, stage: (None, ["never called for stage 3"]))
    out = cycle.record_proofs(cfg, state, NOW)
    waits = st.entry(out, "T075")["proof_waits_for"]
    assert len(waits) == 1 and "--record-proof 3 --evidence TEXT" in waits[0] and "cargo-mutants" in waits[0]
    assert cycle.record_proofs(cfg, out, NOW) is out
    proved = dict(out, stage_proofs={"3": {"evidence": "hand run", "main_sha": "n", "at": "x"}})
    assert cycle.record_proofs(cfg, proved, NOW) is proved and st.status(cycle.release_proven(proved), "T075") == st.DONE


def test_drill_a_task_stuck_merge_pending_on_an_empty_hand_in_heals_itself(tmp_path: Path) -> None:
    """The live state of October 30 (D-551): T008 MERGE_PENDING, its reviewed head main's tip at hand-in,
    no PR (GitHub opens none without a diff), auto-merge 'no open PR for the branch'. The next cycle
    resolves it from code, with no hand edit of claude/kit-state, and claims T167 in the same cycle."""
    env = FakeEnv()
    cfg, _ = proving(env, tmp_path, lambda t, m, log: reviewed(t, m, head="h167"))
    stuck = {"enabled": False, "why": "no open PR for the branch", "head": "main0001"}
    history = [{"attempt": 1, "head_sha": "main0001", "pr": None, "checks": None, "result": "MERGE_PENDING"}]
    env.store = st.with_task(env.store, "T008", status=st.MERGE_PENDING, reviewed_sha="main0001", auto_merge=stuck, history=history)
    env.head, env.main_commits = "main0002", {"main0001"}  # main moved on since the hand-in
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    assert st.status(env.store, "T008") == st.BLOCKED and st.entry(env.store, "T008")["reason"] == "stage proof missing"
    assert st.entry(env.store, "T008")["history"][-1]["result"] == "proof_missing"
    assert [r[0] for r in env.runs] == ["T167"] and env.branch_pushes == [("claude/task/T167-x", "h167")]


def test_drill_an_empty_cleanup_hand_in_waits_until_mains_checks_are_known_green(tmp_path: Path) -> None:
    graph = [make_task("T057", stage="2", type="cleanup")]
    env, cfg = FakeEnv(lambda t, m, log: empty(t, m)), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING  # main0001 is no DONE merge and its checks are unknown
    assert "waiting for Ci, Twin and Ally green on main main0001" in st.entry(env.store, "T057")["auto_merge"]["why"]
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == "merge_pending" and env.branch_pushes == []
    assert st.entry(env.store, "T057")["empty_since"] == st.iso(NOW)  # the attempt's end
    env.checks_green = True
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=2)) == "done"
    assert st.entry(env.store, "T057")["reason"] == "stage proof missing"  # no proof check for stage 2: --record-proof


def test_drill_an_empty_cleanup_hand_in_on_a_red_main_is_a_failed_attempt(tmp_path: Path) -> None:
    """A check that failed on the head it would certify: the next attempt runs on the newer main (D-551 review)."""
    graph = [make_task("T057", stage="2", type="cleanup")]
    env, cfg = FakeEnv(lambda t, m, log: empty(t, m)), config(graph, tmp_path)
    env.checks_green = False
    assert cycle.run_cycle(cfg, env, NOW) == st.QUEUED
    entry = st.entry(env.store, "T057")
    assert entry["attempts"] == 1 and entry["last_failure"] == "empty hand-in: Ci, Twin or Ally failed on main main0001"
    assert entry["history"][-1]["result"] == "check_failed" and env.branch_pushes == []
    env.store = st.with_task(env.store, "T057", status=st.MERGE_PENDING, reviewed_sha="main0001")  # the self-heal path too
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == "check_failed"
    assert st.entry(env.store, "T057")["attempts"] == 2


def test_drill_an_empty_cleanup_hand_in_stops_waiting_for_unknown_checks_after_a_few_hours(tmp_path: Path) -> None:
    """Checks that never become known (a commit with no PR checks) must not stall the build either."""
    graph = [make_task("T057", stage="2", type="cleanup"), make_task("T058", stage="2")]
    env, cfg = FakeEnv(lambda t, m, log: empty(t, m)), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    almost = NOW + cycle.EMPTY_WAIT - timedelta(minutes=1)
    assert cycle.run_cycle(cfg, env, almost) == "merge_pending" and env.runs == [("T057", MODELS["sonnet"], "")]
    assert cycle.run_cycle(cfg, env, NOW + cycle.EMPTY_WAIT) == "check_failed"
    entry = st.entry(env.store, "T057")
    assert entry["status"] == st.QUEUED and "still unknown on main main0001" in entry["last_failure"]
    assert entry["empty_since"] is None
    env.worker = lambda t, m, log: reviewed(t, m)
    assert cycle.run_cycle(cfg, env, NOW + cycle.EMPTY_WAIT + timedelta(minutes=1)) == st.MERGE_PENDING


def test_drill_a_push_with_no_head_gets_its_own_blocked_reason(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head=""))
    env.push_branch = lambda branch, head: bool(head)  # type: ignore[method-assign]  # reason: GitHubEnv refuses an empty head
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "push_failed"
    assert st.entry(env.store, "T001")["reason"].startswith("no head to push: git could not read the task branch or main")


def test_drill_an_empty_hand_in_from_any_other_task_is_a_failed_attempt(tmp_path: Path) -> None:
    """No commits is no work: the retry ladder runs (the task's model, then Opus with the log, D-2474), then
    BLOCKED holds only the dependents. Nothing is pushed and the task never waits for a PR."""
    graph = [make_task("T001"), make_task("T002", ["T001"]), make_task("T003")]
    env, cfg = FakeEnv(lambda t, m, log: empty(t, m) if t["id"] == "T001" else reviewed(t, m)), config(graph, tmp_path)
    for minute in range(3):
        assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=minute)) in (st.QUEUED, st.BLOCKED)
    assert [r[1] for r in env.runs] == [MODELS["sonnet"], MODELS["opus"], MODELS["opus"]]  # Opus from attempt 2 (D-2474)
    assert env.runs[1][2] == cycle.NO_CHANGES and st.entry(env.store, "T001")["reason"] == cycle.NO_CHANGES
    assert st.status(env.store, "T001") == st.BLOCKED and env.branch_pushes == []
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=3)) == st.MERGE_PENDING and env.runs[-1][0] == "T003"


def test_drill_a_stuck_empty_hand_in_from_a_build_task_goes_back_for_a_retry(tmp_path: Path) -> None:
    env, cfg = FakeEnv(), config([make_task("T001")], tmp_path)
    env.store = st.with_task(st.sync_graph(env.store, cfg.graph), "T001", status=st.MERGE_PENDING, reviewed_sha="old0001")
    assert cycle.run_cycle(cfg, env, NOW) == "merge_pending"  # a head main lacks: its PR is still to come
    env.main_commits = {"old0001"}
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == "no_changes"
    entry = st.entry(env.store, "T001")
    assert entry["status"] == st.QUEUED and entry["attempts"] == 1 and entry["last_failure"] == cycle.NO_CHANGES


def test_a_failing_proof_check_is_noted_and_never_records_a_proof(tmp_path: Path) -> None:
    env = FakeEnv()
    cfg, _ = proving(env, tmp_path, lambda t, m, log: reviewed(t, m))

    def broken(state: st.State, stage: str) -> tuple[dict[str, Any] | None, list[str]]:
        raise RuntimeError("git fetch failed")

    cfg = dataclasses.replace(cfg, stage_proof=broken)
    env.store = st.with_task(env.store, "T008", status=st.BLOCKED, reason="stage proof missing", merged_sha="main0001")
    cycle.run_cycle(cfg, env, NOW)
    assert st.entry(env.store, "T008")["proof_waits_for"] == ["the proof check failed: git fetch failed"]
    assert "stage_proofs" not in env.store and st.status(env.store, "T008") == st.BLOCKED


def test_an_empty_hand_in_is_never_blamed_for_a_red_main() -> None:
    state = st.with_task(st.new_state(), "T007", status=st.DONE, merged_sha="m7", merged_at="2026-11-01T10:00:00Z", files=["a"])
    state = st.with_task(state, "T008", status=st.DONE, merged_sha="m7", merged_at="2026-11-01T11:00:00Z", files=[], empty_handin=True)
    assert cycle.offending_merge(state) == ("T007", "m7", ["a"])


# ---- D-583: a retry builds on the pushed attempt; an honest non-fast-forward; --requeue


def test_drill_a_renamed_branch_is_recorded_before_the_worker_runs(tmp_path: Path) -> None:
    """The old pull request was closed (or main conflicted): prepare_branch made `<branch>-a2`. The task's
    `branch` is recorded under the lease before the worker starts, and the worker is told the branch is made."""
    seen: list[tuple[dict[str, Any], str | None]] = []
    env = FakeEnv(lambda t, m, log: seen.append((t, st.entry(env.store, "T001").get("branch"))) or cycle.WorkerResult("handed_off"))
    env.prep = {"branch": "claude/task/T001-x-a2", "branch_ready": True, "base": "main", "renamed_from": "claude/task/T001-x",
                "why": "its pull request was closed"}
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "handed_off"
    task, recorded = seen[0]
    assert recorded == "claude/task/T001-x-a2" and task["branch"] == "claude/task/T001-x-a2" and task["branch_prep"]["branch_ready"]
    assert env.prepared_for == [("T001", 1)] and st.status(env.store, "T001") == st.IN_PROGRESS


def test_drill_a_retry_is_prepared_with_its_attempt_number(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("handed_off"))
    env.store = st.with_task(st.sync_graph(env.store, [make_task("T001")]), "T001", attempts=1, last_failure="Ci: failure")
    env.prep = {"branch": "claude/task/T001-x", "branch_ready": True, "base": "origin/claude/task/T001-x"}
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "handed_off"
    assert env.prepared_for == [("T001", 2)] and "branch" not in st.entry(env.store, "T001")  # same name: nothing recorded


def test_drill_a_non_fast_forward_push_is_a_failed_attempt_not_a_credential_block(tmp_path: Path) -> None:
    """T167, October 30, 2026: attempt 2 rebuilt the branch from main and its push was rejected as a
    non-fast-forward; the runner blamed the credential and BLOCKED the task. Now it is a failed attempt
    whose reason says what happened, the lease is freed, and the next attempt starts from origin's branch."""
    env = FakeEnv(lambda t, m, log: dataclasses.replace(reviewed(t, m, head="good0001"), usage={"output_tokens": 7}))
    cfg = config([make_task("T001"), make_task("T002")], tmp_path)
    env.push_branch = lambda branch, head: False  # type: ignore[method-assign]  # reason: a rejected push
    env.rejection = "To https://github.com/o/r.git\n!\tgood0001:refs/heads/claude/task/T001-x\t[rejected] (non-fast-forward)"
    assert cycle.run_cycle(cfg, env, NOW) == "push_failed"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["last_failure"] == cycle.PUSH_NOT_FAST_FORWARD
    assert "credential" not in t1["last_failure"] and env.store["lease"] is None
    # The attempt is on record: its history entry (ending QUEUED, not MERGE_PENDING) and its token usage.
    assert len(t1["history"]) == 1 and t1["history"][0]["head_sha"] == "good0001" and t1["history"][0]["result"] == st.QUEUED
    assert env.store["usage"]["by_task"]["T001"]["output_tokens"] == 7
    env.rejection = "!\tgood0001:refs/heads/claude/task/T001-x\t[rejected] (fetch first)"
    env.store = st.with_task(env.store, "T001", attempts=2)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=1)) == "push_failed"
    assert st.status(env.store, "T001") == st.BLOCKED  # the last attempt failed: the normal ladder ends BLOCKED


def test_drill_a_credential_rejection_still_blocks_and_names_the_requeue_command(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    env.push_branch = lambda branch, head: False  # type: ignore[method-assign]  # reason: a rejected push
    env.rejection = "remote: Permission to o/r.git denied to fake-app."
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "push_failed"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.BLOCKED and "fix the push credential" in t1["reason"] and "Permission to o/r.git denied" in t1["reason"]
    assert "--requeue" in t1["reason"] and t1.get("attempts", 0) == 0
    assert t1["history"][-1]["result"] == st.BLOCKED


def test_drill_a_pull_request_closed_to_drop_auto_merge_is_recorded_under_the_lease(tmp_path: Path) -> None:
    """B1: prepare_branch closed the continued branch's open PR because auto-merge was on; its number goes
    on the task's `runner_closed_prs` before the worker runs, so the next attempt still continues the branch."""
    seen: list[list[int]] = []
    env = FakeEnv(lambda t, m, log: seen.append(st.entry(env.store, "T001").get("runner_closed_prs")) or cycle.WorkerResult("handed_off"))
    env.store = st.with_task(st.sync_graph(env.store, [make_task("T001")]), "T001", attempts=1, runner_closed_prs=[90])
    env.prep = {"branch": "claude/task/T001-x", "branch_ready": True, "base": "origin/claude/task/T001-x", "dropped_pr": 94}
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "handed_off"
    assert seen == [[90, 94]] and st.entry(env.store, "T001")["branch"] == "claude/task/T001-x"


def test_drill_a_merged_head_that_was_not_reviewed_is_never_done(tmp_path: Path) -> None:
    """B1 defence in depth: auto-merge took a head pushed after the review; the task is BLOCKED, not DONE."""
    env, cfg = FakeEnv(lambda t, m, log: reviewed(t, m, head="head0001")), config([make_task("T001")], tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    env.prs["T001"] = dict(green_pr(sha="late0002"), merged_sha="m1", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "not_done"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.BLOCKED and t1["reason"].startswith("merged head late0002 is not the reviewed head head0001")
    assert "merged_sha" not in t1 and env.head_checks == [("head0001", "late0002")]
    # N2 (D-584): a person must see it and it must have a way out: main is red with check "review", FIX-MAIN
    # reverts the merge, and once main is green again the task returns to the queue with its attempt counted.
    red = env.store["main_red"]
    assert red["check"] == "review" and red["task"] == "T001" and red["revert_sha"] == "m1"
    assert st.eligible(env.store, NOW) == [st.FIX_MAIN]
    env.worker = lambda t, m, log: reviewed(t, m, ["app/t001/x.py"], head="revert01")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == "fix_main"
    env.prs[st.FIX_MAIN] = green_pr(sha="revert01", tree="t-revert")
    env.head = "main0002"
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=20)) == "main_cleared"
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["last_failure"].startswith("reverted by FIX-MAIN (review red")
    env2 = FakeEnv(lambda t, m, log: reviewed(t, m, head="head0001"))
    assert cycle.run_cycle(cfg, env2, NOW) == st.MERGE_PENDING
    env2.prs["T001"] = dict(green_pr(sha="head0001"), merged_sha="m1", files=["app/t001/x.py"])
    assert cycle.run_cycle(cfg, env2, NOW + timedelta(minutes=5)) == "done" and st.status(env2.store, "T001") == st.DONE


PUSH_BLOCK = "branch push rejected (! [rejected]); fix the push credential or permission, then run --requeue"


def _blocked(attempts: int, reason: str = PUSH_BLOCK) -> st.State:
    state = st.sync_graph(st.new_state(), [make_task("T001"), make_task("T002")])
    return st.with_task(state, "T001", status=st.BLOCKED, attempts=attempts, reason=reason, last_failure="Ci: failure")


@pytest.mark.parametrize("reason", [PUSH_BLOCK, "no head to push: git could not read", "permission blocked: gh", st.PROOF_MISSING])
def test_requeue_lifts_a_block_outside_the_tasks_work_and_keeps_the_attempt_cap(reason: str) -> None:
    out = cycle.requeue(_blocked(1, reason), "T001", "the push credential is fixed", NOW, "manual-1")
    assert out is not None
    t1 = st.entry(out, "T001")
    assert t1["status"] == st.QUEUED and t1["reason"] is None and t1["attempts"] == 1  # attempts unchanged
    assert t1["last_failure"] == "Ci: failure\nre-queued: the push credential is fixed"  # the retry sees both (D-584)
    assert t1["requeues"] == [{"at": st.iso(NOW), "reason": "the push credential is fixed", "by": "manual-1", "was": reason, "attempts": 1}]
    assert st.eligible(out, NOW)[0] == "T001"


def test_requeue_refuses_what_it_must_not_move() -> None:
    assert cycle.requeue_refusal(_blocked(1), "T002", NOW) == "T002 is QUEUED, not BLOCKED"
    assert cycle.requeue_refusal(_blocked(1), "T999", NOW) == "no task T999 in the state"
    fix = st.with_task(_blocked(1), st.FIX_MAIN, status=st.BLOCKED, reason=PUSH_BLOCK)
    # FIX-MAIN is re-queued by hand only while main is red (D-1099); see the FIX-MAIN re-queue drills below.
    assert cycle.requeue_refusal(fix, st.FIX_MAIN, NOW).startswith("main is not red; FIX-MAIN is re-queued by hand only")
    assert cycle.requeue_refusal(_blocked(3), "T001", NOW).startswith("T001 has used all 3 attempts")
    assert cycle.requeue_refusal(_blocked(2, "Ci: failure; Twin: failure"), "T001", NOW).startswith("T001 is BLOCKED for its own work")
    lease = {"task": "T002", "session": "s9", "expires": st.iso(NOW + timedelta(hours=1))}
    held = st.with_lease(_blocked(1), st.LANE_ONE, lease)  # any live lease, not only the task's own
    assert cycle.requeue_refusal(held, "T001", NOW) == "a live lease is held (T002); try again once it ends"
    expired = st.with_lease(_blocked(1), st.LANE_ONE, dict(lease, expires=st.iso(NOW - timedelta(hours=1))))
    assert cycle.requeue_refusal(expired, "T001", NOW) == ""
    assert cycle.requeue(held, "T001", "x", NOW, "m") is None and cycle.requeue(_blocked(3), "T001", "x", NOW, "m") is None


# ---- D-677: one more attempt for a capped task after a logged plan fix

STARTED = st.iso(NOW - timedelta(hours=2))
ENDED = st.iso(NOW - timedelta(hours=1))
OWN_WORK = "smoke red only because a protected generated file is stale"


def _capped(attempts: int = 3, **extra: Any) -> st.State:
    """T001 BLOCKED for its own work with every attempt used; its last attempt ran from STARTED to ENDED."""
    state = _blocked(attempts, OWN_WORK)
    history = [{"attempt": n, "started_at": STARTED, "ended_at": ENDED, "result": "BLOCKED" if n == attempts else "QUEUED"}
               for n in range(1, attempts + 1)]
    return st.with_task(state, "T001", history=history, **extra)


def _evidence(**over: Any) -> dict[str, Any]:
    """What GitHubEnv.plan_evidence reports when the plan fix D-677 changed T001's entry, and listed D-677 in it,
    after its last attempt started."""
    found = {"since": STARTED, "base": "base0001" * 5, "head": "head0001" * 5, "plan_then": "a" * 64, "plan_now": "b" * 64,
             "decisions_then": [630, 646], "decisions_now": [630, 646, 677],
             "task_decisions_then": ["D-493"], "task_decisions_now": ["D-493", "D-677"]}
    return {**found, **over}


def test_plan_fix_requeue_gives_a_capped_task_exactly_one_more_attempt() -> None:
    out = cycle.requeue_plan_fix(_capped(), "T001", "T233 now owns the oracle", "D-677", _evidence(), NOW, "manual-1")
    assert out is not None
    t1 = st.entry(out, "T001")
    assert t1["status"] == st.QUEUED and t1["reason"] is None and t1["attempts"] == 3  # attempts unchanged
    assert t1["last_failure"] == "Ci: failure\nre-queued after plan fix D-677: T233 now owns the oracle"
    note = t1["requeues"][-1]
    assert note == {"at": st.iso(NOW), "reason": "T233 now owns the oracle", "by": "manual-1", "was": OWN_WORK, "attempts": 3,
                    "plan_fix": "D-677", "plan_since": STARTED, "plan_base": "base0001" * 5, "plan_head": "head0001" * 5,
                    "plan_then": "a" * 64, "plan_now": "b" * 64}
    assert st.eligible(out, NOW)[0] == "T001"
    assert cycle.attempt_model(make_task("T001"), t1["attempts"], MODELS) == MODELS["opus"]  # the last attempt stays on Opus
    again = cycle.record_failure(out, "T001", "still red")
    assert st.status(again, "T001") == st.BLOCKED and st.entry(again, "T001")["attempts"] == 4  # one attempt, no more
    used = st.with_task(again, "T001", history=[*t1.get("history", []), {"attempt": 4, "ended_at": st.iso(NOW)}])
    assert cycle.plan_fix_precheck(used, "T001", "D-677", NOW) == "T001 was already re-queued once for D-677; a plan fix gives exactly one more attempt"


def test_plan_fix_requeue_refuses_without_the_decision_or_a_changed_plan() -> None:
    capped = _capped()
    no_decision = _evidence(decisions_now=[630])
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", no_decision, NOW) == "D-677 is not in docs/decisions.md on main"
    old = cycle.plan_fix_refusal(capped, "T001", "D-630", _evidence(), NOW)
    assert old.startswith("D-630 was already on main when T001's last attempt started")
    unchanged = cycle.plan_fix_refusal(capped, "T001", "D-677", _evidence(plan_now="a" * 64), NOW)
    assert unchanged.startswith(f"T001's kit/tasks.json entry and prompt file are unchanged on main since its last attempt started at {STARTED}")
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", _evidence(plan_then=None), NOW).startswith("kit/tasks.json could not be read")
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", None, NOW).startswith("git could not read main")
    moved = cycle.plan_fix_refusal(capped, "T001", "D-677", _evidence(since=st.iso(NOW)), NOW)
    assert moved.startswith(f"main was read for {st.iso(NOW)}, but T001's last attempt started at {STARTED}")
    for evidence in (no_decision, _evidence(plan_now="a" * 64), None):
        assert cycle.requeue_plan_fix(capped, "T001", "x", "D-677", evidence, NOW, "m") is None
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", _evidence(), NOW) == ""


def test_plan_fix_requeue_needs_the_decision_newly_listed_in_the_tasks_own_decisions() -> None:
    """An unrelated decision (a prompt-wide regeneration changes every prompt) never frees a capped task."""
    capped = _capped()
    unlisted = _evidence(task_decisions_now=["D-493"])
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", unlisted, NOW) == (
        "D-677 is not in T001's decisions list in kit/tasks.json on main; the plan fix must list it there")
    listed_before = _evidence(task_decisions_then=["D-493", "D-677"])
    assert cycle.plan_fix_refusal(capped, "T001", "D-677", listed_before, NOW) == (
        "D-677 was already in T001's decisions list when its last attempt started (main base0001base)")
    for evidence in (unlisted, listed_before):
        assert cycle.requeue_plan_fix(capped, "T001", "x", "D-677", evidence, NOW, "m") is None


def test_plan_fix_requeue_counts_a_fix_merged_while_the_last_attempt_ran() -> None:
    """Measured from the last attempt's start: a fix merged between its start and its end still counts;
    an attempt with no recorded start falls back to its end."""
    assert cycle.plan_since(st.entry(_capped(), "T001")) == STARTED
    assert cycle.requeue_plan_fix(_capped(), "T001", "fixed mid-attempt", "D-677", _evidence(), NOW, "m") is not None
    assert cycle.plan_fix_refusal(_capped(), "T001", "D-677", _evidence(since=ENDED), NOW).startswith(
        f"main was read for {ENDED}, but T001's last attempt started at {STARTED}")
    no_start = st.with_task(_capped(), "T001", history=[{"attempt": 3, "ended_at": ENDED, "result": "BLOCKED"}])
    assert cycle.plan_since(st.entry(no_start, "T001")) == ENDED
    assert cycle.plan_fix_refusal(no_start, "T001", "D-677", _evidence(since=ENDED), NOW) == ""


def test_plan_fix_requeue_refuses_twice_a_live_lease_and_what_plain_requeue_refuses() -> None:
    used = _capped(requeues=[{"plan_fix": "D-677", "reason": "earlier"}])
    assert cycle.plan_fix_refusal(used, "T001", "D-677", _evidence(), NOW).startswith("T001 was already re-queued once for D-677")
    lease = {"task": "T002", "session": "s9", "expires": st.iso(NOW + timedelta(hours=1))}
    held = st.with_lease(_capped(), st.LANE_ONE, lease)
    assert cycle.plan_fix_refusal(held, "T001", "D-677", _evidence(), NOW) == "a live lease is held (T002); try again once it ends"
    assert cycle.requeue_plan_fix(held, "T001", "x", "D-677", _evidence(), NOW, "m") is None
    left = cycle.plan_fix_precheck(_blocked(2, OWN_WORK), "T001", "D-677", NOW)
    assert left == "T001 has attempts left (2 of 3 used); --plan-fix is only for a task that used them all"
    assert cycle.plan_fix_precheck(_capped(), "T002", "D-677", NOW) == "T002 is QUEUED, not BLOCKED"
    assert cycle.plan_fix_precheck(_capped(), "T999", "D-677", NOW) == "no task T999 in the state"
    assert cycle.plan_fix_precheck(_capped(), "T001", "677", NOW).startswith("--plan-fix needs a decision number like D-677")
    fix = st.with_task(_capped(), st.FIX_MAIN, status=st.BLOCKED, attempts=3)
    assert cycle.plan_fix_precheck(fix, st.FIX_MAIN, "D-677", NOW).startswith("FIX-MAIN takes no --plan-fix")
    no_record = _blocked(3, OWN_WORK)  # no history: no record of its last attempt
    assert cycle.plan_fix_precheck(no_record, "T001", "D-677", NOW) == "no record of when T001's last attempt started or ended"
    assert cycle.requeue_refusal(_capped(), "T001", NOW).endswith("then --plan-fix D-### gives one more (D-677)")


def test_drill_plan_fix_requeue_runs_one_opus_attempt_and_blocks_again(tmp_path: Path) -> None:
    graph = [make_task("T001"), make_task("T003")]
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult("tests_failed", log="oracle stale")), config(graph, tmp_path)
    for minute in range(3):
        cycle.run_cycle(cfg, env, NOW + timedelta(minutes=minute))
    assert st.status(env.store, "T001") == st.BLOCKED and st.entry(env.store, "T001")["attempts"] == 3
    since = cycle.plan_since(st.entry(env.store, "T001"))
    assert since and since == st.entry(env.store, "T001")["history"][-1]["started_at"]  # the start of the third attempt
    fixed = env.update_state(lambda s: cycle.requeue_plan_fix(s, "T001", "plan fixed", "D-677", _evidence(since=since), NOW, "manual-1"))
    assert fixed is not None and st.status(env.store, "T001") == st.QUEUED
    env.runs.clear()
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == st.BLOCKED
    assert env.runs == [("T001", MODELS["opus"], "oracle stale\nre-queued after plan fix D-677: plan fixed")]
    t1 = st.entry(env.store, "T001")
    assert t1["attempts"] == 4 and len(t1["history"]) == 4 and t1["history"][-1]["model"] == MODELS["opus"]
    later = cycle.plan_since(t1)
    assert cycle.plan_fix_refusal(env.store, "T001", "D-677", _evidence(since=later), NOW).startswith("T001 was already re-queued once")
    unchanged = _evidence(since=later, decisions_then=[630, 646, 677], decisions_now=[630, 646, 677, 680],
                          task_decisions_now=["D-493", "D-677", "D-680"], plan_then="b" * 64, plan_now="b" * 64)
    assert "unchanged on main" in cycle.plan_fix_refusal(env.store, "T001", "D-680", unchanged, NOW)


# ---- D-2859: a worker's own plan-gap report blocks the task for a plan fix, never a retry on the same prompt

GAP_REPORT = ("PLAN GAP: tests/fake_fixture.rs is owned by T002, not T001; the fixture needs two rows only T002 may add. "
              "No assertion change; no code changed.")


GOAL = "adding one needs a harness task, since the file is this task's test"  # a task goal's words (T327's), quoted


@pytest.mark.parametrize(("outcome", "log", "want"), [
    ("tests_failed", GAP_REPORT, cycle.PLAN_GAP),
    ("tests_failed", "  plan gap: tests/fake_baseline.json lists files of T002", cycle.PLAN_GAP),
    ("tests_failed", "A plan change must give tests/fake_baseline.json an owner before T001 can pass. 2 failed.", cycle.PLAN_GAP),
    ("tests_failed", "Smoke red on tests/fake_fixture.rs, owned by T002; T001 needs a harness task to add two rows.", cycle.PLAN_GAP),
    ("tests_failed", "Red on tests/fake_fixture.rs owned by T002; needs plan/harness fix", cycle.PLAN_GAP),
    ("tests_failed", "2 failed", "tests_failed"),
    ("tests_failed", "app/x.rs: not owned by T001", "tests_failed"),  # verify's path problem is D-1058's, not this
    ("tests_failed", "the planner changed nothing; see PLAN GAP: below", "tests_failed"),  # the marker opens the log
    # a denial, a doubt or a quoted task goal never matches (D-2859 review)
    ("tests_failed", "T001 does not need a plan change; 2 tests fail in app/t001/x.rs", "tests_failed"),
    ("tests_failed", "T001 does not need a harness task, it needs a fix in app/t001/x.rs", "tests_failed"),
    ("tests_failed", "The worker thought it needs a plan change but the fixture is its own; 2 failed", "tests_failed"),
    ("tests_failed", "No plan change must happen here; 2 failed", "tests_failed"),
    ("tests_failed", f"2 tests fail in app/t001/x.rs; the goal says {GOAL}", "tests_failed"),
    ("tests_failed", f'2 tests fail in app/t001/x.rs; "{GOAL}"', "tests_failed"),
    ("tests_failed", f"2 tests fail in app/t001/x.rs; {GOAL}", "tests_failed"),
    ("tests_failed", "2 tests fail in app/t001/x.rs. T001 needs a harness task.", "tests_failed"),  # first sentence only
    ("tests_failed", "2 tests fail\nA plan change must give it an owner", "tests_failed"),  # first line only
    ("submitted", GAP_REPORT, "submitted"),
    ("usage_limit", GAP_REPORT, "usage_limit"),
])
def test_session_outcome_reads_the_plan_gap_marker_and_only_narrow_phrases(outcome: str, log: str, want: str) -> None:
    assert cycle.session_outcome(outcome, log) == want


def test_drill_a_reported_plan_gap_blocks_at_once_and_is_never_reclaimed_on_the_same_prompt(tmp_path: Path) -> None:
    graph = [make_task("T001"), make_task("T003")]
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult(cycle.PLAN_GAP, log=GAP_REPORT)), config(graph, tmp_path)
    assert cycle.run_cycle(cfg, env, NOW) == st.BLOCKED
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.BLOCKED and t1["attempts"] == 1 and t1["last_failure"] == GAP_REPORT
    assert t1["reason"].startswith(f"{cycle.PLAN_GAP_REPORTED}: {GAP_REPORT}")
    assert t1["reason"].endswith('run `python3 -m runner --requeue T001 --plan-fix D-### --reason "..."` (D-2859)')
    assert t1["history"][-1]["result"] == st.BLOCKED
    env.worker = lambda t, m, log: good(t, m)
    for minute in (5, 10):
        cycle.run_cycle(cfg, env, NOW + timedelta(minutes=minute))
    assert [r[0] for r in env.runs] == ["T001", "T003"], "T001 is not claimed again on its unchanged prompt"
    assert st.status(env.store, "T001") == st.BLOCKED
    attention = ge._attention(env.store, NOW)  # STATUS.md "Needs attention" names it and the way back
    assert any(line.startswith(f"- BLOCKED T001: {cycle.PLAN_GAP_REPORTED}: PLAN GAP:") and "--plan-fix" in line for line in attention)
    item = (tmp_path / "T001-plan-gap.md").read_text(encoding="utf-8")  # and an outbox item, as an owned gap (D-1869)
    assert "id: T001-plan-gap\ntitle: T001: plan gap reported, blocked for a plan fix\nkind: blocked\n" in item
    assert GAP_REPORT in item and "--requeue T001 --plan-fix D-###" in item and "--requeue T001 --reason" in item


def test_a_reported_plan_gap_keeps_a_long_report_whole_for_the_retry_and_short_in_the_reason() -> None:
    long = "PLAN GAP: " + "z" * 2000
    out = cycle.record_plan_gap(st.with_task(st.new_state(), "T001", attempts=1, resync={"attempt": 2}), "T001", long)
    t1 = st.entry(out, "T001")
    assert t1["last_failure"] == long and t1["attempts"] == 2 and "resync" not in t1
    assert len(t1["reason"]) < len(long) and t1["reason"].count("z") == cycle.PLAN_GAP_KEPT - len("PLAN GAP: ")
    assert st.entry(cycle.record_plan_gap(st.new_state(), "T001", " "), "T001")["last_failure"] == cycle.PLAN_GAP


def test_an_ordinary_failure_is_unchanged_and_only_the_plan_gap_outcome_blocks(tmp_path: Path) -> None:
    """The runner acts on the outcome, never on a stored log's text: a tests_failed whose log opens with the
    marker (a resync's lost result carries the earlier last_failure, D-891) counts as an ordinary failure."""
    for log in ("2 failed", GAP_REPORT):
        env = FakeEnv(lambda t, m, log, lg=log: cycle.WorkerResult("tests_failed", log=lg))
        assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.QUEUED
        t1 = st.entry(env.store, "T001")
        assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["last_failure"] == log and "reason" not in t1


def test_a_fix_mains_plan_gap_report_counts_as_an_ordinary_failure(tmp_path: Path) -> None:
    state = st.with_task(st.new_state(), st.FIX_MAIN, status=st.IN_PROGRESS)
    res = cycle.WorkerResult(cycle.PLAN_GAP, log=GAP_REPORT)
    out = cycle._after_worker(state, {"id": st.FIX_MAIN}, res, config([], tmp_path), MODELS["opus"], NOW)
    fix = st.entry(out, st.FIX_MAIN)
    assert fix["status"] == st.QUEUED and fix["attempts"] == 1 and fix["last_failure"] == GAP_REPORT
    assert not list(tmp_path.glob("*plan-gap.md"))


def test_an_ordinary_failure_writes_no_plan_gap_outbox_item(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: cycle.WorkerResult("tests_failed", log="2 failed"))
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW)
    assert not list(tmp_path.glob("*plan-gap.md"))


def test_drill_a_reported_plan_gap_comes_back_through_a_plan_fix_with_its_attempts_left(tmp_path: Path) -> None:
    graph = [make_task("T001")]
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult(cycle.PLAN_GAP, log=GAP_REPORT)), config(graph, tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    blocked = env.store
    since = cycle.plan_since(st.entry(blocked, "T001"))
    assert since and cycle.plan_fix_precheck(blocked, "T001", "D-677", NOW) == ""
    assert "unchanged on main" in cycle.plan_fix_refusal(blocked, "T001", "D-677", _evidence(since=since, plan_now="a" * 64), NOW)
    assert cycle.plan_fix_refusal(blocked, "T001", "D-677", _evidence(since=since), NOW) == ""
    env.update_state(lambda s: cycle.requeue_plan_fix(s, "T001", "T001 now owns the fixture rows", "D-677", _evidence(since=since), NOW, "manual-1"))
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["reason"] is None
    assert t1["requeues"][-1]["plan_fix"] == "D-677" and t1["requeues"][-1]["was"].startswith(cycle.PLAN_GAP_REPORTED)
    env.worker = lambda t, m, log: cycle.WorkerResult("tests_failed", log="1 failed")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == st.QUEUED  # its own failure: one attempt left
    assert env.runs[-1] == ("T001", MODELS["opus"], f"{GAP_REPORT}\nre-queued after plan fix D-677: T001 now owns the fixture rows")
    assert st.entry(env.store, "T001")["attempts"] == 2
    assert cycle.plan_fix_precheck(env.store, "T001", "D-680", NOW) == "T001 is QUEUED, not BLOCKED"


def test_a_mistaken_plan_gap_block_is_lifted_by_a_plain_requeue_with_the_attempt_counted(tmp_path: Path) -> None:
    graph = [make_task("T001")]
    env, cfg = FakeEnv(lambda t, m, log: cycle.WorkerResult(cycle.PLAN_GAP, log=GAP_REPORT)), config(graph, tmp_path)
    cycle.run_cycle(cfg, env, NOW)
    assert cycle.requeue_refusal(env.store, "T001", NOW) == ""
    lease = {"task": "T002", "session": "s9", "expires": st.iso(NOW + timedelta(hours=1))}
    assert cycle.requeue_refusal(st.with_lease(env.store, st.LANE_ONE, lease), "T001", NOW).startswith("a live lease is held")
    reason = "the overseer checked: tests/fake_fixture.rs is T001's own; not a plan gap"
    assert env.update_state(lambda s: cycle.requeue(s, "T001", reason, NOW, "manual-1")) is not None
    t1 = st.entry(env.store, "T001")
    assert t1["status"] == st.QUEUED and t1["attempts"] == 1 and t1["reason"] is None  # the attempt stays counted
    assert t1["last_failure"] == f"{GAP_REPORT}\nre-queued: {reason}"
    assert t1["requeues"] == [{"at": st.iso(NOW), "reason": reason, "by": "manual-1",
                               "was": st.entry(env.store, "T001")["requeues"][0]["was"], "attempts": 1}]
    assert t1["requeues"][0]["was"].startswith(cycle.PLAN_GAP_REPORTED)
    env.worker = lambda t, m, log: good(t, m)
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == st.MERGE_PENDING
    assert env.runs[-1] == ("T001", MODELS["opus"], f"{GAP_REPORT}\nre-queued: {reason}")


def test_a_plan_gap_block_at_the_cap_is_lifted_by_one_plan_fix_as_before() -> None:
    capped = cycle.record_plan_gap(_capped(2), "T001", GAP_REPORT)
    assert st.entry(capped, "T001")["attempts"] == 3 and st.status(capped, "T001") == st.BLOCKED
    assert cycle.requeue_refusal(capped, "T001", NOW).startswith("T001 has used all 3 attempts")
    assert cycle.plan_fix_precheck(capped, "T001", "D-677", NOW) == ""


def test_after_hands_a_plan_gap_log_on_as_the_plan_gap_outcome(monkeypatch: pytest.MonkeyPatch) -> None:
    """`--after --outcome tests_failed --log "PLAN GAP: ..."` reaches the runner as `plan_gap`; the log is kept."""
    seen: list[tuple[str, str]] = []

    def collect(task: dict[str, Any], outcome: str, work: list[str], review: list[str], log: str) -> cycle.WorkerResult:
        seen.append((outcome, log))
        return cycle.WorkerResult(outcome, log=log)

    monkeypatch.setattr(entry, "read_handoff", dict)
    monkeypatch.setattr(cycle, "after_handoff", lambda cfg, env, res_for, hold, own_models: res_for({"id": "T001"}).outcome)
    env = type("Env", (), {"collect_result": staticmethod(collect), "log": []})()
    for given, log, want in (("tests_failed", GAP_REPORT, cycle.PLAN_GAP), ("tests_failed", "2 failed", "tests_failed"),
                             (cycle.PLAN_GAP, GAP_REPORT, cycle.PLAN_GAP), ("submitted", "", "submitted")):
        args = argparse.Namespace(transcript=[], worker_agent=[], reviewer_transcript=[], reviewer_agent=[], log=log,
                                  outcome=given, model_fallback="")
        assert entry.after(args, None, env) == want  # type: ignore[arg-type]  # reason: fakes for the config and env
    assert seen[0] == (cycle.PLAN_GAP, GAP_REPORT)


def test_after_keeps_a_plan_gap_when_a_held_pre_hand_in_gate_is_appended(monkeypatch: pytest.MonkeyPatch) -> None:
    """A session whose hand-in was held for a red gate (D-1300) and then reports a plan gap: the outcome is read
    from its own `--log` before the gate's output is appended, so it stays `plan_gap` and the log keeps both."""
    seen: list[tuple[str, str]] = []

    def collect(task: dict[str, Any], outcome: str, work: list[str], review: list[str], log: str) -> cycle.WorkerResult:
        seen.append((outcome, log))
        return cycle.WorkerResult(outcome, log=log)

    gate = f"{ge.PREHANDIN_RED} on abc: FAILED: check_pr_change; T001 needs a harness task"
    monkeypatch.setattr(entry, "read_handoff", lambda: {"prehandin_log": gate})
    monkeypatch.setattr(cycle, "after_handoff", lambda cfg, env, res_for, hold, own_models: res_for({"id": "T001"}).outcome)
    env = type("Env", (), {"collect_result": staticmethod(collect), "log": []})()
    for log, want in ((GAP_REPORT, cycle.PLAN_GAP), ("2 failed", "tests_failed")):
        args = argparse.Namespace(transcript=[], worker_agent=[], reviewer_transcript=[], reviewer_agent=[], log=log,
                                  outcome="tests_failed", model_fallback="")
        assert entry.after(args, None, env) == want  # type: ignore[arg-type]  # reason: fakes for the config and env
    assert seen[0] == (cycle.PLAN_GAP, f"{GAP_REPORT}; the last pre-hand-in gate before it: {gate}")
    assert seen[1][0] == "tests_failed", "a gate's own words never make a plan gap"


@pytest.mark.parametrize("path", ["kit/prompts/TEMPLATE.md", ".github/workflows/backup-runner.yml", "BUILD_BRIEF.md"])
def test_workers_and_sessions_are_told_to_report_a_plan_gap(path: str) -> None:
    text = (Path(__file__).resolve().parent.parent / path).read_text(encoding="utf-8")
    assert cycle.PLAN_GAP_MARKER in text




# ---- the hand-in merge: main merged in before the push when the reviewed head is behind (D-2798)


def test_drill_a_head_behind_main_is_pushed_once_with_the_merge_adopted_before_the_push(tmp_path: Path) -> None:
    """The review record names the merge before the push (the reviewed head is recorded as its `from`), so
    the one push, auto-merge, the PR-head check and a crash-adoption all see one reviewed head."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    env.hand_in = {"status": "built", "sha": "merge001", "main": "main0002"}
    cfg = config([make_task("T001")], tmp_path)
    states: list[st.State] = []
    real_push = env.push_branch
    env.push_branch = lambda b, h: states.append(copy.deepcopy(env.store)) or real_push(b, h)  # type: ignore[method-assign]  # reason: the state at push time
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    task = st.entry(env.store, "T001")
    assert env.hand_ins == [("claude/task/T001-x", "good0001")] and env.branch_pushes == [("claude/task/T001-x", "merge001")]
    assert st.entry(states[0], "T001")["reviewed_sha"] == "merge001"  # recorded before the push
    assert task["reviewed_sha"] == "merge001" and task["update_merges"][-1]["from"] == "good0001"
    assert {k: task["update_merges"][-1][k] for k in ("to", "main", "how")} == {"to": "merge001", "main": "main0002", "how": "hand-in"}
    assert env.auto_merges == [("claude/task/T001-x", "merge001")] and task["auto_merge"]["enabled"] is True
    env.prs["T001"] = dict(green_pr("good0001", merged=False), number=7)  # GitHub still shows the reviewed head
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "merge_pending" and env.head_checks == []
    env.prs["T001"] = green_pr("merge001")
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=20)) == "done"


@pytest.mark.parametrize("answer", [{"status": "current"}, {"status": "conflict", "paths": ["README.md"], "main": "main0002"},
                                    {"status": "error", "why": "the update merge failed its own tree check"}, {"status": "built"}])
def test_drill_a_hand_in_without_a_built_merge_pushes_the_reviewed_head_as_before(tmp_path: Path, answer: dict[str, Any]) -> None:
    """Not behind, a conflict (stage C's conflict path takes it, D-891), a refused merge or a malformed answer:
    exactly today's hand-in, with no update-merge record."""
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    env.hand_in = answer
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.MERGE_PENDING
    task = st.entry(env.store, "T001")
    assert env.branch_pushes == [("claude/task/T001-x", "good0001")] and env.auto_merges == [("claude/task/T001-x", "good0001")]
    assert task["reviewed_sha"] == "good0001" and "update_merges" not in task


def test_drill_a_rejected_push_of_the_hand_in_merge_fails_the_attempt_as_any_rejected_push(tmp_path: Path) -> None:
    env = FakeEnv(lambda t, m, log: reviewed(t, m, head="good0001"))
    env.hand_in = {"status": "built", "sha": "merge001", "main": "main0002"}
    env.push_branch = lambda b, h: env.branch_pushes.append((b, h)) and False  # type: ignore[method-assign]  # reason: origin refuses
    env.rejection = "! refs/heads/claude/task/T001-x [rejected] (non-fast-forward)"
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == "push_failed"
    assert env.branch_pushes == [("claude/task/T001-x", "merge001")] and env.auto_merges == []
    assert st.status(env.store, "T001") == st.QUEUED
    assert st.entry(env.store, "T001")["last_failure"] == cycle.PUSH_NOT_FAST_FORWARD


def test_drill_an_env_without_a_hand_in_merge_pushes_the_reviewed_head(tmp_path: Path) -> None:
    class Older(FakeEnv):
        hand_in_merge = None  # type: ignore[assignment]  # reason: an Env written before D-2798

    env = Older(lambda t, m, log: reviewed(t, m, head="good0001"))
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.MERGE_PENDING
    assert env.branch_pushes == [("claude/task/T001-x", "good0001")]


def test_drill_main_turning_red_while_the_task_is_in_flight_gives_an_unmerged_push(tmp_path: Path) -> None:
    """Stage C merges nothing into a task while `main` is red (D-620), so neither does the hand-in: the review
    record's write sees `main_red` on the fresh state and adopts no merge, and the reviewed head is pushed."""
    env = FakeEnv()
    env.hand_in = {"status": "built", "sha": "merge001", "main": "main0002"}

    def red_meanwhile(task: dict[str, Any], model: str, log: str) -> cycle.WorkerResult:
        env.store = dict(env.store, main_red={"check": "smoke", "sha": "main0002"})
        return reviewed(task, model, head="good0001")

    env.worker = red_meanwhile
    assert cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW) == st.MERGE_PENDING
    task = st.entry(env.store, "T001")
    assert env.branch_pushes == [("claude/task/T001-x", "good0001")] and env.auto_merges == [("claude/task/T001-x", "good0001")]
    assert task["reviewed_sha"] == "good0001" and "update_merges" not in task
    assert env.hand_ins == [("claude/task/T001-x", "good0001")]  # built from the state before, refused in the write


def test_drill_a_red_main_at_finish_builds_no_hand_in_merge(tmp_path: Path) -> None:
    env = FakeEnv()
    env.hand_in = {"status": "built", "sha": "merge001", "main": "main0002"}
    cfg = config([make_task("T001")], tmp_path)
    env.store = st.claim(st.sync_graph(env.store, cfg.graph), "T001", cfg.session, NOW)
    env.store = dict(env.store, main_red={"check": "smoke", "sha": "main0002"})
    task = cfg.graph[0]
    assert cycle.finish(cfg, env, env.read_state(), task, reviewed(task, MODELS["sonnet"], head="good0001"), MODELS["sonnet"], NOW) == st.MERGE_PENDING
    assert env.hand_ins == [] and env.branch_pushes == [("claude/task/T001-x", "good0001")]
    assert "update_merges" not in st.entry(env.store, "T001")
