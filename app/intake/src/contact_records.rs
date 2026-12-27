//! What `intake` holds of a vault contact, asked before a typed number's contact is deleted.
//!
//! A right code in the web chat ends the contact's mark as a typed number at once
//! (`web_chat::finish_check`), before the request opens. The chat's own row says so only when a
//! request did open: not after a full new-request limit or an age stop in the replayed words.
//! Requirements: CON-022, CON-025, PRIV-032.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;

/// How long after its start or its code a web chat counts as open: past any binding (an hour before
/// the code, 24 hours after it).
const OPEN_CHAT: SignedDuration = SignedDuration::from_hours(24);

/// PRIV-032: whether `contact` has a request, consent record or property (each belongs to a
/// homeowner row, and every request makes one), a chat whose right code opened or joined a request, or
/// a place in the consent sweep's wait list. Such a contact is kept for good under the other retention rules.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn contact_has_request(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM intake.homeowner h WHERE h.contact_id = $1)
             OR EXISTS (SELECT 1 FROM intake.property p WHERE p.contact_id = $1)
             OR EXISTS (SELECT 1 FROM intake.consent_phone_wait w WHERE w.contact_id = $1)
             OR EXISTS (SELECT 1 FROM intake.web_chat_session s WHERE s.contact_id = $1
               AND (s.verified_at IS NOT NULL OR s.code_used_at IS NOT NULL
                 OR s.conversation_id IS NOT NULL))) AS "kept!""#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// PRIV-032: whether a web chat that names `contact` may still be open at `now`: started or sent a
/// code in the last 24 hours, or its code still works.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn contact_in_open_chat(
    db: &mut PgConnection,
    contact: Uuid,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.web_chat_session s WHERE s.contact_id = $1
             AND (s.started_at > $2 OR s.code_sent_at > $2 OR s.code_expires_at > $3)) AS "open!""#,
        contact,
        (now - OPEN_CHAT).to_sqlx() as _,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}
