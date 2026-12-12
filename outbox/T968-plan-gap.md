---
id: T968-plan-gap
title: T968: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-12
---
T968's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/j2_full.ts
tests/e2e/j2_full.ts:108,393,447 belongs to T851/T970/T960, not T968. When J2 starts after 16:00 Arizona, cardDay jumps to 8:30 next day and digestSlot to 17:00, so Confirm lands about 24.6h after signup's ROC check. app/picks/src/confirm.rs check_at_confirm (DAILY_FRESH 24h, lines 203-220) then ends the pick as ineligible: "This pick can't be confirmed anymore." Unchanged main j2_full.spec.ts fails the same way at about 16:25 AZ. T968 prompt forbids clock moves or waits in the sentinel spec. Fix needs a harness task on j2_full.ts (renew the ROC check before Confirm, as D-7015 did for J1). Reviewer confirmed the ownership and the code behaviour; it did not re-run the spec.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T968 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T968 --reason "..."` brings it back with the attempts it has left (D-2859).
