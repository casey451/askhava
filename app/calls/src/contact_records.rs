//! What `calls` holds of a vault contact, asked before a typed number's contact is deleted.
//! Requirements: PRIV-032, CALL-002. Decisions: D-7676.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::CallsError;

/// PRIV-032: whether `contact` has or had a call line (`calls.number_pool.homeowner_id` is the
/// vault contact).
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn contact_has_line(db: &mut PgConnection, contact: Uuid) -> Result<bool, CallsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM calls.number_pool l WHERE l.homeowner_id = $1) AS "kept!""#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(|_| CallsError::Database)
}
