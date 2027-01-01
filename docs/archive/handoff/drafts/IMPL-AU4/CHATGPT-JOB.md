# ChatGPT job IMPL-AU4 (T545): finish the intake half of the web-chat cut-over

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16) connects homeowners with local businesses. A homeowner can run her request in a web chat. Task T545 moves that chat-run request onto "web dispatch": the page shows the replies, and no text messages are sent to her. Your earlier IMPL-AU2/AU3 work is already in the base files. The overseer ran it on current code (main + T878's head), with PostgreSQL 16 and every migration. Everything passes except the four items below.

`base/kit/prompts/T545.md` is the task prompt (goal, acceptance, owned files). The goal and acceptance there win over anything here.

## What's in the package

- `base/`: the current files at their repository paths. These are the files T545 may change, plus read-only references: `app/intake/src/web_update_choice.rs`, `tests/integration/tests/web_update_choice.rs` and `app/intake/CLAUDE.md`.

## Fix these (most important first)

1. **Dead code (clippy `-D warnings` fails):** in `app/intake/src/replies.rs`, `receive_chat_reply` (line 182) and the `Entry::Chat` variant (line 198) are unused now. Delete both, plus anything only they use. Nothing else references them. Leave `service::receive_chat` alone (task T546 removes it).
2. **`app/server/tests/web_chat_after_code.rs`, `td_int_43_the_chat_answer_lands_on_her_vault_contact`, line 319:** `assert!(page.contains(TEXTED), "the text path took it")`. The page now shows web dispatch's reply instead of the TEXTED notice (see the `ChatAnswer::Page` arm in `app/site/src/chat.rs`, about line 783). Change only this assertion, so it checks that the page shows a reply from the chat and no TEXTED notice. Keep every vault and field assertion after it.
3. **Same file, `td_int_43_list_keeps_its_path_while_the_question_is_open`, line 368:** `assert!(page.contains(TEXTED), "answered by text")`. Make the same kind of change: LIST is answered on the page. Keep the "no name or address" and "still open" assertions.
4. **Same file, `td_ai_30_a_stated_name_is_removed_from_a_later_turn`, line 386:** it fails with `the later turn is kept:  || job.plumbing.none=... | zip=asked | page_turn...=yes | zip=again | page_turn...=yes`. Web dispatch now asks for her ZIP, and ZIP 86403 has no eligible business in this fixture, so the ZIP is asked again and the later turn's words are never kept. Give the fixture an eligible business for the ZIP, using a served or API-level set-up the way `tests/integration/tests/web_dispatch_zip.rs` does. **No raw `sqlx::query*` and no cross-schema macros anywhere under `app/`, tests included (TD-SEC-10).** Don't change what the test asserts (the stated name is removed from a later turn's kept words, and "sink leaks" is kept).

## Rules

- Change only files T545 owns (the prompt lists them). Never edit `web_update_choice.rs` or any other unowned file.
- Never weaken a test. Change only the assertions named above, and only toward what the page now does.
- Functions under 50 lines. No `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. Format with rustfmt (edition 2024).
- Fake data only.
- If something can't be done inside these rules, say so in NOTES. Don't guess.

## Return

1. `T545-fix.patch.txt`: one unified diff (`diff --git a/... b/...`) against the `base/` files, covering only your changes.
2. `NOTES.md.txt`: what you changed and why, per item, plus anything you couldn't do.
