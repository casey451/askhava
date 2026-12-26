//! Counts each trade's requests this month and reports them to `ops`, once an hour.
//!
//! `ops` may read nothing above it, so it has to be told. It alerts the owner when a trade has a
//! request and fewer than 2 active businesses. A request that never got as far as its cards has no
//! trade yet and is not counted. Each run queues the next.
//!
//! Requirements: OPS-006.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_core::api::{HandlerError, NewTask, TaskError, enqueue};
use laftly_ops::api::record_request_counts;
use serde_json::json;
use sqlx::{PgConnection, PgPool};

use crate::models::JobsError;

/// The `core.task` kind of the hourly request count.
pub const REQUEST_COUNTS_KIND: &str = "jobs.request_counts";
/// How often the count runs.
const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// The handler's failure sentence.
const FAILED: HandlerError = HandlerError("the request count database call failed");

/// OPS-006: queues the count for the hour after `now`, once per hour (dedupe key by hour number).
///
/// # Errors
/// [`TaskError::Db`].
pub async fn schedule_request_counts(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<(), TaskError> {
    let run_at = now.checked_add(HOUR).map_err(|_| TaskError::Db)?;
    let hour = run_at.as_second().div_euclid(3_600);
    let mut task = NewTask::new(REQUEST_COUNTS_KIND, json!({}), run_at);
    task.dedupe_key = Some(format!("{REQUEST_COUNTS_KIND}.{hour}"));
    enqueue(db, &task).await.map(|_| ())
}

/// The [`REQUEST_COUNTS_KIND`] handler (OPS-006, JOB-006): queues the next hour's run, then
/// [`report_request_counts`] at `now`. Safe to run twice: it stores the same counts again.
///
/// # Errors
/// A fixed [`HandlerError`] when the database cannot be reached.
pub async fn run_request_counts(pool: &PgPool, now: Timestamp) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_request_counts(&mut conn, now)
        .await
        .map_err(|_| FAILED)?;
    report_request_counts(&mut conn, now)
        .await
        .map_err(|_| FAILED)
}

/// OPS-006: counts this Arizona calendar month's requests per trade (`now`'s month) and
/// reports them to `ops`.
///
/// # Errors
/// [`JobsError::Database`].
pub async fn report_request_counts(db: &mut PgConnection, now: Timestamp) -> Result<(), JobsError> {
    let rows = sqlx::query!(
        r#"SELECT f.category AS "trade!", count(*) AS "requests!" FROM jobs.job j
           JOIN jobs.job_facts f ON f.job_id = j.id AND f.seq = 1
           WHERE date_trunc('month', j.created_at AT TIME ZONE 'America/Phoenix')
             = date_trunc('month', $1 AT TIME ZONE 'America/Phoenix')
           GROUP BY f.category ORDER BY f.category"#,
        now.to_sqlx() as _,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    let counts: Vec<(String, u32)> = rows
        .into_iter()
        .map(|r| (r.trade, u32::try_from(r.requests).unwrap_or(u32::MAX)))
        .collect();
    record_request_counts(db, &counts, now)
        .await
        .map(|_| ())
        .map_err(|_| JobsError::Database)
}
