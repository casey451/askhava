# TESTS-BSAC — CR-BSAC regression handoff

**Status: uncompiled test-first drafts.** Four new Rust files, 27 named tests: 15 intended to run on the supplied main without a production change, 12 B04 tests blocked on a non-spawning production-command seam. B02's six limit/race tests are provisional pending a threshold ruling and use real wall time (see below). No production files, existing tests, manifests, specs or migrations changed. All data is synthetic. Only the supplied package was used.

**Predictions, not results:** 20 RED and 7 GREEN across all vectors *if* the missing B04 seam is exposed without changing existing behavior and B02's portal cap policy is accepted. Of the 15 intended main tests, 11 predicted RED and 4 GREEN. Cargo, rustc, rustfmt and PostgreSQL binaries are unavailable in this environment. Nothing has been compiled, formatted with rustfmt, or executed. Some helpers may exceed 50 lines after formatting; clean up before merge, retaining the assertions. No claim of CI, PostgreSQL, clippy or main baseline success.

## Files and integration

Paths relative to `repo/`:

- `tests/integration/tests/bsac_b01_replay_hold.rs` — real `recovery::api::replay`, app-role worker registry and direct send claim path, counted non-deduplicating fake carrier.
- `app/server/tests/bsac_b02_code_send_limits.rs` — actual assembled router, real pre-session CSRF and trusted IP header, loopback Verify counter, independent sessions, barrier races.
- `tests/recovery/tests/bsac_b03_restore_grants.rs` — actual monthly restore into a disposable PG16 cluster plus real monthly handler/result record.
- `app/recovery/src/tests/bsac_b04_command_args.rs` — blocked unit module draft, not an auto-discovered integration target; leave unregistered until the seam is available. Do not silently skip or mark ignored; record it as blocked until executable.

## Matrix

| Finding | Test fn | Requirement / vector | Path driven | Predicted main | Notes |
|---|---|---|---|---|---|
| B01 | `ambiguous_rows_never_reach_sender_even_after_second_replay` | OPS-017/019, D-2764, D-4005; two ambiguous rows and unmatched control | replay → end pause → registry `messaging.send_due` → fresh app pool → replay → worker | RED | Counts submissions by body, no dedupe; both ambiguous IDs reported on first replay; independent unmatched row must send exactly once. |
| B01 | `ambiguous_rows_cannot_be_claimed_directly` | OPS-017; claim path defense in depth | replay → `messaging::api::send_checked` | RED | Two direct attempts, no accepted submission permitted. |
| B01 | `unique_match_marked_and_unmatched_row_sends` | TD-OPS-04; unique match, proven unmatched | replay → worker | GREEN | Unique row sent in DB with zero carrier attempts; unmatched row sends once. |
| B02 | `normal_send_reaches_verify` | SEC-014 permitted number step | GET/POST `/request` → `ChatParts` → intake → Verify HTTP | GREEN | Both canonical spellings permitted below cap. |
| B02 | `opted_out_number_never_reaches_verify` | CON-035 negative control | public suppression API → POST `/request` | GREEN | Same vault keys as route; zero Verify attempts. |
| B02 | `canonical_phone_cap_precedes_provider_call` | SEC-014 destination cap across fresh sessions/IPs | POST `/request` number → Verify | RED (provisional) | Existing portal cap alias; alternate spelling at boundary; other number control. |
| B02 | `ip_cap_precedes_provider_call` | SEC-014/040 trusted-client IP cap | POST `/request` number → Verify | RED (provisional) | Different numbers, same client; different client control; shared socket peer. |
| B02 | `final_phone_permit_left_first` | SEC-014 atomic final permit | two simultaneous number POSTs | RED (provisional) | Barrier, left-polled first; distinct IPs, same phone. |
| B02 | `final_phone_permit_right_first` | SEC-014 atomic final permit | two simultaneous number POSTs | RED (provisional) | Barrier, right-polled first; separate test DB. |
| B02 | `final_ip_permit_left_first` | SEC-014 atomic final IP permit | two simultaneous number POSTs | RED (provisional) | Barrier, different numbers, one IP. |
| B02 | `final_ip_permit_right_first` | SEC-014 atomic final IP permit | two simultaneous number POSTs | RED (provisional) | Reverse poll order, separate test DB. |
| B03 | `status_history_delete_fails_restore_and_monthly_record` | OPS-051 DELETE omitted table | `test_restore` + registered monthly worker | RED | Grant as migration role; direct `Grant` plus failed monthly row. |
| B03 | `job_facts_update_fails_restore_and_monthly_record` | OPS-051 UPDATE omitted table | same | RED | Verify effective grant on source; clean pre-grant restore. |
| B03 | `audit_log_truncate_fails_restore_and_monthly_record` | OPS-051/core append-only TRUNCATE | same | RED | Already inventoried table, tests missing privilege kind. |
| B03 | `clean_migrated_source_passes_restore_and_monthly_record` | OPS-013 clean control | same | GREEN | Fresh successful export record, correct owners, no leftover DBs. |
| B04 | `export_plain_query_password_is_safe` | SEC-001/052 `?password=` | export command builder | BLOCKED; RED after seam | No subprocess; sentinel absent from argv or fixed rejection. |
| B04 | `export_encoded_query_password_is_safe` | SEC-001/052 encoded parameter name | export command builder | BLOCKED; RED after seam | `%70assword` variant. |
| B04 | `export_combined_password_is_safe` | SEC-001/052 conflicting credentials | export command builder | BLOCKED; RED after seam | Both sentinel values must be absent from argv. |
| B04 | `export_userinfo_only_in_child_env` | SEC-052 userinfo control | export command builder | BLOCKED; GREEN after seam | Decoded PGPASSWORD; retained sslmode. |
| B04 | `monthly_plain_query_password_is_safe` | SEC-001/052 `?password=` | monthly restore command builder | BLOCKED; RED after seam | Explicit throwaway database override. |
| B04 | `monthly_encoded_query_password_is_safe` | SEC-001/052 encoded parameter name | monthly restore command builder | BLOCKED; RED after seam | Same. |
| B04 | `monthly_combined_password_is_safe` | SEC-001/052 combined credentials | monthly restore command builder | BLOCKED; RED after seam | Same. |
| B04 | `monthly_userinfo_only_in_child_env` | SEC-052 userinfo control | monthly restore command builder | BLOCKED; GREEN after seam | Same. |
| B04 | `drill_plain_query_password_is_safe` | SEC-001/052 `?password=` | operator drill pg_restore command builder | BLOCKED; RED after seam | Inert dump and tool paths. |
| B04 | `drill_encoded_query_password_is_safe` | SEC-001/052 encoded parameter name | operator drill command builder | BLOCKED; RED after seam | Same. |
| B04 | `drill_combined_password_is_safe` | SEC-001/052 combined credentials | operator drill command builder | BLOCKED; RED after seam | Same. |
| B04 | `drill_userinfo_only_in_child_env` | SEC-052 userinfo control | operator drill command builder | BLOCKED; GREEN after seam | Same. |

## Ambiguities, blocked vectors, and acceptance decisions

### B01 — real path and durable hold

- `app/recovery/src/replay.rs:265–279`, `app/messaging/src/models.rs:405–417`, `app/messaging/src/outbox_sender.rs:257–293`: the first replay's report is asserted before the worker. Fake carrier records every invocation, not the provider's accepted/deduped set. The historical listing is intentionally immutable and separate from later attempts; any later attempt is forbidden regardless of fake log behavior. Use the unmatched control to rule out an inert sender. The second replay is run on a reopened app pool with a later manual instant. On red main, first-round sends can make the second round vacuous, which is why first-round attempts are captured and asserted independently. Do not require a repeated ambiguity report if the repaired durable state already excludes those rows. Do not assert a particular new hold status spelling.
- Consent is seeded using static literal SQL with binds in the integration crate, with real open job creation/transition and `intake.request_job` links; the fixture does not fake any send, claim or replay service. `app/messaging/src/service.rs:124–135,296–299` currently accepts the open-request relation from the caller and does not itself join the jobs state. The fixture deliberately avoids exploiting that shortcut. The owner texting and all switches use `ops::api::set_switch`; these are not simulated line suspensions. See `tests/integration/tests/outbox_sender.rs` and `app/recovery/src/tests/replay_ids.rs` for the base harnesses. No new private production APIs are needed.
- Direct claim test allows the repair to refuse with a new explicit error or `Ok(None)`; no provider attempt may occur. If a direct-call fixture returns an unrelated DB error on main, diagnose that first. No independent operator-adjudication release test or replay/ordinary-worker overlap is supplied; not part of the quoted B01 regression vector. The refused-match branch shares the suggested policy but is not separately reproduced by this suite.

### B02 — policy and clock ruling needed

- `app/portals/src/limits.rs:34–36` exports `CODE_SENDS_PER_IP` (10/hour) and `CODE_SENDS_PER_NUMBER` (5/Arizona day). `app/portals/src/api.rs:181–182` re-exports them; `app/intake/src/limits.rs:62–73` exposes `Limit.max`. The number cap's comment is specifically portal Verify/PICK-055. `docs/spec/security.md:18` requires per-phone/IP code-send limits but does not set a separate web-chat number. `app/intake/src/web_chat.rs:622–649` has no configured web-chat send cap. Do not silently declare the portal quotas approved for this path. The draft aliases the existing values as `WEB_CHAT_CODE_SENDS_PER_NUMBER` and `WEB_CHAT_CODE_SENDS_PER_IP`, so main can run without a new API and the reviewer can establish a provisional reproduction. **BLOCKED final numeric acceptance:** approve reuse of those actual named caps, or add and export web-chat-specific constants with those names from the owning layer and replace the aliases. Do not choose new numbers from this test.
- `app/site/src/chat.rs:410,480,509` uses `Timestamp::now()` directly, and `app/server/src/lib.rs:642–646` / `chat_routes` does not accept a clock. **BLOCKED fixed-time route proof:** current executable drafts deliberately drive real guard, actual `ChatParts`, actual intake and recording Verify. A caller-supplied `Arc<dyn Clock>` through the actual route is required for deterministic window tests; once added, fix the clock away from hour/day boundaries. Until then run well inside a window, and do not interpret an unexpected extra provider call during a rollover as a proven bug. No sleep or external provider.
- Barrier races run both first-poll orderings in separate databases. They prove a simultaneous submission outcome if the runtime executes them as intended; first-poll order is NOT a guaranteed ordering of DB permit acquisition. A test of a particular winner needs a seam or observed database lock; neither exists for this missing limiter. Assert the exact pre-race count before releasing the barrier, then one final call. If the final policy has a mandatory resend interval independent of the per-day cap, the sequential phone setup must use the injected clock to space sends within the same budget window. The canonical spelling control prevents a formatting rejection from masquerading as a phone-cap denial.
- Test fixture assumes chosen thresholds fit 100 reserved fake numbers and documentation IP range. The cap values currently imported fit. No missing-IP behavior or window-reset test is claimed. Existing app provider stand-in accepts all sends, so production provider-side rate limits are not established.

### B03 — throwaway only

- `app/recovery/NOTES.md:19–20` and `tests/recovery/tests/export_restores.rs` prescribe source migration as `askhava_migrator`, isolated PG16 initdb target, role bootstrap and drop. The test source is an unmigrated SQLx disposable DB; the only database GRANT identifier is PostgreSQL's own `current_database()`, quoted with `%I` in a fixed SQL DO block. No dynamic Rust SQL, `AssertSqlSafe`, or production data. All GRANT variations use static strings. Use only a dedicated role-bootstrapped test cluster, never a production URL. The existing test harness's free-port selection and `runuser` root setup assumptions remain.
- `app/recovery/src/restore.rs:58–64,338–352` misses the two tables and checks only UPDATE/DELETE. `app/core/CLAUDE.md:17` extends the contract to TRUNCATE; `docs/spec/ops-recovery.md:55` explicitly names UPDATE/DELETE. TRUNCATE coverage follows the stricter existing contract rather than inventing a new one. The source grant is verified before dumping, and each defect scenario runs a clean restore first. The monthly worker is not replaced by an isolated `check_restored` unit test. Its synthetic successful export record satisfies D-4835 so a red is not just missing export metadata. Both direct result and monthly result are collected before the combined assertion.
- Full inventory consistency, other privilege types and production backup-role ACLs are not independently proven; add inventory coverage if the fix extends the scope. No deliberate change to source ownership beyond the forbidden grant.

### B04 — required non-spawning seam

- `app/recovery/src/backup.rs:149–160` has private `dump_command`; `app/recovery/src/restore.rs:192–219` has private `tool_command` which also invokes tool discovery (itself spawns `--version`); `app/recovery/src/service.rs:118–145` constructs then runs the operator command in one private function. No existing public no-spawn path covers all three. `pg_tool` is not the requested seam. Do not use `#[path]` on these modules or reimplement the sanitizer in a test: those would not establish that the actual production commands are safe.
- **BLOCKED:** this test-only file lives in `app/recovery/src/tests/` and is intentionally not yet registered. Proposed API (names chosen for the draft, not present on main):

```rust
pub fn build_dump_command(program: &Path, url: &SecretString)
    -> Result<Command, RestoreError>;
pub fn build_monthly_command(program: &Path, url: &SecretString, database: Option<&str>)
    -> Result<Command, RestoreError>;
pub fn build_drill_command(program: &Path, url: &SecretString, dump: &Path)
    -> Result<Command, RestoreError>;
```

Expose through `recovery::api` (or adapt the three call sites to the equivalent approved public API), have production call the same builders, and only then register `mod bsac_b04_command_args;` in `app/recovery/src/tests/mod.rs`. The export currently returns `RecoveryError`; the proposed common seam returns `RestoreError` with production-specific mapping. This is a test seam proposal, not an implementation or mandate to change the runtime error taxonomy. If the fix instead preserves the export's original error type, adapt the test wrapper to map its fixed settings code to the common rejection contract. First extract the seam **without fixing the sanitizer**, run the 12 tests to obtain main red/green evidence, then fix. No child, not even a version probe, should run from these tests. Never copy a production credential or path into a test.
- `sslmode=require` is the selected non-secret positive option; if the approved strict allowlist deliberately rejects it, obtain an explicit settings ruling and change the control to an approved nonsecret option, not to an untested absence of any query. Combined credentials can be rejected or safely normalized for the regression assertion; smallest fix in review recommends rejecting conflict. `Command::get_envs` inspects explicit environment edits, not whether the inherited environment was cleared. Existing backup environment test continues to cover inheritance. No claim that this module independently tests `env_clear` or libpq's full query grammar.

## Run on unchanged main first

Copy only the three auto-discovered integration test files to their exact paths; keep B04 unregistered until the extraction above. Use the repo's pinned toolchain (`rust-toolchain.toml`: 1.99.0), PostgreSQL 16, test role bootstrap, offline SQLx metadata and isolated test database configuration as the existing CI uses. The recovery target also requires `initdb`, `pg_ctl`, `psql`, `pg_dump`, `pg_restore`, and `runuser` if root. Do not point `DATABASE_URL` or a restore tool at live or staging customer data. First format the supplied Rust files (including blocked draft separately) using pinned rustfmt, and inspect function lengths.

```sh
# from repo; isolated DB environment only
cargo test -p askhava-integration --test bsac_b01_replay_hold --no-run
cargo test -p askhava-server --test bsac_b02_code_send_limits --no-run
cargo test -p askhava-recovery-tests --test bsac_b03_restore_grants --no-run
cargo test -p askhava-integration --test bsac_b01_replay_hold -- --test-threads=1
cargo test -p askhava-server --test bsac_b02_code_send_limits -- --test-threads=1
cargo test -p askhava-recovery-tests --test bsac_b03_restore_grants -- --test-threads=1
# Only after the behavior-preserving B04 seam and registration:
cargo test -p askhava-recovery bsac_b04_command_args -- --test-threads=1
```

Run each target independently, not one workspace command that stops on the first compile error. Capture exact test names and full failure assertions; if fixtures fail before the target assertion, repair fixture and rerun rather than count that as defect reproduction. If all controls pass and red assertions reproduce, turn them into acceptance tests in the fix tasks. Then rerun all four targets, the original worker/route/recovery controls, architecture checks, and the full project gate. A fix is not accepted simply because the test compiles or an operator sees a warning.

## Reconsidered findings

Static reread of the supplied snapshot does not retract B01–B04. B02's threshold and clock are acceptance-design blockers, not evidence that an application quota already exists. B04's missing seam is a testability blocker, not evidence that query credentials are sanitized. B03's TRUNCATE vector comes from the existing broader append-only contract. Production exploitability, actual vendor quotas, deployed database URLs and main runtime behavior remain unverified. No fix code or modifications to existing tests are included.
