# laftly-calls: masked numbers and masked calls

## Purpose
The layer-5 crate for masked calls between a homeowner and the business they picked (`docs/architecture.md` section 3).

## Never break
- Each job gets a pool number neither side's own, once: `tests/integration/tests/number_pool.rs::td_call_01_each_connected_job_gets_a_pool_number_neither_sides_own`.
- No brand word is written in `voice.rs` or `lifecycle.rs`: the greetings and the code call say `brand().legal_name()` (Spanish `brand().es().legal_name()`), the safety script `spoken_legal_name` and `display_name` (WORD-001); `tests/docs/test_brand_literals.py` fails on a new literal.
- Same homeowner or business gets another number while one is free; concurrent jobs too: `td_call_01_same_homeowner_or_business_gets_another_number`, `td_call_01_two_jobs_at_once_get_two_numbers`.
- At most one pool alert open: `td_call_01_an_exhausted_pool_shares_with_pin_routing_and_alerts_once`.
- No buy-number method, no Proxy endpoint: `td_call_01_the_voice_adapter_has_no_buy_number_method`.
- No automated call after an opt-out: `td_con_28_no_automated_call_after_an_opt_out`.
- An untextable number is not dialled, and a safety call to one alerts: `td_con_28_an_untextable_number_is_not_dialled_and_a_safety_call_alerts`.
- A repeat call for a job with another business or homeowner is refused: `td_call_01_each_connected_job_gets_a_pool_number_neither_sides_own`.
- A line's number never changes and alerts are append-only for the app role: `td_call_01_lines_keep_their_number_and_alerts_are_append_only`.
- A wrong PIN never connects; two jobs route only by PIN; the read-back only for the paid business on attestation A; 10 wrong PINs never connect: `tests/integration/tests/pin_routing.rs` (`td_call_02_*`, `td_call_11_*`).
- Never recorded; one log row per call; the log is append-only: `tests/integration/tests/no_recording.rs` (`td_call_03_*`, `td_call_04_each_finished_call_is_logged_once`).
- Talking is a person answering, never a machine, never the length: `app/calls/src/tests/connection.rs` (`td_call_04_*`).
- Lines close on cancel, no-show, complaint and at 30 days, a cancel tells the business once and no strike is written; a blocked phone hears the PIN prompt and LINK names its last 4 digits; an email-preferred homeowner gets a line; a removed member's phones hear the PIN prompt; the greeting never records or forwards; an unapproved member-linked phone does not connect: `tests/integration/tests/line_lifecycle.rs` (`td_call_05_*`, `td_call_07_*`, `td_call_08_*`).
- A start is never moved by a repeat or late callback, a lost webhook start is created by the callback, and `call_log` returns the joined start: `tests/integration/tests/call_start.rs` (`td_call_15_*`).
- The homeowner's own call rings the business from the pool number, never shows their number, is logged as theirs and queues no business-call check (CALL-002, CALL-007): `app/server/tests/call_status.rs` (`call_002_*`, `call_007_*`, `call_009_*`).
- Open lines on one number never share a PIN, and a PIN has no relation to the line's ID. When the draws run out the pool alert goes up. Twelve wrong tries at once never count past 6 and raise one alert, a repeated request counts nothing, and the count starts again at midnight in Arizona: `tests/integration/tests/call_pins.rs` (`td_call_13_*`). A failed draw costs one draw, and a failing random source gives `None`: `src/pins.rs` `tests` (`td_call_20_*`).
- The PIN prompts, the code call, the safety call and its switch, and the owner's bridge keep their scripts and conditions: `tests/integration/tests/voice_calls.rs` (`td_call_06_*`, `td_call_09_*`, `td_txt_09_*`, `ops_028_*`). Never add a `url` to `dial_twiml`'s `Number` or a `Play` to a prompt.
- The safety voice call switch is stored append-only (`calls.safety_switch`, latest row in force, none is off) and read through `SafetySwitch::turn_on` with `SAFETY_CONDITIONS`, so it never reads on without a stored approval and every CALL-022 item; a refusal stores nothing: `tests/integration/tests/safety_switch.rs` (`td_call_26_*`).
- A safety-call key whose step fails is queued (`calls.safety_key_retry`, IDs only) or redirected back at most 3 times, never only logged (CON-035): `tests/integration/tests/safety_key_retry.rs`.
- A parent CallSid binds to one line for good, no contact is read before the binding check, and a call asked for a PIN never takes the single-own-line shortcut (missing digits count, never read back): `tests/integration/tests/call_turn_binding.rs`.
- A "Link this phone" action links only a live, unused pending link of the acting person's own business, a member's phone stays out of the sender directory until the owner approves it, and every refusal changes nothing (CALL-011, CALL-012, BIZ-033): `tests/integration/tests/link_by_action.rs`.
- A queued line close closes only a line assigned by its `queued_at` plus five seconds, never a later replacement, and a present but bad `queued_at` closes nothing and sends no notice: `tests/integration/tests/line_close_generation.rs`.

## Detail
`app/calls/NOTES.md`: one entry per line, `- [REQUIREMENT-IDS] (section) text`; grep it by ID, file or word (`grep -n 'FEE-039' app/calls/NOTES.md`), never read it whole; append yours, one line each (`docs/code-docs.md` section 2).
