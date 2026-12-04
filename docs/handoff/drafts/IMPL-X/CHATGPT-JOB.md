# ChatGPT job IMPL-X (T875: LIST's one private quote link on the page)

Repo: casey451/askhava. Fake data only. Rust 2024, functions under 50 lines, clippy -D warnings clean, rustfmt.

**Base** (apply in order on T874's branch head 38811356): `docs/handoff/drafts/IMPL-V/T874-web_last_question.rs.txt` at `tests/integration/tests/web_last_question.rs`; `docs/handoff/drafts/IMPL-W/T858.patch.txt`; `docs/handoff/drafts/IMPL-W3c/T859.patch.txt`; `docs/handoff/drafts/IMPL-X/T875-rebased.patch.txt`. (The attached files are that stack's result for the four files you change.)

**Status:** `web_card_address_list` 5/6. `list_one_private_link` fails because `handlers::answer_list_for_page` returns `IntakeError::Quotes` for exactly one quoted job: the private link `replies::quote_link(tx, secret, job, at)` needs the ID secret, and the page path has none.

**Do:**
1. Thread an `Option<&SecretString>` from `web_dispatch_with_secret` (T859's secret-carrying entry, `web_dispatch.rs`) down to `answer_list_for_page`; the four-argument `web_dispatch` passes `None`.
2. One quoted job with a secret: reply `web_list_link` (EN and ES keys already in the patch) carrying `quote_link`'s `https://<domain>/q/<token>`; never the job ID or session ID in the body; no outbox row.
3. One quoted job with no secret (four-argument entry): refuse, writing nothing (D-6458: "a step needing the secret refuses there, writing nothing") — return an error, rolled back.
4. Test `tests/integration/tests/web_card_address_list.rs`: change only `list_one_private_link` so it drives `web_dispatch_with_secret` (build the verified-page key and `ChatIn` the way `app/server/tests/web_chat_photos.rs` in the T859 patch does); keep every assertion. Add `list_one_without_secret_refuses`: four-argument entry, one quote, error, zero new outbox rows, zero new `intake_answer` rows. Change no other test.
5. Keep T875 within 7 owned files (`web_dispatch.rs`, `order_dispatch.rs`, `replies.rs`, `handlers.rs`, `order.rs`, `update_texts.rs`, the test) plus shared `api.rs`, en/es.json, CLAUDE/NOTES, architecture.

**Return:** one full replacement patch `T875.patch.txt` against the base above (not incremental), and `NOTES.md.txt` listing any PLAN GAP with file:line.
