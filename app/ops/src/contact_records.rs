//! What `ops` holds of a vault contact, asked before a typed number's contact is deleted.
//! Requirements: PRIV-032, CON-034, OPS-036. Decisions: D-7676.
//!
//! The audit log is not asked: every contact has its `contact_created` row there, and its rows hold
//! IDs only and stay (PRIV-010, PRIV-028).

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OpsError;

/// PRIV-032: whether `contact` texted HELP, asked for help, or is the subject of an alert or of an
/// item on the owner's list, open or not.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn contact_has_help_or_alert(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<bool, OpsError> {
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM ops.help_keyword k WHERE k.contact_id = $1)
             OR EXISTS (SELECT 1 FROM ops.help_request r WHERE r.asker_id = $1)
             OR EXISTS (SELECT 1 FROM ops.alert a WHERE a.subject_id = $1)
             OR EXISTS (SELECT 1 FROM ops.push_item p WHERE p.subject_id = $1)) AS "kept!""#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(|_| OpsError::Database)
}
