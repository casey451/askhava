# T976 ahead-of-time draft: notes

Base: origin/main 6e4594e4 + T975 draft patch (applied cleanly with `git apply --index`, no --3way),
committed locally ONLY in the worktree as throwaway commit `base` (never pushed).
Worktree /tmp/claude-0/wt-t976 (detached). Patch: /tmp/claude-0/t976-draft/T976.patch.txt =
`git diff HEAD` after `git add -N` (T976 changes only, on top of the T975 draft).
Env: PostgreSQL 16 local, DB from `docs/handoff/drafts/overseer-scripts/pgsetup.sh <worktree>`,
CARGO_TARGET_DIR=/tmp/claude-0/target, -j 2. Final verification with SQLX_OFFLINE=true (as Ci).
Scripts: run.sh (baseline), batch.sh (web batch), full.sh (crates + clippy), final.sh (3x + checks).

## Baseline on the T975-draft tree (copied tests unchanged, before the fix)
- W04: 3 ok, `w04_other_browser_cannot_opt_out` FAILED (line 147). W05: 2 ok,
  `w05_new_session_ip_allowance` (144) and `w05_repeated_turn_allowance` (155) FAILED.
  3 red / 5 green, matches run-results-on-main.txt. No hang. Logs: base_*.log.

## Files (owned, changed: 8 of 10)
- `app/intake/src/web_chat.rs` (+361/-1, of which ~165 test module `admission_tests`)
- `app/site/src/chat.rs` (+136/-7), `app/intake/src/limits.rs` (+26)
- `migrations/0227_intake_web_chat_browser_admission.sql` (+13)
- `app/server/tests/home_request_box.rs` (+10: `bind` helper called in `verified_then_live`)
- `tests/integration/tests/web_chat_photos.rs` (+16 incl. rustfmt: first message in `photo_kit`)
- W04/W05 copies: byte-identical to `rustfmt --edition 2024` of the drafts (not counted, D-6239).
- Unchanged owned: `app/server/src/chat_codes.rs`, `app/site/src/api.rs` (no export needed).
- Shared: `app/intake/src/api.rs` (6 `pub use`), `.sqlx/` (+6 files, 0 removed, 0 modified —
  prepare run with `-- --all-targets --all-features`, list diffed), `docs/decisions.md`
  (D-YYYY: take number from claim), `docs/architecture.md` §8 line, `app/intake/NOTES.md`,
  `app/site/NOTES.md` (one line each).
- Counted lines about 570 of 600 (tight: shrinking the intake test module is the lever).

## Design
- `intake::admit_chat(db, key, ChatBrowser{proof, ip, live}, (ChatPost, g, now)) -> ChatAdmit`
  {Go, Spent, Fresh, Busy, Refused}; one transaction; error rolls back explicitly.
- Proof = guard's `ChatCsrf` extension (cookie-derived); stored as SHA256("askhava.web_chat.browser\0"+token).
- Message + new key: INSERT bound row (pre_code_turns=1) then `limits::admit_web_chat` (scope
  `intake.web_chats_per_ip`, 10/h, quiet alert; no IP -> `:all` bucket; live+no IP refused);
  refused -> DELETE row (count/alert commit) -> Busy -> TRY_LATER.
- Existing: digest must match and binding live (unverified: started_at+1h; verified: verified_at+24h).
  Mismatch/expired/legacy NULL digest -> Fresh (new key page, nothing run). Empty proof -> 403.
- Step (number/code/photo) on unknown key -> Busy (TRY_LATER); keeps TD-SEC-74
  `web_chat_client_ip` eleventh-refused test green unchanged.
- Live homeowner texting: message -> `ChatPost::Screen`: no row creation (keeps
  `t866_live_hero_post_and_message_write_nothing`), existing rows checked as Message.
- Spent (10 pre-code turns; same message ID spends none): only `chat_message` pre-code screen over
  `Scrub` (no keys.read, no Verify), so 911/STOP/age still answer and the age bar persists.
- Site test helper `post()` in chat.rs tests now inserts a fake `ChatCsrf` (plumbing).

## Results (SQLX_OFFLINE=true unless noted)
- 3 runs each: W04 4/4, W05 4/4, web_chat_photos 69/69, home_request_box 9/9, W01 4/4, W02 6/6,
  W03 8/8 — all green (r1_/r2_/r3_*.log). intake `admission_tests` 4/4 (expiry 59/60 min and
  24h-1/24h, other browser, empty proof, step creates nothing, 10/11 per IP, hour rollover, other
  IP, live missing-IP refusal, shared missing-IP bucket, 10/11 pre-code turns, resent ID, live screen).
- Online (SQLX_OFFLINE=false): intake 1041 passed; site 62 passed; server 500 tests / 84 binaries
  passed (before the home_request_box helper refactor; that file re-run 3x after); 31 web-related
  integration binaries + 5 server chat binaries green (b1_*.log; web_chat_client_ip re-run after fix: 2/2).
- clippy --workspace --all-targets -D warnings: clean. fmt --check: clean.
  check_code_docs: 0 problems. pii_scan --root .: 0 findings.
- Not run: smoke.sh, prehandin.sh, --ally, Twin, `cargo sqlx prepare --check`, full integration suite.

## Gaps / notes for the worker
- No plan gap needed. Choices to confirm in review: unknown-key step -> TRY_LATER; "close" revocation
  is via `start_again` clearing `verified_at` (unverified hour from first admission applies), no
  explicit revoke column; duplicate-delivery dedupe is last-message-ID only.
- `/request/photos` mismatch is covered only indirectly (photo_kit binding); W04 cross-cookie and
  W05 trusted-IP assembled proof remain T979's.
