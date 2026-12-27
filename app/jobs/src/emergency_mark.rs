//! Marks an open job as an emergency when the homeowner chooses that later.
//!
//! [`mark_emergency`] only ever sets the mark. The job's timer was counted on the ordinary clock,
//! so this also makes that timer stale and queues it again on the emergency clock, in the caller's
//! transaction. The daily timer check then finds the new one by the same key.
//! Requirements: INT-006, INT-029, PICK-043, PICK-044.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;
use crate::service::queue_timer;
use crate::status::JobStatus;

/// The audit subject kind of a job (PRIV-028).
const SUBJECT: &str = "jobs.job";

/// Marks job `id` an emergency at `at` (INT-029, PICK-044, PICK-043): `emergency` goes from
/// false to true only, with `version` and `timer_version` bumped, one audit row and the status's
/// timer queued again from its current start under the new fence. A final job, one already marked
/// or none with this ID changes nothing. Returns `true` only when this call marked it. Runs in the
/// caller's transaction.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn mark_emergency(
    tx: &mut PgConnection,
    id: Uuid,
    at: Timestamp,
) -> Result<bool, JobsError> {
    let finals: Vec<&str> = JobStatus::ALL
        .into_iter()
        .filter(|s| s.targets().is_empty())
        .map(JobStatus::code)
        .collect();
    let row = sqlx::query!(
        "UPDATE jobs.job SET emergency = true, version = version + 1, \
         timer_version = timer_version + 1 \
         WHERE id = $1 AND NOT emergency AND status <> ALL($2::text[]) \
         RETURNING status, version, timer_version, timer_from",
        id,
        &finals as &[&str],
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(JobsError::Database))?;
    let Some(row) = row else {
        return Ok(false);
    };
    let status = JobStatus::from_code(&row.status).ok_or(JobsError::Database)?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: "emergency_marked",
        subject_kind: SUBJECT,
        subject_id: id,
        change: Change::Field("emergency"),
    };
    audit(&mut *tx, &entry)
        .await
        .map_err(|_| JobsError::Database)?;
    let fenced = (row.version, row.timer_version, true);
    queue_timer(tx, id, status, fenced, row.timer_from.to_jiff()).await?;
    tracing::debug!(job = %id, at = %at, "job marked an emergency");
    Ok(true)
}
