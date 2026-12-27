//! Closes the payment of a pick that ended while its business was pressing Confirm, or before.
//! Requirements: FEE-020, FEE-021, PICK-044.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use sqlx::{PgConnection, types::Uuid};

use crate::models::PicksError;

/// FEE-021, FEE-020: closes the PaymentIntent of pick `pick`, which the caller just ended in `tx`
/// (an auto-confirm that fell back leaves one open), so no later charge of it stands; a success
/// already stored for the ended pick gets its one late-success refund. Never call it for a pick
/// the caller did not end: a settled pick would be refunded. Nothing happens with no open
/// PaymentIntent.
///
/// # Errors
/// [`PicksError::Database`]
pub(crate) async fn close_intent(
    tx: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<(), PicksError> {
    laftly_payments::api::end_pick_intent(tx, pick, at)
        .await
        .map_err(|_| PicksError::Database)
        .map(drop)
}

/// FEE-021, FEE-020: lock the pick before its intent; only an ended pick ends its intent.
/// Call in a new transaction after the provider call, even when that call failed.
///
/// # Errors
/// [`PicksError::Database`] on a failed lock or intent update.
pub async fn end_intent_if_ended(
    tx: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<(), PicksError> {
    let ended = sqlx::query_scalar!(
        r#"SELECT ended_at IS NOT NULL AS "ended!" FROM picks.pick WHERE id = $1 FOR UPDATE"#,
        pick
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    if ended == Some(true) {
        laftly_payments::api::end_pick_intent(tx, pick, at)
            .await
            .map_err(|_| PicksError::Database)?;
    }
    Ok(())
}
