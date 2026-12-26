//! The limits on sending and trying phone codes in the web chat.
//!
//! A send is counted for the visitor's address before the number is looked up or stored, then for
//! the number. A wrong try counts on the number across every chat, so a new chat gives no fresh
//! tries.
//! Requirements: SEC-014, SEC-020, SEC-055.

use jiff::Timestamp;
use laftly_privacy::api::{UsPhone, Vault};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::{ChatError, CodeStep, Session, live, same_contact, verify_to};
use crate::limits::{Admission, CODE_TRIES_PER_NUMBER, Key, admit_with};
use crate::models::IntakeError;

/// SEC-014: goes on when the code step admits a send for the address (no `contact`) or for
/// her `contact`. A refusal says whether the session's last code to this number still works, so the
/// page can leave its code box open.
pub(super) async fn admit_send<C: CodeStep>(
    db: &mut PgConnection,
    (code, vault, s, number): (&C, &Vault, &Session, &UsPhone),
    contact: Option<Uuid>,
    now: Timestamp,
) -> Result<(), ChatError> {
    if code.admit_send(db, contact, now).await? {
        return Ok(());
    }
    let same = same_contact(db, vault, &verify_to(number), s.contact).await?;
    if same.is_some() && live(db, s, now).await? {
        return Err(ChatError::SendLimitLive);
    }
    Err(ChatError::SendLimit)
}

/// SEC-020, SEC-055: counts one try on the session's number across every chat. It runs only
/// after `reserve` took a try of a live challenge, so nobody spends her tries without a code sent
/// to her number; a refused try stays spent on its own session.
pub(super) async fn number_has_tries(
    db: &mut PgConnection,
    s: &Session,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let contact = s.contact.ok_or(IntakeError::Database)?;
    let checks = [(CODE_TRIES_PER_NUMBER, Key::Record(contact))];
    let admission = admit_with(db, &checks, now).await;
    Ok(admission.map_err(|_| ChatError::Limit)? == Admission::Admitted)
}
