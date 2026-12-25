//! The daily purge of short-lived counters, code challenges, web chat sessions and typed numbers.
//! Requirements: PRIV-010, PRIV-032. Decisions: D-7658, D-7676, D-5836.
//!
//! One worker task, [`SHORT_LIVED_PURGE_KIND`], runs each module's own purge: `calls`' PIN and LINK
//! counts, `ai`'s call budgets and `intake`'s web chat sessions after 7 days, `portals`' code
//! challenges after 30. The contacts of typed numbers ([`super::typed_contact_purge`], 48 hours) go
//! first, while the sessions and codes that keep one are still there. `worker.rs` queues the first
//! run; each run queues the next day's before it deletes anything, so a run that fails for good
//! still leaves it. A module's failure does not stop the others; the task then fails, retries, and
//! on its last attempt raises `privacy.purge_failed`, as the other purges do. The next run is due on
//! the worker's clock and the rows age on its `real_now()`, so a test-control advance never deletes
//! a live row.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{Clock, HandlerError, NewTask, Registry, TaskError, enqueue};
use sqlx::{PgConnection, PgPool};

use super::registry_purges::alert_if_last;

/// The `core.task` kind of the daily purge of short-lived rows (PRIV-010, D-7658).
pub const SHORT_LIVED_PURGE_KIND: &str = "privacy.short_lived_purge";
/// The most rows one statement deletes, as in the other daily prunes (D-2306).
const BATCH: i64 = 5_000;
const DAY: SignedDuration = SignedDuration::from_hours(24);
const FAILED: HandlerError = HandlerError("a short-lived purge database call failed");

/// Queues [`SHORT_LIVED_PURGE_KIND`] for the day after `now`, once per day (PRIV-010, D-7658).
///
/// # Errors
///
/// [`TaskError::Db`] when the next day is out of range or the enqueue fails.
pub async fn schedule(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    let run_at = now.checked_add(DAY).map_err(|_| TaskError::Db)?;
    let day = run_at.as_second().div_euclid(86_400);
    let mut task = NewTask::new(SHORT_LIVED_PURGE_KIND, serde_json::json!({}), run_at);
    task.dedupe_key = Some(format!("{SHORT_LIVED_PURGE_KIND}:{day}"));
    enqueue(db, &task).await.map(drop)
}

/// Registers the daily purge on the worker's `clock` (PRIV-010, D-7658).
pub(super) fn register(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(SHORT_LIVED_PURGE_KIND, move |pool, task| {
        let times = (at.now(), at.real_now());
        async move {
            let outcome = run(&pool, times).await;
            alert_if_last(&pool, &task, outcome).await
        }
    });
}

/// PRIV-010, D-7658: queues the next day's run from `schedule_now`, then runs every module's purge
/// with the rows aged at `real_now`.
async fn run(
    pool: &PgPool,
    (schedule_now, real_now): (Timestamp, Timestamp),
) -> Result<(), HandlerError> {
    {
        let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
        schedule(&mut conn, schedule_now)
            .await
            .map_err(|_| FAILED)?;
    }
    let done = [
        super::typed_contact_purge::purge_typed_contacts(pool, real_now, BATCH)
            .await
            .is_ok(),
        laftly_calls::api::purge_counts(pool, real_now, BATCH)
            .await
            .is_ok(),
        laftly_ai::api::purge_budgets(pool, real_now, BATCH)
            .await
            .is_ok(),
        laftly_intake::api::purge_chat_sessions(pool, real_now, BATCH)
            .await
            .is_ok(),
        laftly_portals::api::purge_challenges(pool, real_now, BATCH)
            .await
            .is_ok(),
    ];
    if done.contains(&false) {
        return Err(FAILED);
    }
    Ok(())
}
