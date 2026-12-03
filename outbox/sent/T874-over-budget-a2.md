---
id: T874-over-budget-a2
title: T874: over budget, blocked for a split or plan fix
kind: blocked
---
T874 attempt 2 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: fix round returned stuck; done: 2 workers; next: hand in over_budget; tests: prehandin red coverage; turns: 3

This attempt's work is kept on `claude/wip/T874-a2` at `0014b2fcb338067be4a4eeab7d35be6722864f98`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T874 --plan-fix D-### --reason "..."`.
