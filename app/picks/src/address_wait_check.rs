//! Says whether a pick's release is still waiting for an emergency job's street address.
//!
//! `picks.address_wait` holds one row per pick whose release came before the address, written only
//! after a proof from `payments`. `server` asks [`awaiting_address`] before it clears the pick
//! again through `payments::api::reclear_release`, so a stored success alone never makes a first
//! release.
//! The read locks the pick's own row, not the wait row: the app role has no UPDATE on
//! `picks.address_wait`, and PostgreSQL refuses a row lock without it. Every status move updates
//! that pick row, so none can commit between this read and the caller's settle.
//! Requirements: INT-029, PICK-022, SEC-030.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;

/// True when `pick` has its `picks.address_wait` row (INT-029); locks
/// the pick's `picks.pick` row `FOR UPDATE` until the caller's transaction ends, as `settle_at`
/// does next: two handlers that both held a share of it would wait on each other. An
/// unknown pick is `false`.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn awaiting_address(conn: &mut PgConnection, pick: Uuid) -> Result<bool, PicksError> {
    let found = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM picks.address_wait w WHERE w.pick_id = p.id) AS "found!"
           FROM picks.pick p WHERE p.id = $1 FOR UPDATE OF p"#,
        pick
    )
    .fetch_optional(conn)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(found.unwrap_or(false))
}
