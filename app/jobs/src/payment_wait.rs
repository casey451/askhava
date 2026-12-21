//! The Payment pending wait's end, handed to `picks` (JOB-006, JOB-014, FEE-020, FEE-038; T663,
//! D-805, D-4349).
//!
//! The wait itself (1 business hour, 60 clock minutes on an emergency job, `rules::timeout`) does
//! not change, but `jobs`' timer no longer moves the job: `payments` holds the pick while a card
//! fix, a Stripe-down release, an attempt in flight or a charge pause lasts, and only `picks`
//! may ask it (`jobs` may not call `picks` or `payments`, D-491). So a live Payment pending timer
//! queues one [`PAYMENT_RETURNED_KIND`] task `{job, version, timer}` on the timer's connection, and `server` runs
//! `picks::api::run_payment_returned` on it, which restarts the wait while the pick is held and
//! otherwise ends the pick and returns the job to Quotes ready. The dedupe key names the job, its
//! version and its timer version, so each live timer queues one task and a restarted wait's next
//! timer queues its own.
//!
//! [`entered_payment_pending_since`] (T669, D-4349) reads `jobs.status_history`: whether a job
//! entered Payment pending at or after an instant. `picks`' lapse uses it so a pick whose
//! business pressed Confirm is never recorded `expired` (OPS-034); T670 uses it too.

use askhava_core::api::{Claimed, NewTask, enqueue, task_has_key};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;
use crate::status::JobStatus;

/// The `core.task` kind a Payment pending timer queues; `picks` handles it (JOB-014, D-4349).
pub const PAYMENT_RETURNED_KIND: &str = "picks.payment_returned";

/// JOB-006, JOB-014, D-4349: queues one [`PAYMENT_RETURNED_KIND`] task for job `job`, whose live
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

/// OPS-034, D-4349: whether job `job` entered Payment pending at or after `since` (a history row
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
    .map_err(|_| JobsError::Database)
}

/// JOB-006: the same identity for enqueue, backstop revival and legacy delivery.
pub(crate) fn payment_returned_key(job: Uuid, version: i32, timer: i32) -> String {
    format!("{PAYMENT_RETURNED_KIND}.{job}.{version}.{timer}")
}

/// JOB-006, JOB-014: lock the job after the waiting pick, then compare both
/// counters. Keep the transaction open until the pick ends or the wait restarts.
/// A job-only payload from before L-1431 must own this exact wait's dedupe key.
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
