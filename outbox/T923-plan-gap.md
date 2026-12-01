---
id: T923-plan-gap
title: T923: plan gap reported, blocked for a plan fix
kind: blocked
---
T923's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/integration/tests/pick_moved_text.rs
TXT-039 (docs/spec/messaging.md:43) says a homeowner text uses the English template while the stored Spanish switch is off. The three tests expect Spanish job texts without turning the stored switch on (pick_ended.rs:344-369, pick_lapsed_email.rs:387, pick_moved_text.rs:438-441). They passed on main only because of defect TR-15. The T923 goal requires the TR-15 fix, and T923 owns none of them (owners: T328/T471, T446/T599, T471). Run on the T923 worktree, each fails one test: td_pick_54_a_spanish_request_gets_the_spanish_text, pick_046_a_spanish_request_gets_the_spanish_no_other_quote_email, pick_047_a_spanish_request_gets_the_spanish_text. Smallest plan change: let T923 own those three tests so each fixture turns the stored switch on (turn_spanish_on). The reviewer confirmed this. All six vectors (TR-05, TR-10, TR-11, TR-12, TR-15, TR-16) pass; the work was left uncommitted because of the plan gap.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T923 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T923 --reason "..."` brings it back with the attempts it has left (D-2859).
