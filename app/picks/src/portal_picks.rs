//! Reads what the business portal shows about a pick: which ones wait, and which are confirmed.
//!
//! The business home and job page link to the Confirm page of each waiting pick. The Confirm page
//! asks how a pick ended before it says anything about a fee. Nothing here locks or changes a row.
//! Requirements: BIZ-038, PICK-021, PICK-022.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;
use crate::status::{PickStatus, settled_as};

/// How a business's Confirm of a pick was settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmedAs {
    /// The fee was paid.
    Paid,
    /// No fee was due.
    Free,
}

/// BIZ-038: every pick waiting for `business`'s Confirm now, as (pick, job), oldest first.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn waiting_confirms(
    db: &mut PgConnection,
    business: Uuid,
) -> Result<Vec<(Uuid, Uuid)>, PicksError> {
    let rows = sqlx::query!(
        "SELECT id, job_id FROM picks.pick WHERE business_id = $1 AND status = $2 \
         ORDER BY picked_at, id",
        business,
        PickStatus::AwaitingConfirm.code(),
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(rows.into_iter().map(|r| (r.id, r.job_id)).collect())
}

/// PICK-022: how pick `pick` was confirmed, or none while it waits or once it ended another way.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn confirmed_as(
    db: &mut PgConnection,
    pick: Uuid,
) -> Result<Option<ConfirmedAs>, PicksError> {
    let status = sqlx::query_scalar!("SELECT status FROM picks.pick WHERE id = $1", pick)
        .fetch_optional(db)
        .await
        .map_err(database_failure(PicksError::Database))?;
    Ok(status.as_deref().and_then(settled_as))
}
