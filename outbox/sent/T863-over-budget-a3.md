---
id: T863-over-budget-a3
title: T863: over budget, blocked for a split or plan fix
kind: blocked
---
T863 attempt 3 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: fix round returned; done: fix 68400b6afc committed; next: over_budget hand-in; tests: pick_code_by_email 16/16; turns: 9

This attempt's work is kept on `claude/wip/T863-a3` at `68400b6afc395ba4aaf33c681bf0ee1c5535f58c`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T863 --plan-fix D-### --reason "..."`.
