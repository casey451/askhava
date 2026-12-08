---
id: T853-over-budget-a3
title: T853: over budget, blocked for a split or plan fix
kind: blocked
---
T853 attempt 3 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker returned; done: spec seeds and timeouts fixed, committed; next: hand in over_budget; tests: LIC-019 pass, 3 failed, others not run; turns: n/a

This attempt's work is kept on `claude/wip/T853-a3` at `17143af9fe8131d3ef3deafb27bb4b29461c6372`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T853 --plan-fix D-### --reason "..."`.
