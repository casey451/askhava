# ChatGPT job IMPL-BA2 (T801 round 2): reach the name-and-address question through the page

## Where round 1 stands

Your IMPL-BA patch was run by the overseer on the same base (`claude/wip/T545-a1` 69888c4), with PostgreSQL 16, every migration and live SQLx. `round1-T801.patch.txt` is your patch plus two overseer additions:

- **Your PLAN GAP:** the two intake helpers `chat_web_open` and `lock_chat_page` are restored in `app/intake/src/web_chat.rs` (copied from T545's earlier draft) and exported from `app/intake/src/api.rs`. Treat them as part of the base; the overseer handles their ownership.
- **rustfmt** on every touched file.

It compiles. Results:

- **Green:** `home_request_box` 9/9, `name_address_answer` 5/5, `web_chat_client_ip` 2/2, `web_chat_route` 4/4, `web_chat_stops` 7/7, site lib 62/62, and every `web_*`, `consent_*` and `guarded_*` integration suite (`web_chat` 16/16, `web_dispatch_zip` 17/17, `web_chat_photos` 68/68, `web_card_on_page` 20/20, `web_update_choice` 34/34, …).
  - The one exception is `guarded_enqueue::the_chat_exemption_keeps_the_old_chat_texts`. It is T545's, already ruled on. Ignore it.
- **Red:** `web_chat_after_code` 3/7 (`round1-after-code-summary.txt`). Four tests fail at line 253, "the question asked through the page" (`round1-failures.txt`):
  - `t801_edit_keeps_words_without_vault_or_stated_names`
  - `td_int_43_an_age_under_13_deletes_the_session_row`
  - `td_int_43_list_keeps_its_path_while_the_question_is_open`
  - `td_int_43_the_chat_answer_lands_on_her_vault_contact`

  Your new `ask` helper posts "86403" and "as soon as possible", but web dispatch's step order needs more page turns before it asks for the name and address.
- **Clippy** (`-D warnings`): `app/site/src/chat.rs:612` `try_rendered` is 55 lines (the limit is 50).

## Do this

1. **Fix the `ask` helper** so a verified chat reaches the open name-and-address question through real page turns.
   - Follow the real step sequence. `base/tests/integration/tests/web_chat_order_steps.rs` and `web_card_on_page.rs` drive the page steps in order, with the answers each step accepts.
   - `base/app/intake/src/web_dispatch.rs` has the step logic.
   - Keep the `name_address_open` assertion.
2. **Make `t801_edit_keeps_words_without_vault_or_stated_names` reach the card's EDIT state** the same way, and keep every assertion it has.
3. **Split `try_rendered`** under 50 lines with no behaviour change.
4. Leave untouched: the two `contains("sink leaks")` lines (T545's), and every assertion that a name is absent.

## Rules

As in round 1:

- T801's owned files only, plus the two restored helpers as given.
- Never weaken a test; correct one only toward the spec.
- No raw `sqlx::query*` or cross-schema macros in `app/` files, tests included (TD-SEC-10). Use the server test file's existing helpers.
- Functions under 50 lines; rustfmt style (edition 2024); fake data only.
- Say "can't tell" when unsure.

## Return

1. `T801.patch.txt`: a **full replacement** diff against `base/` (the T545 head files, not round 1), including the two helpers in `web_chat.rs` and `api.rs` exactly as in `round1-T801.patch.txt`.
2. `NOTES.md.txt`: what changed since round 1, and the step sequence you used.
