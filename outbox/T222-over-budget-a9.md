---
id: T222-over-budget-a9
title: T222: over budget, blocked for a split or plan fix
kind: blocked
---
T222 attempt 9 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: j1_full steps 1-5 pass; next: hand in over_budget; tests: j1_full fails at step 6; turns: n/a

This attempt's work is kept on `claude/wip/T222-a9` at `134cd2cc4f40d33702846edf36cf287f07379a5a`; a `--plan-fix` requeue offers it to the next attempt.

This is a second over-budget stop: a split or a plan fix is due, never a third requeue on the same plan.
