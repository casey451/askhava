---
id: T878-over-budget-a1
title: T878: over budget, blocked for a split or plan fix
kind: blocked
---
T878 attempt 1 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: fix round returned; done: tests added 34/34; next: review or over_budget; tests: task test 34/34, prehandin not run; turns: 3

This attempt's work is kept on `claude/wip/T878-a1` at `95ec4ded655629b80c140c5941826afbe34f05ca`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T878 --plan-fix D-### --reason "..."`.
