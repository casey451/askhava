# verify-2 results (base origin/main 90ceb774d, PG16, rust 1.99)

## A1: T736 + T760 (applied cleanly)
- intake_follow_up_joins 7/7 pass; intake_also_coverage 3/3 pass; askhava-intake --lib 899/899.
- clippy -D warnings (intake, integration, all targets): clean.
- fmt --check: FAIL (3 files): app/intake/src/order_dispatch.rs:824 (open_job call), tests/integration/tests/intake_also_coverage.rs:251, intake_follow_up_joins.rs:246. Draft bug (cosmetic; NOTES said manual wrapping).

## A2: T899 + T906 (applied cleanly)
- under_13_purge_sender 23/23; under_13_purge 6/6; under_13_purge_complete 1/1; line_close_paths 10/10; intake --lib 899/899; ops --lib 0 tests.
- age_stop_races 13/14 (deterministic: 3 runs at 2 threads, 1 run single-thread). FAIL: td_int_65_an_order_dispatch_reply_waiting_on_the_stop_queues_nothing, settled() age_stop_races.rs:186 answers==0 got 1.
  Cause: production draft gap. The reply blocked on the stop then runs replies.rs::in_request -> conversation::hear, which inserts an intake_answer ('heard','msg') on the request the stop already closed and purged. T906 only rechecks in begin_job. Reverting the fixture to the old LEAK first message (and dropping the new zero-link baseline assertion) gives the same failure, so not caused by the fixture change.
- clippy clean (intake, ops, integration). fmt --check FAIL: intake/src/api.rs:46, conversation.rs:379,444,475, and ~60 hunks across tests under_13_purge_sender.rs and age_stop_races.rs (whole files not rustfmt-formatted).

### Assertion audit (S1 T899/T906 test files vs IMPL-N drafts; IMPL-N is a strict superset of TESTS-1 versions, nothing removed vs TESTS-1)
T899 under_13_purge_sender.rs (3 changes, no assert/assert_eq/expect line removed or edited):
1. td_int_62_a_request_closed_by_closing_still_purges: `text(who, "CLOSE", 10)` -> `text(who, "CLOSE ALL", 10)` (input only).
2. F21 td_int_62_f21_...: `let j = job(&mut db, a, "plumbing", 1).await;` -> `let j: Uuid = sqlx::query_scalar("SELECT job_id FROM intake.request_job WHERE conversation_id = $1").bind(a).fetch_one(&mut *db).await.expect("first job");` (new expect; reads existing job instead of creating one).
3. td_int_62_help_with_an_age_stops_...: `use askhava_messaging::api::keyword;` -> `use askhava_messaging::api::{detect_opt_out, keyword as help_keyword}; let keyword = |words| help_keyword(words).map(|_| ()).or_else(|| detect_opt_out(words).map(|_| ()));` Asserts `keyword("help, I'm 12").is_none()` and `keyword(words).is_some()` for HELP/STOP are textually unchanged but now test a union classifier (is_none is slightly stronger, is_some for STOP now satisfied by opt-out detector).
T906 age_stop_races.rs (no existing assert/assert_eq/expect line removed or value changed; additions only):
1. request(): `text(who, LEAK, minute)` -> `text(who, "plumbing", minute)`; `got.conversation.expect("request")` now bound to `req` plus NEW `assert_eq!(count(... request_job ...), 0)`.
2. Two closer tests: `"CLOSE"` -> `"CLOSE ALL"` at minutes 10 and 11.
3. Trigger rewrite: t906_config (last_n, last_status) -> (last_n); old nested-UPDATE refuse trigger replaced by statement trigger t906_count (advisory lock at last attempt) + row trigger t906_refuse; new fn last_move() with `assert!(Instant::now() < deadline, ...)` and `assert_eq!(moved.rows_affected(), 1)` plus expects.
4. run_out(): added `pool` param; NEW `assert_eq!(total, 1)` job count; peer joined via finish().
5. Six td_int_65_* tests: signature `(mut db: Db)` -> `(pool: PgPool)` with `pool.acquire()`; existing assertions unchanged.
Test deletions: none.

## B
- T982: applies, builds. askhava-server --lib 40/40, owner_o01_csv_export 4/4 pass; clippy clean; fmt clean. (Full server integration run aborted as too long; not needed.)
- T296: applies, askhava-ai --lib 39/39, clippy clean, fmt clean.
- T298: applies (Cargo.lock adds tracing-subscriber dev-dep; fmt/clippy clean). askhava-adapters --lib 80/80, askhava-core --lib 56/56, clippy clean, fmt clean.
- T934: applies, askhava-intake --lib 1015/1015, clippy clean, fmt clean.
- docs hunks (decisions.md etc.) all applied cleanly.
Environment note: disk briefly hit 0 MB free during T982 clippy; incremental dir removed; no test affected.
