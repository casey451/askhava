# T801 split: Fable's rulings to file as plan change D-6651 (reserved by the runner CLI)

Status: not yet filed. T801 cannot claim before T878 (which waits for T892), so file this before then.

## Why
- IMPL-AU2/AU3 (`T801.patch.txt` here; results in `run-results.md`) is about 1,337 raw changed lines, and it leaves `receive_chat_reply` and `Entry::Chat` in `app/intake/src/replies.rs` dead, so their deletion must land in the same merge as the caller's removal.
- T801 already measures 53% against the 50% harness context cap on main (T866's growth of `chat.rs` and `chat_codes.rs`). The validator requires `docs/spec/messaging.md` and `docs/spec/website.md` reads for the IDs T801 names, and owning `replies.rs` (37 KB) would also need deps on T823 and T906. So T801 cannot pass unsplit (measured with `gen_prompts.py`).

## Rulings (Fable, December 5, 2026)
1. **Upload mount out of T801 into new harness T539** (after T801): `build_router` mounts `POST /request/photos` behind `photo_guard`; `default_router_does_not_mount_upload` in `tests/integration/tests/web_chat_photos.rs` becomes `default_router_mounts_upload_behind_its_guard` (same-origin POST without a valid form gets the guard's 400, never 404, stores no photo; cross-site refused; every other test unchanged); section 13 row to `yes`. Owns `app/site/src/chat.rs`, `app/server/src/chat_codes.rs`, the photos test file. T971 and T126 wait for it. T801: "does not mount `POST /request/photos`; `web_chat_photos.rs` passes unchanged, including `different_verified_session_same_contact_refused` (409)."
2. **Split by layer, intake first:**
   - **T545 (harness, merges first): intake cut-over.** Owns `app/intake/src/web_chat.rs`, `web_dispatch.rs`, `replies.rs`, `api.rs`; `tests/integration/tests/web_chat.rs`, `web_dispatch_zip.rs`, `consent_per_request.rs`, `consent_records.rs`; `app/server/tests/web_chat_stops.rs`; `tests/e2e/web_chat.spec.ts` (text-count assertions only). Deletes `receive_chat_reply` / `Entry::Chat`. Requirements CON-005/007/008, TXT-034; reads consent.md, messaging.md. Deps: T801's current deps plus T823, T906, T872 (`replies.rs` co-owners) and the `api.rs` co-owners as the validator orders them. About 47% context.
   - **T801 (stays): site and server half.** Owns `app/site/src/chat.rs`, `app/site/templates/request.html`, `app/server/src/chat_codes.rs`, `app/server/tests/web_chat_after_code.rs`, `tests/e2e/web_chat.spec.ts` (page assertions). Requirements CON-025, WEB-009, TXT-021/038. Deps: current plus T545. About 30%.
   - **T546 (build, after T545): remove `service::receive_chat`**, unused after T545 but `pub` and re-exported from `api.rs`. Owns `app/intake/src/service.rs`, `api.rs`.
   - **Gate before filing:** overlay T545's files from the draft on main (with the T878 stack) and run the server tests and the e2e spec. If the old `web_chat_after_code.rs` fails there, T545 co-owns it too, changing only the assertions the intake cut-over breaks.
   - The old site copy stays on main between the T545 and T801 merges; acceptable before Gate C.
3. **Budget:** T801's budget was ruled 1,000 lines, but the validator caps any task at 800; the draft's unchanged lines are exempt (D-6239), so each part stays at most 800.
4. **IMPL-AU3 is the last ChatGPT round.** Point T545 and T801 at the relevant files of `T801.patch.txt` and list the remaining reds from `run-results.md` in their prompts.
