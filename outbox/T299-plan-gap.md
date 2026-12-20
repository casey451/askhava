---
id: T299-plan-gap
title: T299: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-20
---
T299's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: kit/tasks.json:64629 (T915 cites) says app/server/src/inbound_text.rs:882, which is a blank line on the T299 branch (the cited doc comment moves to 883 because T299's reviewed changes add one line above it; T915's goal text at kit/tasks.json:64573 names :882 too). scripts/validate_tasks.py fails prehandin with only that error. kit/tasks.json is not owned by T299. ai_wiring passed 17/17. Fix: change T915's cite (and goal mention) from :882 to :883.

This attempt's work is kept on `claude/wip/T299-a7` at `6441d05885a75d45382532700ac6853ddaeaa677`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T299 --reason "..."` brings it back with the attempts it has left (D-2859).
