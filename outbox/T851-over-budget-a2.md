---
id: T851-over-budget-a2
title: T851: over budget, blocked for a split or plan fix
kind: blocked
---
T851 attempt 2 stopped at its worker budget; the task is BLOCKED (D-6028).

Last progress note: worker stopped on budget; done: sign-up to card sent passes; next: hand in over_budget; tests: j2 spec failing at firmQuote; turns: 123

This attempt's work is kept on `claude/wip/T851-a2` at `30fdcf985e3069e21f13e6e1827559179dd2792c`; a `--plan-fix` requeue offers it to the next attempt.

Split the task or fix its plan, then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."`.
