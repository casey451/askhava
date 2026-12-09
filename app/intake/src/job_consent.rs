//! Whether a job's homeowner may be texted about it (CON-005, CON-021, D-5848, D-6926; T693).
//!
//! [`job_sms_consented`] resolves the request that holds the job only through
//! `handlers::request_of_subject` (`intake.request_job`, kept after a close, or the request's
//! own job; one request or none, D-6038), so it answers whether or not that request is still
//! open, and then asks the one per-request predicate D-5848 made the gate of every request text:
//! an `sms` consent record of that request's own (`models::sms_consented`). A `web_chat` record
//! never counts, and a job no request holds (or two do) is never texted. `calls`' who's-calling
//! text and `picks`' missed-call text read it through the `calls::api::JobSms` the composition
//! passes in, because they may not call `intake`.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::request_of_subject;
use crate::models::{self, IntakeError};

/// CON-005, CON-021, D-5848, D-6926: whether the request holding job `job` (open or closed) has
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
