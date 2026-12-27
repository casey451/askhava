//! Counts the opt-outs still filed only under an old index key.
//!
//! `server rotate-keys` uses the count to limit its [`crate::api::rekey_suppression_batch`] loop,
//! and to report what was skipped: opt-outs whose phone no contact holds. It returns a count, never
//! a digest.
//! Requirements: CON-035, PRIV-024.

use laftly_core::api::database_failure;
use laftly_privacy::api::Vault;
use sqlx::PgConnection;

use crate::suppression_rekey::RekeyError;

/// Counts the `messaging.suppression` rows held under a version other than `vault`'s active index
/// version whose opt-out event has no row under the active version: the rows the re-keying batch
/// selects (PRIV-024, CON-035).
///
/// # Errors
///
/// [`RekeyError::Database`].
pub async fn suppression_backlog(db: &mut PgConnection, vault: &Vault) -> Result<u64, RekeyError> {
    let active = i16::try_from(vault.index_version()).map_err(|_| RekeyError::Database)?;
    let count = sqlx::query_scalar!(
        "SELECT count(*) AS \"count!\" FROM messaging.suppression s \
         WHERE s.index_version <> $1 AND NOT EXISTS (SELECT 1 FROM messaging.suppression a \
           WHERE a.index_version = $1 AND a.event_id = s.event_id)",
        active
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(RekeyError::Database))?;
    Ok(count.cast_unsigned())
}

/// Counts the business text lines whose phone is known only by digests of an older index version
/// (`messaging.sender_directory`, and `messaging.sender_held` for a phone waiting for the owner's
/// approval): no batch keys them again, so once that version is dropped their texts would match
/// no business (PRIV-024).
///
/// # Errors
///
/// [`RekeyError::Database`].
pub async fn sender_line_backlog(db: &mut PgConnection, vault: &Vault) -> Result<u64, RekeyError> {
    let active = i16::try_from(vault.index_version()).map_err(|_| RekeyError::Database)?;
    let count = sqlx::query_scalar!(
        "SELECT count(*) AS \"count!\" FROM ( \
           SELECT line_id FROM messaging.sender_directory GROUP BY line_id \
           HAVING NOT bool_or(index_version = $1) \
           UNION ALL SELECT line_id FROM messaging.sender_held GROUP BY line_id \
           HAVING NOT bool_or(index_version = $1)) AS line",
        active
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(RekeyError::Database))?;
    Ok(count.cast_unsigned())
}
