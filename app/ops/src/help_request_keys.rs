//! Lists the help requests one homeowner asked, for "Delete my data".
//!
//! A request with no job keeps its words in `privacy` under the request's own ID, so the delete
//! needs these IDs to find them. It reads IDs only and writes nothing; `help_requests.rs` is the
//! one writer.
//! Requirements: PRIV-006, PRIV-011, PRIV-030.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OpsError;

/// PRIV-011, PRIV-030: the ID of every help request the homeowner with vault contact
/// `contact` asked (`Asker::Homeowner(contact)`), open or closed, oldest first; empty when none.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn help_requests_of_homeowner(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<Uuid>, OpsError> {
    sqlx::query_scalar!(
        "SELECT id FROM ops.help_request WHERE asker = 'homeowner' AND asker_id = $1 \
         ORDER BY opened_at, id",
        contact
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OpsError::Database))
}
