---
id: T636-plan-gap
title: T636: plan gap reported, blocked for a plan fix
kind: blocked
---
T636's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/picks/src/confirm_reminders.rs, tests/integration/tests/pick_ended.rs
Spanish lapse text (confirm_reminders.rs:357) ends "Al elegir, acepta los Términos" but app/intake/src/service.rs:1778 stores assent_line terms_line(Es) = "Al elegir, usted acepta los Términos" (TERMS-033). Smallest plan change: let T636 change the Spanish lapse sentence to "usted acepta" (and pick_ended.rs:383), or add app/intake/src/service.rs to T636 so assent_line stores the sent line. Also DOC-ONLY: app/picks/NOTES.md:369 wording per D-6976. Reviewer confirmed: PLAN-GAP: CONFIRMED.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T636 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T636 --reason "..."` brings it back with the attempts it has left (D-2859).
