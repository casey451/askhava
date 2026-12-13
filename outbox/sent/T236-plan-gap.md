---
id: T236-plan-gap
title: T236: plan gap reported, blocked for a plan fix
kind: blocked
---
T236's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/server/tests/sentinel.rs, tests/integration/tests/prop_prompt_injection.rs, tests/integration/tests/ai_zero_retention.rs, tests/integration/tests/vault_scrub_photo_review.rs, tests/integration/tests/inbound_scrub_context.rs
Adding conversation/job/step/business fields to IntakeCall (app/ai/src/service.rs:52) breaks the four-field IntakeCall literals in these five test files (sentinel.rs:330, prop_prompt_injection.rs:271, ai_zero_retention.rs:60, vault_scrub_photo_review.rs:90, inbound_scrub_context.rs:164). Owners: T966, T072/T424, T025, T926, T257/T317/T671. Reviewer confirmed. Smallest plan change: give T236 these files for setup lines only (as D-6398 and D-6846 did for adapter_calls.rs and reply_budget.rs) and raise its file budget.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T236 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T236 --reason "..."` brings it back with the attempts it has left (D-2859).
