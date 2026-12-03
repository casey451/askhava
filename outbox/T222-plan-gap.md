---
id: T222-plan-gap
title: T222: plan gap reported, blocked for a plan fix
kind: blocked
---
T222's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/picks/src/handlers.rs:107-110 and app/picks/src/reminder_run.rs:189-191: the original pick email (template pick_notice, app/messaging/templates/en.json:352-356) and its first reminder carry no Confirm link, only "Can't take it". T222 M02/Q2 (kit/prompts/T222.md:11) makes a missing original-email Confirm link a hard PLAN GAP: add one narrow stage-5 predecessor adding a per-recipient signed Confirm link (ActionKind::Confirm) to the pick notice and reminder, with T222, T851, T853, T533 depending on it. Only Confirm link today is the open-cards digest (open_cards_run.rs:221, server lib.rs:2011), not allowed as a substitute. Reviewer a70d55511f5aed4c6 confirmed. Nothing committed. The earlier SystemClock gap is fixed on main (T849).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T222 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T222 --reason "..."` brings it back with the attempts it has left (D-2859).
