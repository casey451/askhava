# laftly-intake: requests, conversations and homeowner consent

## Purpose
The layer-7 crate that turns a homeowner's text or web chat into a request, and gets the job card approved (`docs/architecture.md` section 3).

## Never break
- INT-038: no job opens after an age stop. A cancel that loses a race is retried, then raises an alert; a job maybe paid stays: `age_stop_races.rs`.
- The second job's questions start only after the first card's approval: `intake_order_second_job.rs`. More: `(never 76)` in NOTES.md.
- Photo replies need their request's SMS consent: `web_chat_photos.rs`. More: `(never 77)` in NOTES.md.
- Page card timer starts at render, never reset: `web_card_on_page.rs`. More: `(never 78)` in NOTES.md.
- Page steps follow the spec's order; a retry never uses up the next answer: `web_chat_order_steps.rs`, `web_timing_safety.rs`. More: `(never 79)` in NOTES.md.
- An INT-038 stop covers all the sender's requests: `under_13_purge_sender.rs`. More: `(never 80)` in NOTES.md.
- The consent text is CON-031's, word for word; Spanish only while switched on: `td_con_18_*`, `td_txt_24_*`. More: `(never 81)`, `(never 82)` in NOTES.md.
- CON-025: while live texting is on, the web chat opens no request: `web_chat_route.rs`. More: `(never 83)` in NOTES.md.
- Consent first, once per request: `td_con_01_*`. More: `(never 84)` in NOTES.md.
- No text asks for a consent reply: `td_con_24_*`, `td_int_17_*`. More: `(never 85)` in NOTES.md.
- No page or text gives a phone number but 911: `test_no_phone_numbers_in_templates.py`. More: `(never 86)` in NOTES.md.
- A trade answer keeps the keyword job type: `td_int_03_*`. More: `(never 87)` in NOTES.md.
- The AI flag never sends the 911 text: `td_int_10_*`. More: `(never 88)` in NOTES.md.
- No card before SAFE: `emergency_flow.rs`, `emergency_choice_flag.rs`. More: `(never 89)` in NOTES.md.
- Consent records append-only, one per channel per request, none from a chat turn: `consent_records.rs`, `consent_per_request.rs`. More: `(never 90)`, `(never 91)`, `(never 92)` in NOTES.md.
- Unset skip threshold skips nothing: `td_int_21_*`. More: `(never 93)` in NOTES.md.
- The INT-019 closing text is the spec's: `intake_timeouts.rs`. More: `(never 94)` in NOTES.md.
- "cancel" alone never closes: `td_job_05_*`, `close_by_text.rs`. More: `(never 95)` in NOTES.md.
- A check-in PROBLEM's words are stored first: `check_in_replies.rs`. More: `(never 96)` in NOTES.md.
- After HELP a 911 match gets the safety text: `help_answers.rs`. More: `(never 97)` in NOTES.md.
- The web chat texts nothing before the Verify code, and a web-only request nothing after: `web_chat.rs`, `web_dispatch_zip.rs`. More: `(never 98)` in NOTES.md.
- The PICK-046 email and the PICK-047 text go once per pick: `pick_lapsed_email.rs`, `pick_moved_text.rs`. More: `(never 99)`, `(never 100)` in NOTES.md.
- By text, the ZIP question comes right after the consent text: `intake_order_area_trade.rs`. More: `(never 101)` in NOTES.md.
- SAFE is never a ZIP answer: `intake_order_corrections.rs`. More: `(never 102)` in NOTES.md.
- `two_jobs` goes only when the first text names two trades, right after the first ZIP question: `intake_order_two_jobs*.rs`. More: `(never 103)`, `(never 104)` in NOTES.md.
- CON-022: a phone is cleared only while `still_unlisted`: `consent_purge.rs`. More: `(never 105)` in NOTES.md.
- No Twilio call in the webhook transaction: `intake_order_photos.rs`. More: `(never 106)` in NOTES.md.
- No card before SEND or the timer: `intake_order_flow.rs`. More: `(never 107)` in NOTES.md.
- `job_answers` returns no contact answer: `job_answers_reader.rs`. More: `(never 108)` in NOTES.md.
- After the code an opt-out texts nothing: `web_chat_stops.rs`. More: `(never 109)` in NOTES.md.
- Trade questions at most twice: `intake_order_trade_questions.rs`. More: `(never 110)` in NOTES.md.
- Under-13 purge keeps no words: `under_13_purge_complete.rs`. More: `(never 111)` in NOTES.md.
- Request texts go only through the consent guard, to the request's own homeowner, on its own `sms` record: `guarded_enqueue.rs`, `recipient_guard.rs`, `guarded_direct_callers`. More: `(never 112)`, `(never 113)`, `(never 114)` in NOTES.md.
- INT-038: the age check never panics, a correction only lowers the age, and an exception is a fixed ending (`age/limits.rs`): `td_int_61_*`, `td_int_66_*`. More: `(never 115)`, `(never 116)`, `(never 117)`, `(never 118)`, `(never 132)` in NOTES.md.
- Page ZIP and close steps check session and request: `page_zip_auth.rs`, `page_close_auth.rs`. More: `(never 119)`, `(never 120)` in NOTES.md.
- A right code replays the earlier words only when it opens the request: `web_dispatch_zip.rs`. More: `(never 121)` in NOTES.md.
- A 911 hold on the page queues no text or email: `page_timing_safety`. More: `(never 122)` in NOTES.md.
- An age stop on the page touches no other contact: `web_last_question.rs`. More: `(never 123)` in NOTES.md.
- An unsure job type that a business covers never gets INT-017's refusal: `intake_order_job_unsure.rs`. More: `(never 124)` in NOTES.md.
- INT-044: a picture fetched for a request that moved on is not attached: `picture_text_fetch_boundary.rs`. More: `(never 125)` in NOTES.md.
- Requests resolve only via `request_of_subject`: `job_request_resolution.rs`. More: `(never 126)` in NOTES.md.
- INT-019: a request with no job is reminded once and closed at 72 hours: `request_no_reply.rs`. More: `(never 127)` in NOTES.md.
- INT-050: each update-choice step is marked once; the address is stored whole or not at all: `web_update_store.rs`. More: `(never 128)` in NOTES.md.
- INT-050: the update choice never holds the card and queues no text: `web_update_choice.rs`. More: `(never 129)` in NOTES.md.
- TXT-032: a web request's cards-out email goes only to the update address, in the cards-out transaction: `cards_out_email.rs`. More: `(never 130)` in NOTES.md.
- INT-038: an age-stopped web session never verifies; under 13 only a marker with no contact stays: `web_age_bar.rs`. More: `(never 131)` in NOTES.md.
- TXT-024: while texting is paused, each 911 message on the page raises one alert: `web_chat_paused_emergency.rs`.
- INT-002: an address shape never hides a 911-list match: `emergency_screen_shapes.rs`. More: `(never 133)` in NOTES.md.
- AI-029, INT-005: the text path's AI turn runs after the webhook's commit, queues nothing during a 911 hold, and its marker is taken once: `ai_wiring.rs`. More: `(never 134)` in NOTES.md.
- AI-029, INT-005: the page's AI hand-off is applied once, nothing during a 911 hold or after an age stop or opt-out, held words purged: `ai_page_handoff.rs`. More: `(never 135)` in NOTES.md.
- AI-029, INT-043: `web_dispatch::page_retry` reads a page message whose `ai_turn` marker still waits as `Waiting`, so its retry runs no step: `ai_wiring_chat.rs`.
- INT-049, AI-028: no ZIP goes to the AI: `ai_reads_description.rs`. More: `(never 136)` in NOTES.md.
- INT-013: nothing reaches a business while the trade question is open: `trade_second_opinion.rs`. More: `(never 137)` in NOTES.md.

## Detail
Everything else (what the crate owns, the code behind each requirement ID, change recipes, tests, decisions) is in `app/intake/NOTES.md`, one entry per line. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/intake/NOTES.md`); never read it whole. Add yours at its end, one line each (`docs/code-docs.md` section 2).
