//! Shuts off a homeowner's quote-page links when an address they were sent to is replaced.
//! Requirements: SEC-037, TXT-018, INT-050, PICK-018. Decisions: D-7605.
//!
//! An update or shared address takes links before anyone confirms it, so a mistyped one may hand a
//! stranger her page. The vault address is one per homeowner, so every job of hers is covered.
//! Both functions run in the transaction that stores the new address. An email still queued for
//! the old update address is dropped at send, because it names the replaced address row
//! (`messaging`'s `email_address`).

use askhava_core::api::IdSecret;
use askhava_jobs::api::quote_token::{Browser, replace_for, revoke};
use jiff::Timestamp;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;

/// Replaces the live quote-page link of every job of vault contact `contact`, noting `browser` so
/// the page she did it on can send her on to the new link (SEC-037, TXT-018, D-7605).
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Job`]; roll the caller's transaction back.
pub async fn replace_quote_links(
    tx: &mut PgConnection,
    secret: &IdSecret,
    (contact, browser): (Uuid, &Browser),
    at: Timestamp,
) -> Result<(), IntakeError> {
    for job in jobs_of(tx, contact).await? {
        replace_for(tx, secret, (job, browser), at)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    Ok(())
}

/// Revokes the live quote-page link of every job of vault contact `contact` (INT-050, D-7605): the
/// web chat has no page to send on, and the next message or her LIST makes a new link.
pub(crate) async fn revoke_quote_links(
    tx: &mut PgConnection,
    contact: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    for job in jobs_of(tx, contact).await? {
        revoke(tx, job, at).await.map_err(|_| IntakeError::Job)?;
    }
    Ok(())
}

/// Every job of `contact`'s requests, open or closed, in one order so two calls never deadlock.
async fn jobs_of(db: &mut PgConnection, contact: Uuid) -> Result<Vec<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT j.id AS "id!" FROM intake.homeowner h
           JOIN intake.conversation c ON c.homeowner_id = h.id
           CROSS JOIN LATERAL (SELECT c.job_id AS id UNION SELECT r.job_id
             FROM intake.request_job r WHERE r.conversation_id = c.id) j
           WHERE h.contact_id = $1 AND j.id IS NOT NULL ORDER BY 1"#,
        contact,
    )
    .fetch_all(db)
    .await
    .map_err(|_| IntakeError::Database)
}
