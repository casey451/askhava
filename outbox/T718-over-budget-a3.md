---
id: T718-over-budget-a3
title: T718: over budget, blocked for a split or plan fix
kind: blocked
---
T718 attempt 3 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: reviewing T718 diff; running second-job and photo suites

This attempt's work is kept on `claude/wip/T718-a3` at `867f7b898050ae350a759cd185f70f51fa221a35`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T718 --plan-fix D-### --reason "..."`.
