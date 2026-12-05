# askhava-intake: requests, conversations and homeowner consent

## Purpose
The layer-7 crate that turns a homeowner's inbound text into a request (`docs/architecture.md` section 3).

## Never break
- A request's second job starts only after the first job's card is approved, once per request, the timer path included: `tests/integration/tests/intake_order_second_job.rs` (T718).
- Photo replies and carrier media require their exact request’s SMS consent: `tests/integration/tests/web_chat_photos.rs` (T859).
- A web card's page timer starts only at a successful render and a re-show never resets it; the cards-out page notice is stored once: `tests/integration/tests/web_card_on_page.rs` (T860).
- T858: page steps follow TD-INT-30; a retry never consumes the next answer and a page SAFE hold never advances (`web_chat_order_steps.rs`, `web_timing_safety.rs`).
- INT-038: a stop on an already closed request closes and cancels sender-wide; under 13 purges all her requests, not another sender's: `under_13_purge_sender.rs`.
- The English consent text equals CON-031, GSM-7 in 2 segments: `tests::consent::td_con_18_english_consent_text_is_con_031_exactly`.
- Spanish consent only while the setting is on: `td_con_18_spanish_consent_text_only_while_spanish_is_on`, `td_txt_24_*`.
- CON-025: while homeowner texting is live, no web Verify send, code check or request open (checked before and after Verify): `app/server/tests/web_chat_route.rs` `td_con_10_live_switch_refuses_stale_steps` (T866).
- Consent first and once per request: `tests::prop_consent_first::td_con_01_*`. More: `(never 56)` in NOTES.md.
- No text asks for a consent reply: `td_con_24_*`, `tests::safety_text::td_int_17_*`. More: `(never 44)` in NOTES.md.
- No phone number but 911 in any template or page: `tests/docs/test_no_phone_numbers_in_templates.py`. More: `(never 25)` in NOTES.md.
- A trade answer keeps the keyword job type: `tests::twin_warnings_regression::td_int_03_*`. More: `(never 57)` in NOTES.md.
- The AI flag never sends the 911 text: `tests::emergency::td_int_10_the_ai_flag_never_stands_in_for_the_stem_match`.
- No card before SAFE: `tests/integration/tests/emergency_flow.rs`, `emergency_choice_flag.rs`. More: `(never 58)` in NOTES.md.
- Consent records are append-only for the app role: `consent_records_are_append_only_for_the_app_role`. More: `(never 45)` in NOTES.md.
- One consent record per channel per request: `tests/integration/tests/consent_records.rs`, `consent_per_request.rs`. More: `(never 46)` in NOTES.md.
- No chat turn writes a consent record: `tests/integration/tests/consent_per_request.rs`. More: `(never 59)` in NOTES.md.
- With the skip threshold unset no question is skipped: `tests::question_bank::td_int_21_*`. More: `(never 28)` in NOTES.md.
- The INT-019 closing text equals the spec: `tests::intake_timeouts::td_pick_33_*`, `tests/integration/tests/intake_timeouts.rs`. More: `(never 29)` in NOTES.md.
- "cancel" alone never closes: `td_job_05_*`, `close_which.rs`, `close_by_text.rs`. More: `(never 47)` in NOTES.md.
- A check-in PROBLEM's words are stored first: `tests/integration/tests/check_in_replies.rs`. More: `(never 60)` in NOTES.md.
- After HELP a 911-list match gets the safety text first: `tests/integration/tests/help_answers.rs`. More: `(never 61)` in NOTES.md.
- Web chat texts nothing before the Verify code: `tests/integration/tests/web_chat.rs`. More: `(never 62)` in NOTES.md.
- PICK-046's email goes once, only when its text cannot: `tests/integration/tests/pick_lapsed_email.rs`. More: `(never 63)` in NOTES.md.
- PICK-047's `pick_moved` text goes once per ended pick: `tests/integration/tests/pick_moved_text.rs` (T471). More: `(never 35)` in NOTES.md.
- Text intake: consent then the ZIP question: `tests/integration/tests/intake_order_area_trade.rs`. More: `(never 64)` in NOTES.md.
- SAFE or an INT-037 answer is never a ZIP answer: `intake_order_corrections.rs`. More: `(never 48)` in NOTES.md.
- `two_jobs` only after a two-trade first text: `tests/integration/tests/intake_order_two_jobs.rs`. More: `(never 65)` in NOTES.md.
- `two_jobs` only right after the first ZIP question: `intake_order_two_jobs_rules.rs`. More: `(never 49)` in NOTES.md.
- CON-022: a vault phone clears only after `still_unlisted`: `tests/integration/tests/consent_purge.rs`. More: `(never 66)` in NOTES.md.
- Photos: no Twilio call in the webhook's transaction: `tests/integration/tests/intake_order_photos.rs`. More: `(never 67)` in NOTES.md.
- Step 12 (D-5039): no card before SEND or the timer: `tests/integration/tests/intake_order_flow.rs` (TD-INT-47). More: `(never 39)` in NOTES.md.
- `job_answers` never returns a contact answer: `tests/integration/tests/job_answers_reader.rs` (T745). More: `(never 40)` in NOTES.md.
- Web chat after the code: an opt-out texts nothing: `app/server/tests/web_chat_stops.rs`. More: `(never 50)` in NOTES.md.
- Trade questions ask at most twice: `intake_order_trade_questions.rs`, `intake_boundary_count.rs`. More: `(never 51)` in NOTES.md.
- An under-13 purge keeps none of her words: `tests/integration/tests/under_13_purge_complete.rs`. More: `(never 68)` in NOTES.md.
- No request text enters the outbox without T856's guard: `guarded_enqueue.rs`. More: `(never 52)` in NOTES.md.
- CON-021: `queue_body` queues only to the resolved request's own homeowner contact, else `NoConsent` and nothing queued: `src/tests/recipient_guard.rs` (T895).

- A job text uses only its own request's `sms` record: `guarded_direct_callers::*`. More: `(never 53)` in NOTES.md.
- INT-038 reads every TD-INT-61 own-age form: `tests::age_stop_forms::td_int_61_*`. More: `(never 69)` in NOTES.md.
- INT-038 reads every TD-INT-66 own-school form: `tests::age_stop_school::td_int_66_*`. More: `(never 70)` in NOTES.md.
- `age_stop` never panics and reads the CR-AGE2 rows: `tests::age_stop_review_missed::td_int_61_*`. More: `(never 71)` in NOTES.md.
- The page ZIP step keeps nothing for a wrong session or request: `page_zip_auth.rs`. More: `(never 54)` in NOTES.md.
- The page close step keeps nothing for a wrong session or request: `page_close_auth.rs`. More: `(never 55)` in NOTES.md.
- A correction only lowers a tier: `tests::age_stop_review_false_stops::td_int_61_*`. More: `(never 72)` in NOTES.md.
- The code POST replays only on a fresh open, never past a 911 or age hit: `web_dispatch_zip.rs`. More: `(never 73)` in NOTES.md.
- A page hold queues nothing; a refused 911 text still holds: `tests::page_timing_safety`. More: `(never 74)` in NOTES.md.
- The page age stop changes nothing for another session or contact: `web_last_question.rs`. More: `(never 75)` in NOTES.md.
- A still-unsure job type never gets INT-017 while a business covers a kept job type: `intake_order_job_unsure.rs` (T723).
- INT-044: a stale carrier fetch attaches nothing and advances no step: `picture_text_fetch_boundary.rs` (T993, D-6471).
- A job's request resolves only through `request_of_subject`, one request or none: `job_request_resolution.rs`. More: `(task 894)` in NOTES.md.
- INT-019 at request level: a request with no job is reminded once and closed at 72h, never texted without `may_text_request`: `request_no_reply.rs` (T719).
- INT-050 step 11a: each mark is stored once per request and none after `Closed`; the web update store writes both address rows and the channel in the caller's transaction (all or none), refuses a non-literal address with no write, and queues nothing: `web_update_store.rs` (T892).
## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/intake/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/intake/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).

- [INT-027 INT-041 TXT-031] (task 875) Page card, address and LIST use verified request boundaries; see NOTES.
