---
id: T969-plan-gap
title: T969: plan gap reported, blocked for a plan fix
kind: blocked
---
T969's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/e2e/sentinel_helpers.ts:197 owner T967 (owned file, not T969's). scanProcesses (sentinel_helpers.ts:192-199) requires new log bytes from the active keyed-web process (and worker) at every checkpoint with no allowIdle; sentinel_inventory.ts:363 (T970) always names keyed-web active, which writes no new log lines at many journey steps (D-6923, D-6934). J3 fails at step 4 Confirm-page checkpoint (j3.ts:498), J4 at end of step 1 (j4.ts:251), with "journey proof: expected log activity missing", role=keyed-web active=keyed-web grew=0. No workaround in T969's two spec files without narrowing the scan or faking activity. Smallest fix: harness task owning sentinel_helpers.ts letting the keyed-web checkpoint window be idle (scan only if grown, like allowIdle), or T958's journey-attributable web log line. Likely affects T968 too. Reviewer confirmed (PLAN-GAP: CONFIRMED).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T969 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T969 --reason "..."` brings it back with the attempts it has left (D-2859).
