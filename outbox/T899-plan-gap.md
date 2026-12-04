---
id: T899-plan-gap
title: T899: plan gap reported, blocked for a plan fix
kind: blocked
---
T899's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/integration/tests/web_last_question.rs
T874's test asserts a stop on an already-closed request answers None (lines 583, 1066, 1140) and a choice fault case at 650. T899 acceptance (D-6047 B) requires Some plus sender-wide purge/cancel, and allows only TD-INT-20's second-call assertion to change. cargo test -p askhava-integration --test web_last_question: 19 passed, 4 failed (direct_reask_and_stop_early_returns, page_stop_refuses_unknown_and_closed_requests, stop_read_faults_are_atomic, text_stop_refuses_unknown_and_closed_requests). Confirmed by reviewer agent a59452a0664f1db71. Fix: give T899 ownership of web_last_question.rs (or a T874 follow-up), logged in docs/decisions.md.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T899 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T899 --reason "..."` brings it back with the attempts it has left (D-2859).
