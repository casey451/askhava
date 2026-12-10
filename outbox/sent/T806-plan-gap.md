---
id: T806-plan-gap
title: T806: plan gap reported, blocked for a plan fix
kind: blocked
---
T806's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/a11y/reflow_spacing.spec.ts:74 (A11Y-009 hidden-control check, a protected test this task does not own) fails the S1 skip link hidden until focus (288 page states: "text is clipped" and "is hidden"). Smallest plan change: a harness task lets that check pass a .skip-link that shows on focus, then S1 goes back in. Reviewer confirmed. The other nine items (S2, B1, B2, B3, B5, B14, O1, O3, H12) are committed at a3d86700aa, reviewer-approved.

This attempt's work is kept on `claude/wip/T806-a1` at `a3d86700aa54ddfc981287b1fe9f9d337f6548b4`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T806 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T806 --reason "..."` brings it back with the attempts it has left (D-2859).
