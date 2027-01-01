# ChatGPT job IMPL-AY2 (T901): fix the code send and keep the neighbours green

## Result of your IMPL-AY T901 patch (`your-T901.patch.txt`)

The overseer ran it on the same base (PostgreSQL 16, every migration, live SQLx, `0223` adds `age_stopped`). It applies cleanly and compiles, but most tests fail (`suite-results.txt`):

- Its own suite `web_age_bar` passes 40 of 49 tests.
- It breaks these neighbouring suites, which were all green before:
  - `web_card_address_list` 0/11
  - `web_chat_order_steps` 1/15
  - `web_chat_photos` 45/68
  - `home_request_box` 5/9
  - `web_chat_after_code` 0/4
  - `web_chat_stops` 1/7
- **Common cause:** every fixture that sends a code now gets `send_code` → `Err(Intake(Outbox))` (`failure-sample.txt`). Your `send_code` moved `contact_of(...)` and `opted_out(...)` inside a new `db.begin()` transaction. `opted_out` calls messaging's `send_window`, which fails inside that transaction, and `opted_out` maps the failure to `IntakeError::Outbox`.
  - Fix: keep `contact_of` and `opted_out` on `db` as before.
  - Make the stop-safe update a single conditional `UPDATE ... WHERE id = $1 AND NOT age_stopped AND conversation_id IS NULL` (no extra transaction needed).
  - Then re-read the flag before `code.send`, as you did.
- The 9 `web_age_bar` failures: most fail at line 221 or 321 in the same send set-up, and `verify_in_flight_cannot_open_after_age_stop` fails at line 570. Recheck those after the fix.

`base/` holds the files before your patch. The neighbour test files (`web_chat_photos.rs`, `home_request_box.rs`, `web_chat_after_code.rs`) are included read-only so you can see what they expect.

## Do this

1. Return a **full replacement** `T901.patch.txt` against `base/` (not incremental) that fixes the send path as above and keeps every neighbouring suite's behaviour unchanged. A session that isn't stopped must send, check and open exactly as before.
2. Keep your answers to the open questions, and put them in NOTES:
   - **(a) Ownership:** the verified stop path runs through `web_dispatch.rs`, which T901 doesn't own. Name the exact lines needed there as `PLAN GAP:`, and don't edit the file.
   - **(b) Unverified phone:** do **not** purge other sessions or requests of a phone that is not yet verified. Detach and bar only the current session. Note it in NOTES as the safe default.
   - **(c) Verify send in flight:** re-read the flag immediately before `code.send` (no locks held over the network call). That's enough here.

## Rules

- Owned files only (see `base/kit/prompts/T901.md`).
- Never weaken a test. No raw `sqlx::query*` or cross-schema macros in `app/` (TD-SEC-10).
- Functions under 50 lines: split `chat_turn` if it grew.
- rustfmt style, edition 2024. Fake data only.

## Return

1. `T901.patch.txt`: a full replacement diff against `base/`.
2. `NOTES.md.txt`: what changed, plus (a)–(c).
