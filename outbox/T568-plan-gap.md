---
id: T568-plan-gap
title: T568: plan gap reported, blocked for a plan fix
kind: blocked
---
T568's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_emails.rs, app/intake/src/job_texts.rs
Evidence: DONE_TEMPLATE (text_pick_done, app/picks/src/service.rs:64) text at en.json:337 has no business placeholder, but PICK-045 needs "<Business> has your pick"; the prompt says T568 owns no customer copy. text_pick_done is in TEXT_ONLY_UPDATES (app/messaging/src/update_emails.rs:56), so no email fallback exists for an opted-out homeowner, which the prompt requires; no pick-done email template exists. Reviewer confirmed (GAP-VERDICT: CONFIRMED). Smallest plan change: give T568 an owned page-pick Done key with a {business} placeholder in en/es plus a pick-done email notice and routing in app/messaging (or split the copy into its own task T568 depends on), or cut the opted-out email check from acceptance. Branch unchanged from main; nothing edited.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T568 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T568 --reason "..."` brings it back with the attempts it has left (D-2859).
