//! The phones a homeowner's call back may ring, as opaque IDs (CALL-002, CALL-012; D-7659).
//!
//! A homeowner who calls her masked line reaches the business through one of its linked phones.
//! Only this crate knows which phones a business linked and the owner approved, so
//! [`call_back_lines`] lists their IDs, the main phone first; `server` opens the number under
//! `privacy`'s `BusinessPurpose::CallBack`. No number is ever read or returned here (PRIV-016).

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::BusinessesError;

/// CALL-002, CALL-012, D-7659: the linked phones of `business` a homeowner's call back may ring,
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
    .map_err(|_| BusinessesError::Database)
}
