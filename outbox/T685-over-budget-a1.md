---
id: T685-over-budget-a1
title: T685: over budget, blocked for a split or plan fix
kind: blocked
---
T685 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: fix round committed; done: fix d415ac91dc untested; next: hand in; tests: not run; turns: 7

This attempt's work is kept on `claude/wip/T685-a1` at `d415ac91dc89c8c24f10272a426153b14885f06d`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T685 --plan-fix D-### --reason "..."`.
