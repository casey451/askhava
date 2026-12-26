# ChatGPT job IMPL-Y5 (T723): IMPL-Y4 fixed both — one regression left

Overseer ran your IMPL-Y4 `T723.patch.txt` unchanged on the base (T874 + T858 + T859 W3c + T875 IMPL-X), PostgreSQL 16, Dec 4 ~03:00Z:
- `intake_order_job_unsure` **17/17**; intake lib 900; `check_copy`/`check_ai_smell` 0; intake+quotes clippy clean.
- **Regression:** `tests/integration/tests/intake_order_photos.rs` (unowned, must pass unchanged) `td_int_49_a_picture_at_the_zip_step_is_confirmed_at_step_9` fails at line 715: after walking to step 9, `left: []`, `right: ["photo_ask", "photo_check"]`. The test (excerpt in `files/`) sends a picture text at the ZIP step whose caption is "86403"; the caption must still answer the ZIP step as text, and the stored photo is confirmed later at step 9. Your new early exit in `order_dispatch.rs` (~672–705) for a marked MMS skips all order-step processing, so the caption no longer answers ZIP and the walk never reaches the photo ask. Narrow it: a picture's caption must not clarify a pending job-type wait (your `caption_cannot_clarify` stays green), but every other step a caption answers today still works. Run the reasoning against both tests.
- Clippy `-D warnings` on the test file: `type_complexity` at line 114 (add a `type` alias); `unnecessary clone to create a slice` at 921 and 936.
- A new `sqlx::query!` macro at `order_dispatch.rs:1242` has no offline cache: use runtime `sqlx::query`/`query_as` instead (as elsewhere in your patch).

Owned files only; never edit `intake_order_photos.rs`. Functions under 50 lines.

**Return:** one full replacement `T723.patch.txt` against the base (not incremental) and `NOTES.md.txt`.
