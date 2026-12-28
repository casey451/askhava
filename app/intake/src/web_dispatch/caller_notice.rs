//! Reads the current caller notice for an authorized web chat.
//! Requirements: CON-021, TXT-027, TXT-034, TXT-039.

use jiff::Timestamp;
use sqlx::{PgConnection, types::Uuid};

use crate::models::{self, IntakeError};
use crate::rules::Settings;

/// A job link alone cannot authorize a caller notice. Check its one request and
/// the release's contact while the verified page still holds the request lock.
pub(super) async fn body(
    tx: &mut PgConnection,
    (id, job): (Uuid, Uuid),
    settings: Settings,
    now: Timestamp,
) -> Result<Option<String>, IntakeError> {
    if crate::handlers::request_of_subject(tx, &[job]).await? != Some(id) {
        return Ok(None);
    }
    let (contact, code) = models::recipient(tx, id)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let on = settings.spanish_conversations_on;
    let language = crate::rules::consent_language(crate::rules::language_from_code(&code), on);
    laftly_picks::api::web_call_notice(tx, (job, contact), (language, on), now)
        .await
        .map_err(|_| IntakeError::Database)
}
