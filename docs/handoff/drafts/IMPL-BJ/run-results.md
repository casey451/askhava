# IMPL-BJ run results, verified by the overseer on main ac185b7 merged with T823's head (af9a9e8), PostgreSQL 16

## T906 (`T906.patch.txt`, a refresh of IMPL-W2b's, which no longer applied after T823)
- `git apply --check` and apply: clean (intake `conversation.rs`, `replies.rs`, `api.rs`, `CLAUDE.md`, `NOTES.md`; `app/ops/src/alerts.rs`; new `tests/integration/tests/age_stop_races.rs`).
- Production code compiles; `askhava-intake` lib tests 907 pass.
- `age_stop_races.rs:871` does not compile: `ChatAnswer::Replied(Reply::Handled(_))` no longer exists (the variants are `Shown`, `AskNumber`, `Page(Vec<PageReply>)`). With that line locally changed to `ChatAnswer::Page(_)` (a measurement only, not a ruling), 18 of 20 pass. Two fail:
  - `td_int_65_chat_reply_does_not_wait_on_homeowner`: `race deadline: Elapsed` at `:228` (the chat reply waited on the held homeowner lock);
  - `td_int_65_first_carrier_text_waiting_on_stop_keeps_web_only_consent`: `left: 0, right: 1` at `:236`.
  
  The worker decides whether the test or the code is wrong for each, by the goal.

## T633 (`T633.patch.txt`, over `docs/handoff/drafts/IMPL-AC/browser_tamper.rs.txt`, T548's starting file)
- Applies cleanly to IMPL-AC's file; 439 changed lines.
- Compiles. 48 of 51 pass: all 44 of T548's cases, plus 4 of the 7 new tests (complaint authorization, quote link and log redaction, sign-in replay, homeowner photos).
- 3 fail on their positive controls, each a 404 where a 200 is expected. These are fixture or route-path issues, not security failures:
  - `sec_033_emailed_token_not_in_public_pages_or_quote_script`: `/static/portals/quote_page.js` (asset root);
  - `td_sec_14_action_link_wrong_binding_expired_and_unknown`: "real quote door opens" at `:826`;
  - `td_sec_14_not_a_fit_foreign_job_and_unknown_object`: "own card reached" at `:904`.
- NOTES lists the PLAN GAP candidates (cells not drafted). T633's prompt rules them.
