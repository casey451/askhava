---
id: T994-plan-gap
title: T994: plan gap reported, blocked for a plan fix
kind: blocked
---
T994's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/messaging/src/tests/template_registry.rs
The fixed VALUES list at template_registry.rs:10 lacks job_type, town and fee, which the new templates pick_notice_email and pick_notice_email_free need. Test tests::template_registry::every_kind_has_both_languages_and_begins_ask_hava fails with MissingValue { id: "pick_notice_email", name: "job_type" }. The file is owned by T026, T386 and T421, not T994. A reviewer confirmed it (GAP-CONFIRMED). Smallest plan change: let T994 add ("job_type","Plumbing"), ("town","Lake Havasu City"), ("fee","75") to VALUES, nothing else.

This attempt's work is kept on `claude/wip/T994-a1` at `f833056fa8c267ecfbfae4abf869352fb8dcfe91`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T994 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T994 --reason "..."` brings it back with the attempts it has left (D-2859).
