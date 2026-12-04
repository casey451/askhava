# TESTS-FENCE — tests-first handoff

**Status: 3 new test targets / 19 named tests; 14 predicted RED, 5 predicted GREEN.** Predictions are from the supplied T862 branch, not measured. No production file, existing test, migration or manifest changed. All values are fake. No cargo/rustc/rustfmt/PostgreSQL executables were available; compilation, formatting by rustfmt and execution remain for the overseer. The files were checked against the supplied public signatures and fixture patterns, not against an actual compiler.

## Placement and acceptance

Copy `repo/` contents into the checkout root (the archive contains only three new Rust files plus this handoff). E01 uses `app/server/tests/fence_e01_lifecycle.rs` because the real composition root's `session_minter()` is exposed through the server library, while integration's manifest does not depend on that library. This avoids the expressly prohibited `#[path]` inclusion that broke retention R04. E02 and E03 live in `tests/integration/tests/`. No test uses `#[ignore]` or a sleep. Fixed SQL literals, typed binds and isolated per-test migrated databases are used throughout.

### Test matrix

| Finding | Test function | Vector / required result | Path driven | Predicted on T862 | Notes |
|---|---|---|---|---|---|
| E01 | `e01_manual_phone_only` | Phone-only, no conversation email; no resurrection or capture audit after B commits | inbound capture vs portal delete | RED | Zero-field UPDATE path; barrier A after vault read |
| E01 | `e01_manual_existing_email` | Existing old conversation address removed; stale replacement must not reappear | same | RED | Old audit retained, no new audit |
| E01 | `e01_manual_no_conversation_email` | Contact has name/page email but no conversation email; stale capture must not appear | same | RED | Check retained phone and cleared vault fields |
| E01 | `e01_retention_phone_only` | Phone-only, eligible old jobless request | inbound capture vs real request purge handler | RED | Zero-field UPDATE path |
| E01 | `e01_retention_existing_email` | Old conversation address, eligible old jobless request | same | RED | Old audit retained |
| E01 | `e01_retention_no_conversation_email` | Vault name/page email but no conversation address; eligible old request | same | RED | Both readers empty |
| E01 | `e01_manual_fresh_message` | Committed delete then real new intake request and fresh cued message; both readers return new value | portal delete, receive_text, capture | GREEN | Positive control, not a served provider-auth test |
| E01 | `e01_retention_fresh_message` | Eligible purge then real new intake request and fresh cued message | request purge, receive_text, capture | GREEN | Same positive control |
| E02 | `e02_prose_fresh` | Contractor prose with angle-bracket mailbox; false, no row/audit | bare keep in caller transaction | RED | Exact ruling vector |
| E02 | `e02_prose_existing` | Same, with Zelda address; false, identical row/seal/audits | same | RED | Existing value preserved |
| E02 | `e02_display_name_fresh` | Display name plus angle-bracket mailbox; false, no row/audit | same | RED | Exact ruling vector |
| E02 | `e02_display_name_existing` | Same, existing address | same | RED | Existing value preserved |
| E02 | `e02_two_addresses_fresh` | Two literal addresses, second inside brackets; false, no row/audit | same | RED | Exact ruling vector |
| E02 | `e02_two_addresses_existing` | Same, existing address | same | RED | Existing value preserved |
| E02 | `e02_trim_and_lowercase_literal` | Trimmed mixed-case literal stored lowercase; one row/audit | same, pick-code read | GREEN | Positive control |
| E03 | `e03_concurrent_first_store` | A uncommitted first store, B same address waiting; after both commit A's row/seal survives, one audit | two bare keep transactions | RED | Unique-key wait today; lifecycle-lock wait acceptable after fix |
| E03 | `e03_concurrent_same_replacement` | Seed old; A and B replace with same new value; A's row/seal survives, one additional audit | same | RED | Exactly two total audits |
| E03 | `e03_sequential_same_address` | Sequential repeat retains ID/seal and one audit | bare keep and pick-code read | GREEN | Idempotence control |
| E03 | `e03_different_address_replaces` | Sequential different address replaces row ID and adds exactly one audit | same | GREEN | Legitimate replacement control |

## Ordering proof and caveats

**E01.** Two application-role worker sessions A and B, plus migration-role advisory controller/observer sessions in the same isolated database. Seed a real vault contact, homeowner and jobless request closed 200 days ago (past the 180-day cutoff, no jobs/holds). An optional old conversation email is stored using the real inbound reader. The third variant has an ordinary vault name/page email but no conversation email. Install a database-local BEFORE INSERT trigger on `ops.audit_log` restricted to `vault_read.messaging.inbound`; it takes the fixed two-integer transaction advisory key `(862,101)`, which the controller holds. `vault::read_audited` opens the contact before calling `audit_read`, so A reaching this trigger proves it has already read the contact and has not yet reached conversation-email capture. `pg_blocking_pids` identifies the exact A PID waiting on the controller; no sleeps. B invokes and commits `delete_her_data` or runs `run_request_purge` (the jobless-request scheduled retention handler, not direct `purge_contact`). On the branch, B can commit while A is paused. Assert zero conversation rows before releasing A and then assert no resurrection, no added capture audit, both readers return None, and phone retained/other vault fields cleared. The expected RED is at the final lifecycle assertion, not a timeout or setup error.

The CR report permits either correct order: if a fixed implementation takes the fence before the audited read, B may instead be observed waiting on A. In that case release the test gate, await both calls, require no row and both readers empty; allow at most one additional capture audit (a pre-delete write, not a post-delete write). **BLOCKED (conditional on fix placement):** the strict delete-first stale-generation vector cannot be forced by this trigger if the fix takes the fence before the audited read. Add a narrow test-only hook immediately after the authorized message's generation snapshot and before acquisition of any retention/homeowner/contact lock, then pause A, commit B, resume A and assert zero new capture audit. Do not expose a production bypass or forcibly release a real fence. The source carries the same `// BLOCKED:` note. If the fix deliberately returns a new typed stale-generation result instead of successfully scrubbing without capture, update the driver's result expectation to that explicitly documented result; the branch currently has no such result. The test is scoped to the public privacy entry, with a genuine new intake request for the positive control, not full provider authentication. The existing R03 photo race is a separate mandatory acceptance target (not copied or edited).

**E03.** A starts a caller transaction and invokes the actual keep API. Before A commits, save its row ID and ciphertext; B enters its own transaction using a separate connection and calls keep. The observer checks B's exact PID is blocked by A, which today happens on the upsert after B's nonlocking read; after a fix it may happen at the lifecycle fence before the equality read. Commit A, await B, compare final row/seal and ordered capture audit subjects to A's row. No reliance on scheduler timing. The old-row variant checks one additional audit rather than just final unique-row count. Identical-address failure should be the final comparison, not the barrier timeout.

**E02.** Each invalid vector is a separately migrated database, so a failing first case cannot mask the others. Capture audit subject IDs are filtered by actor/contact, action and subject kind. Existing rows compare ID and ciphertext, not plaintext. Positive read checks use boolean assertions, not value-bearing assertion messages. The future T892/T878 caller is absent in this snapshot; served-stage validation is an additional acceptance when it lands, not something this draft claims to test.

## External items verified in the supplied repo

All paths below relative to checkout root. Third-party APIs are confirmed by existing fixture usage and declared pinned dependencies; vendored crate sources are not included, so exact upstream implementation lines cannot be provided from this package.

| External item / SQL surface | Source evidence |
|---|---|
| `askhava_core::api::MIGRATOR`, `#[sqlx::test(migrator = ...)]` | `app/core/src/api.rs:18`; `app/core/src/db.rs:27`; `tests/integration/tests/conversation_email.rs:130-131` |
| `Claimed` fields `id`, `kind`, `payload`, `attempts` | `app/core/src/api.rs:47-51`; `app/core/src/tasks.rs:105-114`; `tests/integration/tests/retention_purge_races.rs:133-148` |
| `NewContact` fields and `Default`; `Vault`, `Vault::new`, `store_contact` | `app/privacy/src/api.rs:49-52,83-87`; `app/privacy/src/models.rs:325-338`; `app/privacy/src/vault.rs:63,77-93,383-400`; `tests/integration/tests/conversation_email.rs:52-65` |
| `InboundWords`, inbound result `text`, `ScrubbedText::as_str` | `app/privacy/src/api.rs:65-69`; `app/privacy/src/reader.rs:31-40,57-62`; `app/privacy/src/scrub.rs:505`; `tests/integration/tests/conversation_email.rs:40-45,68-73` |
| `read_inbound_for`, ordering relative to audited contact read/capture | `app/privacy/src/api.rs:76`; `app/privacy/src/scrub_context.rs:40-69`; `app/privacy/src/vault.rs:644-667,672-690,711-739`; `app/privacy/src/models.rs:242` |
| `CONVERSATION_EMAIL_STORED`, `ConversationAddress::into_secret`, `keep_conversation_address` | `app/privacy/src/api.rs:30-33`; `app/privacy/src/conversation_email.rs:36,71-78,189-199,205-247`; `tests/integration/tests/conversation_email.rs:224-241` |
| `read_conversation_for_pick_code`, `read_own_conversation_email`, proof mint | `app/privacy/src/conversation_email.rs:257-290`; `app/privacy/src/api.rs:169-180,215-224`; `app/server/src/lib.rs:3189-3192`; `tests/integration/tests/conversation_email.rs:75-89`; `app/server/tests/homeowner_portal_route.rs:431-438` |
| `delete_her_data`, `DELETE_CONFIRMATION`, caller commit and purge internals | `app/portals/src/api.rs:131`; `app/portals/src/data_download.rs:384-424`; `app/privacy/src/api.rs:58-63`; `app/privacy/src/purge.rs:47,398-448,461-479`; `docs/handoff/drafts/TESTS-RETENTION/retention_r03_photo_write.rs.txt:213-219` |
| `REQUEST_PURGE_KIND`, `run_request_purge`, eligibility and lock order | `app/intake/src/api.rs:120-123`; `app/intake/src/purge.rs:55-57,87-154,187-254,393-420`; `app/privacy/src/purge.rs:76-85`; `app/intake/src/models.rs:645`; `tests/integration/tests/retention_purge_races.rs:81-148` |
| `receive_text`, `TextIn`, `Handled.conversation`, `rules::{Inbound, Settings}` | `app/intake/src/api.rs:151-159,187`; `app/intake/src/service.rs:59-69,81-85,284-310`; `app/intake/src/rules.rs:31-53`; `tests/integration/tests/retention_purge_races.rs:184-201` |
| `askhava_integration::set_app_role`; explicit `SET ROLE askhava_app` and pool after_connect | `tests/integration/src/lib.rs:17-29`; `tests/integration/tests/retention_purge_races.rs:59-77` |
| `privacy.contact` and `privacy.conversation_email` columns, FK, unique key, grants | `migrations/0036_privacy_vault.sql:21-34`; `migrations/0218_privacy_conversation_email.sql:15-24`; `tests/integration/tests/conversation_email.rs:110-116` |
| `ops.audit_log` actor/action/subject fields, append-only; audit API insert and stream | `migrations/0021_ops_audit.sql:16-31`; `app/ops/src/service.rs:29-49`; `app/ops/src/api.rs:163-168` |
| `intake.homeowner`, `intake.conversation` columns, constraints, fixture | `migrations/0053_intake_tables.sql:20-25,35-49`; `tests/integration/tests/retention_purge_races.rs:81-130` |
| SQLx `PgPool`, `PgConnection`, `Uuid`, `Acquire::begin`, transaction commit, query/query_as/query_scalar/bind/fetch/execute, `PgPoolOptions::after_connect` | `Cargo.toml:47`; `tests/integration/tests/conversation_email.rs:27-29,110-125,224-241`; `tests/integration/tests/retention_purge_races.rs:35-38,59-98` |
| PostgreSQL `pg_advisory_xact_lock`, lock observation | `app/privacy/src/purge.rs:76-85` (production advisory lock); `tests/integration/tests/retention_purge_races.rs:165-181` (database lock observation precedent). New test-local `pg_backend_pid()`, `pg_blocking_pids(int)`, two-int advisory overload and PL/pgSQL trigger are PostgreSQL primitives; no vendor manual included, not executed here. |
| Tokio spawn/timeout/select/yield_now; Duration | `Cargo.toml:38`; `docs/handoff/drafts/TESTS-RETENTION/retention_r03_photo_write.rs.txt:162-195`; `tests/integration/tests/retention_purge_races.rs:207-224`; see dependency line (new select/yield uses standard Tokio APIs). |
| `base64::Engine`, `STANDARD`, `SecretString`, `ExposeSecret`, `Timestamp::now`, `serde_json::json` | `Cargo.toml:45,48,62,70`; `tests/integration/tests/conversation_email.rs:22-26,52-56,75-89`; `tests/integration/tests/retention_purge_races.rs:29-34,133-148,184-201` |
| Target crate dependencies (no new dependencies) | `app/server/Cargo.toml:13-52`; `tests/integration/Cargo.toml:9-47` |

## Overseer run instructions

Run on the unchanged T862 branch using the repository's existing migration role and PostgreSQL 16 configuration (`DATABASE_URL`; offline SQLx metadata as required by the project). Do not install production schema changes to make the tests pass. From the checkout root:

```sh
rustfmt --edition 2024 app/server/tests/fence_e01_lifecycle.rs tests/integration/tests/fence_e02_literal.rs tests/integration/tests/fence_e03_idempotence.rs
cargo test -p askhava-server --test fence_e01_lifecycle -- --test-threads=2
cargo test -p askhava-integration --test fence_e02_literal -- --test-threads=2
cargo test -p askhava-integration --test fence_e03_idempotence -- --test-threads=2
```

Capture actual compiler diagnostics and named outcomes separately; setup/timeout failures are not evidence of the findings. After the stage-6 fence fix, run all three targets again, plus `retention_r03_photo_write` (existing R03 acceptance), existing `conversation_email` tests, and the retention purge regression suite. The supplied retention log reports R03 delete-before-photo-commit RED and photo-before-delete GREEN on d808b92; these are inherited results, not a rerun here. If any positive control fails, investigate before using the suite as a gate. Gate C requires the E01/E03/R03 fix and all intended tests green; E02's future stage-5 caller remains separately required by ruling 2.
