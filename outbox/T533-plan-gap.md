---
id: T533-plan-gap
title: T533: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-10
---
T533's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRelease webLog capture for every surface, but the keyed-web log is 0 bytes in web-and-email journeys (D-6923 narrows it); J1 stops at "journey proof: missing webLog capture". Reviewer (head 747645058d91294702102845e96d88007093c1bc) confirmed this half. Licensing half (license_check.checked_at uses clock_timestamp(), migration 0050:55; service.rs:310-317, :353; confirm.rs:164 freshness by app clock, J2 Confirm refused after J1 moves the clock ~28h) is NOT confirmed as outside ownership: reviewer suggests running J2 before J1 in the owned spec (J1 seedHvac stamps checks with the app clock, j1_full.ts:239,268) and dropping freshRoc's long jump; unproven.

This attempt's work is kept on `claude/wip/T533-a3` at `747645058d91294702102845e96d88007093c1bc`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T533 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T533 --reason "..."` brings it back with the attempts it has left (D-2859).
