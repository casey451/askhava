//! Tells other crates when a homeowner may be texted, without giving them the number.
//!
//! A crate above `messaging` holds only a contact ID. [`send_window`] reads the phone here, checks
//! the suppression list and answers: send now, wait until a time, or never. [`window`] is the pure
//! part, and uses the same rules as the sender. A number outside the area-code table is never
//! texted.
//! The phone never leaves this file, and it is read under this crate's own grant from the vault.
//! `intake` has no such grant on purpose.
//!
//! Requirements: CON-013, CON-028, CON-035, PRIV-004, QH-001, QH-003, QH-006.

use jiff::Timestamp;
use laftly_privacy::api::{
    Field, IndexPurpose, Purpose, Reader, Vault, normalize_phone, read_contact,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, OutboxError};
use crate::rules::{AreaCodes, Channel, Decision, Kind, Outgoing, QuietHoursError, decide};

/// When a non-urgent homeowner text may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendWindow {
    /// Inside the window in both zones: send now (QH-001).
    Now,
    /// Outside it: queue the text again for `until`, the next instant both zones are open (QH-006).
    Hold {
        /// The start of the next allowed window.
        until: Timestamp,
    },
    /// The number is on the suppression list: no text at all (CON-013, CON-028, CON-035).
    OptedOut,
    /// Not a `+1` number or its area code is not in the table: never texted (QH-003).
    NotTextable,
}

/// The window for an update text (`Kind::Update`, never a QH-004 night exception) to `phone` at
/// `now` (QH-001, QH-003, QH-006). Pure: no clock, no I/O.
///
/// # Errors
///
/// [`OutboxError::Template`] when the compiled-in area-code table or the zone data is broken.
pub fn window(table: &AreaCodes, phone: &str, now: Timestamp) -> Result<SendWindow, OutboxError> {
    let msg = Outgoing {
        phone,
        kind: Kind::Update,
        channel: Channel::Text,
        emergency_job: false,
        after_hours_business: false,
        emergency_emails: false,
    };
    match decide(table, &msg, now) {
        Ok(Decision::Send) => Ok(SendWindow::Now),
        Ok(Decision::Hold { until }) => Ok(SendWindow::Hold { until }),
        Err(QuietHoursError::NotNorthAmerican | QuietHoursError::UnknownAreaCode) => {
            Ok(SendWindow::NotTextable)
        }
        Err(QuietHoursError::InvalidTable | QuietHoursError::Zone) => Err(OutboxError::Template),
    }
}

/// The window for a non-urgent text to the homeowner with vault contact `contact` at `now`: her
/// phone is read from the vault here (`Reader::Messaging`, `Purpose::Send`, one audited read), an
/// opted-out number answers [`SendWindow::OptedOut`], else [`window`] (QH-001, QH-006, CON-013).
/// The read is audited as `Send` whatever the answer: it is the send attempt's own read, and the
/// vault has no narrower purpose for deciding whether a text may go. Call it outside a
/// transaction: the vault refuses a read inside one.
///
/// # Errors
///
/// [`OutboxError::Recipient`] when the phone cannot be read, [`OutboxError::Database`] or
/// [`OutboxError::Template`].
pub async fn send_window(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    now: Timestamp,
) -> Result<SendWindow, OutboxError> {
    Ok(checked_window(db, vault, contact, now)
        .await?
        .unwrap_or(SendWindow::NotTextable))
}

/// INT-023: true only for a normalized number outside the area table with no suppression.
/// A malformed number can never qualify. Like send_window, call outside a transaction.
///
/// # Errors
/// [`OutboxError`] if the vault, listing or area table cannot be read.
pub async fn outside_text_area(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    now: Timestamp,
) -> Result<bool, OutboxError> {
    Ok(checked_window(db, vault, contact, now).await? == Some(SendWindow::NotTextable))
}

async fn checked_window(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    now: Timestamp,
) -> Result<Option<SendWindow>, OutboxError> {
    let phone = phone_of(db, vault, contact).await?;
    let Ok(phone) = normalize_phone(phone.expose_secret()) else {
        return Ok(None);
    };
    let digests = vault.blind_index(IndexPurpose::HomeownerPhone, &phone);
    if digests.is_empty() {
        return Err(OutboxError::Database);
    }
    if models::listing(db, &digests).await?.is_some() {
        return Ok(Some(SendWindow::OptedOut));
    }
    let table = AreaCodes::embedded().map_err(|_| OutboxError::Template)?;
    window(&table, &phone, now).map(Some)
}

/// Her phone from the vault under `messaging`'s send grant (PRIV-003, PRIV-004).
async fn phone_of(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<SecretString, OutboxError> {
    let read = (Reader::Messaging, Purpose::Send);
    read_contact(db, vault, read, contact, &[Field::Phone])
        .await
        .map_err(|_| OutboxError::Recipient)?
        .phone
        .ok_or(OutboxError::Recipient)
}
