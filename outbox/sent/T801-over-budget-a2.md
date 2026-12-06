---
id: T801-over-budget-a2
title: T801: over budget, blocked for a split or plan fix
kind: blocked
---
T801 attempt 2 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: smoke_red on head; done: review approved; next: check budget; tests: askhava-quotes td_txt_25 red; turns: 4

This attempt's work is kept on `claude/wip/T801-a2` at `f50ffb10955bacdf8fdbba26ec69ef0005079fe7`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T801 --plan-fix D-### --reason "..."`.
