---
id: T968-plan-gap
title: T968: plan gap reported, blocked for a plan fix
kind: blocked
---
T968's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/e2e/sentinel_helpers.ts:362 (T967) / tests/e2e/sentinel_inventory.ts:363 (T970): closing checkpoint scanProcesses requires fresh keyed-web log output (sentinel_helpers.ts:197-199, journey_proof.ts:259 "expected log activity missing"), but J2 makes no keyed-web request after the last pre-release checkpoint (j2_full.ts:510-546). Fix: let the closing checkpoint accept an idle keyed-web log (allowIdle, as the post-closing scan at sentinel_helpers.ts:371 does), then re-run T968 unchanged. Reviewer confirmed with file:line evidence.

This attempt's work is kept on `claude/wip/T968-a1` at `6ea3851e2811e9ecdd94ba7996d6298484976172`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T968 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T968 --reason "..."` brings it back with the attempts it has left (D-2859).
