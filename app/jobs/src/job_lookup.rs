//! Finds a job by the number its texts carry.
//! The owner types that number on the release page. An unknown number is `None`, never an error.
//! Requirements: JOB-024.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;

/// The job whose number is `number`, or `None` when no job has it (JOB-024).
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn job_by_number(db: &mut PgConnection, number: i64) -> Result<Option<Uuid>, JobsError> {
    sqlx::query_scalar!(
        "SELECT job_id FROM jobs.job_number WHERE number = $1",
        number
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(JobsError::Database))
}
