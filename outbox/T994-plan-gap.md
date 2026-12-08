---
id: T994-plan-gap
title: T994: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-08
---
T994's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs
Smoke red on 60edf62f41: td_call_06_no_route_lets_a_business_text_a_homeowner (voice_calls.rs:251) panics with `{job_type} in en`. Its fixed `slots` allow-list (voice_calls.rs:231-242) lacks {fee}, {job_type}, {town}, which appear only in T994's new pick_notice_email and pick_notice_email_free templates (en.json, es.json). T994 does not own voice_calls.rs. Smallest plan change: let T994 add "{fee}", "{job_type}", "{town}" to that list in sorted order, nothing else; log in docs/decisions.md. Reviewer confirmed (GAP-CONFIRMED). Work on the branch (head 60edf62f41) is reviewed and approved otherwise.; the last pre-hand-in gate before it: runner smoke red on 60edf62f417b (bash scripts/smoke.sh, D-3530):
running 13 tests
test td_call_06_each_pin_prompt_is_spoken_waits_10_seconds_and_repeats_once ... ok
test td_call_06_the_code_call_opens_with_ask_hava_llc_and_says_the_code_twice ... ok
test ops_028_the_owner_bridge_rings_caseys_phone_from_the_ask_hava_number ... ok
test td_call_09_a_bridged_call_plays_nothing_to_the_homeowner ... ok
test td_call_06_no_route_lets_a_business_text_a_homeowner ... FAILED
test td_call_09_only_danger_words_trigger_the_safety_call ... ok
test td_call_09_the_code_call_goes_only_on_her_tap_and_never_to_a_business ... ok
test td_call_09_the_safety_script_is_short_and_generic ... ok
test td_call_09_the_safety_switch_stays_off_while_any_condition_is_unmet ... ok
test td_txt_09_intakes_event_is_the_calls_handler_kind ... ok
test ops_028_a_person_answering_acknowledges_the_critical_alert ... ok
test td_call_09_one_safety_call_from_a_non_main_number_and_press_9_stops_calls ... ok
test td_call_09_each_safety_call_is_claimed_once_and_every_key_and_result_is_logged ... ok

failures:

---- td_

This attempt's work is kept on `claude/wip/T994-a3` at `60edf62f417b5f35803d57bfc088d502ef42c472`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T994 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T994 --reason "..."` brings it back with the attempts it has left (D-2859).
