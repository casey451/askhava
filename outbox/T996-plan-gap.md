---
id: T996-plan-gap
title: T996: plan gap reported, blocked for a plan fix
kind: blocked
---
T996's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs
tests/security/tests/auth_matrix.rs:~649 (td_sec_01) treats every `.route(` in app/**/src as served and demands a `yes` row in docs/architecture.md section 13 for POST /request/photos; app/server/tests/route_wiring.rs:12-13 (D-6036) forbids a `yes` row for a route not mounted in build_router, and T996 must keep the row `| POST | /request/photos | site | T801 |` with the route unmounted. T996 does not own auth_matrix.rs (owned by T088, T231, T302, T308, T348, T489, T766). Smallest plan change: T996 also owns auth_matrix.rs so a probed path whose section 13 row names a queued task passes td_sec_01. Secondary, fixable in owned files: chat.rs:36 imports `post as post_route`, which auth_matrix's parser (methods_in, line ~280) does not read ("no method read"); use axum::routing::post(...) at chat.rs:~399. Reviewer confirmed: PLAN-GAP: CONFIRMED.

This attempt's work is kept on `claude/wip/T996-a2` at `cd7e35b46ec763225d2f82ce74fb6e55ac5fb624`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T996 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T996 --reason "..."` brings it back with the attempts it has left (D-2859).
