---
id: T299-plan-gap
title: T299: plan gap reported, blocked for a plan fix
kind: blocked
---
T299's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: branch does not continue WIP. kit/prompts/T299.md:9 (D-7307) says attempt 6 continues reviewer-approved WIP claude/wip/T299-a5 (b9700e6) and to stop if branch_note does not say so. Handoff has continued_from empty, branch_note says the branch was made from latest main (88de336aea); local task branch == main, origin/claude/wip/T299-a5 == b9700e6. Confirmed by a read-only check agent.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T299 --reason "..."` brings it back with the attempts it has left (D-2859).
