//! Reads when a homeowner last sent HELP and when their contact was made, for their data file.
//!
//! The "Download my data" file shows both. The contact's start date also limits the opt-out records
//! in it, so a phone number that changed hands never shows the last owner's events.
//! Requirements: CON-022, CON-034, PRIV-031.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OpsError;

/// CON-034, PRIV-031: when `contact` last texted HELP, or `None` when she never did.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn help_keyword_of(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<Timestamp>, OpsError> {
    let at = sqlx::query_scalar!(
        "SELECT at FROM ops.help_keyword WHERE contact_id = $1",
        contact
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(at.map(jiff_sqlx::Timestamp::to_jiff))
}

/// CON-022, PRIV-031: when vault contact `contact` was created (its `contact_created`
/// audit row), or `None` when no such row is held.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn contact_created_at(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<Timestamp>, OpsError> {
    let at = sqlx::query_scalar!(
        "SELECT min(at) FROM ops.audit_log \
         WHERE subject_kind = 'privacy.contact' AND subject_id = $1 AND action = 'contact_created'",
        contact
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(at.map(jiff_sqlx::Timestamp::to_jiff))
}
