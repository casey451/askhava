//! Shuts off a homeowner's quote-page links when an address they were sent to is replaced.
//! Requirements: SEC-037, TXT-018, INT-050, PICK-018. Decisions: D-7605.
//!
//! An update or shared address takes links before anyone confirms it, so a mistyped one may hand a
//! stranger her page. The vault address is one per homeowner, so every job of hers is covered.
//! Both functions run in the transaction that stores the new address. An email still queued for
//! the old update address is dropped at send, because it names the replaced address row
//! (`messaging`'s `email_address`).
//!
//! The lock order is in `jobs`' `quote_token` module: take her homeowner row before writing the
//! address (each function takes it again), and, in a transaction that also picks, her waiting picks
//! and jobs before the pick (`portals`' `pick_flow::store`).

use askhava_core::api::IdSecret;
use askhava_jobs::api::quote_token::{Browser, replace_for, revoke};
use jiff::Timestamp;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;
use crate::purge::jobs_of_contact;
use crate::web_chat::lock_homeowner_of;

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
    for job in locked_jobs_of(tx, contact).await? {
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
    for job in locked_jobs_of(tx, contact).await? {
        revoke(tx, job, at).await.map_err(|_| IntakeError::Job)?;
    }
    Ok(())
}

/// Every job of `contact`'s requests, open or closed, in ID order (the lock order of
/// `jobs`' `quote_token`), under her homeowner lock, so none is added meanwhile.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn locked_jobs_of(
    tx: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<Uuid>, IntakeError> {
    lock_homeowner_of(tx, contact).await?;
    let mut jobs = jobs_of_contact(tx, contact).await?;
    jobs.sort_unstable();
    Ok(jobs)
}
