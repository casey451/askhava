# TESTS-R04-FIX — R04 replacement

**Verdict: SOURCE-CHECKED replacement; compile/run pending.** The reported 59 errors arose from nested inclusion of the server crate root. This replacement links the actual server library and uses only public APIs. No production files, manifest, migration or SQLx cache edits are required by this draft.

## Install and verify

Copy `repo/app/server/tests/retention_r04_jobless_text.rs` to the same repository-relative path (without the enclosing `repo/` when already at the repository root). Remove the failed old copy from `tests/integration/tests/` if installed; do not leave both copies in the tree. Run from the repository root using the existing migrated SQLx test environment and pinned toolchain:

```sh
rustfmt --edition 2024 --check app/server/tests/retention_r04_jobless_text.rs
cargo test -p askhava-server --test retention_r04_jobless_text --no-run
cargo test -p askhava-server --test retention_r04_jobless_text -- --test-threads=2
```

Expected baseline: one RED (only at final expiry assertion), one GREEN. Any fixture, registry or day-180 failure is a harness failure or separate defect, not evidence for R04. After an approved R04 fix both should pass. The input's reported results for R01–R03/R05/R06 are not reruns by this reviewer.

## Vector table

| Test fn | Vector | Path driven | Predicted baseline | Notes |
|---|---|---|---|---|
| `r04_jobless_text_expires` | Real `plumbing` first text; no job or request_job link; synthetic closure at open; day 180; day 1097 | `receive_raw_reply` → real worker registry → `jobs.purge_sweep` → request sweep → due purge handlers | RED | Day 180 name/email cleared, text unchanged; day 1097 text/answer counts should be zero, consent and conversation preserved. |
| `r04_fresh_draft_kept` | Same real first text; one minute later, still jobless | Same intake and actual daily worker sweep | GREEN | Descriptions, answers, consent and contact preserved. |

## Why the server test target

The intake entry is public: `app/intake/src/replies.rs:158–172`, exported in `app/intake/src/api.rs:129–130`; the inbound route calls it at `app/server/src/inbound_text.rs:841`. The full composition is not a dependency of `askhava-integration` (`tests/integration/Cargo.toml:12–49`). Testing only `sweep_requests` or hand-registering today's contact handler would not exercise new task registrations introduced by a retention fix. The server test package already uses `askhava_server::{offdb_stream::OffDbStream, worker_registry}` in `app/server/tests/email_provider_workers.rs:32,118–135`. All required dependencies are already present in `app/server/Cargo.toml:13–53`. No `#[path]` includes.

Reviewed passing-draft harnesses R03, R05 and the existing `tests/integration/tests/retention_purge.rs` and `job_answers_reader.rs`, along with `intake_order_flow.rs:54–89` and the server pool in `app/server/tests/web_chat_stops.rs:515–529`. SQL uses static literals; admin pool only observes and synthetically closes the request or isolates the audit task. Real intake and all workers use `askhava_app`. Only the preexisting offdb audit task kind is suppressed, rather than all fixture tasks, so a newly added expiry task is not accidentally disabled. The daily sweep must really complete at both checkpoints. No service network calls are needed. The original `plumbing` text is explicitly recognized by `app/intake/src/matching.rs:45,53`; `opens_job` requires more than two words unless emergency (`app/intake/src/rules.rs:326–332`). The comparable existing held-first-text test uses `water heater` (`tests/integration/tests/intake_boundary_count.rs:450–468`).

## External API ledger (paths relative to repository root)

Every repository API used in the test is listed below; third-party definitions are not vendored, so their source references are existing usage examples, not claims about upstream definition line numbers.

| Item | Definition or existing usage |
|---|---|
| `Clock`, `Clock::now` | `app/core/src/clock.rs:35–37,85–88`; export `app/core/src/api.rs:14–17` |
| `ManualClock`, `new`, `advance` | `app/core/src/clock.rs:60–82`; same export |
| `MIGRATOR`, `#[sqlx::test(migrator = "MIGRATOR")]` | `app/core/src/db.rs:27`; export `app/core/src/api.rs:18`; `app/server/tests/web_chat_stops.rs:515–516` |
| `NewTask::new` | `app/core/src/tasks.rs:74–99` |
| `enqueue` | `app/core/src/tasks.rs:180` |
| `WorkerId::new` | `app/core/src/tasks.rs:118–132` |
| `claim` | `app/core/src/tasks.rs:201–224` |
| `Claimed.kind` | `app/core/src/tasks.rs:105–113` |
| `Lease::WORKER`, `Lease.length` | `app/core/src/tasks.rs:137–149` |
| `Registry`, `Registry::run` | `app/core/src/tasks.rs:357,391–413`; all task items exported in `app/core/src/api.rs:47–51` |
| `Outcome::Done` | `app/core/src/tasks.rs:154–161` |
| `CoreSettings::from_pairs` | `app/core/src/settings.rs:438,516`; export `app/core/src/api.rs:42–45` |
| `Inbound` and fields; `Settings::default` | `app/intake/src/rules.rs:29–51`; export `app/intake/src/api.rs:182–194` |
| `TextIn` and fields; `Handled.conversation` | `app/intake/src/service.rs:59–89`; export `app/intake/src/api.rs:151–159` |
| `RawReply` and fields; `Reply::Handled`; `receive_raw_reply` | `app/intake/src/replies.rs:83–88,118–123,158–172`; export `app/intake/src/api.rs:129–130` |
| `SWEEP_KIND` | `app/jobs/src/purge_events.rs:28`; export `app/jobs/src/api.rs:48–51` |
| `ConfirmSettings::default` | `app/picks/src/confirm.rs:63–74`; export `app/picks/src/api.rs:102–107` |
| `NewContact` and fields | `app/privacy/src/models.rs:326–337`; export `app/privacy/src/api.rs:45–48` |
| `Vault::new`, `store_contact` | `app/privacy/src/vault.rs:63–81,383–387`; export `app/privacy/src/api.rs:79–83` |
| `OffDbStream::from_settings` | `app/server/src/offdb_stream.rs:73–108`; public module `app/server/src/lib.rs:68` |
| `worker_registry` | `app/server/src/lib.rs:1453–1515` |
| `ops.offdb_stream` SQL literal | `app/ops/src/api.rs:66,148–153` |
| `PgPool`, `PgConnection`, `PgPoolOptions::new`, `max_connections`, `after_connect`, `connect_with`, `connect_options`, `Box::pin`, `sqlx::query!` role-setting pattern, `execute` | `app/server/tests/web_chat_stops.rs:515–529`; runtime `sqlx::query` role equivalent `tests/integration/src/lib.rs:26–29` |
| `PgPool::acquire` | `app/server/tests/email_provider_workers.rs:144` (see also `tests/integration/tests/intake_order_flow.rs:130`) |
| `sqlx::query`, `query_scalar`, `query_as`, `.bind`, `.execute`, `.fetch_one` | `tests/integration/tests/retention_purge.rs:57–72,147–155`; `tests/integration/tests/job_answers_reader.rs:41–65`; `tests/integration/tests/intake_boundary_count.rs:423–445` |
| `PgQueryResult::rows_affected` | `app/privacy/src/purge.rs:399–408` |
| `sqlx::types::Uuid::from_u128`, `Timestamp::from_second`, `SecretString::from`, `base64::Engine::encode`, `STANDARD`, `format!` | `app/server/tests/safe_mode_release_once.rs:63–69,90–109` |
| `SignedDuration::from_hours`, timestamp addition | `app/server/tests/owner_digest_route.rs:87,120`; `tests/integration/tests/purge_sweeps.rs:121–132` |
| `serde_json::json!` | `app/jobs/src/purge_events.rs:147–152` |
| `Path::new`, `join`, `display`, `env!("CARGO_TARGET_TMPDIR")`, `AtomicUsize::new`, `fetch_add`, `Ordering::Relaxed`, `std::process::id`, `std::fs::create_dir_all`, `Arc::new`, `Clone::clone`, array `into_iter`, iterator `map`/`collect`, `to_owned` | `app/server/tests/email_provider_workers.rs:89–123` |
| Standard `Result::expect`, `Option::expect`, `Option::is_some`, `assert!`, `assert_eq!`, `panic!`, `Default`, `Into`, deref coercions and comparisons | Standard Rust language/library; example usage `app/server/tests/email_provider_workers.rs:89–135`, `tests/integration/tests/intake_order_flow.rs:64–89`, `app/intake/src/order_dispatch.rs:269–275`. Standard library source is not in package. |

## SQL observations and source trace

- `intake.conversation`, `intake.consent_record`, `intake.intake_answer`: `migrations/0053_intake_tables.sql:35–74`; `intake.request_job`: `migrations/0213_intake_request_job.sql:7–12`.
- `jobs.job`: `migrations/0031_jobs_state_machine.sql:15–26`; `quotes.job_description`: `migrations/0154_quotes_job_text.sql:17–26`; `privacy.contact`: `migrations/0036_privacy_vault.sql:21–32`; `core.task`: `migrations/0020_core_task_queue.sql:10–25`.
- Real first carrier consent is stored in `app/intake/src/service.rs:299–334`; request-only words and trade reading are stored by `app/intake/src/order_dispatch.rs:260–275` through `app/intake/src/order.rs:176–190` and `app/quotes/src/job_text.rs:86–105`.
- `worker_registry` builds `register_handlers` (`app/server/src/lib.rs:1469`), which registers purge handlers (`:1178`); the daily handler calls job and request sweeps (`:3008–3019`); the request purge dispatch is `:2973–2983`.
- `app/jobs/src/purge_events.rs:147–180` schedules next sweep before scanning; `app/intake/src/purge.rs:345–365` only schedules request contact expiry; `:407–420` only runs its contact decision; `:272–284` deletes answers by real job ownership. Current source has no request-keyed text expiry on this path. `app/privacy/src/purge.rs:397–430` clears contact data, not description/answers.

## Verification limits and policy

Cargo, rustfmt and PostgreSQL clients are absent from the provided execution environment. No external sources or downloaded toolchain used. File was manually formatted and checked for public API references, test names, absence of `#[path]`, `#[ignore]` and `AssertSqlSafe`, literal SQL and function length; actual compilation, formatting and database execution are not certified. Third-party call signatures were checked against repository usages. The proposed request-only expiry duration still needs the product policy ruling described in CR-RETENTION R04. The two requested vectors use existing public seams; no new seam needed to run them. A separate future test of an obsolete timer racing a resumed request requires the fix's generation/anchor contract; not silently claimed covered here. Synthetic closure is deliberate; no claim of real-world abandonment-path coverage. Held-word transfer to a real job is not one of the two requested replacement vectors.
