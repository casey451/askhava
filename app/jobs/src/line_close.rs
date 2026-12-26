//! Asks for the masked phone line to be closed when a job ends early.
//!
//! `jobs` and `intake` may not call `calls`, so this queues one task in the same transaction as the
//! move, and `server` runs `calls::api::run_close_line` on it. The task holds IDs, the job number,
//! a reason and the time, never a phone. Its key names the job's version: with the job alone, a
//! second pick's close would be dropped as a repeat.
//!
//! Requirements: CALL-009, CALL-010, JOB-005.

use jiff::Timestamp;
use laftly_core::api::{NewTask, enqueue};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, JobsError};
use crate::service::job_number;

/// The `core.task` kind that closes a job's masked line; `calls` handles it.
pub const LINE_CLOSE_KIND: &str = "calls.close_line";

/// Why a job's masked line closes (CALL-009, CALL-010); its [`code`](Self::code) is the payload's
/// `reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCloseReason {
    /// The homeowner cancelled the job (CALL-010: the business is told, with no strike).
    Cancelled,
    /// A check-in PROBLEM closed the job (CALL-009, JOB-015).
    Complaint,
    /// A check-in NO: the business never reached her (CALL-009, JOB-015).
    NoShow,
}

impl LineCloseReason {
    /// The payload's reason code: `cancelled`, `complaint` or `no_show`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Complaint => "complaint",
            Self::NoShow => "no_show",
        }
    }
}

/// CALL-009, CALL-010, JOB-005: queues one [`LINE_CLOSE_KIND`] task for job `job` closing
/// its masked line for `reason`, due at `now`, on `db` (the move's transaction). Call it only after
/// the move applied; the key is `calls.close_line.<job>.<version after the move>`. Returns whether
/// a task was new.
///
/// # Errors
///
/// [`JobsError::NotFound`] or [`JobsError::Database`].
pub async fn queue_line_close(
    db: &mut PgConnection,
    job: Uuid,
    reason: LineCloseReason,
    now: Timestamp,
) -> Result<bool, JobsError> {
    let number = job_number(db, job).await?;
    let version = models::load(db, job).await?.version;
    let payload = json!({
        "job": job, "number": number, "reason": reason.code(), "queued_at": now.to_string(),
    });
    let mut task = NewTask::new(LINE_CLOSE_KIND, payload, now);
    task.dedupe_key = Some(format!("{LINE_CLOSE_KIND}.{job}.{version}"));
    enqueue(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| JobsError::Database)
}
