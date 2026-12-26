# ChatGPT job IMPL-AU5 (T545): one test fixture left

## Result of your IMPL-AU4 return

The overseer ran it on main + T878's head + T545's files (PostgreSQL 16, every migration):

- `replies.rs` dead items gone. Clippy `-D warnings` is clean on intake, site and server. The overseer moved the `chat.rs` match into a `show_answer` helper to keep the function under 50 lines.
- Intake lib 907/907, and all 39 `intake_*`, `consent_*` and `web_*` integration suites are green.
- `web_chat_after_code` is at 3/4. `td_ai_30_a_stated_name_is_removed_from_a_later_turn` and `td_int_43_list_keeps_its_path_while_the_question_is_open` pass.

## The one red

In `base/app/server/tests/web_chat_after_code.rs`, `td_int_43_the_chat_answer_lands_on_her_vault_contact` fails at line 367. This is the risk you predicted:

```
a later message is kept:  || name_address_asked=asked | address_contact=<32 hex> | page_turn.<32 hex>=yes | trade_reading=plumbing_repair | job_type.plumbing_repair=leak_repair
```

Every assertion up to line 366 passes: the contact, the two vault fields, the page reply with no TEXTED notice, and the name and address question not asked again. After the name and address answer, web dispatch reads the later turn "Maria Sample's sink leaks" as a trade answer. It isn't kept as description words, so `kept` never contains "sink leaks".

## Do this

Change only this test's set-up, the way your `td_ai_30` fixture does: put the request where a later page turn is kept as description words (for example the card's EDIT state, reached through the page and the page API) before the final "Maria Sample's sink leaks" turn. Keep every existing assertion, including `a later message is kept` (contains "sink leaks") and `her vault name removed` (no "Maria"). Reuse the helpers you added for `td_ai_30` instead of duplicating them. If it's cleaner, move shared set-up into one helper used by both tests.

## Rules

- Change only `app/server/tests/web_chat_after_code.rs`. The other files are read-only references.
- No raw `sqlx::query*` and no cross-schema macros in it (TD-SEC-10). The existing `query_to_xml` observation helper stays as it is.
- Never weaken an assertion. Functions under 50 lines. Fake data only. rustfmt style (edition 2024).
- If it can't be done inside these rules, say so in NOTES.

## Return

1. `T545-fix2.patch.txt`: a unified diff against `base/app/server/tests/web_chat_after_code.rs`.
2. `NOTES.md.txt`: what you changed and why.
