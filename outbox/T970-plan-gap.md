---
id: T970-plan-gap
title: T970: plan gap reported, blocked for a plan fix
kind: blocked
---
T970's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/j3.ts:134-468 (J3 has no served masked-call step; kit/prompts/T970.md:11 stop condition). Evidence: grep -ciE 'mask|voice|/webhooks/twilio/voice|call_relay' tests/e2e/j3.ts tests/e2e/j3_operator.spec.ts gives 0 and 0; docs/test-design.md:97-103 J3 steps 1-6 have no masked call; the reviewer confirmed it.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T970 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T970 --reason "..."` brings it back with the attempts it has left (D-2859).
