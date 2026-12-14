---
id: T236-over-budget-a3
title: T236: over budget, blocked for a split or plan fix
kind: blocked
---
T236 attempt 3 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: T236 review: diff read, ai and integration tests green locally, checking edge cases

This attempt's work is kept on `claude/wip/T236-a3` at `d27e24185f94ecfb6e3df59a4e491a412210d6fb`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T236 --plan-fix D-### --reason "..."`.
