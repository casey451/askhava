# IMPL-X0: IMPL-U's T875 draft rebased onto the T874 + T858 + T859 stack (overseer, December 3, 2026, 23:12Z, local PostgreSQL 16)

Base: T874's branch head 38811356 + `IMPL-V/T874-web_last_question.rs.txt` + `IMPL-W/T858.patch.txt` + `IMPL-W3c/T859.patch.txt`, then `IMPL-U/T875.patch.txt`. Two hunks needed a hand rebase (the LIST branch in `web_dispatch.rs` `dispatch_steps`, re-placed onto T858's reformatted condition with no logic change; one `NOTES.md` line appended). Result: `T875-rebased.patch.txt` (13 files, +583/-15).

- `web_card_address_list`: 5/6. `list_one_private_link` fails: `answer_list_for_page` returns `IntakeError::Quotes` for one quoted job (the private link needs the ID secret, IMPL-U's open PLAN GAP).
- No regressions: `askhava-intake` lib 899, `web_chat_order_steps` 15, `web_last_question` 19, `web_dispatch_zip` 17, `web_timing_safety` 8.
- Not run: fmt, clippy, smoke, E2e, coverage.

Spec point (overseer): TESTS-8's `list_one_private_link` drives the four-argument `web_dispatch`, which per D-6458 carries no secret and must refuse a step that needs it, writing nothing. The test is corrected toward the spec (D-6440): it drives T859's `web_dispatch_with_secret`, and a new case proves the four-argument entry's one-quote LIST refuses with zero writes.
