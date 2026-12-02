---
id: T891-plan-gap
title: T891: plan gap reported, blocked for a plan fix
kind: blocked
---
T891's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/integration/tests/clock_composition_portal.rs. TD-SEC-10 (tests/integration/tests/architecture_migrations.rs:710) contradicts D-6305 (2) (docs/decisions.md:3206): the required direct test INSERT of a future-dated payments.ledger_entry row (and the portals.business_session insert) cannot live in app/server/tests/clock_composition_portal.rs, since under app/ no SQL may run outside query macros and a macro may not name another module's schema. Fix: T891 owns tests/integration/tests/clock_composition_portal.rs (function-form sqlx allowed, as deliverability_check.rs:64), plus a logged D-2853 in-place app/server/src/lib.rs exception (#[path], as session_sweep.rs:27 and purge_sweeps.rs:28) because D-736 forbids a test-layer dependency on askhava-server. Reviewer confirmed: PLAN-GAP: CONFIRMED. Worker c0cbb5f276 test passes 3/3 on its own; smoke red only on td_sec_10.; the last pre-hand-in gate before it: runner smoke red on c0cbb5f27626 (bash scripts/smoke.sh, D-3530):
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.04s

     Running tests/architecture_migrations.rs (/home/runner/work/askhava/askhava/target/smoke/debug/deps/architecture_migrations-d6dab0b10c8d6f7e)

running 7 tests
test td_sec_10_missing_migrations_folder_fails ... ok
test td_sec_10_clean_plant_passes ... ok
test td_sec_10_cross_schema_calls_are_exactly_the_listed_ones ... ok
test td_sec_36_dynamic_sql_is_a_finding_unless_allow_listed ... ok
test td_sec_35_core_default_revoke_exception_is_narrow ... ok
test td_sec_10_planted_violations_fail ... ok
test td_sec_10_migrations_and_sql_obey_the_rules ... FAILED

failures:

---- td_sec_10_migrations_and_sql_obey_the_rules stdout ----

thread 'td_sec_10_migrations_and_sql_obey_the_rules' (22

This attempt's work is kept on `claude/wip/T891-a1` at `c0cbb5f2762687272d7668c8da247208dbf5f79f`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T891 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T891 --reason "..."` brings it back with the attempts it has left (D-2859).
