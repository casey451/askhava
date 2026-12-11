---
id: T970-plan-gap
title: T970: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-11
---
T970's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/e2e/j4.ts:231 (step1Retries, setFaults twilio suspended): the unchanged J4 sends and shows no Quote link before the carrier fault. The only Quote link source is the 5 p.m. open-cards digest (DigestLink::Quote, app/picks/src/open_cards_run.rs:231; app/server/src/lib.rs:2062), which J4 does not reach without a clock move D-6967 forbids. The card notice (app/quotes/src/card_notices.rs) and pick email (app/messaging/src/business_notices.rs) carry no Quote link; the business portal needs a sign-in J4 never does. Reviewer confirmed (PLAN GAP: CONFIRMED). Findings 1 and 2 are still open. Smallest fix: let J4 wait for the real digest slot in every run, or let sentinel J4 sign the business in and use its portal quote links, with a docs/decisions.md entry, then confirm with scripts/e2e_late.sh j4.spec.ts.

This attempt's work is kept on `claude/wip/T970-a4` at `917231897e249a9d875288971fb51627369c9ee5`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T970 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T970 --reason "..."` brings it back with the attempts it has left (D-2859).
