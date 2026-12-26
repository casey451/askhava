//! The daily delete of web chat sessions that started over a week ago.
//!
//! A session's browser binding ends an hour after it starts, or 24 hours after its code, so a week
//! later no page can use it. A session that an `intake.consent_record` names is part of that
//! consent's evidence: its row stays as long as the record does, without its key and browser
//! digests. Once the record itself is purged (CON-022) the next run deletes the session too.
//! `intake.conversation.first_inbox_id` can hold a session's ID too (`web_chat` stores it when the
//! page gave no message ID) and keeps it after the session has gone. It has no foreign key: it only
//! names the message that opened the request, and the one query that reads it against sessions
//! (`web_dispatch::originating_photo_session`) starts from a page with a live key.
//! Requirements: CON-022, CON-025, PRIV-010.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgPool;

use crate::models::IntakeError;

/// PRIV-010: for the sessions started more than 7 days before `now`, deletes each one no
/// consent record names and clears both digests of the others, at most `most` rows a statement;
/// returns how many rows it deleted or cleared. Safe to run twice: a cleared session is not
/// counted again.
///
/// # Errors
///
/// [`IntakeError::Database`] when either part failed; the other part still ran, and the batches
/// already done stay done.
pub async fn purge_chat_sessions(
    pool: &PgPool,
    now: Timestamp,
    most: i64,
) -> Result<u64, IntakeError> {
    let deleted = delete_unnamed(pool, now, most).await;
    let cleared = clear_named(pool, now, most).await;
    Ok(deleted? + cleared?)
}

/// Whether a batch of `done` rows filled its limit `most`, so another may be waiting.
fn full(done: u64, most: i64) -> bool {
    done > 0 && u64::try_from(most).is_ok_and(|most| done >= most)
}

async fn delete_unnamed(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, IntakeError> {
    let mut total = 0;
    loop {
        let gone = sqlx::query!(
            "DELETE FROM intake.web_chat_session WHERE id IN \
             (SELECT s.id FROM intake.web_chat_session s \
             WHERE s.started_at < $1::timestamptz - interval '7 days' AND NOT EXISTS \
             (SELECT 1 FROM intake.consent_record r WHERE r.web_chat_session = s.id) LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(database_failure(IntakeError::Database))?
        .rows_affected();
        total += gone;
        if !full(gone, most) {
            return Ok(total);
        }
    }
}

/// Clears the digests of the old sessions [`delete_unnamed`] left, which a consent record names.
async fn clear_named(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, IntakeError> {
    let mut total = 0;
    loop {
        let cleared = sqlx::query!(
            "UPDATE intake.web_chat_session SET key_digest = NULL, browser_digest = NULL \
             WHERE id IN (SELECT s.id FROM intake.web_chat_session s \
             WHERE s.started_at < $1::timestamptz - interval '7 days' \
             AND (s.key_digest IS NOT NULL OR s.browser_digest IS NOT NULL) LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(database_failure(IntakeError::Database))?
        .rows_affected();
        total += cleared;
        if !full(cleared, most) {
            return Ok(total);
        }
    }
}
