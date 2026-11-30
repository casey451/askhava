"""The over-budget and suites-failed outcomes (T889, D-6028, D-6089, D-6101): an `over_budget` stop BLOCKS the task at
once for a `--plan-fix` requeue, with an outbox item per attempt and its head kept as kind `blocked`; a second stop
names a split; `suites_failed` counts as `tests_failed` with its head kept as kind `review`. Fake data only."""

from __future__ import annotations

import copy
import json
import subprocess
import sys
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any

import check_state as cs
import pytest

from runner import cycle, state as st
from tests.test_failure_drills import MODELS, NOW, config, make_task
from tests.test_runner_wip import HEAD, REF, WipEnv, result

LOG = "REVIEW-VERDICT: FINDINGS app/t001/x.py:3 off by one; stopped at the 8M-token soft cap"
NOTE = "tests; done: parser; next: errors; tests: 3 pass 1 fail; turns: 70"
ROOT = Path(__file__).resolve().parents[1]


def over(**extra: Any) -> cycle.WorkerResult:
    return result(cycle.OVER_BUDGET, LOG, reviewer_evidence=[], **extra)


def setup(tmp_path: Path) -> tuple[WipEnv, cycle.Config, list[datetime]]:
    clock = [NOW]
    return WipEnv(), config([make_task("T001")], tmp_path, clock=lambda: clock[0]), clock


def attempt(env: WipEnv, cfg: cycle.Config, clock: list[datetime], res: cycle.WorkerResult, minutes: int,
            notes: tuple[str, ...] = ()) -> dict[str, Any]:
    """One attempt the real way: a claim handed off to the session, its `--renew --note` notes, then `--after`."""
    clock[0] = NOW + timedelta(minutes=minutes)
    env.worker = lambda t, m, log: cycle.WorkerResult("handed_off")
    assert cycle.run_cycle(cfg, env, clock[0]) == "handed_off"
    for note in notes:
        env.store = st.with_progress(env.store, "T001", note, clock[0])
    cycle.after_handoff(cfg, env, lambda task: copy.deepcopy(res))
    return st.entry(env.store, "T001")


def evidence(entry: dict[str, Any], **over_: Any) -> dict[str, Any]:
    """Fake main evidence of a plan fix D-123 that changed T001's plan and listed D-123 after its last attempt began."""
    found = {"since": cycle.plan_since(entry), "base": "a" * 40, "head": "b" * 40, "decisions_now": [123], "decisions_then": [],
             "task_decisions_now": ["D-123"], "task_decisions_then": [], "plan_then": "old", "plan_now": "new"}
    return {**found, **over_}


def plan_fix(env: WipEnv, clock: list[datetime], minutes: int) -> dict[str, Any]:
    clock[0] = NOW + timedelta(minutes=minutes)
    found = evidence(st.entry(env.store, "T001"))
    assert env.update_state(lambda s: cycle.requeue_plan_fix(s, "T001", "split the parser", "D-123", found, clock[0], "manual-1"))
    return st.entry(env.store, "T001")


def item(tmp_path: Path, n: int) -> str:
    return (tmp_path / f"T001-over-budget-a{n}.md").read_text(encoding="utf-8")


def test_over_budget_blocks_with_its_reason_outbox_item_and_kept_head(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    entry = attempt(env, cfg, clock, over(), 0, ("older note", NOTE))
    assert entry["status"] == st.BLOCKED and entry["attempts"] == 1 and entry["last_failure"] == LOG
    assert entry["reason"].startswith(f"{cycle.OVER_BUDGET_REASON}: {LOG}") and "--plan-fix" in entry["reason"]
    assert entry["history"][-1]["over_budget"] is True and entry["history"][-1]["result"] == st.BLOCKED
    rec = {"ref": REF, "sha": HEAD, "attempt": 1, "kind": "blocked", "at": st.iso(NOW)}
    assert entry["wip"] == rec and env.wip_pushes == [(REF, HEAD, rec)]  # recorded before the push
    assert env.branch_pushes == [] and env.auto_merges == []
    text = item(tmp_path, 1)
    assert "id: T001-over-budget-a1\n" in text and "kind: blocked\n" in text and "attempt 1 " in text
    assert f"Last progress note: {NOTE}\n" in text and f"`{REF}` at `{HEAD}`" in text and "older note" not in text
    assert "second over-budget stop" not in text and not list(tmp_path.glob("*plan-gap.md"))


def test_over_budget_at_the_cap_still_keeps_last_failure() -> None:
    state = st.with_task(st.new_state(), "T001", status=st.IN_PROGRESS, attempts=cycle.MAX_ATTEMPTS - 1)
    entry = st.entry(cycle.record_over_budget(state, "T001", LOG), "T001")
    assert (entry["status"], entry["attempts"], entry["last_failure"]) == (st.BLOCKED, cycle.MAX_ATTEMPTS, LOG)
    assert entry["reason"].startswith(cycle.OVER_BUDGET_REASON)


def test_an_unrecorded_note_and_an_unkept_head_say_so(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    env.refusal = "gitleaks: 1 finding in app/t001/x.py"
    entry = attempt(env, cfg, clock, over(), 0)
    assert "wip" not in entry and env.wip_pushes == [] and "gitleaks" in entry["history"][-1]["wip_skipped"]
    text = item(tmp_path, 1)
    assert "Last progress note: (none recorded)" in text and "No work of this attempt was kept." in text and "claude/wip/" not in text


def test_plain_requeue_refuses_and_the_real_plan_fix_passes_below_the_cap(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    entry = attempt(env, cfg, clock, over(), 0)
    blocked = env.store
    assert entry["attempts"] < cycle.MAX_ATTEMPTS
    assert "BLOCKED for its own work" in cycle.requeue_refusal(blocked, "T001", NOW)
    assert cycle.plan_fix_precheck(blocked, "T001", "D-123", NOW) == ""
    assert cycle.plan_fix_refusal(blocked, "T001", "D-123", evidence(entry), NOW) == ""
    for wrong in ({"since": "2026-01-01T00:00:00Z"}, {"decisions_then": [123]}, {"task_decisions_now": []}, {"plan_now": "old"}):
        assert cycle.plan_fix_refusal(blocked, "T001", "D-123", evidence(entry, **wrong), NOW) != ""
    other = st.with_task(blocked, "T001", reason="Ci: failure")  # an ordinary BLOCKED task with attempts left
    assert "attempts left" in cycle.plan_fix_precheck(other, "T001", "D-123", NOW)
    fixed = plan_fix(env, clock, 5)
    assert fixed["status"] == st.QUEUED and fixed["attempts"] == 1
    assert fixed["last_failure"].startswith(f"{LOG}\nre-queued after plan fix D-123")  # the findings survive (D-6101)


def test_a_second_stop_after_a_plan_fix_and_a_failure_names_a_split(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    attempt(env, cfg, clock, over(), 0, (NOTE,))
    assert plan_fix(env, clock, 5)["requeues"][-1]["was"].startswith(cycle.OVER_BUDGET_REASON)
    env.continue_ok = False
    assert attempt(env, cfg, clock, result("tests_failed", "1 failed"), 10)["status"] == st.QUEUED
    entry = attempt(env, cfg, clock, over(), 20, ("third try note",))
    assert entry["status"] == st.BLOCKED and entry["attempts"] == 3
    assert "second over-budget stop: a split or a plan fix is due" in item(tmp_path, 3)
    assert "Last progress note: third try note" in item(tmp_path, 3) and "claude/wip/T001-a3" in item(tmp_path, 3)
    assert "second over-budget stop" not in item(tmp_path, 1) and not (tmp_path / "T001-over-budget-a2.md").exists()


@pytest.mark.parametrize(("before", "second"), [
    ({"history": [{"attempt": 1, "over_budget": True}]}, True),
    ({"requeues": [{"was": "over budget: stopped"}]}, True),
    ({"history": [{"attempt": 1, "over_budget": False}], "requeues": [{"was": "failed: over budget"}]}, False),
    ({"requeues": [{"was": "plan gap reported: x"}, {"was": None}]}, False),
    ({}, False),
])
def test_an_earlier_stop_counts_from_either_source(before: dict[str, Any], second: bool) -> None:
    assert cycle._earlier_over_budget(before) is second


@pytest.mark.parametrize("outcome", [cycle.SUITES_FAILED, "tests_failed"])
@pytest.mark.parametrize("used", [0, cycle.MAX_ATTEMPTS - 1])
def test_suites_failed_counts_exactly_as_tests_failed(outcome: str, used: int) -> None:
    state = st.with_task(st.new_state(), "T001", status=st.IN_PROGRESS, attempts=used)
    res = cycle.WorkerResult(outcome, log="second hand-in suite red")
    out = st.entry(cycle._after_worker(state, make_task("T001"), res, config([], Path("/fake")), MODELS["opus"], NOW), "T001")
    want = st.entry(cycle.record_failure(state, "T001", "second hand-in suite red"), "T001")
    assert out == want


def test_a_suites_failed_head_is_kept_as_review_without_reviewer_evidence(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    entry = attempt(env, cfg, clock, result(cycle.SUITES_FAILED, "Ally red", reviewer_evidence=[]), 0)
    assert entry["status"] == st.QUEUED and entry["wip"]["kind"] == "review" and "over_budget" not in entry["history"][-1]
    assert cycle._ending_kind(result("tests_failed", "x", reviewer_evidence=[]), {}, {"status": st.QUEUED}) == ""


def test_a_refused_suites_failed_head_is_not_kept(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    env.refusal = "blocked path: runner/cycle.py"
    entry = attempt(env, cfg, clock, result(cycle.SUITES_FAILED, "Ally red", reviewer_evidence=[]), 0)
    assert "wip" not in entry and env.wip_pushes == [] and "blocked path" in entry["history"][-1]["wip_skipped"]


def test_fix_mains_over_budget_is_an_ordinary_failure(tmp_path: Path) -> None:
    state = st.with_task(st.new_state(), st.FIX_MAIN, status=st.IN_PROGRESS)
    res = cycle.WorkerResult(cycle.OVER_BUDGET, log=LOG)
    out = cycle._after_worker(state, {"id": st.FIX_MAIN}, res, config([], tmp_path), MODELS["opus"], NOW)
    fix = st.entry(out, st.FIX_MAIN)
    assert (fix["status"], fix["attempts"], fix["last_failure"]) == (st.QUEUED, 1, LOG) and "reason" not in fix
    marks = cycle._free_marks({"attempt": 1}, res, st.entry(state, st.FIX_MAIN), dict(fix, status=st.BLOCKED, reason="over budget"))
    assert "over_budget" not in marks
    cycle._ending_outbox(config([], tmp_path), st.FIX_MAIN, res, (st.entry(state, st.FIX_MAIN), fix), 1)
    assert not list(tmp_path.glob("*over-budget*"))


def test_the_new_records_pass_check_state(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path / "outbox")
    blocked = attempt(env, cfg, clock, over(), 0, (NOTE,))
    assert blocked["history"][-1]["over_budget"] is True and blocked["wip"]["kind"] == "blocked"
    states = [copy.deepcopy(env.store)]
    plan_fix(env, clock, 5)
    env.continue_ok = False
    assert attempt(env, cfg, clock, result(cycle.SUITES_FAILED, "Ally red", reviewer_evidence=[]), 10)["wip"]["kind"] == "review"
    states.append(copy.deepcopy(env.store))
    for n, state in enumerate(states):
        assert cs.check(state, lanes=1, now=clock[0]) == []
        path = tmp_path / f"state{n}.json"
        path.write_text(json.dumps(state), encoding="utf-8")
        run = subprocess.run([sys.executable, "scripts/check_state.py", "--state", str(path)], cwd=ROOT, capture_output=True, text=True)
        assert run.returncode == 0, run.stdout + run.stderr
