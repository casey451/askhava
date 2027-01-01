# TESTS-19 — T930, T931, T932 test-first handoff

Basis: supplied snapshot and `BRIEF.md`; `kit/prompts/T930.md`, `T931.md`, `T932.md`, lines 9 and 11; `docs/test-design.md` rows TD-BIZ-14, TD-PRIV-29, TD-BIZ-32, TD-CALL-02/13/14; CR-COMMS findings and D-6225 rulings. Only new owned test files are supplied. No application code or existing tests changed. Fake data only.

## Coverage matrix

All expected outcomes below describe the desired fixed behavior, **not observed execution results**. Predicted red/pin classifications are static hypotheses; run on unchanged main before fixing.

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T930 | `c05_pick_notice_checks_current_role` | C05 / BIZ-019, BIZ-037, TD-BIZ-14; pick email after demotion | `set_roles` → real `EmailDrain` + `NoticeAddresses` → recording provider | Main and verified backup of demoted member dropped; owner and card controls delivered | Predicted red; real `pick_notice` template |
| T930 | `c05_money_notice_checks_current_role` | C05 / BIZ-019, BIZ-037; money email after demotion | Same drain, `card_fix_notice` | Main and backup dropped; owner money and member card controls sent | Predicted red |
| T930 | `c05_unmapped_notice_keeps_membership_fallback` | C05 fallback per #1626 | Actual queued email resolver | Unknown template reaches current main and live backup, not stranger | Predicted pin; synthetic unmapped template intentionally used |
| T930 | `c05_account_notice_never_uses_backup` | C05 / BIZ-043; account notice main only | Actual drain with held `business_welcome` rows | Owner main sent; owner backup dropped | Predicted red; held marker per `email_due.rs` fixture |
| T930 | `c07_left_business_text_expires_before_purge` | C07 / BIZ-051, SEC-024, TD-PRIV-29 | Real business leave status transition → `run_send_due`, real `may_text`, real vault, fake carrier | Left row expires unread; staying active business sent exactly once; one phone read | Predicted red; no purge invoked |
| T931 | `c06_mailbox_discovery_excludes_left_business` | C06 / BIZ-051, TD-BIZ-32 | Real portal leave, `businesses_of_mailbox` | Shared mailbox returns staying business only | Predicted red; independent discovery check |
| T931 | `c06_left_only_mailbox_gets_no_link` | C06 / SEC-004 | Real `ServedSignIn` and `SignInMailer`, POST `/b/sign-in` | No new link row, no email, generic response | Predicted red |
| T931 | `c06_shared_mailbox_signs_into_staying_business_only` | C06 positive control | Real sign-in request/link/code through recording email/Verify | One email; session scoped to staying business only | Predicted red until discovery fixed |
| T931 | `c06_link_issued_before_leave_cannot_exchange` | C06 pre-leave link cleanup | Real link request, code prompt, leave, link POST | No session cookie or session row | Predicted pin |
| T931 | `c06_stale_unused_link_after_cleanup_cannot_exchange` | C06 independent link exchange gate | Real leave; fixture valid token digest and unused link; real sign-in POST | No session even though unused link row exists | Predicted red; stale row is synthetic, not a claim that a specific race has been reproduced |
| T931 | `c06_old_session_after_real_leave_has_no_principal` | C06 old-session cleanup | Real leave → `business_principal` with old cookie | None | Predicted pin |
| T931 | `c06_stale_session_has_no_principal_even_if_row_exists` | C06 independent principal status gate | Real leave; fixture session row via `start_session`; `business_principal` | None despite live row | Predicted red; synthetic stale session intentionally isolates status check |
| T931 | `c06_leave_wins_while_verification_in_flight` | C06 ordered race, leave first | Real sign-in POST held at recording Verify barrier; leave on separate connection; resume POST | No session after leave | Predicted pin or red; barrier is before final exchange |
| T931 | `c06_exchange_wins_then_leave_ends_session` | C06 reverse order | Same Verify barrier; exchange completes first, then real leave | One session before leave, none after | Predicted pin |
| T932 | `c02_open_binding_survives_new_line` | C02 / SEC-017, CALL-002/008 | Signed Twilio fixture → actual inbound voice route, one A start then B opened | Replay still dials A; no B vault read; start remains A | Predicted red if replay re-prompts; distinct contact IDs |
| T932 | `c02_closed_binding_never_reads_or_dials_b` | C02 core finding | Signed voice route, real line close, B assignment on same number, old parent SID replay | Hangup; no B contact read; original start unchanged; fresh SID can dial B | Predicted red; no TwiML in assertion output |
| T932 | `c03_wrong_digits_after_close` | C03 / CALL-003/004, TD-CALL-02/13/14 | Signed two-line prompt, close A, wrong PIN callback | Retry prompt, no B contact read or start | Predicted red |
| T932 | `c03_missing_digits_after_close` | C03 missing digits | Same but no `Digits` field | Retry prompt, no B read or start | Predicted red |
| T932 | `c03_correct_surviving_pin` | C03 correct PIN control | Same with B's stored PIN | B dialed and bound to SID | Predicted pin |
| T932 | `c04_close_before_route_reads_nothing` | C04 accepted residual pin | Real close commits before signed first turn | No Dial/read-back, no vault read/start | Predicted pin; no attempt to forbid accepted in-flight close race |
| T932 | `c01_linked_single_line_non_a_still_connects` | C01 accepted behavior, CALL-002 | Signed one-line webhook, non-A attestation | Dial with pool caller ID; start binds line | Predicted pin; no C01 production change |

## Ambiguities and scope

- T930 prompt line 9: account notice says “main addresses only”; `app/businesses/src/team.rs:225` makes Account owner-only. The test pins owner main versus owner backup without inventing an entitlement for ordinary members. The task does not enumerate all template-to-purpose entries. The tests use actual pick, card-fix, card and welcome IDs plus an unmapped synthetic ID; the worker must audit all producer templates.
- T930 prompt line 11 says active business. Fixtures explicitly set active status (the standard `create` helper begins pending); leave/demotion/delivery still use actual application paths. SMS fixture uses the existing `outbox_business_rows.rs` composition stand-in.
- T931 prompt line 9 asks both race orders. The tests pause at fake Verify before exchange, and also independently plant valid stale link/session rows to exercise the missing gates rather than relying on normal cleanup. **BLOCKED / limitation:** no exact overlap checkpoint inside the final `start` transaction is exercised; the two barriers cover order at the verification/exchange boundary, not every interleaving of link consumption, session insert and leave. If the fix moves status-lock acquisition, add a row-lock checkpoint using the real lock order; do not treat synthetic fixtures as proof of concurrency safety.
- T931 `ServedSignIn` is compiled into integration test via `#[path]`; the unused settings constructor requires `vault_from` and `email_provider`, so the original configuration helper is copied as compile-only support and the production provider module included. Real route tests construct the mailer with recording adapters. No server crate dependency is added.
- T932 prompt lines 9 and 11 require a replay while A stays open to re-bridge A, and a replay after A closes to hang up. These are both tested. The accepted C04 residual is limited to the before-routing close order; the in-flight close order is intentionally not asserted against. All voice vectors use the signed fake webhook harness from `app/server/tests/inbound_voice.rs` with the integration include layout from `link_reply.rs`.
- T932 is explicitly behind T925; this snapshot does not establish any later post-T925 implementation differences. Recheck the harness and close helper against the actual claim base before running. No future/private API guessed.
- TD rows contain older broad vectors owned by other tests (e.g., 500 PIN allocation, rate cap, leave reason, retention sweep). The draft covers the new findings and named controls, not a second copy of every historical TD test.

## Validation and execution

Static draft only: this environment has no `cargo`, `rustc`, or `rustfmt` on PATH and no verified PostgreSQL test harness; compilation, rustfmt, PostgreSQL red/green runs, Ci, Twin and Ally are **not performed**. SQL statements are fixed literal strings or a helper's `&'static str`; no dynamic SQL, `AssertSqlSafe`, sleeps, ignored vectors, literal Stripe keys, or non-test code changes. The test fixture code follows the supplied repository; check formatting and integration compilation on the worker before accepting any prediction.

From the repo root after copying the files, run (use the repo's prepared PostgreSQL/schema, as in the example):

```sh
rustfmt --edition 2024 tests/integration/tests/{left_business_notice_gates,left_business_sign_in,call_turn_binding}.rs
cargo test -p askhava-integration --test left_business_notice_gates -- --test-threads=2
cargo test -p askhava-integration --test left_business_sign_in -- --test-threads=2
cargo test -p askhava-integration --test call_turn_binding -- --test-threads=2
```

Save baseline results, record any passing defect vector as a pin, fix only confirmed failures, then rerun the task acceptance checks. T932 runs after T925 and before T933, not in parallel with T933. These files are new; no existing test has been replaced.
