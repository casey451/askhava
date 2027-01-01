//! Lists the phones that may ring when a homeowner calls a business back.
//!
//! Only this crate knows which phones a business linked and its owner approved. [`call_back_lines`]
//! gives their IDs, the main phone first; `server` looks up the numbers. No number is read here.
//! Requirements: CALL-002, CALL-012, PRIV-016.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::BusinessesError;

/// CALL-002, CALL-012: the linked phones of `business` a homeowner's call back may ring,
/// in the order to try them: the main phone, then the others by oldest link. A phone waiting for
/// the owner's approval is left out (BIZ-033).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn call_back_lines(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Vec<Uuid>, BusinessesError> {
    sqlx::query_scalar!(
        "SELECT id FROM businesses.staff_phone WHERE business_id = $1 \
         AND approved_at IS NOT NULL ORDER BY is_main DESC, linked_at, id",
        business
    )
    .fetch_all(conn)
    .await
    .map_err(database_failure(BusinessesError::Database))
}
