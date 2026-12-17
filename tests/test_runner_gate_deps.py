"""An owner answer cannot clear a gate whose deps are unfinished (D-7359, D-7316).

An answer to a WAITING_FOR_OWNER gate is always recorded. While any graph dep of the gate is not DONE or
SKIPPED, a phrase answer is held (`held_answer`) and one outbox note names the open deps; once every dep is
done, a later cycle clears the gate from the held answer without a new one. Fixture graphs and fake
answers only; the runner's outside world is the FakeEnv of tests/test_failure_drills.py.
"""

from __future__ import annotations

from datetime import timedelta
from pathlib import Path
from typing import Any

from runner import cycle, outbox, state as st
from tests.test_failure_drills import NOW, FakeEnv, config, make_task

NOTE = "T127-waits-for-deps.md"


def gate(deps: list[str], **extra: Any) -> dict[str, Any]:
    spec = {"kind": "account-checkpoint", "waits_on_owner": True, "resume": "Casey comments 'accounts done'", **extra}
    return {"id": "T127", "deps": deps, "type": "gate", "owns": [], "gate": spec}


def setup(tmp_path: Path, deps: dict[str, str], **extra: Any) -> tuple[cycle.Config, st.State]:
    graph = [*(make_task(d) for d in deps), gate(list(deps), **extra)]
    state = st.with_task(st.new_state(), "T127", status=st.WAITING_FOR_OWNER, type="gate", deps=list(deps))
    for dep, status in deps.items():
        state = st.with_task(state, dep, status=status)
    return config(graph, tmp_path), state


def answer(cfg: cycle.Config, state: st.State, text: str, n: int = 1) -> st.State:
    return cycle._record_inbox(state, cfg, [(f"f{n}", "T127", text)], NOW + timedelta(hours=n))


def test_answer_with_open_deps_holds_the_gate_and_writes_one_note(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.DONE, "T002": st.IN_PROGRESS, "T003": st.MERGE_PENDING})
    state = answer(cfg, state, "Accounts done, thanks")
    task = st.entry(state, "T127")
    assert task["status"] == st.WAITING_FOR_OWNER and "cleared" not in task
    assert task["answers"] == ["Accounts done, thanks"] and task["held_answer"] == "Accounts done, thanks"
    assert [a["note"] for a in state["owner_answers"]] == ["Accounts done, thanks"]
    body = (tmp_path / NOTE).read_text(encoding="utf-8")
    assert "T002, T003" in body and "T001" not in body and "kind: info" in body
    (tmp_path / NOTE).unlink()
    state = answer(cfg, state, "accounts done", 2)
    state = cycle._record_inbox(state, cfg, [], NOW + timedelta(hours=3))
    assert st.status(state, "T127") == st.WAITING_FOR_OWNER and not (tmp_path / NOTE).exists()


def test_deps_finishing_later_clear_the_gate_from_the_held_answer(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.IN_PROGRESS, "T002": st.QUEUED})
    state = answer(cfg, state, "accounts done")
    state = st.with_task(state, "T001", status=st.DONE)
    state = cycle._record_inbox(state, cfg, [], NOW + timedelta(hours=2))
    assert st.status(state, "T127") == st.WAITING_FOR_OWNER  # T002 is still open
    state = st.with_task(state, "T002", status=st.DONE)
    later = NOW + timedelta(hours=3)
    state = cycle._record_inbox(state, cfg, [], later)
    task = st.entry(state, "T127")
    assert task["status"] == st.DONE and task["cleared"] == later.isoformat()
    assert task["answers"] == ["accounts done"] and task["held_answer"] is None


def test_held_answer_clears_through_a_full_cycle_without_a_new_answer(tmp_path: Path) -> None:
    graph = [make_task("T001"), gate(["T001"])]
    env, cfg = FakeEnv(), config(graph, tmp_path, "s2")
    env.store = st.with_task(env.store, "T127", status=st.WAITING_FOR_OWNER, type="gate", deps=["T001"])
    env.store = st.claim(env.store, "T001", "s1", NOW)
    env.inbox = [("7-1", "T127", "accounts done")]
    assert cycle.run_cycle(cfg, env, NOW) == "lease_live"
    assert st.status(env.store, "T127") == st.WAITING_FOR_OWNER and env.acked == ["7-1"]
    env.store = st.with_task(st.release_expired(env.store, NOW + timedelta(days=1)), "T001", status=st.DONE)
    env.inbox = []
    cycle.run_cycle(cfg, env, NOW + timedelta(days=1))
    assert st.status(env.store, "T127") == st.DONE


def test_answer_with_all_deps_done_clears_at_once_as_before(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.DONE})
    state = answer(cfg, state, "accounts done")
    task = st.entry(state, "T127")
    assert task["status"] == st.DONE and task["answers"] == ["accounts done"]
    assert "held_answer" not in task and "deps_noted" not in task and not (tmp_path / NOTE).exists()


def test_a_non_phrase_answer_never_clears(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.IN_PROGRESS})
    state = answer(cfg, state, "not yet, accounts done soon")
    assert "held_answer" not in st.entry(state, "T127") and not (tmp_path / NOTE).exists()
    state = st.with_task(state, "T001", status=st.DONE)
    state = cycle._record_inbox(state, cfg, [], NOW + timedelta(hours=2))
    assert st.status(state, "T127") == st.WAITING_FOR_OWNER


def test_a_later_non_phrase_answer_withdraws_the_held_one(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.IN_PROGRESS})
    state = answer(cfg, state, "accounts done")
    state = answer(cfg, state, "wait, hold on", 2)
    assert st.entry(state, "T127")["held_answer"] is None
    state = st.with_task(state, "T001", status=st.DONE)
    state = cycle._record_inbox(state, cfg, [], NOW + timedelta(hours=3))
    assert st.status(state, "T127") == st.WAITING_FOR_OWNER
    assert st.entry(state, "T127")["answers"] == ["accounts done", "wait, hold on"]


def test_a_skipped_dep_counts_as_done(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.SKIPPED, "T002": st.DONE})
    assert st.status(answer(cfg, state, "accounts done"), "T127") == st.DONE
    cfg, state = setup(tmp_path, {"T001": st.SKIPPED, "T002": st.IN_PROGRESS})
    state = answer(cfg, state, "accounts done")
    assert "T002" in (tmp_path / NOTE).read_text(encoding="utf-8")
    state = st.with_task(state, "T002", status=st.SKIPPED)
    assert st.status(cycle._record_inbox(state, cfg, [], NOW + timedelta(hours=2)), "T127") == st.DONE


def test_a_conditional_answer_is_held_and_keeps_its_answer(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.IN_PROGRESS}, conditional=True)
    state = answer(cfg, state, "No. Do not text me.")
    assert st.status(state, "T127") == st.WAITING_FOR_OWNER and "answer" not in st.entry(state, "T127")
    state = cycle._record_inbox(st.with_task(state, "T001", status=st.DONE), cfg, [], NOW + timedelta(hours=2))
    assert st.status(state, "T127") == st.DONE and st.entry(state, "T127")["answer"] == "no"


def test_gate_p_is_answered_as_before(tmp_path: Path) -> None:
    cfg, state = setup(tmp_path, {"T001": st.IN_PROGRESS})
    state = st.with_task(state, outbox.GATE_P, status=st.WAITING_FOR_OWNER)
    state = cycle._record_inbox(state, cfg, [("g1", "gate-p", "approved to build")], NOW)
    assert st.status(state, outbox.GATE_P) == st.DONE and st.status(state, "T127") == st.WAITING_FOR_OWNER


def test_release_held_leaves_a_gate_without_a_held_phrase(tmp_path: Path) -> None:
    spec = gate(["T001"])
    state = st.with_task(st.new_state(), "T127", status=st.WAITING_FOR_OWNER, held_answer="thanks")
    assert outbox.release_held(state, spec, NOW) == state
    state = st.with_task(state, "T127", held_answer=None)
    assert outbox.release_held(state, spec, NOW) == state
