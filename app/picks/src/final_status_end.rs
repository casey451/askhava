//! Ends a job's waiting picks when the job reaches a final status.
//!
//! `aftermath::run_final_status` calls [`end_for_final`] in its transaction. Every pick still
//! waiting or in Payment pending ends as `job_final` through `connect::end_pending`: its
//! PaymentIntent is cancelled, and a success, before or after, is refunded once. A pick already
//! paid, free or ended is left alone, and no backup is offered.
//! Running twice changes nothing. An auto-confirm charge with no stored PaymentIntent would not be
//! cancelled here, but auto-confirm is not connected yet (see `docs/status.md`).
//! Requirements: FEE-021, PICK-038, QH-007.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_jobs::api::JobStatus;
use laftly_ops::api::Actor;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::connect::{PendingEnd, end_pending};
use crate::models::PicksError;
use crate::status::PickStatus;

/// FEE-021, PICK-038: when `job`'s current `status` is final, ends every waiting,
/// not-ended pick of the job at `at` in the caller's transaction, through [`end_pending`] with
/// [`PendingEnd::JobFinal`] as the system, cancelling each pick's PaymentIntent. Returns how many
/// picks this call found waiting; a replay, or a status not final, ends none.
///
/// # Errors
/// [`PicksError::Database`], or [`end_pending`]'s errors (roll back).
pub async fn end_for_final(
    tx: &mut PgConnection,
    job: Uuid,
    status: JobStatus,
    at: Timestamp,
) -> Result<usize, PicksError> {
    if !status.is_final() {
        return Ok(0);
    }
    let picks = sqlx::query_scalar!(
        "SELECT id FROM picks.pick WHERE job_id = $1 AND status = $2 AND ended_at IS NULL \
         ORDER BY id",
        job,
        PickStatus::AwaitingConfirm.code(),
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    for &pick in &picks {
        end_pending(tx, (pick, job), PendingEnd::JobFinal, (Actor::System, at)).await?;
    }
    Ok(picks.len())
}
