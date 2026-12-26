//! Which language a homeowner's page or text about a job is shown in.
//!
//! Spanish only when the job's request is stored as Spanish and the "Spanish conversations" switch
//! is on. Anything else, a job no request holds included, is English.
//! Requirements: CON-026, PICK-016, TXT-039.

use laftly_messaging::api::{Language, spanish_switch};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, IntakeError};
use crate::rules::consent_language;
use crate::service::request_language;

/// TXT-039, CON-026, PICK-016: the language for job `job`'s homeowner: Spanish only
/// when the request holding it is Spanish and Spanish conversations are on; English otherwise,
/// and English when no request holds the job.
///
/// # Errors
///
/// [`IntakeError::Database`] when a read or the switch fails; [`IntakeError::UnknownRequest`]
/// when the request row is gone.
pub async fn job_language(db: &mut PgConnection, job: Uuid) -> Result<Language, IntakeError> {
    let Some((conversation, _)) = models::request_of_job(db, job).await? else {
        return Ok(Language::En);
    };
    let asked = request_language(db, conversation).await?;
    let switch = spanish_switch(db)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(consent_language(asked, switch.is_on()))
}
