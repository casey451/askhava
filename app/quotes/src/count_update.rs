//! Queues the "you have more quotes" update when another quote appears.
//!
//! It is queued with the quote, one per job and business. The first quote is not counted here; its
//! text is `jobs::api::first_quote`'s. After a pick nothing is queued. `intake` runs the task,
//! keeps updates 3 hours apart and sends the text.
//! Requirements: PRIV-002, TXT-016, TXT-017, TXT-042.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_core::api::{NewTask, enqueue};
use laftly_jobs::api::JobStatus;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, QuotesError};
use crate::notify::QuotesIn;

/// The `core.task` kind of the quote-count update event (TXT-017); `intake::quote_updates` runs it.
pub const COUNT_UPDATE_KIND: &str = "quotes.count_update";

/// TXT-017, PICK-006: true when `business`'s quote on `job` is shown now (confirmed, not
/// withdrawn); read before a write to tell a newly shown quote from one shown already.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub(crate) async fn shown_now(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<bool, QuotesError> {
    Ok(models::shown_quotes(db, job).await?.contains(&business))
}

/// TXT-017, TXT-016, TXT-042: queues one count-update event for `job`, due at `now`, when
/// `business`'s quote was not shown before this write (`was_shown`) and is shown after it, and
/// the job's status read under its row lock (`status`) is Quotes ready. Anything else queues
/// nothing. A second queue for the same job and business is refused by the dedupe key.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub(crate) async fn queue_if_new(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    (status, was_shown): (JobStatus, bool),
    now: Timestamp,
) -> Result<(), QuotesError> {
    if was_shown || !status.gets_count_updates() || !shown_now(db, job, business).await? {
        return Ok(());
    }
    let mut task = NewTask::new(COUNT_UPDATE_KIND, json!({ "job": job }), now);
    task.dedupe_key = Some(format!("{COUNT_UPDATE_KIND}.{job}.{business}"));
    enqueue(db, &task)
        .await
        .map_err(|_| QuotesError::Database)?;
    Ok(())
}

/// TXT-017: the job's quotes her page shows, and every one ever confirmed, by its shown
/// number, which no edit or withdrawal clears (migration 0202).
pub(crate) async fn quotes_in(db: &mut PgConnection, job: Uuid) -> Result<QuotesIn, QuotesError> {
    let row = sqlx::query!(
        "SELECT count(shown_number) AS \"confirmed!\", \
         count(*) FILTER (WHERE confirmed AND withdrawn_at IS NULL) AS \"shown!\" \
         FROM quotes.quote WHERE job_id = $1",
        job
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let count = |v: i64| u32::try_from(v).unwrap_or(u32::MAX);
    Ok(QuotesIn {
        shown: count(row.shown),
        confirmed: count(row.confirmed),
    })
}
