# ChatGPT job IMPL-Z2 (T993): IMPL-Z compiles and mostly passes — three fixes

Overseer ran your IMPL-Z `T993.patch.txt` on the base (T874 + T858 + T859 W3c + T875 IMPL-X; T875 touches none of your files), PostgreSQL 16, Dec 4 ~02:55Z. The `docs/architecture.md` hunk did not apply (dropped; architecture is a shared file the worker updates).

Passing: `picture_text_fetch_boundary` **19/20**, `picture_text_delete` 6/6, `intake_order_photos` 13/13, privacy lib 87, intake lib 899, 17 intake-order/web suites 163/163, 6 photo suites (`card_photos`, `intake_photos`, `photo_key_rotation`, `photo_links`, `photo_open_audit`, `vault_scrub_photo_review`) 80/80. Numstat: picture_text.rs +184/-84, media_fetch.rs +103/-28, boundary test +135, intake_order_photos +48/-34, picture_text_delete +19/-15, server lib.rs +27/-11.

**Fix 1 — `web_only_consent_during_fetch` (boundary test line 73):** `UPDATE intake.consent_record ...` fails `42501 permission denied for table consent_record`: consent records are append-only for the app role. Make the change during the fetch the way the product does it (a new consent row / a web-only current request through the real API or an INSERT the role may do), never an UPDATE, and keep the assertions.

**Fix 2 — breaks an unowned test:** `cargo test -p askhava-server --test web_chat_photos` no longer compiles: `E0407 method take is not a member of trait PictureSource` and `E0046 missing fetch, store, delete` — `app/server/tests/web_chat_photos.rs` (T859/T996/T997's file, full copy in `files/`) implements `PictureSource` with `take`/`discard`. T993 may not edit it. Keep that impl compiling unchanged: e.g. give the new trait methods default bodies built on the old ones, or keep `PictureSource` as is and add the split seam as a separate trait/type the worker uses. No behaviour weakened.

**Fix 3 — clippy `-D warnings`:** `collapsible_if` ("this `if` statement can be collapsed") in `askhava-intake`. Also keep owned changed lines ≤ 600 after rustfmt (you measured 650 before fmt): trim implementation overhead, never tests.

Your NOTES' open items 1–3 (STOP ordering, purge race, crash-boundary replay): answer each with what the code now guarantees and a file:line, or a precise PLAN GAP.

**Return:** one full replacement `T993.patch.txt` against the base (not incremental) and `NOTES.md.txt`.
