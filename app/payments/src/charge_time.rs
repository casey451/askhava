//! FEE-023 to FEE-025: when a pick's charge succeeded, without exposing its evidence.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::MoneyEventError;

/// The success time from the pick's charge evidence, or none before a successful charge.
///
/// # Errors
/// [`MoneyEventError::Database`] if the evidence cannot be read.
pub async fn charged_at(
    db: &mut PgConnection,
    pick: Uuid,
) -> Result<Option<Timestamp>, MoneyEventError> {
    sqlx::query_scalar!(
        "SELECT charged_at FROM payments.charge_evidence WHERE pick_id = $1",
        pick
    )
    .fetch_optional(db)
    .await
    .map(|at| at.map(|t| t.to_jiff()))
    .map_err(database_failure(MoneyEventError::Database))
}
