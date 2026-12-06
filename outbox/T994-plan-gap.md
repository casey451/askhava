---
id: T994-plan-gap
title: T994: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-06
---
T994's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/intake/src/tests/intake_timeouts.rs
Test tests::intake_timeouts::td_int_08_no_template_is_a_hold_text (intake_timeouts.rs:83) panics with renders: MissingValue { id: "pick_notice_email", name: "job_type" }: its fixed VALUES list (intake_timeouts.rs:64-75) lacks job_type, town and fee, which T994's new pick_notice_email and pick_notice_email_free templates need. The file is owned by T048, T420 and T386, not T994. A reviewer confirmed it (GAP-CONFIRMED). Smallest plan change: let T994 add ("job_type","Plumbing"), ("town","Lake Havasu City"), ("fee","75") to VALUES, nothing else (same as D-6683 for template_registry.rs). Work committed on the branch (3c15e522e1): both reviewer findings (free-win/repeat fee wording via read-only decide_at_confirm; real NoticeChecks hook tests) fixed.

This attempt's work is kept on `claude/wip/T994-a2` at `3c15e522e1f7c037a87372d770f4927e1922d6f7`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T994 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T994 --reason "..."` brings it back with the attempts it has left (D-2859).
