---
id: T851-plan-gap
title: T851: plan gap reported, blocked for a plan fix
kind: blocked
---
T851's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/server/src/cant_take_route.rs, app/server/src/lib.rs. cant_take_route.rs:67-68 routes(pool) hard-codes SystemClock; after the e2e clock advance (needed for CARD-022) the Can't take press writes ended_at earlier than picked_at and picks.pick_check1 (migrations/0079_picks_code.sql:32) refuses it (route answers failed). Fix: cant_take_route::routes_at(pool, clock) like action_links::routes_at (app/server/src/action_links.rs:196), lib.rs:605 passes site.clock; log decision (lib.rs:816-818 says business portal stays real clock). Reviewer confirmed. Also business sign-in link cap (models.rs:97 links_since, real time) is plausibly hit by advanced-clock action links. Paid J2 passes; decline journey, no-charge closer, full run, prehandin and --ally not done. Worker's uncommitted j2_full.ts decline() edit (Confirm review step's Can't take it link) is not committed.

This attempt's work is kept on `claude/wip/T851-a5` at `57fecff36250204747dc83402ac0edb6a3f59a7a`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T851 --reason "..."` brings it back with the attempts it has left (D-2859).
