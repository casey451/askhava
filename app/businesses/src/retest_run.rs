//! Asks people again, once a day, whether our alerts still reach their phone.
//!
//! The task runs at [`RETEST_HOUR`] Arizona time and queues the next day first
//! ([`schedule_retests`]). It clears each old Yes, for sample picks and for emergency alerts, in
//! the transaction that queues the new test, so the person stops counting until they answer again.
//! Requirements: BIZ-007, BIZ-042.

use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};
use laftly_core::api::{HandlerError, NewTask, enqueue};
use serde_json::json;
use sqlx::{PgConnection, PgPool};

use crate::deliverability_check::{PICK_ALERT_YES_LIFE, queue_pick_retests};
use crate::emergency_switch::{EMERGENCY_YES_LIFE, queue_emergency_retests};
use crate::models::BusinessesError;

/// The daily re-test run's task kind (BIZ-042).
pub const RETEST_KIND: &str = "businesses.deliverability_retests";
/// The Arizona hour the daily re-test run is due, so the emails arrive in the daytime.
pub const RETEST_HOUR: i8 = 9;

const FAILED: HandlerError = HandlerError("deliverability re-test run failed");

/// BIZ-042, JOB-006: queues the run due at the first [`RETEST_HOUR`] Arizona time after `now`,
/// once per day (dedupe key by its date).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn schedule_retests(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<(), BusinessesError> {
    let arizona = TimeZone::fixed(offset(-7));
    let mut day = now.to_zoned(arizona.clone()).date();
    let due = loop {
        let at = day.at(RETEST_HOUR, 0, 0, 0).to_zoned(arizona.clone());
        let at = at.map_err(|_| BusinessesError::Database)?.timestamp();
        if at > now {
            break at;
        }
        day = day.tomorrow().map_err(|_| BusinessesError::Database)?;
    };
    let mut task = NewTask::new(RETEST_KIND, json!({}), due);
    task.dedupe_key = Some(format!("{RETEST_KIND}.{day}"));
    enqueue(db, &task)
        .await
        .map(|_| ())
        .map_err(|_| BusinessesError::Database)
}

/// The [`RETEST_KIND`] handler (BIZ-042, JOB-006): queues tomorrow's run first,
/// then one re-test email per person and Yes older than its 90-day life, sample pick and
/// emergency alert. Safe to run twice: a re-tested Yes is cleared with its email.
///
/// # Errors
///
/// A fixed [`HandlerError`] on any failure; the task retries and queues nothing twice.
pub async fn run_retests(pool: &PgPool, now: Timestamp) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_retests(&mut conn, now).await.map_err(|_| FAILED)?;
    let picks = queue_pick_retests(&mut conn, PICK_ALERT_YES_LIFE, now).await;
    // A failed pick transaction (even a lost connection) must not skip the emergency pass.
    drop(conn);
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    let emergency = queue_emergency_retests(&mut conn, EMERGENCY_YES_LIFE, now).await;
    picks.map_err(|_| FAILED)?;
    emergency.map(|_| ()).map_err(|_| FAILED)
}
