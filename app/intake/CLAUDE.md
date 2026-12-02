# askhava-intake: requests, conversations and homeowner consent

## Purpose
The layer-7 crate that turns a homeowner's inbound text into a request (`docs/architecture.md` section 3).

## Never break
- CON-031 English consent exact: `td_con_18_*`. More: `(never 43)` in NOTES.md.
- Spanish consent only while on: `td_con_18_*`, `td_txt_24_*`. More: `(never 44)` in NOTES.md.
- Consent first, once per request: `td_con_01_*`. More: `(never 45)` in NOTES.md.
- No consent-reply ask; 911 text exact: `td_con_24_*`, `td_int_17_*`. More: `(never 46)` in NOTES.md.
- No phone number but 911 in templates: `test_no_phone_numbers_in_templates.py`. More: `(never 47)` in NOTES.md.
- A trade answer keeps the keyword job type: `td_int_03_*`. More: `(never 48)` in NOTES.md.
- The AI flag never sends the 911 text: `td_int_10_*`. More: `(never 49)` in NOTES.md.
- No card before SAFE; one release: `emergency_flow.rs`. More: `(never 50)` in NOTES.md.
- Consent records are append-only: `consent_records_are_append_only_for_the_app_role`. More: `(never 51)` in NOTES.md.
- One consent record per channel per request: `consent_records.rs`. More: `(never 52)` in NOTES.md.
- No chat turn writes a consent record: `consent_per_request.rs`. More: `(never 53)` in NOTES.md.
- Skip threshold unset skips nothing: `td_int_21_*`. More: `(never 54)` in NOTES.md.
- INT-019 closing text exact: `td_pick_33_*`. More: `(never 55)` in NOTES.md.
- "cancel" alone never closes: `td_job_05_*`, `close_which.rs`. More: `(never 56)` in NOTES.md.
- Check-in PROBLEM words stored first: `check_in_replies.rs`. More: `(never 57)` in NOTES.md.
- After HELP a 911 match gets the safety text: `help_answers.rs`. More: `(never 58)` in NOTES.md.
- Web chat silent before Verify: `web_chat.rs`. More: `(never 59)` in NOTES.md.
- PICK-046 email only when the text cannot go: `pick_lapsed_email.rs`. More: `(never 60)` in NOTES.md.
- PICK-047 `pick_moved` once: `pick_moved_text.rs`. More: `(never 61)` in NOTES.md.
- Consent then the ZIP question: `intake_order_area_trade.rs`. More: `(never 62)` in NOTES.md.
- SAFE or INT-037 never a ZIP answer: `intake_order_corrections.rs`. More: `(never 63)` in NOTES.md.
- `two_jobs` only after a two-trade first text: `intake_order_two_jobs.rs`. More: `(never 64)` in NOTES.md.
- `two_jobs` after the first ZIP question only: `intake_order_two_jobs_rules.rs`. More: `(never 65)` in NOTES.md.
- CON-022 sweep clears only after `still_unlisted`: `consent_purge.rs`. More: `(never 66)` in NOTES.md.
- No Twilio call in the webhook transaction: `intake_order_photos.rs`. More: `(never 67)` in NOTES.md.
- No card before SEND or the timer: `intake_order_flow.rs`. More: `(never 68)` in NOTES.md.
- `job_answers` never returns a contact answer: `tests/integration/tests/job_answers_reader.rs` (T745). More: `(never 40)` in NOTES.md.
- Web chat after the code (T645): an opt-out lists the number and texts nothing; INT-038 stops the chat: `app/server/tests/web_chat_stops.rs` (TD-CON-36). More: `(never 41)` in NOTES.md.
- Trade questions: "Which fits best?" and `trade_ask` at most twice each: `tests/integration/tests/intake_order_trade_questions.rs`, `intake_boundary_count.rs`. More: `(never 42)` in NOTES.md.
- An under-13 purge leaves none of her kept words and queues her Twilio body deletes at once: `tests/integration/tests/under_13_purge_complete.rs` (T839, D-5821).
- No request text enters the outbox without T856's guard (D-6014): `queue_text` and `queue_body` resolve the request from `subject[0]` (a job on two requests is refused) and the web page's reply never touches the outbox (`page_reply`): `tests/integration/tests/guarded_enqueue.rs` (T857). More: NOTES.md `[CON-021]`.

- A job text goes only on its own request's `sms` record, never another request's of the same contact: `guarded_direct_callers::a_job_text_never_borrows_another_requests_consent`.
- INT-038 reads every TD-INT-61 own-age form after the scrub and never a duration or comparison: `tests::age_stop_forms::td_int_61_*`; `td_int_20_age_rules` unedited.
- INT-038 reads every TD-INT-66 own-school and grade form after an own-school lead, never a school named without one: `tests::age_stop_school::td_int_66_*`.
- `age_stop` never panics on any prefix and reads the CR-AGE2 fix rows (D-6195): `tests::age_stop_review_missed::td_int_61_*`.
- The page ZIP step keeps nothing for a wrong session, an `sms` request, another web request, another contact or a closed request: `tests/integration/tests/page_zip_auth.rs` (T893, D-6038).
- The page close step keeps nothing (no mark, no cancel) for a wrong session, an `sms` request, another web request or a closed request; a "Close which?" 24 hours old or more is answered by nothing: `tests/integration/tests/page_close_auth.rs`, `close_which_day.rs` (T824, D-6306).
- A correction (`but|pero actually|really|en realidad`) only lowers a tier, iteratively, and no stop of main is lost (D-6237, D-6210): `tests::age_stop_review_false_stops::td_int_61_*`.
## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/intake/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/intake/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
