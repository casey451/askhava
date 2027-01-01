---
id: T1092-plan-gap
title: T1092: plan gap reported, blocked for a plan fix
kind: blocked
---
T1092's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/portals/src/data_download/tests.rs:331 is owned by no task T1092 can touch, and it builds laftly_catalog::api::Question field by field (no ..Default). T1092 rule 4 adds `danger: Vec<u32>` to Question in app/catalog/src/question_bank.rs, so that initializer fails E0063 (missing field `danger`) and breaks cargo clippy --workspace --all-targets. Smallest plan change: let T1092 change that file (share or own it) to add one line, `danger: Vec::new(),`. Reviewer confirmed: no in-ownership fix exists; only this one literal found by grep. Worker's other work (word lists moved, rules 1-5, tests) was written and passing but left uncommitted.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1092 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1092 --reason "..."` brings it back with the attempts it has left (D-2859).
