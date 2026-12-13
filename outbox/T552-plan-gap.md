---
id: T552-plan-gap
title: T552: plan gap reported, blocked for a plan fix
kind: blocked
---
T552's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: docs/for-casey-review.md:3795 (cited by kit/prompts/T237.md:100, kit/prompts/T578.md:9 and :69, kit/tasks.json:41539, docs/handoff/drafts/GROK-PF5/FABLE-RULINGS.md:75) and :3785 (docs/handoff/drafts/CI-SPEED/CI-SPEED-findings.md:120) sit inside the second-to-last section (line 3769, Texting registration plan); the last section (3918) must stay. Nothing is movable. Reviewer confirmed at head e7a7253a75e928a6496a9db69635a4e06eeb64e7.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T552 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T552 --reason "..."` brings it back with the attempts it has left (D-2859).
