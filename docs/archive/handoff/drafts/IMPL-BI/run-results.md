# IMPL-BI (T568) run results, verified by the overseer on main ac185b7 (after T863, #1911)

- `git apply --3way --exclude=docs/decisions.md T568.patch.txt`: applies cleanly (11 files, +545 -38).
- `cargo check --workspace --all-targets` (PostgreSQL 16, SQLX_OFFLINE=false): production code compiles, including the new `query_scalar!` in `app/messaging/src/update_emails.rs`. Only the new test `app/server/tests/page_pick_done_text.rs` fails, on 4 fixture guesses ChatGPT marked `CHECK`:
  - `askhava_businesses::api::set_public_name` does not exist (see `app/businesses/src/public_name.rs` and the about-us helpers);
  - `MailboxKind::Street` does not exist (the variants are `PoBox`, `PrivateMailbox`; use a "PO Box" footer line);
  - `store_update_address` takes `&UpdateAddress` (`UpdateAddress::parse`), not `&SecretString`;
  - `RevokeChannel::Sms` does not exist (`Text`, `Email`, `EmailReply`, `HelpForm`, `Portal`, ...).
- `cargo clippy -D warnings` on intake, messaging, quotes, picks, portals libs: clean.
- `cargo fmt --check` on the changed files: NOT clean; run `cargo fmt`.
- Lib tests: intake 907, messaging 66, picks 51, portals 160, quotes 70: all pass.
- Guard suites unchanged and passing: `update_email_sends` 10, `check_in_texts` 5, `voice_calls` 9, `backup_choice` 51, `pick_lapsed_email` 9, `pick_moved_text` 13, `text_pick_route` 9, `confirm_route` 6, `opted_out_pick_route` 6.
- Not run: the new test (does not compile yet), `cargo sqlx prepare`, prehandin, Ally.
