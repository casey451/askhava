---
id: T394-plan-gap
title: T394: plan gap reported, blocked for a plan fix
kind: blocked
---
T394's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/security/tests/startup_and_supply.rs
Runner smoke on 0bb882464f8e red: td_sec_05_every_route_input_refuses_unknown_fields: app/ai/src/writing.rs writing_schema and text_from_reply (serde_json::from_str, lines 175 and 234) are not in CLASSIFIED. Fix: add rows `ai-output ai/src/writing.rs text_from_reply` and `embedded ai/src/writing.rs writing_schema` next to the schemas.rs rows (startup_and_supply.rs:61,64), with a decisions.md entry. File is owned by T121; T394 scope and shared paths do not include it. Reviewer confirmed with evidence.; the last pre-hand-in gate before it: runner smoke red on 0bb882464f8e (bash scripts/smoke.sh, D-3530):

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.67s

     Running tests/startup_and_supply.rs (/home/runner/work/askhava/askhava/target/smoke/debug/deps/startup_and_supply-1261cbd890a23941)

running 6 tests
test td_sec_05_wrong_keys_and_accounts_stop_startup ... ok
test td_sec_05_planted_strict_inputs_pass_the_scan ... ok
test td_sec_05_planted_loose_inputs_fail_the_scan ... ok
test td_sec_24_supply_chain_steps_are_present_and_fail_on_a_gap ... ok
test td_sec_24_every_workflow_action_and_image_is_pinned ... ok
test td_sec_05_every_route_input_refuses_unknown_fields ... FAILED

failures:

---- td_sec_05_every_route_input_refuses_unknown_fields stdout ----

thread 'td_sec_05_every_route_input_refuses_unknown_fields' (194244) panicked at tests/security/tests/startup_and_supply.rs:784:5:
assertion `left == right` failed
  left: ["app/ai/src/writing.rs writing_schema: F2/F4/F5 site not in CLASSIFIED", "app/ai/src/writing.rs text_from_reply: F2/F4/F5 site not in CLASSIFIED"]
 right: []
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace




Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T394 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T394 --reason "..."` brings it back with the attempts it has left (D-2859).
