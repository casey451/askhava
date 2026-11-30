---
id: T919-plan-gap
title: T919: plan gap reported, blocked for a plan fix
kind: blocked
---
T919's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/intake/src/tests/age_stop_review_missed.rs:157 (T918's test, not owned by T919) pins ("I'm 12, minutes away", U13) in KEPT_UNTIL_T919, checked by td_int_61_age_stop_review_missed_kept_until_t919; kit/prompts/T919.md:9,11 and docs/handoff/drafts/AGEFIX/RULINGS.md:24 require AGE2-017 to return None. Smallest plan change: give T919 ownership of age_stop_review_missed.rs (move that one row to its false-stop rows, with a decisions.md entry). The other three rows stay Under13 (RULINGS.md section 5). Reviewer confirmed.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T919 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T919 --reason "..."` brings it back with the attempts it has left (D-2859).
