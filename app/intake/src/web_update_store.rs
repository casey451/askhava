//! Stores a web homeowner's choice of email or text updates, and the email address.
//!
//! The caller owns the transaction and must already hold the homeowner's and the request's locks.
//! Requirements: INT-050.
use crate::link_shutoff::revoke_quote_links;
use crate::models::{self, IntakeError};
use crate::web_chat::lock_homeowner_of;
use jiff::Timestamp;
use laftly_messaging::api::{UpdateChannel, set_update_channel};
use laftly_privacy::api::{
    UpdateAddress, Vault, keep_conversation_address, replaces_update_address,
    store_web_chat_address,
};
use sqlx::{PgConnection, types::Uuid};

/// Durable steps of the web update choice; no submitted words or email are stored here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebUpdateMark {
    /// The choice was shown.
    Asked,
    /// An address was requested for email updates.
    ForEmail,
    /// An address was requested for both channels.
    ForBoth,
    /// The one invalid-address re-ask was used.
    BadAddress,
    /// The extra text-unavailable reply was shown.
    TextUnavailable,
    /// The choice is finished and cannot reopen on this request.
    Closed,
}

impl WebUpdateMark {
    const fn key(self) -> &'static str {
        match self {
            Self::Asked => "web_updates_asked",
            Self::ForEmail => "web_updates_for_email",
            Self::ForBoth => "web_updates_for_both",
            Self::BadAddress => "web_updates_bad_address",
            Self::TextUnavailable => "web_updates_text_unavailable",
            Self::Closed => "web_updates_closed",
        }
    }
}

/// Read one durable marker for the exact request.
///
/// # Errors
/// Returns the intake database error if the read fails.
pub async fn has_web_update_mark(
    db: &mut PgConnection,
    request: Uuid,
    mark: WebUpdateMark,
) -> Result<bool, IntakeError> {
    Ok(models::latest_answer(db, request, mark.key())
        .await?
        .is_some())
}

/// Store a marker once, returning whether a row was added. Closed 11a never reopens.
/// Call inside the verified page transaction under its homeowner and request locks.
///
/// # Errors
/// Returns the intake database error if a lock, read or write fails.
pub async fn mark_web_update(
    db: &mut PgConnection,
    request: Uuid,
    mark: WebUpdateMark,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    if !models::lock_conversation(db, request).await? {
        return Ok(false);
    }
    if has_web_update_mark(db, request, WebUpdateMark::Closed).await?
        || has_web_update_mark(db, request, mark).await?
    {
        return Ok(false);
    }
    models::insert_plain(db, request, (mark.key(), "yes"), now).await?;
    Ok(true)
}

/// Accept only a literal address; the privacy parser also checks the address shape.
fn literal_address(typed: &str) -> Option<UpdateAddress> {
    let typed = typed.trim();
    if typed.matches('@').count() != 1
        || typed.contains(['<', '>'])
        || typed.chars().any(char::is_whitespace)
    {
        return None;
    }
    UpdateAddress::parse(typed)
}

/// Save the web-chat update address, channel and conversation address together.
/// The verified caller must supply its contact, hold the homeowner lock, and roll back its
/// transaction on every error. This function never begins or commits a transaction.
/// SEC-037: replacing a different address also revokes her live quote-page links, which
/// that address may have been sent.
/// Returns false without any writes for invalid addresses or a text-only choice.
///
/// # Errors
/// Vault failures map to `IntakeError::Vault`; channel failures to `IntakeError::Database`; a link
/// that can't be revoked to `IntakeError::Job`.
pub async fn store_web_update_address(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    typed: &str,
    channel: UpdateChannel,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    if channel == UpdateChannel::Text {
        return Ok(false);
    }
    let Some(address) = literal_address(typed) else {
        return Ok(false);
    };
    lock_homeowner_of(db, contact).await?;
    if replaces_update_address(db, vault, contact, &address)
        .await
        .map_err(|_| IntakeError::Vault)?
    {
        revoke_quote_links(db, contact, now).await?;
    }
    store_web_chat_address(db, vault, contact, &address, now)
        .await
        .map_err(|_| IntakeError::Vault)?;
    set_update_channel(db, contact, channel, now)
        .await
        .map_err(|_| IntakeError::Database)?;
    // `keep_conversation_address`'s shape check equals `UpdateAddress::parse`, so `false` here
    // is unexpected; it still fails the caller's transaction rather than keeping two of three.
    keep_conversation_address(db, vault, contact, typed.trim())
        .await
        .map_err(|_| IntakeError::Vault)?
        .then_some(true)
        .ok_or(IntakeError::Vault)
}
