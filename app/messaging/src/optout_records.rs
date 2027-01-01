//! Lists a homeowner's own opt-outs and restarts, for "Download my data".
//!
//! [`optout_records`] returns the action, the channel and the time of each. It starts from the day
//! the contact was created, so a reused number never shows an earlier holder's events; with no such
//! day on record it returns nothing.
//! Requirements: CON-022, CON-035, PRIV-031.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_ops::api::contact_created_at;
use laftly_privacy::api::phone_digests;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OutboxError;

/// One opt-out or START event of hers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptOutRecord {
    /// True for a START (texts back on), false for an opt-out.
    pub start: bool,
    /// The stored channel: `text`, `email`, `email_reply`, `help_form`, `portal`, `owner`,
    /// `carrier` or `web_chat`.
    pub channel: String,
    /// When it took effect.
    pub at: Timestamp,
}

/// PRIV-031, CON-022: `contact`'s opt-out and START events, oldest first, each at or after
/// her contact's creation; none when she has no phone digest or no creation time is held.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn optout_records(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<OptOutRecord>, OutboxError> {
    let digests = phone_digests(db, contact)
        .await
        .map_err(|_| OutboxError::Database)?;
    let created = contact_created_at(db, contact)
        .await
        .map_err(|_| OutboxError::Database)?;
    let Some(since) = created.filter(|_| !digests.is_empty()) else {
        return Ok(Vec::new());
    };
    let hashes: Vec<Vec<u8>> = digests.iter().map(|(_, d)| d.to_vec()).collect();
    let rows = sqlx::query!(
        "SELECT action, channel, effective_at FROM messaging.optout_event \
         WHERE digest = ANY($1) AND effective_at >= $2 ORDER BY effective_at, id",
        &hashes,
        since.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| OptOutRecord {
            start: r.action == "start",
            channel: r.channel,
            at: r.effective_at.to_jiff(),
        })
        .collect())
}

/// Whether a known phone is absent from the current suppression list. Unlike
/// the data export, this checks the number even if an earlier holder opted out.
/// An absent phone never gives a page permission to promise a text.
///
/// # Errors
/// [`OutboxError::Database`] when either index cannot be read.
pub async fn contact_unlisted(db: &mut PgConnection, contact: Uuid) -> Result<bool, OutboxError> {
    let digests = phone_digests(db, contact)
        .await
        .map_err(|_| OutboxError::Database)?;
    Ok(!digests.is_empty() && crate::models::listing(db, &digests).await?.is_none())
}
