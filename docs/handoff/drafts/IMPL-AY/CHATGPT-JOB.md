# ChatGPT job IMPL-AY (T901 and T539): two drafts, two patches

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16) connects homeowners with local businesses. A homeowner can run her request in a web chat. Both tasks here come after T801, the chat page's site and server half.

- The base is current main plus the next tasks' verified drafts: T878, T545 (the chat runs on "web dispatch", replies on the page, no texts) and T535.
- T801's own changes are **not** in the base. They touch `app/site/src/chat.rs`, `app/server/src/chat_codes.rs`, `app/site/templates/request.html`, `app/server/tests/web_chat_after_code.rs` and the e2e spec.
- Keep your edits to those files minimal and well placed, so they re-apply after T801.

`base/kit/prompts/T901.md` and `base/kit/prompts/T539.md` are the task prompts: goal, acceptance, owned files and decisions. They win over anything here.

## Part A: T901 (the age bar before the code)

Read `T901.md`. In short:

- A stated under-18 age, or a school form, typed before the code is checked stops the session.
- A stopped session can neither request nor check a code, nor open a request. This is checked on the server.
- An under-13 stop keeps one marker row with no contact and deletes her other sessions on the web and SMS paths.
- The new migration is `migrations/0223_intake_web_chat_age_stop.sql` (a sample migration is in `base/migrations/` for style).

Its tests are already written:

- `base/docs/handoff/drafts/IMPL-AC/web_age_bar.rs.txt` goes to `tests/integration/tests/web_age_bar.rs`. Copy it, and check every assertion against the prompt.
- In `app/server/tests/web_chat_stops.rs`, do **not** copy the old TESTS-15 draft over the file (`PF-NEXT8K-review.md`, K09). Move in only the TD-CON-36 marker assertion (draft lines 559–568) and keep every other line of the base file.
- Add the K10 13-to-17 stop vector the review names.

Also read `base/docs/handoff/drafts/T901.md`, an earlier unrun plan draft. The prompt wins over it.

## Part B: T539 (mount the photo upload)

Read `T539.md`.

- `build_router` mounts the exported upload handler `POST /request/photos` (`chat.rs` `REQUEST_PHOTOS`, `photo_post`, the guard layer) behind `photo_guard`, with a literal `post(` on the `.route(` line.
  - `base/lib.rs-build_router-excerpt.txt` shows `build_router` in `app/server/src/lib.rs`, which T539 doesn't own.
  - Do the mounting in the owned `chat.rs` / `chat_codes.rs` wiring the excerpt calls. If it can only be done in `lib.rs`, say `PLAN GAP: app/server/src/lib.rs` in NOTES and show the minimal lines.
- In `tests/integration/tests/web_chat_photos.rs`, `default_router_does_not_mount_upload` becomes `default_router_mounts_upload_behind_its_guard`:
  - a same-origin POST without a valid form gets the guard's 400, never 404, and stores no photo;
  - a cross-site POST is refused;
  - every other test in the file stays unchanged.
- Flip the `docs/architecture.md` section 13 row (`base/architecture-section13-excerpt.md`) to `yes`.

## Rules (both parts)

- Change only each task's owned files (the prompts list them) plus the shared docs the prompt names.
- Never weaken a test. Correct a test only toward the spec.
- No raw `sqlx::query*` and no cross-schema macros in any `app/` file, tests included (TD-SEC-10). Integration tests under `tests/integration/tests/` may use their files' existing helpers.
- Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. rustfmt style (edition 2024). Fake data only.
- Say "can't tell" in NOTES instead of guessing.

## Return

1. `T901.patch.txt` and `T539.patch.txt`: one unified diff each (`diff --git a/... b/...`) against the `base/` files. New files are diffs from `/dev/null`.
2. `NOTES.md.txt`: what changed per file and part, the tests added or changed, any `PLAN GAP:`.
