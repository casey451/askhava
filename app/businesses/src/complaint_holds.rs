//! Keeps a job's contact details while a complaint about it is open.
//!
//! `businesses` can't call `privacy`, so it queues one event to hold the details and one to let
//! them go. A complaint counts as open until its 5-day reply time ends and it is listed for the
//! owner. That is a product choice: nothing records how a complaint was resolved.
//! The check runs before `privacy` decides what to delete. Each event has its own key, so it takes
//! effect once.
//! Requirements: PRIV-007.

use jiff::Timestamp;
use laftly_core::api::{Claimed, HandlerError, NewTask, TaskError, enqueue};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The hold and release event `privacy` applies: payload `{"complaint", "job", "open"}`.
pub const COMPLAINT_HOLD_KIND: &str = "businesses.complaint_hold";

/// PRIV-007: queues, at `now`, a hold event for each open complaint about `job` and a
/// release event for each closed one; returns how many events were new.
///
/// # Errors
/// [`TaskError::Db`].
pub async fn queue_complaint_holds(
    db: &mut PgConnection,
    job: Uuid,
    now: Timestamp,
) -> Result<usize, TaskError> {
    let rows = sqlx::query!(
        r#"SELECT id, listed_at IS NULL AS "open!" FROM businesses.complaint WHERE job_id = $1"#,
        job,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| TaskError::Db)?;
    let mut queued = 0;
    for row in rows {
        let payload = json!({ "complaint": row.id, "job": job, "open": row.open });
        let mut task = NewTask::new(COMPLAINT_HOLD_KIND, payload, now);
        let state = if row.open { "open" } else { "closed" };
        task.dedupe_key = Some(format!("{COMPLAINT_HOLD_KIND}:{}:{state}", row.id));
        queued += usize::from(enqueue(db, &task).await?.is_some());
    }
    Ok(queued)
}

/// [`run_complaint_holds_at`] at the wall clock.
///
/// # Errors
/// As [`run_complaint_holds_at`].
pub async fn run_complaint_holds(pool: PgPool, task: Claimed) -> Result<usize, HandlerError> {
    run_complaint_holds_at(pool, task, Timestamp::now()).await
}

/// PRIV-007, BIZ-029: the composition's step on a contact-stage purge task (payload
/// `{"job", "stage"}`): runs [`queue_complaint_holds`] at `now` (the worker's clock) and returns
/// how many events were new, so `privacy` waits for them before it decides; any other
/// stage is left alone (0).
///
/// # Errors
/// A fixed [`HandlerError`] for a bad payload or a database failure.
pub async fn run_complaint_holds_at(
    pool: PgPool,
    task: Claimed,
    now: Timestamp,
) -> Result<usize, HandlerError> {
    if task.payload["stage"].as_str() != Some("contact") {
        return Ok(0);
    }
    let job = task.payload["job"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(HandlerError("purge task payload is not a job"))?;
    let failed = HandlerError("complaint hold database call failed");
    let mut conn = pool.acquire().await.map_err(|_| failed)?;
    queue_complaint_holds(&mut conn, job, now)
        .await
        .map_err(|_| failed)
}

/// PRIV-007. Under the caller's exclusive retention key, refresh dispute holds
/// and read complaint IDs with their current open state. The earlier queue scan
/// can precede a complaint or dispute which commits before the final handoff.
///
/// # Errors
/// A fixed handler error on any failed source read or hold update.
pub async fn retention_sources(
    db: &mut PgConnection,
    job: Uuid,
    now: Timestamp,
) -> Result<Vec<(Uuid, bool)>, HandlerError> {
    laftly_payments::api::place_dispute_holds(db, job, now).await?;
    let rows = sqlx::query!(
        r#"SELECT id, listed_at IS NULL AS "open!" FROM businesses.complaint WHERE job_id = $1"#,
        job,
    )
    .fetch_all(db)
    .await
    .map_err(|_| HandlerError("complaint source read failed"))?;
    Ok(rows.into_iter().map(|row| (row.id, row.open)).collect())
}
