//! Runs the queued closes of masked call lines.
//!
//! [`run_close_line`] closes a job's line after a cancel or an unhappy check-in. `jobs` queues it,
//! because `jobs` may not call this crate. A job with no open line closes nothing, so running it
//! twice is safe. A cancel also queues a notice to the business, with no strike against it.
//! [`run_close_expired_at`] closes every 30-day-old line once a day. It queues the next day's run
//! first, so one failed run never ends the chain.
//! Requirements: CALL-009, CALL-010, JOB-005.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{Claimed, HandlerError, NewTask, TaskError, enqueue};
use serde_json::json;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::lifecycle::{CloseReason, close_expired, close_line, close_queued_line};

/// The daily sweep that closes every masked line [`LINE_DAYS`](crate::lifecycle::LINE_DAYS) old.
pub const CLOSE_EXPIRED_KIND: &str = "calls.close_expired";

const QUEUED_CLOSE_GRACE: SignedDuration = SignedDuration::from_secs(5);
const DAY: SignedDuration = SignedDuration::from_hours(24);
const BAD_PAYLOAD: HandlerError = HandlerError("calls close-line payload is malformed");
const CLOSE_FAILED: HandlerError = HandlerError("calls line close database call failed");

/// The close reason a `calls.close_line` payload names (`jobs::api::LineCloseReason::code`);
/// `None` for any other word.
fn reason_of(code: &str) -> Option<CloseReason> {
    match code {
        "cancelled" => Some(CloseReason::Cancelled),
        "complaint" => Some(CloseReason::Complaint),
        "no_show" => Some(CloseReason::NoShow),
        _ => None,
    }
}

/// CALL-009, CALL-010, JOB-005: the `calls.close_line` handler at `now` (the worker's
/// clock): closes the payload's job's open line for its reason through [`close_line`] (a cancel
/// tells the business, never with a strike). A job with no open line closes nothing. With a
/// `queued_at` it closes only a line assigned by `queued_at` plus five seconds, so a
/// late or retried close never closes a replacement line; with none it keeps the old behaviour.
///
/// # Errors
///
/// [`HandlerError`] for a malformed payload (a `queued_at` that is null, not a string, not RFC
/// 3339 or overflows the grace closes nothing) or an unknown reason, or when the database fails; the
/// worker retries it.
pub async fn run_close_line(
    pool: PgPool,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let payload = &task.payload;
    let job = payload["job"]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok());
    let number = payload["number"].as_i64();
    let reason = payload["reason"].as_str().and_then(reason_of);
    let (Some(job), Some(number), Some(reason)) = (job, number, reason) else {
        return Err(BAD_PAYLOAD);
    };
    let cutoff = match payload.get("queued_at") {
        None => None,
        Some(value) => Some(
            value
                .as_str()
                .and_then(|text| text.parse::<Timestamp>().ok())
                .and_then(|queued| queued.checked_add(QUEUED_CLOSE_GRACE).ok())
                .ok_or(BAD_PAYLOAD)?,
        ),
    };
    let mut conn = pool.acquire().await.map_err(|_| CLOSE_FAILED)?;
    let result = match cutoff {
        Some(cutoff) => close_queued_line(&mut conn, (job, number), reason, now, cutoff).await,
        None => close_line(&mut conn, (job, number), reason, now).await,
    };
    result.map(|_| ()).map_err(|_| CLOSE_FAILED)
}

/// CALL-009: queues the [`CLOSE_EXPIRED_KIND`] sweep for a day after `now`, once per run day.
///
/// # Errors
///
/// [`TaskError::Db`].
pub async fn schedule_close_expired(
    db: &mut sqlx::PgConnection,
    now: Timestamp,
) -> Result<(), TaskError> {
    let run_at = now + DAY;
    let day = run_at.as_second() / 86_400;
    let mut task = NewTask::new(CLOSE_EXPIRED_KIND, json!({}), run_at);
    task.dedupe_key = Some(format!("{CLOSE_EXPIRED_KIND}:{day}"));
    enqueue(db, &task).await?;
    Ok(())
}

/// CALL-009: the [`CLOSE_EXPIRED_KIND`] handler at `now` (the worker's clock): queues the
/// next day's run first, then closes every line [`close_expired`] finds 30 days old, each with
/// its audit row.
///
/// # Errors
///
/// A fixed [`HandlerError`] when the database fails; the worker retries it.
pub async fn run_close_expired_at(
    pool: PgPool,
    _task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| CLOSE_FAILED)?;
    schedule_close_expired(&mut conn, now)
        .await
        .map_err(|_| CLOSE_FAILED)?;
    close_expired(&mut conn, now)
        .await
        .map(|_| ())
        .map_err(|_| CLOSE_FAILED)
}
