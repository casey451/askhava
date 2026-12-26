//! One-time codes for a press and for the Confirm link in an email.
//!
//! The two uses are kept apart by `Purpose`. `send_confirm_code` and `check_confirm_code` are the
//! page's own "Text me a code". `send_link_code` and `check_link_code` serve the emailed link,
//! which may also send the code by email; `server`'s action links call them.
//! Never break: codes go only to the person's own phone or address, which is never logged or shown,
//! and no database connection is held while the code service is asked.
//! Requirements: BIZ-046, SEC-004, SEC-014, SEC-020, SEC-027, SEC-055, TXT-038.

use std::net::IpAddr;
use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_core::api::database_failure;
use laftly_intake::api::Admission;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::business_auth::{CodeAddress, CodeFuture, CodeTo};
use crate::business_portal::inbox_shared;
use crate::code_challenge::{
    ConfirmCodeProof, Purpose, open_confirm_challenge, reserve_confirm_try,
};
use crate::limits::{admit_code_send, admit_code_try};
use crate::session::PortalsError;

/// The Confirm code's parts (SEC-027, TXT-038): the same Verify, [`CodeAddress`] and key secret
/// [`crate::business_auth::DeviceCodes`] is built from; never the outbox.
pub struct ConfirmCodes<V> {
    verify: V,
    to: Box<dyn CodeAddress>,
    key: SecretString,
}

impl<V: VerifyAdapter + Send + Sync> ConfirmCodes<V> {
    /// Codes sent and checked by `verify`, to the phone `to` names, keyed with `key`.
    pub fn new(verify: V, to: impl CodeAddress, key: SecretString) -> Self {
        Self {
            verify,
            to: Box::new(to),
            key,
        }
    }

    /// Where the link's code goes: the person's own texting phone, else their sign-in address while
    /// their inbox is not marked shared. `None` for an empty address or a shared inbox, so nothing
    /// is sent. The connection is given back before Verify is asked (SEC-004, SEC-027).
    async fn link_to(&self, pool: &PgPool, person: Uuid) -> Result<Option<CodeTo>, PortalsError> {
        let mut conn = pool
            .acquire()
            .await
            .map_err(database_failure(PortalsError::Database))?;
        let to = self.to.code_to(&mut conn, person).await?;
        if matches!(&to, CodeTo::Email(address) if address.expose_secret().is_empty()) {
            return Ok(None);
        }
        if matches!(to, CodeTo::Phone(_)) {
            return Ok(Some(to));
        }
        let shared = inbox_shared(&mut conn, person).await;
        let shared = shared.map_err(|_| PortalsError::Database)?;
        Ok((!shared).then_some(to))
    }

    /// The person's own linked phone that takes texts; none for an email-only person.
    async fn phone(&self, pool: &PgPool, person: Uuid) -> Result<Option<String>, PortalsError> {
        let mut conn = pool
            .acquire()
            .await
            .map_err(database_failure(PortalsError::Database))?;
        Ok(match self.to.code_to(&mut conn, person).await? {
            CodeTo::Phone(phone) => Some(phone.expose_secret().to_owned()),
            CodeTo::Email(_) => None,
        })
    }
}

/// What one code send did (SEC-004, SEC-014, SEC-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeSent {
    /// Verify texted a code to the person's own phone.
    Sent,
    /// Verify emailed a code to the person's own sign-in address (SEC-004; link only).
    Emailed,
    /// The person has no phone that takes texts, so nothing was sent.
    NoPhone,
    /// A SEC-014 send limit refused it; nothing was sent.
    Limited,
    /// Verify did not take it.
    Failed,
    /// The live challenge has no tries left. No new code was sent.
    Exhausted,
}

impl CodeSent {
    /// The line the page shows after the send.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Exhausted => "No tries left. Wait 10 minutes before asking for a new code.",
            Self::Sent => "We texted a code to your phone. Type it below.",
            Self::Emailed => "We emailed a code to your sign-in address. Type it below.",
            Self::NoPhone => {
                "We can't text you a code, so you can't confirm yet. In your portal, link a phone that gets texts."
            }
            Self::Limited => {
                "You've asked for too many codes. Try again in an hour, or tomorrow if you see this again."
            }
            Self::Failed => "We couldn't send the code. Press \"Text me a code\" again.",
        }
    }
}

/// Texts `person` a Confirm code for `pick`, to their own phone only. The phone is looked up first,
/// so a person without one ([`CodeSent::NoPhone`]) uses up no send. Then the send limits must admit
/// it: per IP, 5 a day per person, and the global `threshold`. A live code with no tries left
/// answers [`CodeSent::Exhausted`] and Verify is not asked (SEC-014, SEC-027, TXT-038).
///
/// # Errors
/// [`PortalsError::Database`] when a limit or the phone lookup fails.
pub async fn send_confirm_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<CodeSent, PortalsError> {
    let Some(phone) = codes.phone(pool, person).await? else {
        return Ok(CodeSent::NoPhone);
    };
    let request = (ip, person, pick);
    if let Some(stop) =
        confirm_send_stop(pool, Purpose::ConfirmPress, request, (now, threshold)).await?
    {
        return Ok(stop);
    }
    let parts = [pick.to_string(), person.to_string(), now.to_string()];
    let key = IdempotencyKey::derive(
        &codes.key,
        "verify.confirm_code",
        &parts.each_ref().map(String::as_str),
    );
    let sent = codes.verify.send_code(&key, &phone, CodeChannel::Sms).await;
    Ok(if sent.is_ok() {
        CodeSent::Sent
    } else {
        CodeSent::Failed
    })
}

/// What one Confirm code try answered (SEC-014, SEC-020, SEC-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// Verify accepted a reserved challenge: consume the bound proof with the action.
    Right(ConfirmCodeProof),
    /// Not 6 digits: no try was spent.
    Missing,
    /// Verify said no.
    Wrong,
    /// Verify ended the code (its 5 checks, its 10 minutes), or the person has no phone.
    Ended,
    /// Verify was not reached or gave no answer (a network failure): the code may still be good.
    Unchecked,
    /// A SEC-020 try limit refused it; Verify was not asked.
    Limited,
}

impl CodeCheck {
    /// The code field's error, none when it was right.
    #[must_use]
    pub const fn error(self) -> Option<&'static str> {
        match self {
            Self::Right(_) => None,
            Self::Missing => Some("Type the 6-digit code from our text."),
            Self::Wrong => Some("That code isn't right. Check the text and type it again."),
            Self::Ended => Some("That code has run out. Press \"Text me a code\" for a new one."),
            Self::Unchecked => Some("We couldn't check the code. Type it again, then confirm."),
            Self::Limited => Some(
                "Too many wrong codes. Wait an hour, then press \"Text me a code\" for a new one.",
            ),
        }
    }
}

/// Checks a typed `code` for this pick and this person. The try limits come first: 20 an hour per
/// IP and per `business`. With no live code for the pick the answer is Wrong and Verify is not
/// asked. A 4xx from Verify (too many checks, expired or unknown code) ends the code. No answer, a
/// 5xx or an unreadable answer is [`CodeCheck::Unchecked`], because the code may still be good
/// (SEC-020, SEC-027, SEC-055).
///
/// # Errors
/// [`PortalsError::Database`] when a limit or the phone lookup fails.
pub async fn check_confirm_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, business, pick): (IpAddr, Uuid, Uuid, Uuid),
    code: &str,
    now: Timestamp,
) -> Result<CodeCheck, PortalsError> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(CodeCheck::Missing);
    }
    let admitted = admit_code_try(pool, (ip, Some(business)), now).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(CodeCheck::Limited);
    }
    let Some(id) = reserve_confirm_try(pool, Purpose::ConfirmPress, (pick, person), now)
        .await
        .map_err(laftly_core::api::database_failure(PortalsError::Database))?
    else {
        return Ok(CodeCheck::Wrong);
    };
    let Some(phone) = codes.phone(pool, person).await? else {
        return Ok(CodeCheck::Ended);
    };
    Ok(verdict(
        codes.verify.check_code(&phone, code).await,
        (id, Purpose::ConfirmPress, pick, person),
    ))
}

/// The number or address Verify is given for `to`. Never logged or shown (TXT-038).
fn link_address(to: &CodeTo) -> &str {
    match to {
        CodeTo::Phone(to) | CodeTo::Email(to) => to.expose_secret(),
    }
}

/// Sends the code for the emailed Confirm link: by text to `person`'s own phone, or by email to
/// their sign-in address when no phone of theirs gets texts ([`CodeSent::Emailed`]). Never by a
/// call. An empty address or a shared inbox answers [`CodeSent::NoPhone`] and uses up no send. The
/// limits are those of [`send_confirm_code`].
///
/// A resend keeps the first code's expiry and try count, on either channel. Once the tries are
/// spent, [`CodeSent::Exhausted`] tells the person to wait (SEC-004, SEC-014, SEC-027, SEC-055,
/// TXT-038, BIZ-046).
///
/// # Errors
/// [`PortalsError::Database`] when a limit, the address or the shared-inbox lookup fails.
pub async fn send_link_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<CodeSent, PortalsError> {
    let Some(to) = codes.link_to(pool, person).await? else {
        return Ok(CodeSent::NoPhone);
    };
    let request = (ip, person, pick);
    if let Some(stop) =
        confirm_send_stop(pool, Purpose::ConfirmLink, request, (now, threshold)).await?
    {
        return Ok(stop);
    }
    let parts = [pick.to_string(), person.to_string(), now.to_string()];
    let key = IdempotencyKey::derive(
        &codes.key,
        "verify.link_code",
        &parts.each_ref().map(String::as_str),
    );
    let emailed = matches!(to, CodeTo::Email(_));
    let sent = codes
        .verify
        .send_code(&key, link_address(&to), to.channel())
        .await;
    drop(to);
    Ok(match (sent.is_ok(), emailed) {
        (false, _) => CodeSent::Failed,
        (true, true) => CodeSent::Emailed,
        (true, false) => CodeSent::Sent,
    })
}

/// Reads Verify's answer to one check: a 4xx ends the code; no answer, a 5xx or an unreadable
/// answer is [`CodeCheck::Unchecked`] (SEC-020).
fn verdict(
    answer: Result<bool, AdapterError>,
    (id, purpose, pick, person): (i64, Purpose, Uuid, Uuid),
) -> CodeCheck {
    match answer {
        Ok(true) => CodeCheck::Right(ConfirmCodeProof::verified(id, purpose, (pick, person))),
        Ok(false) => CodeCheck::Wrong,
        Err(AdapterError::Vendor { status, .. }) if status < 500 => CodeCheck::Ended,
        Err(_) => CodeCheck::Unchecked,
    }
}

/// Checks the emailed link's code against the same phone or address [`send_link_code`] used, under
/// the limits of [`check_confirm_code`]. With no live code the answer is Wrong. With one, an empty
/// address or a shared inbox is [`CodeCheck::Ended`] (SEC-004, SEC-020, SEC-027, SEC-055, TXT-038).
///
/// # Errors
/// [`PortalsError::Database`] when a limit, the address or the shared-inbox lookup fails.
pub async fn check_link_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, business, pick): (IpAddr, Uuid, Uuid, Uuid),
    code: &str,
    now: Timestamp,
) -> Result<CodeCheck, PortalsError> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(CodeCheck::Missing);
    }
    let admitted = admit_code_try(pool, (ip, Some(business)), now).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(CodeCheck::Limited);
    }
    let Some(id) = reserve_confirm_try(pool, Purpose::ConfirmLink, (pick, person), now)
        .await
        .map_err(laftly_core::api::database_failure(PortalsError::Database))?
    else {
        return Ok(CodeCheck::Wrong);
    };
    let Some(to) = codes.link_to(pool, person).await? else {
        return Ok(CodeCheck::Ended);
    };
    Ok(verdict(
        codes.verify.check_code(link_address(&to), code).await,
        (id, Purpose::ConfirmLink, pick, person),
    ))
}

/// Uses up a right link code in the caller's transaction, for the same pick and person. When it
/// answers false the caller must roll back, which also restores the link itself (SEC-055).
///
/// # Errors
/// [`PortalsError::Database`] when the challenge store fails.
pub async fn consume_confirm_link_code(
    tx: &mut PgConnection,
    proof: ConfirmCodeProof,
    who: (Uuid, Uuid),
    now: Timestamp,
) -> Result<bool, PortalsError> {
    proof
        .consume(tx, Purpose::ConfirmLink, who, now)
        .await
        .map_err(laftly_core::api::database_failure(PortalsError::Database))
}

/// Both Confirm flows enforce the same send limits before opening a challenge.
/// A refused request never creates a row, and a spent challenge keeps its expiry.
async fn confirm_send_stop(
    pool: &PgPool,
    purpose: Purpose,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<Option<CodeSent>, PortalsError> {
    let admitted = admit_code_send(pool, (ip, Some(person)), (now, threshold)).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(Some(CodeSent::Limited));
    }
    let available = open_confirm_challenge(pool, purpose, (pick, person), now)
        .await
        .map_err(laftly_core::api::database_failure(PortalsError::Database))?;
    Ok((!available).then_some(CodeSent::Exhausted))
}

/// Sends and checks codes whatever the Verify client is. `VerifyAdapter` answers with `impl
/// Future`, which a trait object can't hold, so the route keeps its codes behind this (SEC-027).
pub(super) trait CodeDoor: Send + Sync {
    /// [`send_confirm_code`].
    fn send<'a>(
        &'a self,
        pool: &'a PgPool,
        to: (IpAddr, Uuid, Uuid),
        at: (Timestamp, i32),
    ) -> CodeFuture<'a, Result<CodeSent, PortalsError>>;

    /// [`check_confirm_code`].
    fn check<'a>(
        &'a self,
        pool: &'a PgPool,
        who: (IpAddr, Uuid, Uuid, Uuid),
        code: &'a str,
        now: Timestamp,
    ) -> CodeFuture<'a, Result<CodeCheck, PortalsError>>;
}

impl<V: VerifyAdapter + Send + Sync + 'static> CodeDoor for ConfirmCodes<V> {
    fn send<'a>(
        &'a self,
        pool: &'a PgPool,
        to: (IpAddr, Uuid, Uuid),
        at: (Timestamp, i32),
    ) -> CodeFuture<'a, Result<CodeSent, PortalsError>> {
        Box::pin(send_confirm_code(self, pool, to, at))
    }

    fn check<'a>(
        &'a self,
        pool: &'a PgPool,
        who: (IpAddr, Uuid, Uuid, Uuid),
        code: &'a str,
        now: Timestamp,
    ) -> CodeFuture<'a, Result<CodeCheck, PortalsError>> {
        Box::pin(check_confirm_code(self, pool, who, code, now))
    }
}

/// The served route's codes for shared inboxes, given to [`confirm_routes_for_env`] (SEC-027).
#[derive(Clone)]
pub struct PressCodes(pub(super) Arc<dyn CodeDoor>);

impl PressCodes {
    /// The route's codes from `codes`.
    #[must_use]
    pub fn new<V: VerifyAdapter + Send + Sync + 'static>(codes: ConfirmCodes<V>) -> Self {
        Self(Arc::new(codes))
    }
}
