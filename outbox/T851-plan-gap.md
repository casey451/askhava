---
id: T851-plan-gap
title: T851: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-09
---
T851's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/a11y/page_states.ts:684-685 and app/picks/src/open_cards_run.rs:178 (owned by picks). The /owner/health page state inserts a quotes.job_card whose business_id does not exist (gen_random_uuid, no FK); site_speed.spec.ts (e2e main project) uses it before j2_full (late project). open_cards_run.rs:129 lists that business and :178 business() returns UnknownBusiness, failing the whole hourly open-cards run, so no 5 p.m. email is queued for the journey business (CARD-022); j2_full.ts:442 quoteFromDigest times out in a full run (279 passed, 1 failed). Intermittent: only if the bad id sorts before the journey business id and the card is within the 24h window. Smallest plan change: let T851 or a narrow picks task make email_business skip an unknown business, or give the page state a real business row. Reviewer confirmed (head eabfdc23c284cf24681f2ce4c53798f4f0c298cc). Committed: 34171be968 (D-6837 Can't-take routes_at), eabfdc23c2 (decline() via Confirm review link, D-6485). Uncommitted faucet() bystanders edit in j2_full.ts lost; re-apply. Not done: green full run, prehandin, --ally.

This attempt's work is kept on `claude/wip/T851-a6` at `eabfdc23c284cf24681f2ce4c53798f4f0c298cc`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T851 --reason "..."` brings it back with the attempts it has left (D-2859).
