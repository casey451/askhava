//! Tells `picks` when a job is over, so waiting picks end and the other quoters hear it once.
//!
//! A move into a final status queues one task in the same transaction, because `jobs` may not call
//! `picks`. The task carries the time of the move, exactly as the job's history has it.
//!
//! Requirements: PICK-026, QH-007.

use jiff::Timestamp;
use laftly_core::api::{NewTask, enqueue};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;
use crate::status::JobStatus;

/// The `core.task` kind a move into a final status queues; `picks` handles it (PICK-026).
pub const FINAL_STATUS_KIND: &str = "jobs.final_status";

/// PICK-026, QH-007: queues one [`FINAL_STATUS_KIND`] task for job `job`
/// when `status` is final (`JobStatus::is_final`), due at `at` and carrying `at` as the close time,
/// on `db` (the move's transaction); a final status has no arrow out, so the key is the job's
/// alone. Nothing for any other status.
///
/// # Errors
///
/// [`JobsError::Database`].
pub(crate) async fn queue_final_status(
    db: &mut PgConnection,
    job: Uuid,
    status: JobStatus,
    at: Timestamp,
) -> Result<(), JobsError> {
    if !status.is_final() {
        return Ok(());
    }
    let payload = json!({ "job": job, "status": status.code(), "at": at.to_string() });
    let mut task = NewTask::new(FINAL_STATUS_KIND, payload, at);
    task.dedupe_key = Some(format!("{FINAL_STATUS_KIND}.{job}"));
    enqueue(db, &task)
        .await
        .map(drop)
        .map_err(|_| JobsError::Database)
}
