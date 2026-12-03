# Fable's ruling on T859's size (December 3, 2026, about 21:45Z; NOT yet applied to the plan; needs a D-number)

Measured after rustfmt on scratch copies: owned-file changed lines about 1,827, not 988: intake 492 (`web_dispatch.rs` 401, `photos.rs` 67, `picture_text.rs` 19, `picture_text_delete.rs` 5), site/server 414 (`chat_codes.rs` 246, `chat.rs` 138, `request.html` 30), new test lines 921 (the file becomes 1,363; the first 442 stay byte-identical to the TESTS-9 draft). Shared edits (api.rs, docs, crate CLAUDE/NOTES) don't count. `validate_tasks.py` gives non-build tasks 800 lines (`NON_BUILD_LIMITS`); 600 is build only. T859 is harness (D-6526). All three tasks below are harness, model/effort/reviewer as T859.

**T859** (keeps id; intake side). Owns `app/intake/src/photos.rs`, `app/intake/src/picture_text.rs`, `app/intake/src/web_dispatch.rs`, `tests/integration/tests/picture_text_delete.rs`, `app/server/tests/web_chat_photos.rs`. Deps unchanged. Budget 5 files, 800 lines.
- Draft pointers: all intake hunks of `T859.patch.txt` plus intake `api.rs`/CLAUDE/NOTES; test file lines 1-442 (copied, uncounted) plus the page-fixture helpers (formatted 444-595: imports, `fixture_business`, `page_words`, `step_nine`).
- New writing, about 100 lines: direct tests of `web_dispatch_with_secret`/`web_photo_turn` with an in-test `PageUpload` (attach bound to session/request/job, `PHOTO_SHOWN` once, zero outbox, four-argument entry refuses a pending preview, SAFE warning first). The failing SAFE case is intake logic; its fix lands here.
- Acceptance kept: `sms` unchanged; `photo_text` queues no SMS; carrier per-request predicate and revalidation; D-6221 draft-copy sentences; D-6434; D-6526 entry-level retry/link rules; D-6458 (secret entry, T875 reuse); D-6520; D-6239/D-6433.

**T996** (slug `web-photo-upload-route`; site/server). Owns `app/server/src/chat_codes.rs`, `app/site/src/chat.rs`, `app/site/templates/request.html`, `app/server/tests/web_chat_photos.rs`. Deps: T859 plus T859's current deps. Budget 4 files, 800 lines (about 730 measured).
- Draft pointers: those three files' hunks, site `api.rs`, the architecture row; test helpers formatted 596-781 (`PhotoKit` to `counts`); tests `step9_upload_and_replay_same_photo`, `multipart_guard_rejects_invalid_fields`, `photo_csrf_and_cross_site_refused`.
- Acceptance moved: step-9 upload on the guarded endpoint with exact association and no outbox; `build_router` unmounted and row marked T801; D-6246 photo-bound press; D-5989 #6 multipart CSRF; L09 first part (full order to step 9, valid >64 KiB, malformed/repeated fields, token and cross-site refusal with zero writes, no dummy endpoint, no blanket cap enlargement); D-6526 retried-POST counts.

**T997** (slug `web-photo-upload-vectors`; test only). Owns `app/server/tests/web_chat_photos.rs`. Deps: T996. Budget 1 file, 600 lines (about 455 measured).
- Draft pointers: `stale_preview_cannot_confirm_or_remove_new_photo` and everything from `upload_binding_rejects_wrong_job_request_and_key` to the end of the file (formatted 948-1363).
- Acceptance moved: the rest of L09 (max and max+1, wrong session/job/request, stale form, after card, after handoff, after close, SAFE warning first over HTTP, A-then-B, real cleaner/storage); L10 both serial orders; deferred link failure.

Other deps: T875, T993 and T718 stay on T859. Add T997 to T860, T801, T950, T975, T976, T977 (they own `chat.rs`, `chat_codes.rs` or `request.html`). Drop T859's sentence "If the required clean tests exceed 500 changed lines, request a measured re-budget"; this ruling replaces it.

Still open in the draft: fmt and clippy. After fmt, `upload_photo` (~95 lines), `web_photo_turn` (~62) and `photo_action` (~55) break the 50-line rule; splitting them adds lines to T859 (~775 of 800). If it overruns, move the 152-line helper block to T996 rather than drop the direct tests.
