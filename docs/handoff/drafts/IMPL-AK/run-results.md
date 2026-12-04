# IMPL-AK run results (overseer, December 4, 2026, about 20:25Z)

ChatGPT's IMPL-AK replaces IMPL-AH as T860's implementation draft. `T860.patch.txt` here is its patch plus two overseer fixes (the migration's first line `-- intake (T860)`, which TD-SEC-10 requires, and `rustfmt --edition 2024` on the touched files). Base: T718's work branch `claude/wip/T718-a1` (cda7035) merged with main e58b35b (clean merge); the patch applies with `git apply` on it. ChatGPT's notes: `NOTES.md.txt`.

PostgreSQL 16 with every migration, live SQLx checking (`SQLX_OFFLINE` unset), `--test-threads=2`:

- `web_card_on_page`: 18 passed, 0 failed (includes the D-6604 `address_contact` correction toward the stored contact UUID).
- 24 more integration suites green: `cards_out` 10, `intake_order*` (11 files, including T718's `intake_order_second_job` 50/50), `outbox_end_states` 5, `summary_step` 5, `web_card_address_list` 11, `web_chat` 13, `web_chat_order_steps` 15, `web_chat_photos` 51, `web_dispatch_zip` 17, `web_email_mode` 10, `web_last_question` 23, `web_timing_safety` 9.
- `architecture_migrations` 6/7: `td_sec_10` names only `app/intake/src/order_dispatch.rs` and `app/intake/src/photos.rs` (raw `sqlx::query_scalar::<..>` added by T718's work branch, not by this draft).
- `cargo clippy -D warnings`: four functions over 50 lines after rustfmt: `cards_out.rs` `send_stored` (51), `summary_step.rs` `answer_page_card` (69), `web_dispatch.rs` `page_notice_body` (54) and `dispatch_steps` (52). T860 must split them.

Still T860's: split those four functions, `cargo sqlx prepare` for the three new intake macros, crate `CLAUDE.md`, `docs/architecture.md`, `docs/decisions.md`, and the copy and a11y checks. The draft changes neither `app/site/src/chat.rs` nor `request.html` and adds no route (the served switch is T801's).

Update (about 21:05Z, D-6615): `T860.patch.txt` now also carries IMPL-AM part A (the four long functions split, rustfmt'd); `web_card_on_page` still passes 18/18. See `docs/handoff/drafts/IMPL-AM/run-results.md`.
