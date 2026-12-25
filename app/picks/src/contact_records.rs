//! What `picks` holds of a vault contact, asked before a typed number's contact is deleted.
//! Requirements: PRIV-032, PICK-005. Decisions: D-7676.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;

/// PRIV-032: whether `contact` was ever sent a pick code, or was released to a business.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn contact_has_pick(db: &mut PgConnection, contact: Uuid) -> Result<bool, PicksError> {
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM picks.code_attempt a WHERE a.contact_id = $1)
             OR EXISTS (SELECT 1 FROM picks.release r WHERE r.contact_id = $1)) AS "kept!""#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(|_| PicksError::Database)
}
