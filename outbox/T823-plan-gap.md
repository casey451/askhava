---
id: T823-plan-gap
title: T823: plan gap reported, blocked for a plan fix
kind: blocked
---
T823's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/server/tests/name_address_answer.rs:80 (and :464 to :470): D-6818's closed address rule (docs/decisions.md:3540) refuses "Testa 21 smoke tree" (2-digit number, no street-type word), which the DONE test td_int_42_a_street_is_no_hazard_and_no_number_asks_again expects stored (asserts :469, :470). D-5670 allows only the `asked again once` assert_eq! and its doc comment to change in that file. Reviewer confirmed (D-6801 rule (c) existed to keep it accepted; D-6818 drops it). Smallest plan change: let T823 also change SMOKE_STREET at :80 to "Testa 21 smoke tree Ln" (or "Testa 210 smoke tree"); keeps the 911 word "smoke". Branch has nothing committed.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T823 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T823 --reason "..."` brings it back with the attempts it has left (D-2859).
