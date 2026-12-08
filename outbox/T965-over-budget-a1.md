---
id: T965-over-budget-a1
title: T965: over budget, blocked for a split or plan fix
kind: blocked
---
T965 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: T965 review: diff read, browser_tamper 65 passed; checking log_capture callers

This attempt's work is kept on `claude/wip/T965-a1` at `9fb1c8fd4b7d145043c5bc8a492a50d157b180ab`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T965 --plan-fix D-### --reason "..."`.
