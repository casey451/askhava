# ChatGPT job IMPL-AY3 (T539): mount the web chat's photo upload

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16; a Cargo workspace, one crate per module) connects homeowners with local businesses. A homeowner can run her request in a web chat at `/request`. The photo upload handler `POST /request/photos` already exists (T996) but is not mounted on the real router yet; T539 mounts it.

- **The base (`base/`)** is current main plus T801's latest branch, the task just before T539 (main `7632d36` merged into T801's head `6db6f69`).
- **The prompt:** `base/kit/prompts/T539.md` is T539's prompt, with its goal, acceptance, owned files and decisions. It wins over anything here.
- **Owned files:** `app/site/src/chat.rs`, `app/server/src/chat_codes.rs`, `tests/integration/tests/web_chat_photos.rs` and `app/server/tests/door_matrix.rs`, plus the shared docs it names (`docs/architecture.md`'s section 13 row, `app/site/CLAUDE.md`, `docs/decisions.md`).
- **The earlier attempt:** a first draft (`base/previous/IMPL-AY-T539.patch.txt`) did not compile.
  - It defined `post` twice in `app/site/src/chat.rs` (E0255), because the axum `post` import clashed with a local `post` function.
  - It called a 4-argument function with 1 argument (E0061).
  - It reported `PLAN GAP: app/server/src/lib.rs`.
  - `base/previous/IMPL-AY-run-results.md` has the details. Avoid all three.

## Where the mount goes (no lib.rs change needed)

- `app/server/src/lib.rs` (not owned, read only) builds the chat routes with `askhava_site::api::chat_routes(...)` and wraps them in `chat_codes::guard(chat, pool.clone())`; see `link_and_site_pages`.
- Both of those are in owned files:
  - `chat_routes` is in `app/site/src/chat.rs`, around line 412. Add the `REQUEST_PHOTOS` route there, with a literal `post(` on the `.route(` line. `chat_photo_fixture` at line 436 shows how the real upload handler is built for tests.
  - `guard` is in `app/server/src/chat_codes.rs`, around line 506. It must give the mounted route the photo branch that `photo_guard` / `guard_mode(.., true)` already implements: a multipart read under its own cap, and the CSRF field checked.
- `lib.rs` must need no change. If you find it truly does, write `PLAN GAP: app/server/src/lib.rs` in NOTES with the exact lines and why, but try hard first.
- The upload handler needs the chat's photo store (`ChatPhotoStore`, `ChatParts.photos`). When the parts carry no store, keep the behaviour the prompt implies (no store means the upload can't be served) and say what you chose.

## Tests

- In `tests/integration/tests/web_chat_photos.rs`, `default_router_does_not_mount_upload` becomes `default_router_mounts_upload_behind_its_guard`:
  - a same-origin POST without a valid form gets the guard's 400, never 404, and stores no photo;
  - a cross-site POST is refused;
  - every other test in the file stays unchanged.
- `app/server/tests/door_matrix.rs`, per D-6693 in the prompt's acceptance:
  - once the section 13 row says `yes`, the matrix probes `/request/photos`;
  - send that route's CSRF probes as multipart with a wrong `csrf` field (around `:1441`), expecting 403 with the event route `/request/photos` (around `:648`);
  - `refuse` in `chat_codes.rs` records the posted route, not `/request`;
  - every other matrix row stays.
- `tests/security/tests/auth_matrix.rs` treats every `.route(` in `app/**/src` as served and must keep passing (read it).
- Flip the `docs/architecture.md` section 13 row `| POST | /request/photos | site | T539 |` to `yes` (`base/architecture-section13-excerpt.md` is lines 372 to 530 of that file; give the diff against the real path `docs/architecture.md`, with correct line numbers: add 371 to the excerpt's line).

## Rules

- Change only the owned files and the shared docs named above.
- Never weaken a test. Correct a test only toward the spec.
- No raw `sqlx::query*` and no cross-schema macros in any `app/` file, tests included (TD-SEC-10).
- Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. rustfmt style (edition 2024). Fake data only.
- It must compile: check every name you import or call against the base files, especially the axum `post` versus any local function named `post` (rename or qualify, e.g. `axum::routing::post`).
- Say "can't tell" in NOTES instead of guessing.

## Return

1. `T539.patch.txt`: one unified diff (`diff --git a/... b/...`) against the `base/` files, with repo-relative paths.
2. `NOTES.md.txt`: what changed per file, the tests added or changed, any `PLAN GAP:`, and anything you could not check.
