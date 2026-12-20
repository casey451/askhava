//! The hourly vault-read check and the daily database-volume check through the worker
//! (TD-SEC-26, TD-OPS-09; SEC-047, SEC-048, OPS-052; T525, D-3880, D-4044, D-4280).
//!
//! TD-SEC-26 (SEC-047): a planted burst at 4x the 14-day baseline raises one pushed High alert when
//! the worker runs `server::watch_checks`' hourly task for its hour, even when that run starts late,
//! past the next hour's end (D-4435). The unregistered-purpose case is `tests/integration/tests/vault.rs`'s (it alerts at
//! the read), and SEC-048's 50 failed sign-ins are `tests/security/tests/cookies_csrf.rs`'s, which
//! run against `portals`' security events unchanged.
//!
//! TD-OPS-09 (OPS-052): `ops::api::volume_level` at 69, 70, 84 and 85% of the volume; one case
//! through the worker (a database at about 90% raises one High `ops.volume_high`, listed in the next
//! 3 p.m. push, starting no safe mode); a Low `ops.volume_low` stored `normal`, once while it lasts;
//! dev raises nothing; test without `ASKHAVA_DB_VOLUME_BYTES` refuses to register. Fake data only.

use std::sync::Arc;

use askhava_core::api::{Clock, Lease, ManualClock, Outcome, Registry, Settings, WorkerId, claim};
use askhava_ops::api::{
    VOLUME_HIGH_ALERT, VOLUME_LOW_ALERT, VolumeLevel, check_safe_mode, check_volume,
    daytime_push_due, push_slot, safe_mode_on, volume_level,
};
use askhava_privacy::api::BASELINE_HOURS;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;

/// The two checks, compiled in place (the integration crate does not depend on `server`).
#[path = r"../../../app/server/src/watch_checks.rs"]
mod watch_checks;

/// Monday, November 2, 2026, 10:00 in Arizona.
const START: &str = "2026-11-02T17:00:00Z";
/// A fake reader-purpose count name.
const ACTION: &str = "vault_read.calls.bridge_call";
/// A fake test-environment allow-list.
const TEST_LIST: &str =
    "twilio:ACtestfake01,stripe:acct_testfake,resend:test.example.com,bucket:askhava-test";
/// The next UTC midnight after [`START`], when the next volume check is due.
const TOMORROW: &str = "2026-11-03T00:00:00Z";

fn at(text: &str) -> Timestamp {
    text.parse().expect("time")
}

/// A registry running only the two checks on a manual clock at [`START`].
fn setup(volume: Option<u64>) -> (Arc<ManualClock>, Registry) {
    let clock = Arc::new(ManualClock::new(at(START)));
    let mut registry = Registry::new();
    let dyn_clock: Arc<dyn Clock> = clock.clone();
    watch_checks::register_checks(&mut registry, volume, &dyn_clock);
    (clock, registry)
}

/// Claims and runs every task due on `clock`; each must finish.
async fn run_due(pool: &PgPool, registry: &Registry, clock: &ManualClock) {
    let owner = WorkerId::new(pool).await.expect("owner");
    let tasks = claim(pool, owner, clock.now(), Lease::WORKER.length, 50)
        .await
        .expect("claim");
    assert!(!tasks.is_empty(), "a check was due");
    for task in tasks {
        let outcome = registry.run(pool, clock, owner, task, Lease::WORKER).await;
        assert!(matches!(outcome, Ok(Outcome::Done)), "{outcome:?}");
    }
}

/// Alerts of `kind` with `severity`.
async fn alerts(pool: &PgPool, kind: &str, severity: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = $2")
        .bind(kind)
        .bind(severity)
        .fetch_one(pool)
        .await
        .expect("alerts")
}

/// Queued runs of `kind` due at `run_at`.
async fn queued(pool: &PgPool, kind: &str, run_at: Timestamp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1 AND run_at = $2")
        .bind(kind)
        .bind(run_at.to_sqlx())
        .fetch_one(pool)
        .await
        .expect("queued")
}

/// This database's size in bytes.
async fn size(pool: &PgPool) -> u64 {
    let size: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(pool)
        .await
        .expect("size");
    u64::try_from(size).expect("size")
}

/// Settings for `env` with `extra` pairs; fake values only.
fn settings(env: &str, extra: &[(&str, &str)]) -> Settings {
    let mut pairs = vec![
        ("ASKHAVA_APP_ENV", env),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("ASKHAVA_ALLOW_LIST_TEST", TEST_LIST),
    ];
    pairs.extend_from_slice(extra);
    Settings::from_pairs(pairs.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())))
        .expect("settings")
}

/// TD-OPS-09 (OPS-052): 69% raises nothing, 70% Low, 84% Low, 85% High, on a small and a
/// realistic volume; a byte under 70% is still nothing.
#[test]
fn td_ops_09_the_volume_boundary_is_70_and_85_percent() {
    for volume in [100_u64, 50 * 1024 * 1024 * 1024] {
        let pct = |p: u64| volume / 100 * p;
        assert_eq!(volume_level(pct(69), volume), VolumeLevel::Fine);
        assert_eq!(volume_level(pct(70), volume), VolumeLevel::Low);
        assert_eq!(volume_level(pct(84), volume), VolumeLevel::Low);
        assert_eq!(volume_level(pct(85), volume), VolumeLevel::High);
        assert_eq!(volume_level(pct(70) - 1, volume), VolumeLevel::Fine);
    }
    assert_eq!(volume_level(1, 0), VolumeLevel::High);
}

/// TD-OPS-09 (OPS-052): through the worker, a database at about 90% of its volume raises one High
/// `ops.volume_high` (no Low), queues tomorrow's run, is listed in the 3 p.m. daytime push and
/// starts no safe mode, even unacknowledged a day later.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_09_a_volume_at_90_percent_raises_one_high_alert_through_the_worker(pool: PgPool) {
    let volume = size(&pool).await * 10 / 9;
    let (clock, registry) = setup(Some(volume));
    let mut conn = pool.acquire().await.expect("conn");
    watch_checks::schedule_volume_check(&mut conn, at(START))
        .await
        .expect("seed");
    watch_checks::schedule_volume_check(&mut conn, at(START))
        .await
        .expect("seed again");
    run_due(&pool, &registry, &clock).await;
    assert_eq!(alerts(&pool, VOLUME_HIGH_ALERT, "high").await, 1);
    assert_eq!(alerts(&pool, VOLUME_LOW_ALERT, "normal").await, 0);
    let tomorrow = queued(&pool, watch_checks::VOLUME_CHECK_KIND, at(TOMORROW));
    assert_eq!(tomorrow.await, 1);
    let raised: jiff_sqlx::Timestamp =
        sqlx::query_scalar("SELECT raised_at FROM ops.alert WHERE kind = $1")
            .bind(VOLUME_HIGH_ALERT)
            .fetch_one(&pool)
            .await
            .expect("raised");
    let raised = raised.to_jiff();
    // The latest 9 a.m. or 3 p.m. slot 18 hours on is the first slot at or after the raise.
    let slot = push_slot(raised + SignedDuration::from_hours(18));
    let push = daytime_push_due(&mut conn, slot + SignedDuration::from_mins(5))
        .await
        .expect("push")
        .expect("the next daytime push is due");
    assert!(push.alerts.iter().any(|a| a.kind == VOLUME_HIGH_ALERT));
    let later = raised + SignedDuration::from_hours(30);
    assert!(!check_safe_mode(&mut conn, later).await.expect("check"));
    assert!(!safe_mode_on(&mut conn).await.expect("on"));
}

/// TD-OPS-09 (OPS-052): at about 75% the check raises one Low alert stored `normal`, and a second
/// day at the same level leaves that one open alert.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_09_a_volume_at_75_percent_raises_one_low_alert(pool: PgPool) {
    let volume = size(&pool).await * 4 / 3;
    let mut conn = pool.acquire().await.expect("conn");
    for day in ["first", "second"] {
        let level = check_volume(&mut conn, volume).await.expect(day);
        assert_eq!(level, VolumeLevel::Low);
    }
    assert_eq!(alerts(&pool, VOLUME_LOW_ALERT, "normal").await, 1);
    assert_eq!(alerts(&pool, VOLUME_HIGH_ALERT, "high").await, 0);
}

/// OPS-052, D-4280: in dev the daily check registers with no volume and raises nothing (it still
/// queues tomorrow's run); in test a missing `ASKHAVA_DB_VOLUME_BYTES` refuses to register, naming
/// the key; in test with it, both checks register.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ops_052_dev_raises_nothing_and_test_needs_the_volume(pool: PgPool) {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(at(START)));
    let mut registry = Registry::new();
    let missing = watch_checks::register(&mut registry, &settings("test", &[]), &clock);
    let error = missing.expect_err("missing volume in test");
    assert!(error.to_string().contains("ASKHAVA_DB_VOLUME_BYTES"));
    let with = settings("test", &[("ASKHAVA_DB_VOLUME_BYTES", "1000")]);
    watch_checks::register(&mut registry, &with, &clock).expect("test with volume");
    let mut dev = Registry::new();
    let tiny = settings("dev", &[("ASKHAVA_DB_VOLUME_BYTES", "1")]);
    watch_checks::register(&mut dev, &tiny, &clock).expect("dev");
    let manual = ManualClock::new(at(START));
    let mut conn = pool.acquire().await.expect("conn");
    watch_checks::schedule_volume_check(&mut conn, at(START))
        .await
        .expect("seed");
    run_due(&pool, &dev, &manual).await;
    assert_eq!(alerts(&pool, VOLUME_HIGH_ALERT, "high").await, 0);
    let tomorrow = queued(&pool, watch_checks::VOLUME_CHECK_KIND, at(TOMORROW));
    assert_eq!(tomorrow.await, 1);
}

/// Plants `reads` of [`ACTION`] in `hour` and `per_hour` in each of the 336 hours before it.
async fn plant(pool: &PgPool, hour: Timestamp, per_hour: i32, reads: i32) {
    sqlx::query(
        "INSERT INTO privacy.read_count (hour, action, reads) SELECT $1 - make_interval(hours => h), $2, $3 \
         FROM generate_series(1, $4) AS h",
    )
    .bind(hour.to_sqlx())
    .bind(ACTION)
    .bind(per_hour)
    .bind(BASELINE_HOURS as i32)
    .execute(pool)
    .await
    .expect("baseline");
    sqlx::query("INSERT INTO privacy.read_count (hour, action, reads) VALUES ($1, $2, $3)")
        .bind(hour.to_sqlx())
        .bind(ACTION)
        .bind(reads)
        .execute(pool)
        .await
        .expect("burst");
}

/// TD-SEC-26 (SEC-047, D-4435): the 10:05 seed checks the 9:00 hour; 8 reads at 10:00 against a
/// baseline of 2 an hour (4x) raise one pushed High alert when the run due at 11:00 starts late at
/// 12:00:05, crossing an hour boundary; the 11:00 hour's run follows at once, and a repeat of the
/// 10:00 hour raises nothing more.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_sec_26_a_4x_read_burst_alerts_once_even_when_the_hourly_check_runs_late(pool: PgPool) {
    let (clock, registry) = setup(None);
    plant(&pool, at(START), 2, 8).await;
    let mut conn = pool.acquire().await.expect("conn");
    let hour = |m: i64| at(START) + SignedDuration::from_mins(m);
    watch_checks::schedule_read_check(&mut conn, hour(5))
        .await
        .expect("seed");
    clock.set(hour(5));
    run_due(&pool, &registry, &clock).await;
    assert_eq!(alerts(&pool, "privacy.vault_read_spike", "high").await, 0);
    assert_eq!(
        queued(&pool, watch_checks::READ_CHECK_KIND, hour(60)).await,
        1
    );
    clock.set(hour(120) + SignedDuration::from_secs(5));
    run_due(&pool, &registry, &clock).await;
    assert_eq!(alerts(&pool, "privacy.vault_read_spike", "high").await, 1);
    run_due(&pool, &registry, &clock).await;
    assert_eq!(
        queued(&pool, watch_checks::READ_CHECK_KIND, hour(180)).await,
        1
    );
    let ten = at(START).as_second() / 3600;
    watch_checks::run_read_check(&pool, ten)
        .await
        .expect("again");
    assert_eq!(alerts(&pool, "privacy.vault_read_spike", "high").await, 1);
}

/// L-1574: fail only new successor inserts. Retrying the current hour remains
/// possible, and the independent schedule check must leave each retry alone.
async fn exhaust_read_check(pool: &PgPool, registry: &Registry, clock: &ManualClock) {
    use askhava_core::api::DEFAULT_MAX_ATTEMPTS;

    let mut db = pool.acquire().await.expect("conn");
    watch_checks::schedule_read_check(&mut db, clock.now())
        .await
        .expect("first hour");
    sqlx::query(
        "ALTER TABLE core.task ADD CONSTRAINT refuse_read_check
         CHECK (kind <> 'privacy.read_rate_check' OR attempts > 0) NOT VALID",
    )
    .execute(&mut *db)
    .await
    .expect("block successor");
    let owner = WorkerId::new(pool).await.expect("worker");
    for attempt in 1..=DEFAULT_MAX_ATTEMPTS {
        let mut tasks = claim(pool, owner, clock.now(), Lease::WORKER.length, 2)
            .await
            .expect("claim");
        assert_eq!(tasks.len(), 1);
        let task = tasks.pop().expect("single check");
        watch_checks::ensure_read_check(&mut db, clock.now())
            .await
            .expect("leave lease alone");
        let outcome = registry.run(pool, clock, owner, task, Lease::WORKER).await;
        match outcome.expect("run") {
            Outcome::Retry(at) if attempt < DEFAULT_MAX_ATTEMPTS => {
                watch_checks::ensure_read_check(&mut db, clock.now())
                    .await
                    .expect("leave retry alone");
                clock.set(at);
            }
            Outcome::Dead if attempt == DEFAULT_MAX_ATTEMPTS => {}
            other => panic!("unexpected outcome {other:?}"),
        }
    }
    assert!(
        watch_checks::ensure_read_check(&mut db, clock.now())
            .await
            .is_err()
    );
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_read_check")
        .execute(&mut *db)
        .await
        .expect("restore scheduling");
}

/// SEC-047, L-1574: startup and the independent check agree on one recovery.
/// Process the missed hours in order, then leave one future check.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn exhausted_read_check_recovers_each_missed_hour_once(pool: PgPool) {
    let (clock, registry) = setup(None);
    let hour = |n| at(START) + SignedDuration::from_hours(n);
    plant(&pool, hour(0), 2, 8).await;
    for n in 1..=2 {
        sqlx::query("INSERT INTO privacy.read_count (hour, action, reads) VALUES ($1, $2, 8)")
            .bind(hour(n).to_sqlx())
            .bind(ACTION)
            .execute(&pool)
            .await
            .expect("burst");
    }
    clock.set(hour(1));
    exhaust_read_check(&pool, &registry, &clock).await;
    clock.set(hour(3));
    let mut a = pool.acquire().await.expect("worker");
    let mut b = pool.acquire().await.expect("restart");
    let (tick, startup) = tokio::join!(
        watch_checks::ensure_read_check(&mut a, clock.now()),
        watch_checks::schedule_read_check(&mut b, clock.now()),
    );
    tick.expect("independent check");
    startup.expect("restart");
    drop(b);
    for n in 0..=2 {
        let due: Vec<i64> = sqlx::query_scalar(
            "SELECT (payload->>'hour')::bigint FROM core.task
             WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL",
        )
        .bind(watch_checks::READ_CHECK_KIND)
        .fetch_all(&mut *a)
        .await
        .expect("pending");
        assert_eq!(due, [hour(n).as_second() / 3600]);
        run_due(&pool, &registry, &clock).await;
        assert_eq!(
            alerts(&pool, "privacy.vault_read_spike", "high").await,
            n + 1
        );
        watch_checks::ensure_read_check(&mut a, clock.now())
            .await
            .expect("no duplicate");
    }
    assert_eq!(
        queued(&pool, watch_checks::READ_CHECK_KIND, hour(4)).await,
        1
    );
}

/// L-1574: an old restart may already have seeded and finished a later
/// hour. Its future successor cannot hide the gap or cause another check.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn read_check_repairs_a_gap_before_a_completed_restart_seed(pool: PgPool) {
    let (clock, registry) = setup(None);
    let hour = |n| at(START) + SignedDuration::from_hours(n);
    plant(&pool, hour(1), 2, 8).await;
    clock.set(hour(3));
    let mut db = pool.acquire().await.expect("db");
    watch_checks::schedule_read_check(&mut db, clock.now())
        .await
        .expect("late startup");
    run_due(&pool, &registry, &clock).await;
    // Restore the earlier checkpoint left by the original chain.
    sqlx::query(
        "INSERT INTO core.task (kind, payload, dedupe_key, run_at, done_at)
         VALUES ($1, jsonb_build_object('hour', $2::bigint), $3, $4, $4)",
    )
    .bind(watch_checks::READ_CHECK_KIND)
    .bind(hour(0).as_second() / 3600)
    .bind(format!(
        "{}.{}",
        watch_checks::READ_CHECK_KIND,
        hour(0).as_second() / 3600
    ))
    .bind(hour(1).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("earlier completion");
    watch_checks::schedule_read_check(&mut db, clock.now())
        .await
        .expect("repair earlier gap");
    run_due(&pool, &registry, &clock).await;
    assert_eq!(alerts(&pool, "privacy.vault_read_spike", "high").await, 1);
    assert_eq!(
        queued(&pool, watch_checks::READ_CHECK_KIND, hour(4)).await,
        1
    );
}

/// Recreate the queue history before the newer chain started.
async fn old_gaps(pool: &PgPool) {
    let hour = |n| at(START) + SignedDuration::from_hours(n);
    sqlx::query(
        "INSERT INTO core.task (kind, payload, dedupe_key, run_at, attempts, done_at, dead_at)
         SELECT $1::text, jsonb_build_object('hour', $2::bigint + n),
                $1::text || '.' || ($2::bigint + n), $3::timestamptz,
                5, CASE WHEN n = 1 THEN $3 END, CASE WHEN n <> 1 THEN $3 END
         FROM generate_series(0, 2) AS n",
    )
    .bind(watch_checks::READ_CHECK_KIND)
    .bind(hour(0).as_second() / 3600)
    .bind(hour(3).to_sqlx())
    .execute(pool)
    .await
    .expect("old failed, completed and failed checks");
}

/// L-1574: two older failures separated by a completed hour. The first
/// repair hits the existing successor key, while the new chain stays live.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn hourly_reconciliation_finds_a_second_gap_behind_a_live_chain(pool: PgPool) {
    let (clock, registry) = setup(None);
    let hour = |n| at(START) + SignedDuration::from_hours(n);
    plant(&pool, hour(0), 2, 8).await;
    sqlx::query("INSERT INTO privacy.read_count (hour, action, reads) VALUES ($1, $2, 8)")
        .bind(hour(2).to_sqlx())
        .bind(ACTION)
        .execute(&pool)
        .await
        .expect("second burst");
    let mut db = pool.acquire().await.expect("db");
    clock.set(hour(4));
    watch_checks::schedule_read_check(&mut db, clock.now())
        .await
        .expect("new chain");
    run_due(&pool, &registry, &clock).await;
    old_gaps(&pool).await;
    let owner = WorkerId::new(&pool).await.expect("worker");
    for count in 1..=2 {
        watch_checks::ensure_read_check(&mut db, clock.now())
            .await
            .expect("minute probe");
        assert!(
            claim(&pool, owner, clock.now(), Lease::WORKER.length, 1)
                .await
                .expect("minute probe leaves the live schedule alone")
                .is_empty()
        );
        watch_checks::schedule_read_check(&mut db, clock.now())
            .await
            .expect("historical reconciliation");
        run_due(&pool, &registry, &clock).await;
        assert_eq!(
            alerts(&pool, "privacy.vault_read_spike", "high").await,
            count
        );
        clock.advance(SignedDuration::from_hours(1));
        run_due(&pool, &registry, &clock).await;
    }
}
