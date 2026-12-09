---
id: T222-plan-gap
title: T222: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-09
---
T222's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/portals/src/confirm_pay.rs, app/payments/src/service.rs
No served path records a business's FEE-015 card authorization before its first paid Confirm. confirm_pay.rs:1823 calls may_confirm (payments/src/service.rs:344-379), which refuses with NewAuthorizationNeeded when no payments.card_authorization row exists. That row is written only by insert_card (service.rs:156, reached after the charge at confirm_pay.rs:2196/2199) and accept_authorization (service.rs:277, no route calls it). Existing e2e specs seed it by SQL (tests/e2e/keyed.ts:249, j2.ts:131-137), which T222 forbids. Reviewer a8b5b6f3d69ac47ff confirmed both the missing path and that no queued task owns it. Needs a predecessor task owning confirm_pay.rs (or business_portal.rs) that records the acceptance in the press transaction before may_confirm; T222, T851, T853, T533 depend on it. Steps 1-6 pass (head b5a31353ba); steps 7-9 and closing checks not reached.

This attempt's work is kept on `claude/wip/T222-a6` at `b5a31353ba2ea27c127e313047fbf7cdcb26ad9f`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T222 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T222 --reason "..."` brings it back with the attempts it has left (D-2859).
