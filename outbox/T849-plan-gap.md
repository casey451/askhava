---
id: T849-plan-gap
title: T849: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-01
---
T849's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time (clock_timestamp()), but with T849's clock change (D-5836) the inbound STOP in tests/e2e/j1_homeowner.spec.ts:338 (after the clock was advanced at :219) is stored at the advanced test clock, about 10 hours ahead of real time. j3_operator.spec.ts (late, after j1, D-5955) then counts 2 opt-outs at or after mark instead of 1. Evidence: full e2e on a fresh database, 256 passed, 1 failed: [late] j3_operator.spec.ts:24 step 5, j3.ts:325 Expected "1" Received "2". Smallest plan change: T849 (or a T890 follow-up) owns tests/e2e/j3.ts and takes mark from the app clock, or filters on the STOP_PHONE event; the outbox check at j3.ts:328 has the same real-time mark. Reviewer confirmed (head 00e55f1aa6e9073cb5a0af993da71037cc5a2c60). Also: kit/prompts/T915.md regenerated in attempt 6 now cites lib.rs:1586 as an unrelated line (real Twilio URL line is lib.rs:1630); under D-6207 drop T915's lib.rs line cite in kit/tasks.json. Rust checks green on the head: fmt, clippy -D warnings, clock_composition 7 passed, core/picks/portals/server tests ok, check_code_docs 0 problems.

This attempt's work is kept on `claude/wip/T849-a7` at `00e55f1aa6e9073cb5a0af993da71037cc5a2c60`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T849 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T849 --reason "..."` brings it back with the attempts it has left (D-2859).
