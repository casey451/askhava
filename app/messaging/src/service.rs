//! The text outbox and the sender directory (TXT-009, TXT-011, D-492; rust brain R11, R13).
//!
//! [`enqueue`] checks TXT-009, derives the text's idempotency key from the template ID, the
//! recipient ID and the record IDs it is about, and stores it once with those IDs and its QH-004
//! exemption (an any-hour template, or [`enqueue_exempt`]'s emergency job or direct reply): a
//! second enqueue of the same text finds the first row. [`send`] claims a `queued` row in one
//! short statement (`sending`, `sending_since`), calls the carrier outside any transaction with
//! the key re-derived from the stored IDs (D-847), then marks it sent and clears its body (D-850).
//! Twilio does not dedupe by key (D-558). A 21610 refusal blocks the row, other definite
//! refusals return it to `queued`, and an unknown outcome leaves it `sending` until
//! `outbox_sender` moves it, and any row a dead worker left `sending`, to `unknown` (D-2628).
//! A homeowner's number is read from the vault at send time for the row's recipient ID, never
//! supplied by the sender (D-849). Each row records its audience so a homeowner row always
//! gets a vault read and TXT-009 check. A send refused before the claim leaves
//! the row queued. [`delivery_status`] reads the row and its SID callbacks (TXT-013).
//! A homeowner's quote update goes by email instead of, or beside, the text when she chose it
//! (TXT-018, `update_emails`), routed in the one insert both enqueues share (D-5585).

use askhava_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use askhava_privacy::api::{
    Field, IndexPurpose, Purpose, Reader, Vault, VaultError, normalize_phone, read_contact,
};
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, OutboxError, QuietExempt};
use crate::outbox_sender::Dispatch;
use crate::send_cleanup::{Cleanup, finish};
use crate::status::DeliveryStatus;
use crate::update_emails::{self, Routed};

/// The action name every text's idempotency key is derived under (SEC-018).
pub const SEND_ACTION: &str = "sms.send";

/// Who the recipient is to Ask Hava, which decides whether a text may go (TXT-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// A business main or staff phone, texted about its own jobs.
    Business,
    /// A homeowner whose request is still open.
    OpenRequest,
    /// A homeowner whose last request closed at `closed_at`; `last_inbound` is the time of her
    /// latest text to Ask Hava, if any.
    PastCustomer {
        /// When her last request closed.
        closed_at: Timestamp,
        /// When she last wrote to Ask Hava.
        last_inbound: Option<Timestamp>,
    },
}

/// One text to queue: the template, the records it is about and the rendered body (TXT-011). Its
/// `Debug` leaves the body out, which may hold a link token (PRIV-016, SEC-037).
#[derive(Clone, Copy)]
pub struct NewText<'a> {
    /// The template ID it was rendered from (TXT-004).
    pub template_id: &'a str,
    /// The record IDs the text identifies (job, quote, pick, inbound message); with the template
    /// and the recipient they make the key, so pass every ID that makes the text distinct.
    pub subject: &'a [Uuid],
    /// The opaque recipient ID (a vault contact or a business address), never the number.
    pub recipient: Uuid,
    /// Who the recipient is (TXT-009).
    pub relation: Relation,
    /// The rendered body.
    pub body: &'a str,
}

impl std::fmt::Debug for NewText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewText")
            .field("template_id", &self.template_id)
            .field("subject", &self.subject)
            .field("recipient", &self.recipient)
            .field("relation", &self.relation)
            .finish_non_exhaustive()
    }
}

impl Relation {
    /// The recipient kind stored on the row: `business` for [`Relation::Business`], else
    /// `homeowner` (D-849).
    fn kind(self) -> &'static str {
        match self {
            Self::Business => KIND_BUSINESS,
            Self::OpenRequest | Self::PastCustomer { .. } => KIND_HOMEOWNER,
        }
    }
}

/// The stored kind of a row queued for a homeowner's vault contact (D-849).
const KIND_HOMEOWNER: &str = "homeowner";
/// The stored kind of a row queued for a business main or staff phone (D-849).
const KIND_BUSINESS: &str = "business";

/// Where a queued text goes, resolved at send time; it must name the kind the row was queued for
/// (D-849).
#[derive(Clone, Copy)]
pub enum To<'a> {
    /// A homeowner: the row's recipient ID is her vault contact, whose phone is read under
    /// `messaging`'s send grant (PRIV-004); `relation` is checked again before the send (TXT-009).
    Homeowner {
        /// The vault the number is read from.
        vault: &'a Vault,
        /// Who she is to Ask Hava now (TXT-009).
        relation: Relation,
    },
    /// A business main or staff phone, not vault data; the caller reads it from `businesses`.
    Business(&'a str),
}

impl To<'_> {
    /// The recipient kind a row must have been queued for to go to this destination (D-849).
    fn kind(self) -> &'static str {
        match self {
            Self::Homeowner { .. } => KIND_HOMEOWNER,
            Self::Business(_) => KIND_BUSINESS,
        }
    }
}

/// Whether a text to someone with `relation` may go: never to a past customer unless she wrote
/// after her request closed (TXT-009).
#[must_use]
pub fn may_text(relation: Relation) -> bool {
    match relation {
        Relation::Business | Relation::OpenRequest => true,
        Relation::PastCustomer {
            closed_at,
            last_inbound,
        } => last_inbound.is_some_and(|at| at > closed_at),
    }
}

/// Queues `text` once (TXT-009, TXT-011): refused for a past customer who has not written first;
/// otherwise stored under its derived key, `secret` being the `ID_SECRET`, with the recipient kind
/// its `relation` implies (D-849). A template in [`ANY_HOUR_TEMPLATES`] is stored exempt from
/// quiet hours at any hour (QH-004); every other row waits for the window at send time unless it
/// came through [`enqueue_exempt`] (D-2628, D-3106). Returns the row ID and whether this call
/// created it (`false`: the same text was already queued).
///
/// # Errors
///
/// [`OutboxError::PastCustomer`] or [`OutboxError::Database`].
pub async fn enqueue(
    db: &mut PgConnection,
    secret: &SecretString,
    text: &NewText<'_>,
) -> Result<(Uuid, bool), OutboxError> {
    let exempt = if ANY_HOUR_TEMPLATES.contains(&text.template_id) {
        QuietExempt::Always
    } else {
        QuietExempt::None
    };
    insert(db, secret, text, exempt).await
}

/// The text kinds QH-004 lets go at any hour, by template ID: the INT-004 911 text, the STOP,
/// HELP and START replies and the INT-033 after-hours notice (D-2628). [`enqueue`] stores them
/// exempt, so no producer passes anything.
pub const ANY_HOUR_TEMPLATES: [&str; 7] = [
    "emergency_911",
    "help_reply",
    "opt_out_confirmation",
    "start_reply",
    "night_count_many",
    "night_count_one",
    "night_count_none",
];

/// The QH-004 facts a template ID cannot show (D-2628, D-3106).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exemption {
    /// An emergency job's quote, quote-count, question or pick-step text: any hour.
    EmergencyJob,
    /// A direct reply to the person's own text that arrived at `inbound_at`: any hour for 15
    /// minutes from then, after that only in the window (`rules::retry`).
    DirectReply {
        /// When her own text arrived.
        inbound_at: Timestamp,
    },
}

/// Queues `text` as [`enqueue`] does, with the QH-004 exemption `exemption` stored on the row, so
/// the sender lets it go outside the window (QH-004, D-2628). `NewText` is unchanged.
///
/// # Errors
///
/// As [`enqueue`].
pub async fn enqueue_exempt(
    db: &mut PgConnection,
    secret: &SecretString,
    text: &NewText<'_>,
    exemption: Exemption,
) -> Result<(Uuid, bool), OutboxError> {
    let exempt = match exemption {
        Exemption::EmergencyJob => QuietExempt::Always,
        Exemption::DirectReply { inbound_at } => {
            QuietExempt::Until(inbound_at + SignedDuration::from_mins(REPLY_MINUTES))
        }
    };
    insert(db, secret, text, exempt).await
}

/// How long a direct reply may go outside the window after the person's own text (QH-004).
const REPLY_MINUTES: i64 = 15;

/// TXT-009, TXT-011, TXT-018, D-5585: the shared insert of [`enqueue`] and [`enqueue_exempt`].
/// A homeowner's update she chose to get by email is queued as an email first, in the same
/// transaction (`update_emails::route`); with `Email` only no text row is stored and the email's
/// ID is returned, `true` only when this call stored it; with `Both` the text is stored too.
async fn insert(
    db: &mut PgConnection,
    secret: &SecretString,
    text: &NewText<'_>,
    exempt: QuietExempt,
) -> Result<(Uuid, bool), OutboxError> {
    if !may_text(text.relation) {
        return Err(OutboxError::PastCustomer);
    }
    let homeowner = text.relation.kind() == KIND_HOMEOWNER;
    let routed = update_emails::route(&mut *db, secret, text, homeowner).await?;
    if let Routed::EmailOnly(id, created) = routed {
        return Ok((id, created));
    }
    let ids = (text.template_id, text.recipient, text.subject);
    let key = text_key(secret, ids);
    let keys = (key.as_str(), text.relation.kind());
    models::insert_text(db, keys, ids, text.body, exempt).await
}

/// The key of a text: [`SEND_ACTION`] over the template ID, the recipient ID and the subject IDs,
/// so the same text always gets the same key and no personal data is in it (SEC-018, TXT-011). The
/// subject IDs are sorted first, so the order a caller lists them in does not change the key.
fn text_key(
    secret: &SecretString,
    (template_id, recipient, subject): (&str, Uuid, &[Uuid]),
) -> IdempotencyKey {
    let recipient = recipient.to_string();
    let mut sorted = subject.to_vec();
    sorted.sort_unstable();
    let subject: Vec<String> = sorted.iter().map(Uuid::to_string).collect();
    let ids: Vec<&str> = [template_id, recipient.as_str()]
        .into_iter()
        .chain(subject.iter().map(String::as_str))
        .collect();
    IdempotencyKey::derive(secret, SEND_ACTION, &ids)
}

/// Sends outbox row `id` from `from` to `to` through `carrier` under the key re-derived from the
/// row's stored IDs (TXT-011). A homeowner is checked again against TXT-009 before the row is
/// claimed, and her number read from the vault; `to` must name the recipient kind the row was
/// queued for (D-849). Only a `queued` row is claimed, so a row already sent, being sent or in an
/// unknown state is never handed to the carrier again: `None` (D-558, D-2628), and a row held to a
/// `not_before` still ahead of the database's now is not claimed either: `None` (QH-006, D-6192
/// TR-11). It does no suppression read and no quiet-hours check: only tests call it (it has no
/// vault for the keyed digests); every production send goes through `optout::send_checked`, which
/// reads the list before and after the claim (CON-013, D-6240). No transaction is open during the
/// call (R11).
///
/// # Errors
///
/// [`OutboxError::PastCustomer`] and [`OutboxError::RecipientKind`] (the row is left as it was,
/// normally `queued`), [`OutboxError::NotFound`], [`OutboxError::Recipient`],
/// [`OutboxError::Blocked`] (21610, never retried), [`OutboxError::Carrier`] (another refusal:
/// `queued` again for the TXT-014 retries), [`OutboxError::RateLimited`] (a carrier rate limit:
/// `queued` again, with no counted retry), [`OutboxError::OutcomeUnknown`] (the carrier may have
/// taken it: the row stays `sending` and is never resent blind) or [`OutboxError::Database`].
pub async fn send(
    db: &mut PgConnection,
    keys: (&SecretString, &impl SmsAdapter),
    id: Uuid,
    dest: (To<'_>, &str),
) -> Result<Option<SentText>, OutboxError> {
    match send_at(db, keys, id, dest, (None, None, None)).await? {
        Attempt::Done(sent) => Ok(sent),
        Attempt::Blocked(n) => {
            finish(db, (id, n), Cleanup::Block).await?;
            Err(OutboxError::Blocked)
        }
    }
}

/// The number's blind-index digests, one per key version, as `optout::send_checked` read them.
pub(crate) type Digests<'a> = &'a [(u16, [u8; 32])];

/// Claim at the caller's time or the database clock. Use the number already read
/// by the checked sender when available (D-3149). Recheck suppression and worker
/// time after the claim (CON-013, CON-035, D-5382, D-5388, L-2229).
///
/// Retain the monotonically increasing attempt number across the carrier call
/// (D-7417, L-2309). A known refusal releases only that attempt. When the release
/// cannot be committed, defer settlement separately from unknown outcomes.
/// A carrier opt-out returns its attempt so the checked caller can record
/// suppression before blocking it. Do not release that claim for a retry.
pub(crate) async fn send_at(
    db: &mut PgConnection,
    (secret, carrier): (&SecretString, &impl SmsAdapter),
    id: Uuid,
    (to, from): (To<'_>, &str),
    (at, phone, digests): (
        Option<Dispatch<'_>>,
        Option<&SecretString>,
        Option<Digests<'_>>,
    ),
) -> Result<Attempt, OutboxError> {
    if let To::Homeowner { relation, .. } = to
        && !may_text(relation)
    {
        return Err(OutboxError::PastCustomer);
    }
    let stamp = at.map(Dispatch::initial);
    let Some(claim) = models::claim(db, id, to.kind(), stamp).await? else {
        return Ok(Attempt::Done(None));
    };
    let attempt = (id, claim.attempt);
    let number = claim_phone(db, to, claim.recipient, phone, attempt).await?;

    // The idempotency key is stable across attempts (TXT-011).
    let key = text_key(
        secret,
        (&claim.template_id, claim.recipient, &claim.subject),
    );
    if let Some(checked) = at.zip(digests)
        && !recheck(db, id, (&claim, number.expose_secret()), checked).await?
    {
        return Ok(Attempt::Done(None));
    }
    match carrier
        .send_text(&key, number.expose_secret(), from, &claim.body)
        .await
    {
        Ok(sent) => {
            crate::handlers::link_sent(db, id, &sent.sid).await?;
            Ok(Attempt::Done(Some(sent)))
        }
        // CON-014: keep the claim until the caller blocks it. The checked sender also
        // records suppression in that transaction. Neither path retries the text.
        Err(AdapterError::Vendor {
            code: Some(OPTED_OUT_CODE),
            ..
        }) => Ok(Attempt::Blocked(claim.attempt)),
        Err(e) if refused(&e) => {
            let (how, refusal) = if rate_limited(&e) {
                (Cleanup::Rate, OutboxError::RateLimited)
            } else {
                (Cleanup::Carrier, OutboxError::Carrier)
            };
            finish(db, attempt, how).await?;
            Err(refusal)
        }
        Err(_) => Err(OutboxError::OutcomeUnknown),
    }
}

/// CON-013, CON-035, D-5382, D-5388: re-reads the number's listing after claimed row `id` was
/// claimed, with no lock (R11 forbids holding one across the carrier call). A listing that
/// `rules::may_send_to` refuses at `now` for the claimed template and subjects (any text but the
/// current listing's confirmation within 5 minutes, the HELP reply included) puts the row back to
/// `queued`, its counted attempt kept, and is [`OutboxError::Suppressed`], which `outbox_sender`
/// turns into an expired row; a failed read also puts it back. This read is the send's
/// linearization point: an opt-out committing after it is the accepted residual window.
async fn recheck(
    db: &mut PgConnection,
    id: Uuid,
    (claim, phone): (&models::Claim, &str),
    (at, digests): (Dispatch<'_>, Digests<'_>),
) -> Result<bool, OutboxError> {
    let refused = match models::listing(db, digests).await {
        Ok(listing) => {
            let (now, window) = at.handoff(phone, claim.exemption);
            if crate::rules::may_send_to(listing, &claim.template_id, &claim.subject, now) {
                return apply_window(db, (id, claim.attempt), window).await;
            }
            OutboxError::Suppressed
        }
        Err(error) => error,
    };
    finish(db, (id, claim.attempt), refused_cleanup(&refused)).await?;
    Err(refused)
}

/// Twilio refused a send to an opted-out recipient (CON-014).
const OPTED_OUT_CODE: i64 = 21610;

/// Twilio's "too many requests" error code, a rate limit whatever the HTTP status (D-4052).
const TWILIO_RATE_LIMIT: i64 = 20429;

/// TXT-011, D-558: whether the carrier's error proves nothing was sent: the request never left, the
/// vendor answered with a 4xx refusal, or with Twilio's rate-limit code. A timeout, a lost or
/// unreadable answer and any other 5xx may hide an accepted send, so they are an unknown outcome.
fn refused(error: &AdapterError) -> bool {
    match error {
        AdapterError::NotSent | AdapterError::InvalidId | AdapterError::BadConfig => true,
        AdapterError::Vendor { status, code } => {
            (400..500).contains(status) || *code == Some(TWILIO_RATE_LIMIT)
        }
        _ => false,
    }
}

/// TXT-014, D-4052: whether a refusal is the carrier's rate limit (HTTP 429 or Twilio 20429), which
/// the sender holds without counting a failure; the adapter surfaces no `Retry-After`.
fn rate_limited(error: &AdapterError) -> bool {
    matches!(
        error,
        AdapterError::Vendor { status: 429, .. }
            | AdapterError::Vendor {
                code: Some(TWILIO_RATE_LIMIT),
                ..
            }
    )
}

/// The delivery status of outbox row `id` (TXT-013, INT-041): `Queued` or `Sending` while the row
/// is; `Failed` once it ended `blocked`, `failed` or `expired`; `Sent` for an `unknown` row (the
/// carrier may hold it, and it is never resent); and once sent the furthest status Twilio reported
/// for its SID (`Sent` if none yet). A callback that arrives late with an earlier status never
/// moves it back; between two final ones the later wins (D-4052).
///
/// # Errors
///
/// [`OutboxError::NotFound`] or [`OutboxError::Database`].
pub async fn delivery_status(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<DeliveryStatus, OutboxError> {
    let (status, sid) = models::outbox_state(db, id)
        .await?
        .ok_or(OutboxError::NotFound)?;
    let sid = match (status.as_str(), sid) {
        ("queued", _) => return Ok(DeliveryStatus::Queued),
        ("blocked" | "failed" | "expired", _) => return Ok(DeliveryStatus::Failed),
        ("unknown", _) => return Ok(DeliveryStatus::Sent),
        ("sent", Some(sid)) => sid,
        _ => return Ok(DeliveryStatus::Sending),
    };
    let events = models::delivery_events(db, &sid).await?;
    Ok(events
        .iter()
        .filter_map(|e| DeliveryStatus::from_twilio(e))
        .fold(DeliveryStatus::Sent, |now, next| {
            if next.rank() >= now.rank() { next } else { now }
        }))
}

/// The number to text: a homeowner's from the vault for contact `recipient` (PRIV-003, PRIV-004,
/// D-849), a business phone as the caller gave it. `optout::send_checked` reads the number it
/// checks against the suppression list here too, so both see the same number (D-1362). A read
/// that may pass (the vault's database or audit write) is [`OutboxError::Database`], so the
/// sender holds the row for its retry; any other failed read, or no phone, is
/// [`OutboxError::Recipient`], which the sender expires (CON-009, CON-013, TXT-021; D-3149,
/// D-3581).
pub(crate) async fn recipient_phone(
    db: &mut PgConnection,
    to: To<'_>,
    recipient: Uuid,
) -> Result<SecretString, OutboxError> {
    match to {
        To::Business(phone) => Ok(SecretString::from(phone.to_owned())),
        To::Homeowner { vault, .. } => read_contact(
            db,
            vault,
            (Reader::Messaging, Purpose::Send),
            recipient,
            &[Field::Phone],
        )
        .await
        .map_err(|e| match e {
            VaultError::Database | VaultError::Audit => OutboxError::Database,
            _ => OutboxError::Recipient,
        })?
        .phone
        .ok_or(OutboxError::Recipient),
    }
}

/// Links phone `phone_ref` (`phone` its number) to `business` in the sender directory, replacing
/// any earlier number of that phone; T220 calls it for every main and staff phone added or changed
/// (D-492). The phone's earlier rows are replaced whatever business they named, so re-adding a
/// `phone_ref` under another business moves it there; the caller owns which business a phone
/// record belongs to. Only blind-index digests are stored, never the number (PRIV-002).
///
/// # Errors
///
/// [`OutboxError::BadPhone`], [`OutboxError::SenderTaken`] or [`OutboxError::Database`].
pub async fn sender_add(
    db: &mut PgConnection,
    vault: &Vault,
    (business, phone_ref): (Uuid, Uuid),
    phone: &str,
) -> Result<(), OutboxError> {
    let digests = sender_digests(vault, phone)?;
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    models::put_sender(&mut tx, (business, phone_ref), &digests).await?;
    tx.commit().await.map_err(|_| OutboxError::Database)
}

/// Unlinks phone `phone_ref` from the sender directory; T220 calls it when a phone is removed
/// (D-492). Removing an unknown phone is not an error.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn sender_remove(db: &mut PgConnection, phone_ref: Uuid) -> Result<(), OutboxError> {
    models::delete_sender(db, phone_ref).await
}

/// The business an inbound text from `phone` belongs to, if the number is a linked main or staff
/// phone (D-492).
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn sender_business(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
) -> Result<Option<Uuid>, OutboxError> {
    models::find_sender(db, &sender_digests(vault, phone)?).await
}

/// The digests of `phone` under the per-purpose `sender-dir` index key, one per key version, so a
/// number still matches during an index-key rotation (PRIV-024).
fn sender_digests(vault: &Vault, phone: &str) -> Result<Vec<(u16, [u8; 32])>, OutboxError> {
    let phone = normalize_phone(phone).map_err(|_| OutboxError::BadPhone)?;
    Ok(vault.blind_index(IndexPurpose::SenderDir, &phone))
}

/// CON-014: the checked sender needs the original attempt for durable block recovery.
pub(crate) enum Attempt {
    Done(Option<SentText>),
    Blocked(i32),
}

fn refused_cleanup(error: &OutboxError) -> Cleanup {
    if matches!(
        error,
        OutboxError::Suppressed | OutboxError::BadPhone | OutboxError::Recipient
    ) {
        Cleanup::Expire
    } else {
        Cleanup::Release
    }
}

/// L-2229, QH-006: no worker can claim a released text before its hold is visible.
async fn apply_window(
    db: &mut PgConnection,
    key: crate::send_cleanup::Key,
    window: Result<crate::rules::Decision, OutboxError>,
) -> Result<bool, OutboxError> {
    use crate::rules::Decision;
    match window {
        Ok(Decision::Send) => Ok(true),
        Ok(Decision::Hold { until }) => {
            finish(db, key, Cleanup::Hold(until)).await?;
            Ok(false)
        }
        Err(error) => {
            finish(db, key, refused_cleanup(&error)).await?;
            Err(error)
        }
    }
}

/// D-3149: a failed read has a known outcome. No carrier call happened.
async fn claim_phone(
    db: &mut PgConnection,
    to: To<'_>,
    recipient: Uuid,
    phone: Option<&SecretString>,
    key: crate::send_cleanup::Key,
) -> Result<SecretString, OutboxError> {
    if let Some(phone) = phone {
        return Ok(phone.clone());
    }
    match recipient_phone(db, to, recipient).await {
        Ok(number) => Ok(number),
        Err(error) => {
            finish(db, key, refused_cleanup(&error)).await?;
            Err(error)
        }
    }
}
