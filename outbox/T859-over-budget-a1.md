---
id: T859-over-budget-a1
title: T859: over budget, blocked for a split or plan fix
kind: blocked
---
T859 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: budget stop after smoke-fix worker; done: 6 SQL reads fixed, 3 fixture writes remain; next: hand in over_budget; tests: architecture_migrations red 3 hits; turns: 6

This attempt's work is kept on `claude/wip/T859-a1` at `56da7ffe83a1995c069e8f0f6532435f31b85a28`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T859 --plan-fix D-### --reason "..."`.
