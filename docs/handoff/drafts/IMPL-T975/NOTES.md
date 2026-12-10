# T975 ahead-of-time draft: notes

Base: origin/main 6e4594e4 (Dec 10 2026). Worktree /tmp/claude-0/wt-t975 (detached, nothing committed or pushed).
Patch: /tmp/claude-0/t975-draft/T975.patch.txt (`git diff origin/main` after `git add -N` of new files).
Environment: PostgreSQL 16 local (trust), DB from `docs/handoff/drafts/overseer-scripts/pgsetup.sh`,
CARGO_TARGET_DIR=/tmp/claude-0/target, `-j 2`, SQLX_OFFLINE=true for every verification run (as Ci).

## Files

Owned and changed: `app/intake/src/web_chat.rs`, `app/server/src/chat_codes.rs`,
`migrations/0226_intake_web_chat_challenge.sql` (new; 0226 was free), the three test copies.
Owned and NOT changed: `app/intake/src/web_dispatch.rs` (its `verified_page` reads only id,
conversation and contact; no change needed).
Shared: `.sqlx/` (10 new query files, 6 stale removed), `docs/decisions.md` (one entry, number
`D-XXXX` to take from the claim's `decision_ids`), `docs/architecture.md` section 8 note (same
`D-XXXX`), `app/intake/NOTES.md` (one line).

Budget: owned changed lines about 416 of 600 (web_chat.rs 285 = +229/-56, chat_codes.rs 14,
migration 16, W03 additions about 101); W01 and W02 copies are byte-identical to `rustfmt` of the
drafts (D-6239/D-6433: not counted), W03 is the rustfmt'd draft plus three appended tests. 6 of 7 files.

## Baseline on main 6e4594e (copied tests, unchanged, before the fix)

- W01: `w01_same_number_resend` ok, `w01_independent_sessions` ok, `w01_send_paused_then_check`
  ok (red on 3cb8aef; now green on main), `w01_check_paused_then_other_send` HANGS (killed after
  more than 2 minutes). Cause (pg_stat_activity): `check_code_inner` returns on a relock refusal
  (`Err(done) => return Ok((done, Vec::new()))`, main `app/intake/src/web_chat.rs:976-979`) without
  ending the transaction; sqlx only queues the rollback, so the test's `db` connection sits "idle in
  transaction" holding the session row `FOR UPDATE`, and `invariant(&mut other)`'s STOP turn waits
  on it forever. Not a clean red; the draft fixes it (`rolled_back`).
- W02: 2 ok (`correct_final_and_replay`, `serial_cap`), 4 FAILED (`parallel_last_try`,
  `provider_error_consumes_try`, `right_first_wrong_second`, `wrong_first_right_second`), all on
  their safe-outcome asserts.
- W03: 1 ok (`live_resend_keeps_budget`), 4 FAILED (`expired_check_never_reaches_provider`,
  `failed_send_never_reaches_provider`, `live_resend_does_not_extend_lifetime`,
  `new_generation_after_expiry`).
- Total: 6 green, 8 red, 1 hang (the plan expects 10 red, 5 controls on 3cb8aef).
- Logs: base_w01_identity_race.log, base2_w02_*.log, base2_w03_*.log.

## After the fix (SQLX_OFFLINE=true)

- W01 4/4, W02 6/6, W03 8/8 (15 original + 3 new), each run three times: all green.
- `tests/integration/tests/age_stop_races.rs`: 20 passed. `app/server/tests/chat_clock.rs`: 2 passed.
- `cargo test -p askhava-intake`: 1037 + doc tests, all passed.
- `cargo test -p askhava-server`: 500 tests in 84 binaries, all passed.
- `cargo clippy -p askhava-intake -p askhava-server -p askhava-integration --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean. `python3 scripts/check_code_docs.py`: 0 problems.
  `python3 scripts/pii_scan.py --root .`: 0 findings.
- Web-chat integration batch (17 files using send_code/check_code: web_age_bar, web_chat, web_chat_order_steps, web_chat_paused_emergency, web_chat_photos, web_dispatch_zip, web_last_question, web_timing_safety, web_update_choice, web_update_store, web_card_on_page, web_card_address_list, page_zip_auth, page_close_auth, consent_per_request, under_13_purge_sender, guarded_enqueue): 17/17 binaries green, 358 tests (all_webbatch.log). The other ~35 integration files that mention send_code/check_code were not run.
- Not run: full `scripts/smoke.sh`, `prehandin.sh`, `--ally`, Twin, `cargo sqlx prepare --check`
  (the .sqlx set was built from a `cargo sqlx prepare --workspace` run plus a by-hand restore of the
  files a cached prepare dropped; the offline build of every touched crate passes, but the worker
  should run `cargo sqlx prepare --workspace --check` via smoke).

## Design (see the D-XXXX entry)

- Migration 0226 adds `code_purpose` (default 'web_chat_verify', CHECK), `code_generation` (default
  0), `code_expires_at`, `code_sid`, `code_used_at` (nullable). `wrong_tries` stays the reserved-try
  count (D-7071 (1)); `code_sent_at` is the generation's first successful send (D-7071 (3)). Legacy
  rows fail closed: no expiry, so no unverified old challenge is checkable; verified rows unaffected.
- `send_code`: `claim_send` (short tx, `SELECT ... FOR UPDATE`, then a new-generation UPDATE unless
  the same contact's challenge is sent, unused and unexpired), idempotency
  `web-chat-<session>-<generation>-<second>`, `CodeStep::send_sid`, then `sent` completes only the
  same generation/contact while unused, unverified, not age-stopped (COALESCE keeps first send time
  and expiry on a live resend). Failed send: nothing becomes checkable; a failed live resend leaves
  the earlier challenge as it was.
- `check_code`: no-provider wrong paths unchanged (now bounded `wrong_tries < 5`); `reserve` is one
  conditional UPDATE (generation, contact, sent, unused, `code_expires_at > now`, `wrong_tries < 5`)
  before Verify; a provider error keeps the try; after Verify the suppression list is read again on
  the bare connection; the opening tx `relock` rechecks contact, generation and liveness; `verified`
  sets `code_used_at` fenced on generation and fails the open otherwise. A refused relock rolls back
  at once. `start_again` and `forget_session` bump the generation and clear the challenge.
- `CodeStep::send_sid` default calls `send` and answers `None`; only `ChatCodes` overrides it
  (`send` now delegates to it). No `send`/`send_code` signature change (D-6930).
- New tests appended to W03: exact expiry boundary (alive at 9:59 after send, refused at 10:00),
  failed live resend keeps the challenge, SID kept and generation kept/bumped.

## Plan gaps / rulings needed

1. Suppression revalidation "in the same transaction as request attachment/open" (goal) is not
   possible from owned files: every vault read refuses a transaction (`app/privacy/src/vault.rs:580-587`
   `ensure_bare`), and `messaging::api::send_window` reads the phone through the vault
   (`app/messaging/src/send_window.rs:81,96-105`); the draft's first attempt returned
   `Err(Intake(Outbox))` for every right code. The digest-only reader `still_unlisted`
   (`app/messaging/src/optout.rs:747`) must be its transaction's first statement with no other lock,
   so it cannot follow the homeowner/session locks. The draft rechecks on the bare connection after
   Verify (a narrow window remains). Smallest plan change: a `messaging::api` digest reader usable
   mid-transaction (stored digests from `privacy::api::phone_digests`), owned by a messaging task,
   or a ruling that the post-Verify bare recheck satisfies the goal.
2. "A provider approval for a different purpose/session must never be treated as this generation
   proof": Verify checks by number only (`app/adapters/src/verify.rs:50-53,86`, SID dropped), so two
   live sessions (or another Verify purpose) on the same fake number share the provider's code. The
   local fences (generation, contact, expiry, reservation) stop stale or mixed-contact results, but
   cross-session code reuse on one number needs T939's SID check (D-6693). Needs explicit
   acknowledgement that T975 cannot close it.
3. Baseline differs from the acceptance's "10 previously red": on 6e4594e it is 8 red + 1 hang, with
   `w01_send_paused_then_check` already green (record honestly, per acceptance).
4. "Ambiguous send" has no distinct signal: `CodeStep::send` answers only Ok/Err, so a timeout is
   treated as a failed send (fail closed: nothing checkable until a send succeeds). Fine by the goal's
   "failed/ambiguous first send cannot enable a check", noted for the reviewer.
5. Function length: `open_verified` (52 lines incl. signature) was already at the limit on main;
   unchanged in length, clippy passes.
