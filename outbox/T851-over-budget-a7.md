---
id: T851-over-budget-a7
title: T851: over budget, blocked for a split or plan fix
kind: blocked
---
T851 attempt 7 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: D-6850 fix and 5 j2_full fixes committed; next: over_budget hand-in; tests: green full e2e not run; turns: n/a

This attempt's work is kept on `claude/wip/T851-a7` at `321b2836a8c3c1a2955ca5712048210f736c5c3f`; a `--plan-fix` requeue offers it to the next attempt.

This is a second over-budget stop: a split or a plan fix is due, never a third requeue on the same plan.
