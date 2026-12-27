//! Sends check-ins by email when the homeowner cannot receive a text.
//!
//! Requirements: JOB-015, TXT-021, TXT-022, TXT-034, SEC-037.

use super::{JobText, JobTextKeys, due, email_postal};
use crate::models::IntakeError;
use crate::rules::language_from_code;
use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_jobs::api::quote_token::live_or_issue;
use laftly_jobs::api::{CHECK_IN_DAY3, job_number, lock_for_quote_change};
use laftly_messaging::api::{CheckInFacts, CheckInSender, queue_check_in_email};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

/// TXT-034, JOB-015: only a failed text gate can send a check-in by email. Recheck the job
/// under lock and commit the link only with a newly queued email (SEC-037).
pub(super) async fn check_in_by_email(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let Some(postal) = email_postal(db, keys, text, contact).await? else {
        return Ok(());
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let status = lock_for_quote_change(&mut tx, text.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    if !status.takes_check_ins() || !due(&mut tx, text).await? {
        return Ok(());
    }
    let day = if text.template == CHECK_IN_DAY3 {
        3
    } else {
        14
    };
    let job_number = job_number(&mut tx, text.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    let token = live_or_issue(&mut tx, &keys.link, text.job, now)
        .await
        .map_err(|_| IntakeError::Job)?;
    let sender = CheckInSender::from_postal(keys.outbox.clone(), postal);
    let to = (contact, language_from_code(language));
    let message = (CheckInFacts { job_number, day }, token.as_str());
    if queue_check_in_email(&mut tx, &sender, to, message, now)
        .await
        .map_err(|_| IntakeError::Outbox)?
    {
        tx.commit()
            .await
            .map_err(database_failure(IntakeError::Database))?;
    }
    Ok(())
}

/// TXT-021, TXT-022: read the stored switch and provider state, independent of the
/// sending number, which the outbox worker supplies at delivery.
pub(super) async fn homeowner_line_paused(db: &mut PgConnection) -> Result<bool, IntakeError> {
    let line = laftly_messaging::api::load_lines(db, (None, None))
        .await
        .map_err(|_| IntakeError::Database)?
        .homeowner;
    Ok(!line.texting_on || line.state.paused())
}
