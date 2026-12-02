---
id: T873-over-budget-a1
title: T873: over budget, blocked for a split or plan fix
kind: blocked
---
T873 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: T873 built and committed, crate tests green; next: hand in over_budget; tests: intake 888 pass, web_timing_safety 10 pass, prehandin not run; turns: n/a

This attempt's work is kept on `claude/wip/T873-a1` at `317763ae58e78034799f65fce64ff885ffdf55c6`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T873 --plan-fix D-### --reason "..."`.
