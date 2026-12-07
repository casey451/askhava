---
id: T851-plan-gap
title: T851: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-07
---
T851's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/payments/src/service.rs:343-379 (may_confirm refuses with NewAuthorizationNeeded; app/portals/src/confirm_pay.rs:1823-1827). A brand-new business cannot Confirm its first paid pick through any served page: the FEE-015 authorization is stored only after a payment succeeds (confirm_pay.rs:~2196, via store_reported after ChargeOutcome::Succeeded), and payments::accept_authorization has no non-test caller or route. Reviewer confirmed (GAP CONFIRMED); T851 does not own confirm_pay.rs or service.rs. Needs a stage-5 predecessor owning app/portals/src/confirm_pay.rs (and app/payments/src/service.rs if needed) to store the shown authorization on the Confirm press before may_confirm. Also blocks T222, T853, T533.
Reviewer findings at head 80541f664f8d4c7b21219fb488353d93abd6df9d: (1) tests/e2e/j2_full.ts pickFirm: PICK-045 assertion was weakened to "Done. The business has your pick." (spec requires text naming the business; page pick queues no such text, app/picks/src/service.rs:450) - restore it and report as a second PLAN GAP. (2) Stale PLAN GAP/BLOCKED comments in j2_full.ts pay/decline must be removed or made true. Untracked app/portals/static/{confirm_pay,passkey,quote_page}.js are build output, not to be committed.
Progress: steps 1-4 and the Confirm review page pass; fails at Confirm press. Charge, statement CSV, Can't take it pick, HOLD/Away/BUSY and closers not run.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T851 --reason "..."` brings it back with the attempts it has left (D-2859).
