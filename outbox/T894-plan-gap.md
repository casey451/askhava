---
id: T894-plan-gap
title: T894: plan gap reported, blocked for a plan fix
kind: blocked
---
T894's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs, tests/integration/tests/vault_phone_grant_review.rs, tests/integration/tests/vault_release_races.rs (and probably app/server/tests/*). These fixtures link a job to its request only through a job.% answer (accepted_quote_email.rs:104-112 record_answer job.hvac.p0; connect_moves.rs:163; vault_phone_grant_review.rs:577; vault_release_races.rs:301) and never write intake.request_job. D-6038 forbids resolving by that answer. On the branch accepted_quote_email fails (td_pick_42..., line 312, 3 passed 1 failed); on origin/main 4 passed. Reviewer counted 18 failures across the four files. Smallest plan change: add these fixtures to T894's owned files, or a harness task, to write request_job the way set_first_job does. Confirmed by a second reviewer.

This attempt's work is kept on `claude/wip/T894-a1` at `9986c104364d451fd7a3068a60203865e1677420`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T894 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T894 --reason "..."` brings it back with the attempts it has left (D-2859).
