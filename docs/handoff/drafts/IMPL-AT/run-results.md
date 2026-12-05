# IMPL-AT run results (overseer, December 5, 2026, about 01:10Z)

ChatGPT's T866 draft (`T866.patch.txt`, rustfmt'd; notes `NOTES.md.txt`), on the stack T718 work branch with main, then T860, T719, T736, T760, T892 and T876 (`docs/handoff/drafts/IMPL-AR/run-results.md`). PostgreSQL 16, every migration, live SQLx, `--test-threads=2`:

- `askhava-server --test web_chat_route` 4/4 and `--test home_request_box` 7/7.
- All 10 `tests/integration/tests/web_*` suites green.
- It adds no route (`.route(` count unchanged).
- `cargo clippy -D warnings`: one new finding, `app/site/src/chat.rs:680` "this block is too nested" (`excessive_nesting`), plus T719's known `request_no_reply.rs:539`.
- The `askhava-site` lib test build fails with "queries overflow the depth limit" on this stack because its T718 base predates T718's `#![recursion_limit = "256"]` fix (D-6630); it is not this draft's.
- The draft's own notes: 575 changed lines in owned files (budget 550; trim or apply D-6239's copied-test exemption), and the a11y live-state fixture gap (`tests/a11y/page_states.ts`) for the live-switch page.
