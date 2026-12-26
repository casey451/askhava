# ChatGPT job IMPL-Z (T993: carrier picture text fetches, then revalidates the exact request before storing)

Repo: casey451/askhava. Fake data only. Rust 2024, functions under 50 lines, clippy -D warnings clean, rustfmt. Never weaken a test.

**Task:** `T993-prompt.md` (goal, acceptance, rulings) is the spec. `files/NOTES-R1-T859.md.txt` is ChatGPT's earlier note that found the missing seam.

**Base** (apply in order on T874's head 38811356, now on main): `docs/handoff/drafts/IMPL-V/T874-web_last_question.rs.txt` at `tests/integration/tests/web_last_question.rs`; `docs/handoff/drafts/IMPL-W/T858.patch.txt`; `docs/handoff/drafts/IMPL-W3c/T859.patch.txt` (T859 adds the per-request SMS consent gate in `picture_text.rs` and one `sms` consent row in `picture_text_delete.rs`'s fixture). `files/` holds that stack's version of `media_fetch.rs`, `picture_text.rs`, `privacy/src/api.rs`, `intake_order_photos.rs`, `picture_text_delete.rs`.

**Do:** split `privacy::api` `take_picture_text` into fetch / store / discard so the picture-text worker in `picture_text.rs` fetches the carrier media, then, under the final write lock, revalidates the exact request (still open, same eligible request, channel unchanged, per-request SMS consent) before storing; on a failed revalidation nothing is stored (no photo row, no object), no step advances, no success notice goes to that request or any other, and the media is discarded at the provider. New test file `tests/integration/tests/picture_text_fetch_boundary.rs` with a real-source fixture that pauses deterministically after the fetch (a barrier, never a sleep), covering every case the prompt lists. Owned files only (the prompt's list); `intake_order_photos.rs` and `picture_text_delete.rs` change only in setup if needed, every assertion unchanged.

**Return:** one full patch `T993.patch.txt` against the base and `NOTES.md.txt` (what you did, any PLAN GAP with file:line, what you could not check).
