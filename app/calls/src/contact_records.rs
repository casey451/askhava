//! Says whether `calls` still holds a contact, asked before that contact is deleted.
//! Requirements: CALL-002, PRIV-032.

use laftly_core::api::database_failure;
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
    .map_err(database_failure(CallsError::Database))
}
