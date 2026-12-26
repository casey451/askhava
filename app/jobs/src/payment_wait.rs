//! Hands the end of the payment wait to `picks`, which knows whether the pick is on hold.
//!
//! A pick may be on hold for a card fix, a Stripe outage or a pause on charges, and `jobs` may not
//! ask. So the timer queues one [`PAYMENT_RETURNED_KIND`] task, and `picks` either restarts the
//! wait or ends the pick. The key names the job, its version and its timer, so each timer queues
//! one. [`entered_payment_pending_since`] says whether a job reached the payment step after a
//! moment, so a pick whose business did press Confirm is never recorded as expired.
//! Requirements: FEE-020, FEE-038, JOB-006, JOB-014, OPS-034.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, NewTask, enqueue, task_has_key};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;
use crate::status::JobStatus;

/// The `core.task` kind a Payment pending timer queues; `picks` handles it (JOB-014).
pub const PAYMENT_RETURNED_KIND: &str = "picks.payment_returned";

/// JOB-006, JOB-014: queues one [`PAYMENT_RETURNED_KIND`] task for job `job`, whose live
/// Payment pending timer at `version` and timer version `timer` ran out, due at `at` (the timer's
/// due time), on `db`. Returns whether a task was new.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn queue_payment_returned(
    db: &mut PgConnection,
    job: Uuid,
    (version, timer): (i32, i32),
    at: Timestamp,
) -> Result<bool, JobsError> {
    let payload = json!({"job": job, "version": version, "timer": timer});
    let mut task = NewTask::new(PAYMENT_RETURNED_KIND, payload, at);
    task.dedupe_key = Some(payment_returned_key(job, version, timer));
    enqueue(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| JobsError::Database)
}

/// OPS-034: whether job `job` entered Payment pending at or after `since` (a history row
/// moving it there), on `db`.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn entered_payment_pending_since(
    db: &mut PgConnection,
    job: Uuid,
    since: Timestamp,
) -> Result<bool, JobsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM jobs.status_history WHERE job_id = $1 AND to_status = $2
           AND at >= $3) AS "entered!""#,
        job,
        JobStatus::PaymentPending.code(),
        since.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(JobsError::Database))
}

/// JOB-006: the same identity for enqueue, backstop revival and legacy delivery.
pub(crate) fn payment_returned_key(job: Uuid, version: i32, timer: i32) -> String {
    format!("{PAYMENT_RETURNED_KIND}.{job}.{version}.{timer}")
}

/// JOB-006, JOB-014: lock the job after the waiting pick, then compare both
/// counters. Keep the transaction open until the pick ends or the wait restarts.
/// An older payload names only the job; it counts only when its dedupe key is this exact wait's.
///
/// # Errors
/// [`JobsError::NotFound`] or [`JobsError::Database`] on a missing job or failed read.
pub async fn lock_payment_wait(
    tx: &mut PgConnection,
    job: Uuid,
    task: &Claimed,
) -> Result<bool, JobsError> {
    let status = crate::api::lock_for_quote_change(tx, job).await?;
    if !status.timer_defers_to_payments() {
        return Ok(false);
    }
    let row = crate::models::load(tx, job).await?;
    let payload = &task.payload;
    if payload.get("version").is_none() && payload.get("timer").is_none() {
        let key = payment_returned_key(job, row.version, row.timer_version);
        return task_has_key(tx, task.id, &key)
            .await
            .map_err(|_| JobsError::Database);
    }
    Ok(payload["version"] == row.version && payload["timer"] == row.timer_version)
}
