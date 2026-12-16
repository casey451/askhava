---
id: T1018-plan-gap
title: T1018: plan gap reported, blocked for a plan fix
kind: blocked
---
T1018's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/test_failure_drills.py. test_gate_answer_is_not_lost_when_a_worker_is_running (lines 543-551) has gate T127 depend on running T001 and expects "accounts done" to clear it to DONE; D-7359 forbids that. The test needs line 551 changed to expect WAITING_FOR_OWNER with the answer acked and held (held_answer == "accounts done"). Confirmed by a second reviewer: no change in owned paths satisfies both. Smallest fix: add tests/test_failure_drills.py to T1018's owned files, or a follow-up harness task, with a decisions.md entry citing D-7359.; the last pre-hand-in gate before it: runner smoke red on 0bb4f06bcce0 (bash scripts/smoke.sh, D-3530):
........................................................................ [ 96%]
........................................................................ [ 97%]
........................................................................ [ 98%]
........................................................................ [ 99%]
......................                                                   [100%]
=================================== FAILURES ===================================
____________ test_gate_answer_is_not_lost_when_a_worker_is_running _____________

tmp_path = PosixPath('/tmp/pytest-of-runner/pytest-6/test_gate_answer_is_not_lost_w0')

    def test_gate_answer_is_not_lost_when_a_worker_is_running(tmp_path: Path) -> None:
        graph = [make_task("T001"), gate_task()]
        env, cfg = FakeEnv(), config(graph, tmp_path, "s2")
        env.store = st.with_task(env.store, "T127", status=st.WAITING_FOR_OWNER, type="gate", deps=["T001"])
        env.store = st.claim(env.store, "T001", "s1", NOW)
        env.inbox = [("7-1", "T127", "accounts done")]
        assert cycle.run_cycle(cfg, env, NOW) == "l

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1018 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1018 --reason "..."` brings it back with the attempts it has left (D-2859).
