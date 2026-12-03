---
id: T851-plan-gap
title: T851: plan gap reported, blocked for a plan fix
kind: blocked
---
T851's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/picks/src/handlers.rs:109 and app/messaging/templates/en.json:352 — the original pick email has no Confirm action link (pick_notice carries only {job, window, cant_take}; business_notices.rs:368/398-404 adds no /b/a/confirm link; mint_action_link Confirm is minted only in the open-cards digest, lib.rs:2008). T851 cannot drive "Confirm signed out from the email" without a minted token (D-6333 Q2). Reviewer confirmed; no task owns the fix. Needs a narrow stage-5 predecessor adding a member-specific Confirm link to pick_notice/pick_notice_emergency (both languages).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T851 --reason "..."` brings it back with the attempts it has left (D-2859).
