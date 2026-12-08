"""The WIP policy (T727, D-4720): when a failed attempt's head is kept on a `claude/wip/<id>-a<n>` ref, when a
claim continues it, and the sweep that deletes every ref no task records. The mechanics (scans, pushes, the
listing) are T726's and replaced here by WipEnv. Fake data only."""

from __future__ import annotations

import copy
from datetime import timedelta
from pathlib import Path
from typing import Any

import check_state as cs
import pytest

from runner import cycle, state as st, wip
from tests.test_failure_drills import NOW, FakeEnv, config, green_pr, make_task
from tests import test_runner_wip_env as wip_env

git_world = wip_env.world  # the real-git clone with main's scanners (T726's fixture)

HEAD = "a" * 40
OTHER = "b" * 40
REF = "claude/wip/T001-a1"
REVIEWER = "claude-opus-5-5"


def result(outcome: str = "review_failed", log: str = "REVIEW-VERDICT: FINDINGS app/t001/x.py:3 off by one", **extra: Any) -> cycle.WorkerResult:
    fields: dict[str, Any] = {"head_sha": HEAD, "commits_ahead": 2, "branch": "claude/task/T001-x", "reviewer_evidence": [REVIEWER],
                              "changed_paths": ["app/t001/x.py"], "model_evidence": ["claude-sonnet-5-5"] * 2}
    return cycle.WorkerResult(outcome, log=log, **{**fields, **extra})


class WipEnv(FakeEnv):
    """FakeEnv with T726's WIP methods: a scripted check, push, listing and delete."""

    def __init__(self, res: cycle.WorkerResult | None = None) -> None:
        super().__init__(lambda t, m, log: copy.deepcopy(res or result()))
        self.prep = {"branch": "claude/task/T001-x", "branch_ready": True, "base": "main", "base_sha": "main0001", "remote_sha": ""}
        self.flag, self.refusal, self.push_ok, self.delete_ok = True, "", True, True
        self.wip_pushes: list[tuple[str, str, Any]] = []
        self.refs: dict[str, str] = {}
        self.deleted: list[str] = []
        self.offered: list[Any] = []
        self.continue_ok = True
        self.after_listing: Any = None

    def wip_continue(self) -> bool:
        return self.flag

    def wip_check(self, head: str) -> str:
        if isinstance(self.refusal, Exception):
            raise self.refusal
        return self.refusal

    def push_wip(self, ref: str, sha: str) -> bool:
        self.wip_pushes.append((ref, sha, copy.deepcopy(st.entry(self.store, "T001").get("wip"))))
        if self.push_ok:
            self.refs[ref] = sha
        return self.push_ok

    def prepare_branch(self, task: dict[str, Any], attempt: int, session: str) -> dict[str, Any]:
        self.offered.append(task.get("wip_continue"))
        prep = super().prepare_branch(task, attempt, session)
        if task.get("wip_continue"):
            done = {"base": "wip", "continued_from": task["wip_continue"]["ref"]} if self.continue_ok else {"wip_dropped": "the WIP ref is missing"}
            prep.update(done)
        return prep

    def wip_refs(self) -> dict[str, str] | None:
        listed = dict(self.refs)
        if self.after_listing:
            self.after_listing(self)
        return listed

    def delete_wip_ref(self, name: str) -> bool:
        self.deleted.append(name)
        if self.delete_ok:
            self.refs.pop(name, None)
        return self.delete_ok


def run(env: FakeEnv, tmp_path: Path, minutes: int = 0) -> dict[str, Any]:
    cycle.run_cycle(config([make_task("T001")], tmp_path), env, NOW + timedelta(minutes=minutes))
    return st.entry(env.store, "T001")


def descent(monkeypatch: pytest.MonkeyPatch, why: str) -> list[tuple[Path, str, str]]:
    """wip.descends played by a fake answering `why` ('' = the head descends); the (root, base, head) asked."""
    asked: list[tuple[Path, str, str]] = []
    monkeypatch.setattr(cycle.wip, "descends", lambda root, base, head: asked.append((root, base, head)) or why)
    return asked


class RootedEnv(WipEnv):
    """A WipEnv with a clone root, as GitHubEnv has (`_wip_descent` reads `env.root`, D-6020)."""

    def __init__(self, res: cycle.WorkerResult | None = None, root: Path = Path("/fake/clone")) -> None:
        super().__init__(res)
        self.root = root
        self.asked: list[tuple[Path, str, str]] = []


def on_origin(monkeypatch: pytest.MonkeyPatch, why: str = "", res: cycle.WorkerResult | None = None) -> RootedEnv:
    """A RootedEnv whose claim finds the task branch on origin at OTHER, with wip.descends answering `why`."""
    env = RootedEnv(res)
    env.prep["remote_sha"], env.asked = OTHER, descent(monkeypatch, why)
    return env


def test_a_review_failure_records_the_wip_before_pushing_it(tmp_path: Path) -> None:
    env = WipEnv()
    entry = run(env, tmp_path)
    rec = {"ref": REF, "sha": HEAD, "attempt": 1, "kind": "review", "at": st.iso(NOW)}
    assert env.wip_pushes == [(REF, HEAD, rec)]  # the store already held the record when push_wip ran
    assert entry["wip"] == rec and "wip_claim" not in entry and "wip_skipped" not in entry["history"][-1]
    assert env.branch_pushes == [] and env.auto_merges == []  # never a task branch, a pull request or auto-merge


@pytest.mark.parametrize("outcome", ["review_failed", "tests_failed"])
def test_review_failed_counts_exactly_as_tests_failed(tmp_path: Path, outcome: str) -> None:
    env = FakeEnv(lambda t, m, log: result(outcome))  # an Env without the WIP methods: nothing new
    entry = run(env, tmp_path)
    assert (entry["status"], entry["attempts"], entry["last_failure"]) == (st.QUEUED, 1, result().log)
    assert not {"wip", "wip_claim", "wip_used"} & set(entry)
    env.store = st.with_task(env.store, "T001", attempts=cycle.MAX_ATTEMPTS - 1)
    assert run(env, tmp_path, 10)["status"] == st.BLOCKED


@pytest.mark.parametrize("refusal", ["blocked path: runner/cycle.py", "gitleaks: 1 finding in app/t001/x.py",
                                     "scanner error: gitleaks exited 2", RuntimeError("scanner crashed")])
def test_a_refusal_or_a_scanner_error_pushes_nothing_and_says_why(tmp_path: Path, refusal: Any) -> None:
    env = WipEnv()
    env.refusal = refusal
    entry = run(env, tmp_path)
    assert env.wip_pushes == [] and "wip" not in entry and entry["status"] == st.QUEUED
    assert str(refusal) in entry["history"][-1]["wip_skipped"]


def test_a_failed_push_drops_the_record_and_says_so(tmp_path: Path) -> None:
    env = WipEnv()
    env.push_ok = False
    entry = run(env, tmp_path)
    assert len(env.wip_pushes) == 1 and "wip" not in entry and entry["history"][-1]["wip_skipped"] == "the WIP push failed"


@pytest.mark.parametrize("log", ["the worker weakened test_x", "an assertion removed in tests/a.py", "Test removed: test_b",
                                 "edits a PROTECTED PATH", "tampered with runner/"])
def test_a_log_naming_test_weakening_or_tampering_pushes_nothing(tmp_path: Path, log: str) -> None:
    env = WipEnv(result(log=log))
    entry = run(env, tmp_path)
    assert env.wip_pushes == [] and "wip" not in entry and entry["history"][-1]["wip_skipped"]


@pytest.mark.parametrize("log", ["tampered with runner/", "Tampering with a protected path", "the worker weakened test_x",
                                 "it tampers with stand_ins/", "(tamper)", "TAMPER: kit/layers.json"])
def test_tamper_as_a_whole_word_still_pushes_nothing(tmp_path: Path, log: str) -> None:
    env = WipEnv(result(log=log))  # D-6869: every form of the word still refuses
    entry = run(env, tmp_path)
    assert env.wip_pushes == [] and "wip" not in entry and entry["history"][-1]["wip_skipped"]


@pytest.mark.parametrize("log", [
    "FAILED tests/integration/tests/browser_tamper.rs on branch claude/task/T633-browser-tamper-links",
    "tests/integration/tests/browser_tamper.rs", "claude/task/T633-browser-tamper-links", "tamper_links", "tamperproof",
    "anti-tampering", "tampered-row", "tamper9", "untampered", "2tamper",
])
def test_tamper_inside_a_name_keeps_the_wip(tmp_path: Path, log: str) -> None:
    env = WipEnv(result(log=f"REVIEW-VERDICT: FINDINGS {log}"))  # D-6869: a file or branch name is not tampering
    entry = run(env, tmp_path)
    assert [p[0] for p in env.wip_pushes] == [REF] and entry["wip"]["sha"] == HEAD
    assert "wip_skipped" not in entry["history"][-1]


@pytest.mark.parametrize("res", [
    result("tests_failed", "prehandin red: smoke failed"),  # a smoke-red or prehandin-red gate
    result("submitted", changed_paths=["runner/cycle.py"]),  # a path-check failure
    result("usage_limit"), result("api_error", "Overloaded"),
    result(reviewer_evidence=[]),  # review_failed without a reviewer's evidence
    result(commits_ahead=0),
])
def test_every_other_ending_pushes_nothing(tmp_path: Path, res: cycle.WorkerResult) -> None:
    env = WipEnv(res)
    entry = run(env, tmp_path)
    assert env.wip_pushes == [] and "wip" not in entry and "wip_claim" not in entry
    assert "wip_skipped" not in (entry.get("history") or [{}])[-1]


def test_a_task_branch_on_origin_or_the_flag_off_pushes_nothing(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = on_origin(monkeypatch, "the head does not descend from bbbbbbbbbbbb")
    entry = run(env, tmp_path)
    assert "wip" not in entry and env.wip_pushes == []
    assert entry["history"][-1]["wip_skipped"] == "the head does not descend from bbbbbbbbbbbb (origin's task branch tip at the claim)"
    off = WipEnv()
    off.flag = False
    assert "wip" not in run(off, tmp_path) and off.wip_pushes == []


def test_the_flag_turned_off_never_continues_a_kept_wip(tmp_path: Path) -> None:
    env = WipEnv()
    assert run(env, tmp_path)["wip"]["ref"] == REF  # kept while the flag was on
    env.flag = False  # the overseer's kill switch in kit/runner.json (D-4720)
    entry = run(env, tmp_path, 10)
    assert env.offered == [None, None] and len(env.wip_pushes) == 1
    assert "continued_from" not in entry["history"][-1] and "wip" not in entry


def test_a_continued_attempt_keeps_its_own_head_and_that_one_is_offered(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env, bases = RootedEnv(root=tmp_path), descent(monkeypatch, "")
    run(env, tmp_path)
    env.worker = lambda t, m, log: result(head_sha=OTHER)  # the retry continues the kept head, commits and fails again
    entry = run(env, tmp_path, 10)
    assert env.offered == [None, {"ref": REF, "sha": HEAD}] and bases == [(tmp_path, HEAD, OTHER)]
    assert entry["wip_used"] is True and entry["history"][-1]["continued_from"] == REF
    assert {k: entry["wip"][k] for k in ("ref", "sha", "attempt", "kind")} == {"ref": "claude/wip/T001-a2", "sha": OTHER, "attempt": 2, "kind": "review"}
    run(env, tmp_path, 20)
    assert env.offered[-1] == {"ref": "claude/wip/T001-a2", "sha": OTHER}  # the newest record, not a1's


def test_a_missing_ref_or_sha_mismatch_starts_fresh_and_drops_the_wip(tmp_path: Path) -> None:
    env = WipEnv()
    run(env, tmp_path)
    env.continue_ok = False
    entry = run(env, tmp_path, 10)
    assert entry["history"][-1]["wip_dropped"] == "the WIP ref is missing" and entry["wip_used"] is True
    assert entry["wip"]["ref"] == "claude/wip/T001-a2"  # D-6020: the attempt after a dropped continuation keeps its own head


def plan_gap_kept(tmp_path: Path) -> WipEnv:
    env = WipEnv(result("plan_gap", "PLAN GAP: outside ownership: app/other/x.rs, `docs/y.md`", reviewer_evidence=[]))
    entry = run(env, tmp_path)
    assert entry["status"] == st.BLOCKED and entry["plan_gap"]["paths"] == ["app/other/x.rs", "docs/y.md"]
    assert entry["wip"]["kind"] == "plan_gap" and env.wip_pushes
    return env


def test_a_plan_gap_wip_continues_only_after_a_plan_fix_requeue(tmp_path: Path) -> None:
    env = plan_gap_kept(tmp_path)
    later = st.iso(NOW + timedelta(minutes=5))
    env.store = st.with_task(env.store, "T001", status=st.QUEUED, requeues=[{"at": later, "plan_fix": "D-123"}])
    run(env, tmp_path, 10)
    assert env.offered[-1] == {"ref": "claude/wip/T001-a1", "sha": HEAD}


def test_a_plan_gap_wip_is_not_continued_after_a_plain_requeue(tmp_path: Path) -> None:
    env = plan_gap_kept(tmp_path)
    requeued = cycle.requeue(env.store, "T001", "mistaken", NOW + timedelta(minutes=5), "test")
    assert requeued is not None and "plan_gap" not in st.entry(requeued, "T001")  # the reported record goes
    env.store, env.worker = requeued, lambda t, m, log: result("tests_failed", "fails again")
    entry = run(env, tmp_path, 10)
    assert env.offered[-1] is None and "wip" not in entry  # a fresh start drops the record
    early = {"wip": {"ref": REF, "sha": HEAD, "kind": "plan_gap", "at": st.iso(NOW)}, "requeues": [{"at": st.iso(NOW), "plan_fix": "D-1"}]}
    assert cycle._wip_offer(env, early) is None  # a plan fix not later than the record


def test_no_pull_request_auto_merge_or_adoption_from_a_wip_ref(tmp_path: Path) -> None:
    env = WipEnv()
    run(env, tmp_path)
    env.prs["T001"] = green_pr(HEAD, merged=False)  # even a pull request on the WIP head
    dead = {"task": "T001", "session": "dead", "expires": st.iso(NOW)}
    env.store = st.with_lease(st.with_task(env.store, "T001", status=st.IN_PROGRESS), st.LANE_ONE, dead)
    env.worker = lambda t, m, log: result("tests_failed", "fails again")
    entry = run(env, tmp_path, 30)
    assert entry["status"] != st.MERGE_PENDING and env.auto_merges == [] and env.branch_pushes == []


def recorded(tid: str, sha: str, status: str = st.QUEUED) -> dict[str, Any]:
    return {"id": tid, "deps": [], "status": status, "attempts": 1, "wip": {"ref": f"claude/wip/{tid}-a1", "sha": sha}}


@pytest.mark.parametrize("flag", [True, False])
def test_the_sweep_deletes_every_unrecorded_ref_and_keeps_a_recorded_one(flag: bool) -> None:
    env = WipEnv()
    env.flag = flag
    env.store = cycle.drop_closed_wips(dict(st.new_state(), tasks=[
        recorded("T001", HEAD, st.DONE), recorded("T002", HEAD, st.SKIPPED), recorded("T003", HEAD), recorded("T004", OTHER)]))
    env.refs = {f"claude/wip/T00{n}-a1": HEAD for n in range(1, 5)} | {"claude/wip/T009-a3": HEAD}

    def lane_records(e: WipEnv) -> None:  # another lane records then pushes between the listing and the read
        e.store = dict(e.store, tasks=[*e.store["tasks"], recorded("T005", OTHER)])
        e.refs["claude/wip/T005-a1"] = OTHER

    env.after_listing = lane_records
    assert cycle.wip_sweep(env) == ["claude/wip/T001-a1", "claude/wip/T002-a1", "claude/wip/T004-a1", "claude/wip/T009-a3"]
    assert set(env.refs) == {"claude/wip/T003-a1", "claude/wip/T005-a1"}


def test_the_sweep_keeps_a_ref_recorded_between_the_listing_and_the_read() -> None:
    env = WipEnv()
    env.store = dict(st.new_state(), tasks=[{"id": "T006", "deps": [], "status": st.IN_PROGRESS}])
    env.refs = {"claude/wip/T006-a1": HEAD}  # pushed before the listing, so recorded before it too (D-515's order)
    env.after_listing = lambda e: setattr(e, "store", dict(e.store, tasks=[recorded("T006", HEAD, st.IN_PROGRESS)]))
    assert cycle.wip_sweep(env) == [] and env.refs == {"claude/wip/T006-a1": HEAD}


def test_a_failed_delete_is_retried_and_a_plain_env_sweeps_nothing() -> None:
    env = WipEnv()
    env.refs, env.delete_ok = {"claude/wip/T009-a1": HEAD}, False
    assert cycle.wip_sweep(env) == [] and cycle.wip_sweep(env) == [] and env.deleted == ["claude/wip/T009-a1"] * 2
    assert cycle.wip_sweep(FakeEnv()) == []  # type: ignore[arg-type]


def test_the_cycle_sweeps_and_drops_a_done_tasks_wip(tmp_path: Path) -> None:
    env = WipEnv()
    run(env, tmp_path)
    env.store = st.with_task(env.store, "T001", status=st.DONE)
    run(env, tmp_path, 10)
    assert "wip" not in st.entry(env.store, "T001") and env.deleted == [REF] and env.refs == {}


def test_check_state_reads_states_with_and_without_the_wip_keys(tmp_path: Path) -> None:
    env = WipEnv()
    plain = copy.deepcopy(env.store)
    run(env, tmp_path)
    kept = env.store
    env.store = st.with_task(env.store, "T001", plan_gap={"at": st.iso(NOW), "problems": ["x"], "paths": ["a/b.rs"]})
    run(env, tmp_path, 10)
    for state in (plain, kept, env.store):
        assert cs.check(state, lanes=1, now=NOW) == []
    assert "wip" in st.entry(kept, "T001") and "continued_from" in st.entry(env.store, "T001")["history"][-1]


def test_a_wip_save_whose_commit_carries_the_co_authored_by_trailer_passes_the_scan(git_world: dict[str, Any]) -> None:
    """D-5934: every worker commit ends with Anthropic's no-reply trailer; main's PII scan must not refuse it."""
    message = "Fake change\n\nCo-Authored-By: Claude Opus 5.5 <noreply" + "@anthropic.com>"
    head = wip_env.commit(git_world["root"], {"app/demo/notes.txt": "start\nok\n"}, message)
    assert git_world["env"].wip_check(head) == ""


GAP = "PLAN GAP: outside ownership: app/other/x.rs"
CLONE = Path("/fake/clone")


def test_a_plan_gap_on_a_branch_origin_had_keeps_the_head_and_the_outbox_names_it(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = on_origin(monkeypatch, res=result("plan_gap", GAP, reviewer_evidence=[]))
    entry = run(env, tmp_path)
    assert entry["status"] == st.BLOCKED and entry["wip"] == {"ref": REF, "sha": HEAD, "attempt": 1, "kind": "plan_gap", "at": st.iso(NOW)}
    assert env.asked == [(CLONE, OTHER, HEAD)] and [p[:2] for p in env.wip_pushes] == [(REF, HEAD)]
    assert f"kept on `{REF}` at `{HEAD}`" in (tmp_path / "T001-plan-gap.md").read_text(encoding="utf-8")


def test_a_plan_gap_head_not_kept_leaves_no_ref_in_the_outbox_item(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = on_origin(monkeypatch, "the head does not descend from bbbbbbbbbbbb", result("plan_gap", GAP, reviewer_evidence=[]))
    entry = run(env, tmp_path)
    assert "wip" not in entry and env.wip_pushes == [] and "does not descend" in entry["history"][-1]["wip_skipped"]
    item = (tmp_path / "T001-plan-gap.md").read_text(encoding="utf-8")
    assert GAP in item and "claude/wip/" not in item


def test_an_earlier_attempts_wip_is_never_named_by_a_later_plan_gap(tmp_path: Path) -> None:
    env = plan_gap_kept(tmp_path)
    later = st.iso(NOW + timedelta(minutes=5))
    env.store = st.with_task(env.store, "T001", status=st.QUEUED, requeues=[{"at": later, "plan_fix": "D-123"}])
    env.prep, env.flag = {}, False  # no branch prepared: no claim, so attempt 1's record stays and attempt 2 keeps nothing
    entry = run(env, tmp_path, 10)
    assert entry["wip"]["attempt"] == 1 and len(env.wip_pushes) == 1
    assert "claude/wip/" not in (tmp_path / "T001-plan-gap.md").read_text(encoding="utf-8")


@pytest.mark.parametrize("log", [cycle.SAFETY_HAND_IN, f"{cycle.SAFETY_HAND_IN}; the last pre-hand-in gate before it: smoke red"])
def test_a_safety_hand_in_keeps_the_head_as_stopped(tmp_path: Path, log: str) -> None:
    env = WipEnv(result("tests_failed", log, reviewer_evidence=[]))
    entry = run(env, tmp_path)
    assert entry["status"] == st.QUEUED and entry["wip"]["kind"] == "stopped" and [p[:2] for p in env.wip_pushes] == [(REF, HEAD)]
    run(env, tmp_path, 10)
    assert env.offered[-1] == {"ref": REF, "sha": HEAD}  # a stopped WIP is continued without a plan fix


@pytest.mark.parametrize("log", ["2 failed", f"{cycle.SAFETY_HAND_IN}.", f"{cycle.SAFETY_HAND_IN};x", f"red; {cycle.SAFETY_HAND_IN}", ""])
def test_a_workers_own_tests_failed_keeps_nothing(tmp_path: Path, log: str) -> None:
    env = WipEnv(result("tests_failed", log))
    entry = run(env, tmp_path)
    assert env.wip_pushes == [] and "wip" not in entry and "wip_skipped" not in entry["history"][-1]


def test_a_permission_block_keeps_nothing(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    blocked = result("permission_blocked", "Bash denied", reviewer_evidence=[])
    for env in (WipEnv(blocked), on_origin(monkeypatch, res=blocked)):
        entry = run(env, tmp_path)
        assert (entry["status"], entry["attempts"]) == (st.BLOCKED, 0)
        assert env.wip_pushes == [] and "wip" not in entry and "wip_skipped" not in entry["history"][-1]


def test_the_last_attempts_failure_is_kept_as_blocked_and_offered_only_after_a_plan_fix(tmp_path: Path) -> None:
    env = WipEnv(result("tests_failed", "2 failed"))
    run(env, tmp_path)
    env.store = st.with_task(env.store, "T001", attempts=cycle.MAX_ATTEMPTS - 1)
    entry = run(env, tmp_path, 10)
    ref = f"claude/wip/T001-a{cycle.MAX_ATTEMPTS}"
    assert entry["status"] == st.BLOCKED and entry["wip"]["kind"] == "blocked" and entry["wip"]["ref"] == ref
    assert cycle._wip_offer(env, entry) is None
    fixed = dict(entry, requeues=[{"at": st.iso(NOW + timedelta(minutes=15)), "plan_fix": "D-123"}])
    assert cycle._wip_offer(env, fixed) == {"ref": ref, "sha": HEAD}


def test_a_refused_scan_keeps_nothing_over_an_origin_branch(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = on_origin(monkeypatch, res=result("plan_gap", GAP, reviewer_evidence=[]))
    env.refusal = "gitleaks: 1 finding in app/t001/x.py"
    entry = run(env, tmp_path)
    assert env.asked and env.wip_pushes == [] and "wip" not in entry
    assert entry["history"][-1]["wip_skipped"] == env.refusal


def test_a_head_whose_ancestry_cannot_be_checked_is_skipped(tmp_path: Path) -> None:
    env = WipEnv()  # no clone root
    env.prep["remote_sha"] = OTHER
    entry = run(env, tmp_path)
    assert "wip" not in entry and env.wip_pushes == []
    assert entry["history"][-1]["wip_skipped"] == "the head's descent from origin's task branch tip at the claim could not be checked"
    no_sha = cycle._wip_descent(RootedEnv(), {"attempt": 2, "remote_sha": "", "continued_from": REF}, HEAD)
    assert no_sha == "the head's descent from the continued WIP's sha could not be checked"


def test_descends_reads_the_real_ancestry(git_world: dict[str, Any], tmp_path: Path) -> None:
    root, main = git_world["root"], git_world["main"]
    head = wip_env.commit(root, {"app/demo/notes.txt": "start\nmore\n"})
    assert wip.descends(root, main, head) == ""
    assert wip.descends(root, head, main) == f"the head does not descend from {head[:12]}"
    assert wip.descends(root, head, head) == f"the head is not ahead of {head[:12]}"
    assert wip.descends(root, "--all", head) == wip.descends(root, main, "HEAD") == "the head or its ancestry base is not a full commit sha"
    assert wip.descends(root, main, "c" * 40).startswith("git merge-base failed (exit 128)")
    assert wip.descends(tmp_path / "missing", main, head).startswith("the ancestry check failed: ")

    def bound(args: list[str], cwd: Path, seconds: float) -> tuple[int, str, str]:
        raise wip.Refused("the WIP scan passed its bound")

    assert wip.descends(root, main, head, bound) == "the ancestry check failed: the WIP scan passed its bound"


@pytest.mark.parametrize("kind", cycle.WIP_KINDS)
def test_check_state_reads_a_wip_record_of_each_kind(tmp_path: Path, kind: str) -> None:
    env = WipEnv()
    run(env, tmp_path)
    rec = st.entry(env.store, "T001")["wip"]
    assert cs.check(st.with_task(env.store, "T001", wip=dict(rec, kind=kind)), lanes=1, now=NOW) == []
    assert cs.check(st.with_task(env.store, "T001", wip=dict(rec, kind="kept")), lanes=1, now=NOW) != []
