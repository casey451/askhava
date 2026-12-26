//! Whether a job's homeowner may be texted about it.
//!
//! The job's own request must have an SMS consent record. A web chat record never counts, and a job
//! that no request holds, or two do, is never texted. `calls` and `picks` ask this through a
//! function the server passes in, because they may not call this crate.
//! Requirements: CON-005, CON-021.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::request_of_subject;
use crate::models::{self, IntakeError};

/// CON-005, CON-021: whether the request holding job `job` (open or closed) has
/// an `sms` consent record of its own; `false` when no single request holds the job.
///
/// # Errors
///
/// [`IntakeError::Database`] when a read fails.
pub async fn job_sms_consented(db: &mut PgConnection, job: Uuid) -> Result<bool, IntakeError> {
    match request_of_subject(db, &[job]).await? {
        Some(conversation) => models::sms_consented(db, conversation).await,
        None => Ok(false),
    }
}
