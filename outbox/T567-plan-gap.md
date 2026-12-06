---
id: T567-plan-gap
title: T567: plan gap reported, blocked for a plan fix
kind: blocked
---
T567's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/j3.ts
Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 step 4 (step4FeeMode, tests/e2e/j3.ts:279-282, run by j3_operator.spec.ts) switches to flat fee mode, stores an old-version authorization row, presses Confirm with pm_card_visa and expects the removed refusal text "Accept the updated card authorization in your portal, then confirm. Nothing was charged." and standInCharges == []. With T567's behaviour (confirm_pay.rs:1848) the press records a new-version authorization row and charges, so the required E2e job and Ci go red. Smallest plan change: add tests/e2e/j3.ts (step 4 only) to T567's files; step 4 then asserts one new-version authorization row and a charge, doc comment cites D-6738. Work is otherwise complete and approved on every other point (4 new tests pass, clippy/fmt clean).

This attempt's work is kept on `claude/wip/T567-a1` at `b46b46749d4f59ce95b210ddc8c2c339be112eb9`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T567 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T567 --reason "..."` brings it back with the attempts it has left (D-2859).
