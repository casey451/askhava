//! The 5-minute health check's alert (T624, D-4280; TD-OPS-44's health-check cases and TD-OPS-08's
//! health case; OPS-004, OPS-023, OPS-029, D-220).
//!
//! A failing check is planted by the test: one waiting task due an hour before the clock, so
//! `/healthz`'s worker-down test fails; deleting it makes the check pass. Each run takes the
//! oldest open `ops.health_check` task's payload from the queue, marks it done and runs it as the
//! handler does (`health_watch::run_payload`), so the chain's carried result is what decides; the
//! restart case runs the registered handler through the queue. All data is fake.

use std::sync::Arc;

use askhava_core::api::{
    Clock, Environment, Lease, ManualClock, NewTask, Outcome, Registry, WorkerId, claim, enqueue,
};
use askhava_ops::api::{HEALTH_ALERT, alerts_to_push};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use sqlx::PgPool;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the health check task is called here")]
mod server;
use server::*;

use health_watch::{CHECK_KIND, HealthRun, SLOT_SECS, run_check, run_payload, schedule};
use healthz::HealthLimits;

/// A 5-minute slot start (fake time).
const START: &str = "2026-11-02T17:00:00Z";
const FIVE: SignedDuration = SignedDuration::from_mins(5);

fn clock() -> ManualClock {
    ManualClock::new(START.parse().expect("time"))
}

/// Plants the failing check: a task due an hour ago that no worker took.
async fn plant_stuck(pool: &PgPool, now: Timestamp) {
    let due = now - SignedDuration::from_hours(1);
    let mut task = NewTask::new("test.health_stuck", json!({}), due);
    task.dedupe_key = Some("test.health_stuck".to_owned());
    let mut conn = pool.acquire().await.expect("conn");
    enqueue(&mut conn, &task).await.expect("stuck task");
}

/// Makes the check pass again.
async fn unstick(pool: &PgPool) {
    sqlx::query("DELETE FROM core.task WHERE kind = 'test.health_stuck'")
        .execute(pool)
        .await
        .expect("unstick");
}

/// Runs the oldest open health check run at the clock's time in `environment`.
async fn run_next(pool: &PgPool, clock: &ManualClock, environment: Environment) {
    let (id, payload): (i64, Value) = sqlx::query_as(
        "SELECT id, payload FROM core.task WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL ORDER BY run_at LIMIT 1",
    )
    .bind(CHECK_KIND)
    .fetch_one(pool)
    .await
    .expect("a queued run");
    sqlx::query("UPDATE core.task SET done_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .expect("done");
    let limits = HealthLimits::default();
    run_payload(pool, environment, &limits, &payload, clock.now())
        .await
        .expect("run");
    clock.advance(FIVE);
}

/// Seeds the chain at the clock's time.
async fn seed(pool: &PgPool, clock: &ManualClock) {
    let mut conn = pool.acquire().await.expect("conn");
    schedule(&mut conn, clock.now()).await.expect("seed");
}

/// The severities of the open health alerts; a raised one is pinned to `raised` (the clock's
/// time, so T204's 10-minute push rule reads it as raised then).
async fn open_alerts(pool: &PgPool, raised: Timestamp) -> Vec<String> {
    sqlx::query("UPDATE ops.alert SET raised_at = $2::text::timestamptz WHERE kind = $1")
        .bind(HEALTH_ALERT)
        .bind(raised.to_string())
        .execute(pool)
        .await
        .expect("pin");
    sqlx::query_scalar("SELECT severity FROM ops.alert WHERE kind = $1 AND resolved_at IS NULL")
        .bind(HEALTH_ALERT)
        .fetch_all(pool)
        .await
        .expect("alerts")
}

/// The dedupe keys of the queued health check runs, oldest first.
async fn keys(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT dedupe_key FROM core.task WHERE kind = $1 ORDER BY run_at")
        .bind(CHECK_KIND)
        .fetch_all(pool)
        .await
        .expect("keys")
}

/// TD-OPS-44 (OPS-004, OPS-023): one failure raises none, the second in a row one High alert, a
/// third nothing more, and a passing check clears it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_44_two_failed_checks_raise_one_high_alert_and_a_pass_clears_it(pool: PgPool) {
    let clock = clock();
    seed(&pool, &clock).await;
    plant_stuck(&pool, clock.now()).await;
    run_next(&pool, &clock, Environment::Test).await;
    assert!(
        open_alerts(&pool, clock.now()).await.is_empty(),
        "one failure raises none"
    );
    run_next(&pool, &clock, Environment::Test).await;
    assert_eq!(
        open_alerts(&pool, clock.now()).await,
        ["high"],
        "two raise one High alert"
    );
    run_next(&pool, &clock, Environment::Test).await;
    assert_eq!(open_alerts(&pool, clock.now()).await, ["high"], "still one");
    unstick(&pool).await;
    run_next(&pool, &clock, Environment::Test).await;
    assert!(
        open_alerts(&pool, clock.now()).await.is_empty(),
        "a pass clears it"
    );
}

/// TD-OPS-44: failures with a pass between them are never two in a row; dev and ci raise nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_44_failures_not_in_a_row_and_dev_or_ci_raise_none(pool: PgPool) {
    let clock = clock();
    seed(&pool, &clock).await;
    plant_stuck(&pool, clock.now()).await;
    run_next(&pool, &clock, Environment::Test).await;
    unstick(&pool).await;
    run_next(&pool, &clock, Environment::Test).await;
    plant_stuck(&pool, clock.now()).await;
    run_next(&pool, &clock, Environment::Test).await;
    for environment in [Environment::Dev, Environment::Ci] {
        run_next(&pool, &clock, environment).await;
    }
    assert!(open_alerts(&pool, clock.now()).await.is_empty());
    assert_eq!(keys(&pool).await.len(), 6, "every run queued the next slot");
}

/// D-4280: a second start-up in the same slot, before or after its run, queues no second run; the
/// registered handler (test environment) queues the next slot with the check's result.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_44_a_second_start_up_in_the_slot_queues_no_second_run(pool: PgPool) {
    let clock = Arc::new(clock());
    let slot = clock.now().as_second() / SLOT_SECS;
    seed(&pool, &clock).await;
    clock.advance(SignedDuration::from_mins(2));
    seed(&pool, &clock).await;
    assert_eq!(keys(&pool).await, [format!("{CHECK_KIND}.{slot}")]);
    let mut registry = Registry::new();
    let limits = HealthLimits::default();
    health_watch::register(
        &mut registry,
        Environment::Test,
        limits,
        check_stream(clock.clone()),
    );
    let owner = WorkerId::new(&pool).await.expect("owner");
    let tasks = claim(&pool, owner, clock.now(), Lease::WORKER.length, 10)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 1);
    for task in tasks {
        let outcome = registry
            .run(&pool, clock.as_ref(), owner, task, Lease::WORKER)
            .await;
        assert!(matches!(outcome, Ok(Outcome::Done)), "{outcome:?}");
    }
    seed(&pool, &clock).await;
    let next = format!("{CHECK_KIND}.{}", slot + 1);
    assert_eq!(
        keys(&pool).await,
        [format!("{CHECK_KIND}.{slot}"), next.clone()]
    );
    let payload: Value = sqlx::query_scalar("SELECT payload FROM core.task WHERE dedupe_key = $1")
        .bind(&next)
        .fetch_one(&pool)
        .await
        .expect("next run");
    assert_eq!(payload, json!({"health_failed": false, "slot": slot + 1}));
}

/// D-4280: a run whose `now` is 1 second before its own slot's start still queues its slot plus 1.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_44_a_clock_behind_the_slot_still_moves_the_chain_on(pool: PgPool) {
    let start: Timestamp = START.parse().expect("time");
    let slot = start.as_second() / SLOT_SECS;
    let run = HealthRun {
        slot,
        health_failed: false,
    };
    let now = start - SignedDuration::from_secs(1);
    run_check(&pool, Environment::Test, &HealthLimits::default(), run, now)
        .await
        .expect("run");
    assert_eq!(keys(&pool).await, [format!("{CHECK_KIND}.{}", slot + 1)]);
}

/// Fails at 0 and 5 minutes, passes at 10 unless `still_failing`, runs at 15, and counts the
/// health alerts T204's push takes at 15 minutes.
async fn health_pushes_at_15(pool: &PgPool, still_failing: bool) -> usize {
    let clock = clock();
    let zero = clock.now();
    seed(pool, &clock).await;
    plant_stuck(pool, zero).await;
    run_next(pool, &clock, Environment::Test).await;
    run_next(pool, &clock, Environment::Test).await;
    assert_eq!(open_alerts(pool, zero + FIVE).await, ["high"]);
    if !still_failing {
        unstick(pool).await;
    }
    run_next(pool, &clock, Environment::Test).await;
    run_next(pool, &clock, Environment::Test).await;
    let mut conn = pool.acquire().await.expect("conn");
    let pushed = alerts_to_push(&mut conn, zero + FIVE * 3)
        .await
        .expect("push");
    pushed.iter().filter(|a| a.kind == HEALTH_ALERT).count()
}

/// TD-OPS-08's health case (OPS-023, OPS-029, D-218, D-220): failing at 0 and 5 minutes and passing
/// at 10 gives no push (the alert was acknowledged automatically).
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_08_a_health_check_passing_at_10_minutes_never_pushes(pool: PgPool) {
    assert_eq!(health_pushes_at_15(&pool, false).await, 0);
}

/// TD-OPS-08's health case: still failing at 15 minutes gives the push.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_08_a_health_check_still_failing_at_15_minutes_pushes(pool: PgPool) {
    assert_eq!(health_pushes_at_15(&pool, true).await, 1);
}

/// L-0065: an overdue check survives a restart. Whether startup precedes
/// the delayed run or follows it, only its real successor can check again.
async fn delayed_restart(pool: &PgPool, seed_first: bool) {
    let clock = clock();
    let slot = health_watch::slot_of(clock.now());
    seed(pool, &clock).await;
    run_next(pool, &clock, Environment::Test).await;
    clock.advance(FIVE * 2);
    plant_stuck(pool, clock.now()).await;
    if seed_first {
        seed(pool, &clock).await;
        assert_eq!(keys(pool).await.len(), 2, "reuse the overdue task");
    }
    run_next(pool, &clock, Environment::Test).await;
    if !seed_first {
        seed(pool, &clock).await;
    }
    assert_eq!(
        keys(pool).await,
        [slot, slot + 1, slot + 4].map(|s| format!("{CHECK_KIND}.{s}"))
    );
    assert!(open_alerts(pool, clock.now()).await.is_empty());
    run_next(pool, &clock, Environment::Test).await;
    assert_eq!(open_alerts(pool, clock.now()).await, ["high"]);
    unstick(pool).await;
    run_next(pool, &clock, Environment::Test).await;
    assert!(open_alerts(pool, clock.now()).await.is_empty());
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn restart_before_overdue_check_preserves_the_chain(pool: PgPool) {
    delayed_restart(&pool, true).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn restart_after_overdue_check_preserves_the_chain(pool: PgPool) {
    delayed_restart(&pool, false).await;
}

/// L-0065: the dead task keeps its dedupe key and the last failed observation.
/// Concurrent starts in the dead slot and the next agree on a single replacement.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn restarting_a_dead_check_keeps_its_predecessor(pool: PgPool) {
    let clock = clock();
    seed(&pool, &clock).await;
    plant_stuck(&pool, clock.now()).await;
    run_next(&pool, &clock, Environment::Test).await;
    let exhaust = "UPDATE core.task SET dead_at = now(), attempts = max_attempts
                   WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL RETURNING id";
    let original: i64 = sqlx::query_scalar(exhaust)
        .bind(CHECK_KIND)
        .fetch_one(&pool)
        .await
        .expect("exhaust check");
    let mut first = pool.acquire().await.expect("connection");
    let mut second = pool.acquire().await.expect("connection");
    let (a, b) = tokio::join!(
        schedule(&mut first, clock.now()),
        schedule(&mut second, clock.now() + FIVE)
    );
    a.expect("first restart");
    b.expect("second restart");
    drop(first);
    drop(second);
    assert_eq!(keys(&pool).await.len(), 3);
    clock.advance(FIVE);
    sqlx::query(exhaust)
        .bind(CHECK_KIND)
        .execute(&pool)
        .await
        .expect("exhaust replacement");
    seed(&pool, &clock).await;
    let next: Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL",
    )
    .bind(CHECK_KIND)
    .fetch_one(&pool)
    .await
    .expect("replacement");
    assert_eq!(next["recover"], original);
    clock.advance(FIVE);
    run_next(&pool, &clock, Environment::Test).await;
    assert_eq!(open_alerts(&pool, clock.now()).await, ["high"]);
}

/// A separate object store per test. A normal pass creates no objects.
fn check_stream(
    clock: Arc<ManualClock>,
) -> Arc<offdb_stream::OffDbStream<askhava_adapters::api::LocalStorage>> {
    let root = std::env::temp_dir().join(format!("health-{}", sqlx::types::Uuid::new_v4()));
    let base = format!("file://{}", root.display());
    Arc::new(offdb_stream::OffDbStream {
        storage: askhava_adapters::api::LocalStorage::new(&base).expect("store"),
        id_secret: secrecy::SecretString::from("health-test-secret".to_owned()),
        clock,
        purge_root: Some(root),
    })
}

/// A fresh registry for each attempt prevents process memory from carrying a result.
async fn observed_attempt(
    pool: &PgPool,
    stream: &Arc<offdb_stream::OffDbStream<askhava_adapters::api::LocalStorage>>,
    stuck: bool,
) -> Outcome {
    let mut registry = Registry::new();
    health_watch::register(
        &mut registry,
        Environment::Test,
        HealthLimits::default(),
        Arc::clone(stream),
    );
    let owner = WorkerId::new(pool).await.expect("owner");
    let now = stream.clock.now();
    let task = claim(pool, owner, now, Lease::WORKER.length, 50)
        .await
        .expect("claim")
        .into_iter()
        .find(|t| t.kind == CHECK_KIND)
        .expect("health check");
    if stuck {
        plant_stuck(pool, now).await;
    }
    registry
        .run(pool, stream.clock.as_ref(), owner, task, Lease::WORKER)
        .await
        .expect("run")
}

/// L-0064: reject only the alert transaction for the second failure. When the
/// database and the stuck queue recover, keep that observation for one incident.
async fn recover_observation(pool: &PgPool, exhaust: bool) {
    let clock = Arc::new(clock());
    let stream = check_stream(clock.clone());
    seed(pool, &clock).await;
    plant_stuck(pool, clock.now()).await;
    run_next(pool, &clock, Environment::Test).await;
    unstick(pool).await;
    if exhaust {
        sqlx::query("UPDATE core.task SET max_attempts = 1 WHERE kind = $1 AND done_at IS NULL")
            .bind(CHECK_KIND)
            .execute(pool)
            .await
            .expect("one claim");
    }
    sqlx::query(
        "ALTER TABLE ops.alert ADD CONSTRAINT no_health CHECK (kind <> 'ops.health_check_failed')",
    )
    .execute(pool)
    .await
    .expect("fail persistence");
    let outcome = observed_attempt(pool, &stream, true).await;
    assert!(matches!(
        (exhaust, outcome),
        (true, Outcome::Dead) | (false, Outcome::Retry(_))
    ));
    assert!(open_alerts(pool, clock.now()).await.is_empty());
    unstick(pool).await;
    sqlx::query("ALTER TABLE ops.alert DROP CONSTRAINT no_health")
        .execute(pool)
        .await
        .expect("restore writes");
    clock.advance(FIVE);
    seed(pool, &clock).await;
    assert_eq!(observed_attempt(pool, &stream, false).await, Outcome::Done);
    assert_eq!(open_alerts(pool, clock.now()).await, ["high"]);
    clock.advance(FIVE);
    assert_eq!(observed_attempt(pool, &stream, false).await, Outcome::Done);
    assert!(open_alerts(pool, clock.now()).await.is_empty());
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM ops.alert WHERE kind = $1")
        .bind(HEALTH_ALERT)
        .fetch_one(pool)
        .await
        .expect("count");
    assert_eq!(total, 1);
    std::fs::remove_dir_all(stream.purge_root.as_ref().expect("test directory")).expect("cleanup");
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_retried_check_preserves_the_second_failed_observation(pool: PgPool) {
    recover_observation(&pool, false).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_reseeded_check_recovers_the_dead_tasks_observation(pool: PgPool) {
    recover_observation(&pool, true).await;
}

/// A crash between successor commit and finish leaves an older task retryable.
/// Replaying it after a healthy successor must not reopen the incident.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_committed_observation_cannot_reopen_a_cleared_incident(pool: PgPool) {
    let clock = Arc::new(clock());
    let stream = check_stream(clock.clone());
    seed(&pool, &clock).await;
    plant_stuck(&pool, clock.now()).await;
    run_next(&pool, &clock, Environment::Test).await;
    unstick(&pool).await;
    let old_key = format!("{CHECK_KIND}.{}", health_watch::slot_of(clock.now()));
    assert_eq!(observed_attempt(&pool, &stream, true).await, Outcome::Done);
    assert_eq!(open_alerts(&pool, clock.now()).await, ["high"]);
    unstick(&pool).await;
    clock.advance(FIVE);
    assert_eq!(observed_attempt(&pool, &stream, false).await, Outcome::Done);
    assert!(open_alerts(&pool, clock.now()).await.is_empty());
    let before = keys(&pool).await;
    sqlx::query("UPDATE core.task SET done_at = NULL WHERE dedupe_key = $1")
        .bind(old_key)
        .execute(&pool)
        .await
        .expect("simulate lost finish");
    assert_eq!(observed_attempt(&pool, &stream, false).await, Outcome::Done);
    assert_eq!(keys(&pool).await, before);
    assert!(open_alerts(&pool, clock.now()).await.is_empty());
    std::fs::remove_dir_all(stream.purge_root.as_ref().expect("test directory")).expect("cleanup");
}
