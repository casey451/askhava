---
id: T718-plan-gap
title: T718: plan gap reported, blocked for a plan fix
kind: blocked
---
T718's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/intake/src/picture_text.rs, app/intake/src/web_dispatch.rs. picture_text.rs:200 binds a carrier picture to intake.conversation.job_id only (Some(job) => Hold::Take(conversation, job)), so a second job's picture text is stored on the first job; T718 needs it bound to the active job (order_dispatch::regular_place). web_dispatch.rs:160 photo_job reads the old photo_ask/photo_done keys for the first job only. Neither file is in T718's prompt (grep picture_text kit/prompts/T718.md: no match). Reviewer a220df5091fffd4a4 confirmed at head cda7035a2e; everything else reviewed OK, 50 T718 tests pass.

This attempt's work is kept on `claude/wip/T718-a1` at `cda7035a2efa2a1bfda49135064897ea699b3682`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T718 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T718 --reason "..."` brings it back with the attempts it has left (D-2859).
