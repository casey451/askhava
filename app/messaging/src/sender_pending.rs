//! Handles the two directory steps of a business's "LINK <PIN>" text.
//!
//! [`sender_line`] says which linked phone wrote, so `calls` can check that it was the business's
//! main phone. [`sender_put_pending`] then files the new phone's digests under its own line. If
//! another phone holds one, nothing is filed ([`OutboxError::SenderTaken`]) and the caller's
//! transaction stays usable.
//! Requirements: CALL-011, CALL-012, PRIV-002.

use laftly_core::api::database_failure;
use laftly_privacy::api::{IndexPurpose, Vault, normalize_phone};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, OutboxError};

/// The business and line ID of linked phone `phone`, if it is a linked main or staff phone
/// (CALL-012). Matches any `sender-dir` key version (PRIV-024).
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn sender_line(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
) -> Result<Option<(Uuid, Uuid)>, OutboxError> {
    let phone = normalize_phone(phone).map_err(|_| OutboxError::BadPhone)?;
    let (versions, hashes): (Vec<i16>, Vec<Vec<u8>>) = vault
        .blind_index(IndexPurpose::SenderDir, &phone)
        .iter()
        .filter_map(|(v, d)| Some((i16::try_from(*v).ok()?, d.to_vec())))
        .unzip();
    let row = sqlx::query!(
        "SELECT d.business_id, d.line_id FROM messaging.sender_directory d \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON d.index_version = k.v AND d.digest = k.h LIMIT 1",
        &versions,
        &hashes
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| (r.business_id, r.line_id)))
}

/// Files `digests` (one per `sender-dir` key version, already keyed) as phone `line` of
/// `business`, in a savepoint of the caller's transaction (CALL-011). A digest another
/// phone holds rolls back the savepoint only and is [`OutboxError::SenderTaken`].
///
/// # Errors
///
/// [`OutboxError::SenderTaken`] or [`OutboxError::Database`].
pub async fn sender_put_pending(
    db: &mut PgConnection,
    (business, line): (Uuid, Uuid),
    digests: &[(u16, [u8; 32])],
) -> Result<(), OutboxError> {
    let mut savepoint = db
        .begin()
        .await
        .map_err(database_failure(OutboxError::Database))?;
    models::put_sender(&mut savepoint, (business, line), digests).await?;
    savepoint
        .commit()
        .await
        .map_err(database_failure(OutboxError::Database))
}
