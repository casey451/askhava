//! Checks, when a job's last card runs out, whether every business had its time to quote.
//!
//! A card sent later moves that moment, and then the check waits again. Otherwise it hands the
//! counts to `jobs`, which sends the "that's all" text or closes a job with no quote. A second run
//! changes nothing.
//!
//! Requirements: CARD-018, JOB-006, JOB-025, PICK-001, PRIV-002, TXT-042.

use jiff::Timestamp;
use laftly_core::api::{Claimed, Guarded, HandlerError, NewTask, enqueue};
use laftly_jobs::api::rules::WindowsEnd;
use laftly_jobs::api::{all_windows_ended, close_after_lapse, lock_for_quote_change};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::intake::QUOTE_WINDOW;
use crate::models::{self, QuotesError, WindowState};

/// The `core.task` kind of the every-window-ended check, registered by `server`.
pub const WINDOWS_KIND: &str = "quotes.windows_end";
/// The handler's fixed failure sentences (no values).
const BAD_PAYLOAD: &str = "quotes.windows_end payload is not a job and a time";
const DB: &str = "quotes.windows_end database call failed";

/// What judging a job's quote windows at a time did.
#[derive(Debug, PartialEq, Eq)]
pub enum WindowsCheck {
    /// The job has no card, so no window to end.
    NoCards,
    /// A card's window is still open until this time; the check is scheduled for it.
    Open(Timestamp),
    /// Every window has ended; what `jobs::api::all_windows_ended` did (TXT-042, JOB-025).
    Ended(Guarded<WindowsEnd>),
}

/// When the last of the job's card windows ends, or none when it has no card (PICK-001).
fn last_end(state: &WindowState) -> Option<Timestamp> {
    state
        .last_sent
        .and_then(|s| s.checked_add(QUOTE_WINDOW).ok())
}

/// Queues the check for the job's last window end; one task per job and end time (JOB-006).
pub(crate) async fn schedule(db: &mut PgConnection, job: Uuid) -> Result<(), QuotesError> {
    match last_end(&models::window_state(db, job).await?) {
        Some(end) => enqueue_at(db, job, end).await,
        None => Ok(()),
    }
}

/// Queues the check for `job` at `end`, its last window end. The key keeps the stored
/// microseconds, so a later end within the same second is its own task.
async fn enqueue_at(db: &mut PgConnection, job: Uuid, end: Timestamp) -> Result<(), QuotesError> {
    let payload = json!({"job": job, "at": end.to_string()});
    let mut task = NewTask::new(WINDOWS_KIND, payload, end);
    task.dedupe_key = Some(format!("{WINDOWS_KIND}.{job}.{}", end.as_microsecond()));
    enqueue(db, &task)
        .await
        .map_err(|_| QuotesError::Database)?;
    Ok(())
}

/// TXT-042, JOB-025, PICK-001: once every card's 24 hours have ended by `at`, passes the
/// job's counts (`quoted` and `sent` for the text, `choosable` for the close) to
/// `jobs::api::all_windows_ended`, stamped at the last window's end; while one is still open it
/// schedules itself for that end instead. It takes the job's row lock before it counts, as
/// `submit_quote` does, so a quote sent just inside the window and still being stored is counted.
/// Call it in a transaction.
///
/// # Errors
///
/// [`QuotesError::Database`] or [`QuotesError::Job`].
pub async fn windows_ended(
    db: &mut PgConnection,
    job: Uuid,
    at: Timestamp,
) -> Result<WindowsCheck, QuotesError> {
    lock_for_quote_change(db, job)
        .await
        .map_err(|_| QuotesError::Job)?;
    let state = models::window_state(db, job).await?;
    let Some(end) = last_end(&state) else {
        return Ok(WindowsCheck::NoCards);
    };
    if at < end {
        enqueue_at(db, job, end).await?;
        return Ok(WindowsCheck::Open(end));
    }
    let done = all_windows_ended(db, job, state.windows, end)
        .await
        .map_err(|_| QuotesError::Job)?;
    Ok(WindowsCheck::Ended(done))
}

/// JOB-025: when a pick fails after the last quote window ended, the window
/// timer may already have run while the job awaited confirmation. Close at
/// the failure time only if no choice remains. Never resend the all-quotes text.
/// Run inside the same transaction as the failed pick. The closing notice carries
/// the failed pick and business IDs for email delivery when texting is unavailable.
///
/// # Errors
/// Returns [`QuotesError::Job`] on a job failure and [`QuotesError::Database`] on a failed count.
pub async fn close_after_failed_pick(
    db: &mut PgConnection,
    job: Uuid,
    lapse: (Uuid, Uuid),
    at: Timestamp,
) -> Result<bool, QuotesError> {
    let status = lock_for_quote_change(db, job)
        .await
        .map_err(|_| QuotesError::Job)?;
    if !status.awaits_pick() {
        return Ok(false);
    }
    let state = models::window_state(db, job).await?;
    if state.windows.choosable != 0 || last_end(&state).is_none_or(|end| end > at) {
        return Ok(false);
    }
    let closed = close_after_lapse(db, job, lapse, at)
        .await
        .map_err(|_| QuotesError::Job)?;
    Ok(closed.applied().is_some())
}

/// The [`WINDOWS_KIND`] handler: runs [`windows_ended`] at the payload's time in one transaction.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a database failure.
pub async fn run_windows_end(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    let p = &task.payload;
    let job = p["job"].as_str().and_then(|s| Uuid::parse_str(s).ok());
    let at = p["at"].as_str().and_then(|s| s.parse::<Timestamp>().ok());
    let (Some(job), Some(at)) = (job, at) else {
        return Err(HandlerError(BAD_PAYLOAD));
    };
    let mut tx = pool.begin().await.map_err(|_| HandlerError(DB))?;
    windows_ended(&mut tx, job, at)
        .await
        .map_err(|_| HandlerError(DB))?;
    tx.commit().await.map_err(|_| HandlerError(DB))
}
