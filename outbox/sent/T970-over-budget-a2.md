---
id: T970-over-budget-a2
title: T970: over budget, blocked for a split or plan fix
kind: blocked
---
T970 attempt 2 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: D-6922 patch committed; next: hand in; tests: prehandin green; turns: 1

This attempt's work is kept on `claude/wip/T970-a2` at `e8c8742a9aab97435a1dd6ef0ef59c3e83b2b676`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T970 --plan-fix D-### --reason "..."`.
