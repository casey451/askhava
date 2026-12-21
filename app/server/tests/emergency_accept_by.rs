//! The emergency pick notice's "Accept by" is the deadline the app enforces (PICK-044, PICK-019;
//! Hermes L-3350, L-3353, L-3356): 60 clock minutes from when the job began to wait for Confirm,
//! never from when the notice was sent. Fake IDs only, on a fresh database.

use askhava_core::api::Guarded;
use askhava_jobs::api::{JobStatus, move_to};
use askhava_ops::api::Actor;
use askhava_picks::api::ConfirmSettings;
use askhava_server::notice_accept_by;
use jiff::{SignedDuration, Timestamp};
use sqlx::PgPool;
use sqlx::types::Uuid;

/// 2 p.m. Arizona time on November 9, 2026, plus `minutes`.
fn at(minutes: i64) -> Timestamp {
    let base: Timestamp = "2026-11-09T14:00:00-07:00".parse().expect("time");
    base + SignedDuration::from_mins(minutes)
}

/// `t` as PostgreSQL's `to_timestamp` reads it.
fn seconds(t: Timestamp) -> f64 {
    t.as_duration().as_secs_f64()
}

/// A pick on an emergency job that began to wait for Confirm at `at(0)`.
async fn picked(pool: &PgPool) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("conn");
    let job = askhava_jobs::api::create(&mut db, at(0), true, Actor::System)
        .await
        .expect("job");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
        (JobStatus::QuotesReady, JobStatus::AwaitingConfirm),
    ] {
        let moved = move_to(&mut db, job, step, at(0), Actor::System).await;
        assert!(matches!(moved, Ok(Guarded::Applied(()))), "move");
    }
    let pick = sqlx::query_scalar(
        "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) \
         VALUES ($1, $2, 1, 'page', 'awaiting_confirm', to_timestamp($3)) RETURNING id",
    )
    .bind(job)
    .bind(Uuid::from_u128(0x3350))
    .bind(seconds(at(0)))
    .fetch_one(&mut *db)
    .await
    .expect("pick");
    (job, pick)
}

/// PICK-044, L-3350: a notice sent 20 minutes late still names the enforced deadline, the same one
/// its Confirm-end task runs at, and a second send names it again.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3350_a_late_emergency_notice_names_the_enforced_deadline(pool: PgPool) {
    let (job, pick) = picked(&pool).await;
    let mut db = pool.acquire().await.expect("conn");
    for sent_at in [at(20), at(35)] {
        let named = notice_accept_by(&mut db, pick, sent_at, ConfirmSettings::default()).await;
        assert_eq!(named.expect("read"), Some(at(60)));
    }
    let enforced: i64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM run_at)::bigint FROM core.task WHERE kind = $1 AND payload->>'job' = $2::text",
    )
    .bind(askhava_picks::api::CONFIRM_ENDS_KIND)
    .bind(job)
    .fetch_one(&pool)
    .await
    .expect("one window end");
    assert_eq!(enforced, at(60).as_second());
}

/// PICK-035, L-3350: a pick that no longer waits names no deadline, so no notice goes.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3350_a_pick_that_moved_on_names_none(pool: PgPool) {
    let (_, pick) = picked(&pool).await;
    sqlx::query(
        "UPDATE picks.pick SET status = 'cancelled', ended_at = to_timestamp($2) WHERE id = $1",
    )
    .bind(pick)
    .bind(seconds(at(5)))
    .execute(&pool)
    .await
    .expect("ended");
    let mut db = pool.acquire().await.expect("conn");
    let named = notice_accept_by(&mut db, pick, at(20), ConfirmSettings::default()).await;
    assert_eq!(named.expect("read"), None);
}
