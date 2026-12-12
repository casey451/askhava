---
id: T125-over-budget-a1
title: T125: over budget, blocked for a split or plan fix
kind: blocked
---
T125 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: audit report committed; next: after; tests: not run; turns: 1

This attempt's work is kept on `claude/wip/T125-a1` at `bec0a77b0e8be26dc1294674049f8e26ac484bd5`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T125 --plan-fix D-### --reason "..."`.
