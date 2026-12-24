//! Sends one queued email: claims its row, reads the address, calls the provider, records the answer.
//! Requirements: SEC-018, SEC-037, OPS-038, PRIV-004, PICK-030, TXT-018.
//!
//! No transaction is open while the provider is called ([`send_email_on`]); a retry carries the
//! same key, and only an answer whose outcome is unknown stays reserved (D-4327).

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use laftly_ops::api::{NewAlert, Severity, raise_alert, raise_kind_once};
use laftly_privacy::api::{
    ConversationAddress, Field, Purpose, Reader, Vault, VaultError, read_contact,
    read_conversation_for_send, read_update_address,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool, Postgres, pool::PoolConnection};

use super::webhooks::MAX_PROVIDER_ID;
use super::{DailyLimit, FROM, Rendered, day_start, email_key, next_reset, reply_to};
use crate::models::{self, EmailError};
use crate::update_emails::{DATA_REQUEST_TEMPLATE, is_update_email};

/// How long a provider limit refusal waits while today's count is still under the daily limit.
const PROVIDER_PAUSE: SignedDuration = SignedDuration::from_mins(1);

/// PICK-030, D-050, D-6793: the opted-out pick emails (the Terms-line email and the pick
/// confirmation, T578), sent only to her conversation address
/// (`privacy::api::read_conversation_for_send`), never to `privacy.contact.email`.
pub const CONVERSATION_TEMPLATES: [&str; 2] =
    ["opted_out_pick_terms_email", "opted_out_pick_done_email"];

/// Where an email goes, resolved at send time; it must name the kind it was queued for.
#[derive(Clone, Copy)]
pub enum EmailTo<'a> {
    /// A homeowner: her address is read from the vault under `messaging`'s send grant.
    Homeowner(&'a Vault),
    /// A business sign-in address, given by the caller from `businesses`.
    Business(&'a str),
}

/// What [`send_email`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailSent {
    /// The provider took it; its email ID.
    Sent(String),
    /// It waits until then: the daily-limit share (OPS-038), a provider limit refusal, or an
    /// earlier wait not yet over.
    Waiting(Timestamp),
    /// It was already sent; the provider is not called again.
    AlreadySent,
}

/// Sends email row `id` to `to` at `now` once, under the key re-derived from its stored IDs
/// (SEC-018, OPS-038, SEC-037). No transaction is open during the provider call.
///
/// # Errors
///
/// [`EmailError::NotFound`], [`EmailError::RecipientKind`], [`EmailError::NoAddress`] (none on
/// file), [`EmailError::AddressUnread`] (the vault read failed, D-7412), [`EmailError::Refused`] (a 400 or 422: the row is `dropped` with one alert, D-4327),
/// [`EmailError::Provider`] (a resend carries the same key) or
/// [`EmailError::Database`].
pub async fn send_email(
    db: &mut PgConnection,
    (secret, provider, limit): (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    send_email_on(
        EmailConnection::Borrowed(db),
        (secret, provider, limit),
        id,
        to,
        now,
    )
    .await
}

/// An owned checkout can be returned between the committed claim and its completion.
/// Existing senders with caller-owned connections retain their original contract.
pub(crate) enum EmailConnection<'a> {
    Borrowed(&'a mut PgConnection),
    Pooled(&'a PgPool, PoolConnection<Postgres>),
}

impl EmailConnection<'_> {
    pub(crate) fn db(&mut self) -> &mut PgConnection {
        match self {
            Self::Borrowed(db) => db,
            Self::Pooled(_, db) => db,
        }
    }
}

/// Both paths share the daily reservation, lease and provider response handling.
pub(crate) async fn send_email_on(
    mut connection: EmailConnection<'_>,
    (secret, provider, limit): (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    let plan = prepare_email(connection.db(), secret, limit, id, to, now).await?;
    let mail = match plan {
        EmailPlan::Done(result) => return Ok(result),
        EmailPlan::Send(mail) => mail,
    };
    match connection {
        EmailConnection::Borrowed(db) => mail.deliver(provider).await.record(db).await,
        EmailConnection::Pooled(pool, db) => {
            drop(db);
            let reply = mail.deliver(provider).await;
            let mut fresh = pool.acquire().await.map_err(|_| EmailError::Database)?;
            reply.record(&mut fresh).await
        }
    }
}

/// The High alert raised once per row the provider refused (a 400 or 422, D-4327).
pub const REFUSED_ALERT: &str = "messaging.email_refused";
/// The High alert a 401, 403 or 404 opens once while open: a key or domain fault (D-4327).
pub const SETUP_ALERT: &str = "messaging.email_provider_setup";
/// The subject kind of an alert about one email row; it names the row ID only (PRIV-016).
pub const EMAIL_ROW: &str = "messaging.email_outbox";

/// What the provider's `answer` on row `id` means (SEC-018, OPS-038, D-4327): sent; a 429 holds
/// it (until the reset when the day is `full`); a 400 or 422 drops it with one alert; a 401, 403
/// or 404 opens one setup alert; any other answer has an unknown outcome and records the lease's
/// start in `first_unsure_at`. Only an unknown outcome remains reserved for retry.
async fn provider_answer(
    db: &mut PgConnection,
    (id, pending): (Uuid, &mut Option<DeliveryAlert>),
    answer: Result<String, AdapterError>,
    full: bool,
    (now, lease_start): (Timestamp, Timestamp),
) -> Result<EmailSent, EmailError> {
    let status = match answer {
        Ok(provider_id) => {
            let provider_id = storable_id(id, provider_id);
            models::mark_email_sent(db, id, &provider_id, now).await?;
            return Ok(EmailSent::Sent(provider_id));
        }
        Err(AdapterError::Vendor { status, .. }) => Some(status),
        Err(_) => None,
    };
    match status {
        Some(429) => {
            let until = if full {
                next_reset(now)
            } else {
                now + PROVIDER_PAUSE
            };
            models::hold_email(db, id, until, "provider_limit").await?;
            Ok(EmailSent::Waiting(until))
        }
        Some(400 | 422) => {
            if models::drop_email(db, id).await? {
                let subject = Some((EMAIL_ROW, id));
                let alert = NewAlert {
                    kind: REFUSED_ALERT,
                    severity: Severity::High,
                    subject,
                };
                // L-2134: commit a definitive refusal before attempting its
                // alert. A failed alert must never put this email back in play.
                *pending = Some(DeliveryAlert::Refused(alert));
            }
            Err(EmailError::Refused)
        }
        Some(401 | 403 | 404) => {
            models::cancel_admission(db, id, lease_start).await?;
            // This setup failure is a known non-delivery even if the
            // alert cannot be stored. Do not reserve uncertain usage.
            *pending = Some(DeliveryAlert::Setup);
            Err(EmailError::Provider)
        }
        _ => {
            models::mark_unsure(db, id, lease_start).await?;
            Err(EmailError::Provider)
        }
    }
}

/// The provider's email ID as `messaging.email_outbox` can store it. The email went out, so an
/// empty or overlong ID must not leave the row unsettled to be sent again: `unreadable.<row ID>`
/// stands in and the fault is logged by row ID alone. No provider event names a stand-in, so the
/// row reads as sent with no word of delivery (SEC-018, PRIV-016, Hermes L-2204).
fn storable_id(row: Uuid, provider_id: String) -> String {
    let length = provider_id.chars().count();
    if (1..=MAX_PROVIDER_ID).contains(&length) && !provider_id.contains('\0') {
        return provider_id;
    }
    tracing::error!(email = %row, length, "the email provider's ID can't be stored");
    format!("unreadable.{row}")
}

/// The stored kind a send destination must match.
fn send_kind(to: EmailTo<'_>) -> &'static str {
    match to {
        EmailTo::Homeowner(_) => "homeowner",
        EmailTo::Business(_) => "business",
    }
}

/// Why row `id` was not claimed: sent already, dropped for good ([`EmailError::Refused`]), still
/// waiting, or a bulk email OPS-038 now holds until the reset.
async fn waiting_or_sent(
    db: &mut PgConnection,
    id: Uuid,
    hold: bool,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    let row = models::email_row(db, id)
        .await?
        .ok_or(EmailError::NotFound)?;
    if row.sent_at.is_some() {
        return Ok(EmailSent::AlreadySent);
    }
    if row.dropped {
        return Err(EmailError::Refused);
    }
    if row.not_before > now {
        return Ok(EmailSent::Waiting(row.not_before));
    }
    if row.bulk && hold {
        let until = next_reset(now);
        models::hold_email(db, id, until, "daily_limit").await?;
        return Ok(EmailSent::Waiting(until));
    }
    Err(EmailError::RecipientKind)
}

/// The address to send to: a homeowner's from the vault (PRIV-004), her quote-page update
/// address for an update email and never for anything else (TXT-018, PICK-029; a bounced one, or
/// one whose row is not in the email's subject IDs because she replaced the address, is none and
/// the email is dropped), PRIV-031's data-request link only to that address while confirmed
/// (D-5340, D-5670; a new address clears `confirmed_at`), an opted-out pick email only to her
/// conversation address (PICK-030, D-050, D-6793: none drops it, never the contact email), a
/// business's as given.
async fn email_address(
    db: &mut PgConnection,
    to: EmailTo<'_>,
    claim: &models::ClaimedEmail,
) -> Result<SecretString, EmailError> {
    match to {
        EmailTo::Business(address) => Ok(SecretString::from(address.to_owned())),
        EmailTo::Homeowner(vault) if claim.template_id == DATA_REQUEST_TEMPLATE => {
            read_update_address(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .filter(|u| u.status.confirmed)
                .map(|u| u.address)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault) if is_update_email(&claim.template_id) => {
            read_update_address(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .filter(|u| !u.status.bounced && claim.subject.contains(&u.status.row))
                .map(|u| u.address)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault)
            if CONVERSATION_TEMPLATES.contains(&claim.template_id.as_str()) =>
        {
            read_conversation_for_send(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .map(ConversationAddress::into_secret)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault) => homeowner_email(db, vault, claim.recipient)
            .await?
            .ok_or(EmailError::NoAddress),
    }
}

/// Homeowner `contact`'s email on file, if any, read under `messaging`'s send grant (PRIV-004).
pub(crate) async fn homeowner_email(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<Option<SecretString>, EmailError> {
    read_contact(
        db,
        vault,
        (Reader::Messaging, Purpose::Send),
        contact,
        &[Field::Email],
    )
    .await
    .map(|c| c.email)
    .map_err(address_unread)
}

/// D-7412 (L-2121, L-2128): what a failed vault read of a homeowner's address means for the send.
/// Only a contact that does not exist has no address ([`EmailError::NoAddress`], dropped by the
/// drain, D-3889); every other failure says nothing about the address and may pass (the database,
/// the audit write, a key that does not open the value), so it is [`EmailError::AddressUnread`],
/// which the drain backs off until the row's 72-hour expiry alert.
fn address_unread(error: VaultError) -> EmailError {
    match error {
        VaultError::NotFound => EmailError::NoAddress,
        _ => EmailError::AddressUnread,
    }
}

/// OPS-038, SEC-018, L-2067: the claim and address are complete before provider I/O.
/// Nothing from this point borrows a connection. The caller chooses when to check it back in.
pub(crate) enum EmailPlan {
    Done(EmailSent),
    Send(Box<PreparedEmail>),
}

/// Own the rendered parts and secret address only until the provider returns.
pub(crate) struct PreparedEmail {
    key: IdempotencyKey,
    address: SecretString,
    rendered: Rendered,
    attempt: EmailAttempt,
}

/// Only outcome bookkeeping survives until the completion checkout.
struct EmailAttempt {
    id: Uuid,
    full: bool,
    now: Timestamp,
    lease_start: Timestamp,
}

/// The provider answer paired with the original claim for completion.
pub(crate) struct EmailReply {
    attempt: EmailAttempt,
    answer: Result<String, AdapterError>,
}

/// OPS-038, D-4327: commit admission, then obtain the address and derive the stable key.
/// A held or sent row completes without calling the provider.
pub(crate) async fn prepare_email(
    db: &mut PgConnection,
    secret: &SecretString,
    limit: DailyLimit,
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailPlan, EmailError> {
    prepare_attempt(db, secret, limit, id, to, (now, None)).await
}

/// A drain may admit only its own queued lease. Producers have no prior
/// lease and must wait for a competing claim even when bulk capacity is full.
pub(crate) async fn prepare_attempt(
    db: &mut PgConnection,
    secret: &SecretString,
    limit: DailyLimit,
    id: Uuid,
    to: EmailTo<'_>,
    (now, lease): (Timestamp, Option<Timestamp>),
) -> Result<EmailPlan, EmailError> {
    let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
    let (sent, pending) =
        models::email_capacity(&mut tx, id, (day_start(now), next_reset(now))).await?;
    let (status, claimed, matching) = models::locked_email(&mut tx, id, lease).await?;
    if lease.is_some() {
        if !matching || status != "queued" {
            return Err(EmailError::Provider);
        }
    } else if let Some(start) = claimed {
        let retry = start + crate::email_due::STALE_AFTER;
        if retry > now {
            return Ok(EmailPlan::Done(EmailSent::Waiting(retry)));
        }
        // A crashed attempt may already have reached the provider. Retain
        // its uncertainty and issue a distinct timestamp for the new attempt.
        if status == "sending" {
            models::mark_unsure(&mut tx, id, start).await?;
        }
        models::release_producer(&mut tx, id, start).await?;
    }
    let hold = limit.holds_bulk(sent + pending);
    let Some(claim) = models::claim_email(&mut tx, id, (send_kind(to), hold), now).await? else {
        let result = waiting_or_sent(&mut tx, id, hold, now).await?;
        tx.commit().await.map_err(|_| EmailError::Database)?;
        return Ok(EmailPlan::Done(result));
    };
    tx.commit().await.map_err(|_| EmailError::Database)?;
    let address = attempt_address(db, to, &claim, id, lease).await?;
    let key = email_key(
        secret,
        (&claim.template_id, claim.recipient, &claim.subject),
    );
    let attempt = EmailAttempt {
        id,
        full: sent >= i64::from(limit.per_day),
        now,
        lease_start: claim.lease_start,
    };
    Ok(EmailPlan::Send(Box::new(PreparedEmail {
        key,
        address,
        rendered: claim.rendered,
        attempt,
    })))
}

/// Release the attempt on an address failure, retaining any existing worker lease.
async fn attempt_address(
    db: &mut PgConnection,
    to: EmailTo<'_>,
    claim: &models::ClaimedEmail,
    id: Uuid,
    lease: Option<Timestamp>,
) -> Result<SecretString, EmailError> {
    let address = match email_address(db, to, claim).await {
        Ok(address) => address,
        Err(error) => {
            if lease.is_some() {
                models::cancel_admission(db, id, claim.lease_start).await?;
            } else {
                models::release_producer(db, id, claim.lease_start).await?;
            }
            return Err(error);
        }
    };
    Ok(address)
}

impl PreparedEmail {
    /// SEC-018: use the original key for every retry of this email.
    pub(crate) async fn deliver(self, provider: &impl EmailAdapter) -> EmailReply {
        let (from, reply_to) = (FROM.to_string(), reply_to());
        let email = Email {
            from: &from,
            to: self.address.expose_secret(),
            reply_to: &reply_to,
            subject: &self.rendered.subject,
            html: &self.rendered.html,
            text: &self.rendered.plain,
        };
        let answer = provider.send_email(&self.key, &email).await;
        EmailReply {
            attempt: self.attempt,
            answer,
        }
    }
}

impl EmailReply {
    /// D-4327: apply the answer to the original row using the original lease time.
    pub(crate) async fn record(self, db: &mut PgConnection) -> Result<EmailSent, EmailError> {
        let (id, start) = (self.attempt.id, self.attempt.lease_start);
        let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
        let (status, _, matching) = models::locked_email(&mut tx, id, Some(start)).await?;
        if status == "sent" {
            return Ok(EmailSent::AlreadySent);
        }
        if !matching || status != "sending" {
            return Err(EmailError::Provider);
        }
        let mut pending = None;
        let result = self.record_before_alert(&mut tx, &mut pending).await;
        match result {
            Err(EmailError::Provider) => models::release_producer(&mut tx, id, start).await?,
            Err(EmailError::Refused) | Ok(_) => {}
            Err(error) => return Err(error),
        }
        tx.commit().await.map_err(|_| EmailError::Database)?;
        if let Some(alert) = pending {
            alert.raise(db).await?;
        }
        result
    }

    /// The drain commits the fenced row update before publishing any alert.
    pub(crate) async fn record_before_alert(
        self,
        db: &mut PgConnection,
        pending: &mut Option<DeliveryAlert>,
    ) -> Result<EmailSent, EmailError> {
        let a = self.attempt;
        provider_answer(
            db,
            (a.id, pending),
            self.answer,
            a.full,
            (a.now, a.lease_start),
        )
        .await
    }
}

/// D-4327: one refusal per row or one setup alert while the fault remains.
pub(crate) enum DeliveryAlert {
    Refused(NewAlert),
    Setup,
}

impl DeliveryAlert {
    pub(crate) async fn raise(self, db: &mut PgConnection) -> Result<(), EmailError> {
        match self {
            Self::Refused(alert) => raise_alert(db, &alert).await.map(drop),
            Self::Setup => raise_kind_once(db, SETUP_ALERT, Severity::High)
                .await
                .map(drop),
        }
        .map_err(|_| EmailError::Database)
    }
}

/// D-2349, D-3041, L-2689: as [`send_email`], taking ownership of a checkout from
/// `pool`. Return it after preparation and acquire another only to record the answer.
///
/// # Errors
/// As [`send_email`], including [`EmailError::Database`] if the completion checkout fails.
pub async fn send_email_pooled(
    (pool, db): (&PgPool, PoolConnection<Postgres>),
    keys: (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    send_email_on(EmailConnection::Pooled(pool, db), keys, id, to, now).await
}
