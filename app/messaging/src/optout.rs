//! The one suppression list and the opt-out flow (CON-008 to CON-011, CON-013 to CON-017, CON-030,
//! CON-035, CON-036).
//!
//! [`on_inbound_text`] runs the rules' detector on an inbound text's scrubbed words and the
//! provider's `OptOutType`: an opt-out puts the number on `messaging.suppression` at once and logs
//! the event with its channel, how it was detected, its inbox row (kept after the body is cut,
//! CON-036) and when (a repeat too); the app queues the one CON-009 confirmation only for words the
//! provider did not answer, only on the first opt-out, and never while texting is paused (the
//! caller emails it instead, CON-030). The provider's START or UNSTOP (`OptOutType=START`) takes
//! the number off (CON-015) under its opt-out lock, so a START during a re-key lifts every row
//! (D-5228), and only when no opt-out after it renewed the listing (D-5383); anything else from a listed number sends nothing, and an emergency in it or in the
//! opt-out raises a critical alert (CON-016, CON-017). [`suppress`] is the entry for every other
//! channel (email, email reply, help form, portal switch; owner-recorded via [`suppress_logged`]).
//! [`send_checked`] is the one way a queued text goes out: it refuses a listed number except the
//! confirmation within 5 minutes and the HELP reply (CON-013), and a 21610 refusal lists the number
//! and blocks the row, which is never retried (CON-014). Numbers are held only as blind-index
//! digests (PRIV-002).
//! CON-032's pre-Gate C docs test maps the FCC order's items to the tests that prove this file:
//! TD-CON-04 (`tests::optout_words`), TD-CON-05, TD-CON-13 and TD-CON-20
//! (`tests/integration/tests/optout_flow.rs`).

use std::sync::Arc;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{SentText, SmsAdapter};
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue as enqueue_task};
use laftly_ops::api::{NewAlert, Severity, Switch, is_paused, raise_alert, raise_kind_once};
use laftly_privacy::api::{IndexPurpose, Vault, normalize_phone};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::mode_state::load_lines;
use crate::models::{self, OptOutEvent, OutboxError};
use crate::optout_email::{
    OptOutEmailSender, queue_optout_confirmation_email, queue_optout_wrote_again,
};
use crate::rules::{self, CONFIRMATION_TEMPLATE, Classified, ProviderKeyword};
use crate::sender_pending::sender_line;
use crate::service::{self, NewText, Relation, To};
use crate::templates::{Language, Registry};

/// The alert kind raised for a possible emergency from an opted-out number (CON-017).
const EMERGENCY_ALERT: &str = "messaging.opted_out_emergency";

/// A way a homeowner can revoke texting consent; each feeds the one list (CON-035).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevokeChannel {
    /// A text (CON-008, CON-010).
    Text,
    /// An email to the help address.
    Email,
    /// A reply to a Laftly email.
    EmailReply,
    /// A message on the help page's form.
    HelpForm,
    /// The homeowner portal's texts-off switch (PRIV-021).
    Portal,
    /// A request the owner recorded in the owner portal.
    Owner,
    /// The carrier refused a send with 21610 (CON-014).
    Carrier,
    /// A message typed in the web chat once its phone code is verified (CON-035, D-4292).
    WebChat,
    /// Key 9 pressed on the one safety call (CALL-022, L-2437).
    Voice,
}

impl RevokeChannel {
    /// The stored channel name.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Email => "email",
            Self::EmailReply => "email_reply",
            Self::HelpForm => "help_form",
            Self::Portal => "portal",
            Self::Owner => "owner",
            Self::Carrier => "carrier",
            Self::WebChat => "web_chat",
            Self::Voice => "voice",
        }
    }
}

/// One inbound text, already recorded in the inbox and scrubbed. `Debug` leaves out the phone.
pub struct InboundText<'a> {
    /// Its `messaging.inbox` row, the subject of any alert (CON-017).
    pub inbox_id: Uuid,
    /// The sender's vault contact ID, to whom a confirmation goes.
    pub contact: Uuid,
    /// Who the sender is to Laftly (TXT-009).
    pub relation: Relation,
    /// The `From` number.
    pub phone: &'a str,
    /// The scrubbed words (`privacy::api::read_inbound`).
    pub text: &'a str,
    /// What the provider's Advanced Opt-Out matched (`OptOutType`, CON-030).
    pub provider: ProviderKeyword,
    /// Whether the reader's emergency flag is set (CON-017).
    pub emergency: bool,
}

impl std::fmt::Debug for InboundText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InboundText")
            .field("inbox_id", &self.inbox_id)
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// What the caller does next after [`on_inbound_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The number is on the list. `confirmation` is the outbox row of the app's one confirmation,
    /// if it queued one; `email` asks the caller to confirm by email instead, texting being paused
    /// (CON-009, CON-030).
    OptedOut {
        /// The queued confirmation, if any.
        confirmation: Option<Uuid>,
        /// Confirm by email if one is on file: texting is paused by the owner, or the homeowner
        /// line is switched off, suspended or restored and waiting (T360's email, D-2629).
        email: bool,
        /// The critical alert raised, if the message carried the emergency flag (CON-017): the
        /// number cannot be texted back once this message lists it (D-870).
        alert: Option<Uuid>,
    },
    /// The provider's START or UNSTOP took the number off: a new request, from the consent text (CON-015).
    Resubscribed,
    /// The number is listed and wrote without START: no text; email her or list her in the digest
    /// (CON-016). `alert` is the critical alert raised for an emergency (CON-017).
    Suppressed {
        /// The alert raised, if the message carried the emergency flag.
        alert: Option<Uuid>,
    },
    /// Not listed and not an opt-out: the conversation carries on.
    Open,
}

/// Applies one inbound text to the suppression list (CON-008 to CON-011, CON-013, CON-015 to
/// CON-017, CON-030, CON-035) in one transaction, `now` from the caller's clock, `secret` the
/// `ID_SECRET` for the confirmation's key. It takes the number's opt-out lock before it reads
/// whether the number is listed, so a STOP that waited on a START sees the lift and gets its
/// CON-009 confirmation (D-5383). START takes that lock and lifts only a listing no later opt-out
/// renewed: it lifts when no opt-out event of the number is effective after this START's
/// `messaging.inbox.received_at` (an equal time lifts), else it lifts nothing, logs no `start`
/// event and answers [`Outcome::Suppressed`], so a rerun of a START received before a later STOP
/// leaves the number listed (CON-015, D-5228, D-5383, D-5388). A START whose inbox row is missing
/// (the fake IDs unit tests use) counts as received at `now`; the inbound path calls
/// [`on_received_text`] instead.
///
/// # Errors
///
/// [`OutboxError::BadPhone`], [`OutboxError::Template`] or [`OutboxError::Database`].
pub async fn on_inbound_text(
    db: &mut PgConnection,
    keys: (&SecretString, &Vault),
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Result<Outcome, OutboxError> {
    let detected = rules::detect_opt_out(msg.text);
    apply_inbound(db, keys, (msg, detected), (now, MissingInbox::ReceivedNow)).await
}

/// [`on_inbound_text`] for the real inbound path, its delivery and `inbound_retry`'s rerun
/// (CON-015, CON-035, D-5388): a START whose `messaging.inbox` row is missing, which happens only
/// when `consent_purge` deleted her data while a retry of it was queued, lifts nothing, logs no
/// `start` event, raises one Normal `messaging.stale_start` alert whose subject is the inbox ID
/// (IDs only, PRIV-006) and answers [`Outcome::Suppressed`], so she can text START again.
///
/// # Errors
///
/// [`OutboxError::BadPhone`], [`OutboxError::Template`] or [`OutboxError::Database`].
pub async fn on_received_text(
    db: &mut PgConnection,
    keys: (&SecretString, &Vault),
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Result<Outcome, OutboxError> {
    on_received_read(db, keys, (msg, None), now).await
}

/// [`on_received_text`] with `raw_opt_out`, the verdict of [`rules::detect_opt_out`] on the text
/// before the scrub, which the inbound route takes in its own non-logging read and passes on
/// alone, never the raw words (CON-008, CON-010, CON-035, D-6192 TR-01, TR-02): it is an opt-out
/// when either the raw verdict or the scrubbed words in `msg.text` read as one, so a hidden
/// character the scrub drops ("stop\u{200B}texting me") or an address answer the route hides
/// from the later steps never erases a revocation; the raw verdict wins when both read one.
///
/// # Errors
///
/// As [`on_received_text`].
pub async fn on_received_read(
    db: &mut PgConnection,
    keys: (&SecretString, &Vault),
    (msg, raw_opt_out): (&InboundText<'_>, Option<rules::Detected>),
    now: Timestamp,
) -> Result<Outcome, OutboxError> {
    let detected = raw_opt_out.or_else(|| rules::detect_opt_out(msg.text));
    apply_inbound(db, keys, (msg, detected), (now, MissingInbox::FailClosed)).await
}

/// How to handle a missing inbox receipt for retention and START (D-5383, D-5388, L-2214).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MissingInbox {
    /// It counts as received at the caller's `now` ([`on_inbound_text`]).
    ReceivedNow,
    /// It lifts nothing and raises the stale-START alert ([`on_received_text`]).
    FailClosed,
}

/// The shared body of [`on_inbound_text`] and [`on_received_read`] (CON-008 to CON-011, CON-013,
/// CON-015 to CON-017, CON-030, CON-035, D-5383), classified from the opt-out verdict `detected`.
///
/// L-2214 distinguishes when the provider message arrived from when we process it.
/// A retry after quiet hours still uses the original inbox receipt for both CON-022
/// retention and CON-015 START ordering. The processing time stamps the new event.
/// See `retry_keeps_the_inbox_receipt_across_quiet_hours` and
/// `delayed_contact_expires_from_receipt_and_stays_purged`.
async fn apply_inbound(
    db: &mut PgConnection,
    (secret, vault): (&SecretString, &Vault),
    (msg, detected): (&InboundText<'_>, Option<rules::Detected>),
    (now, missing): (Timestamp, MissingInbox),
) -> Result<Outcome, OutboxError> {
    let digests = digests(vault, msg.phone)?;
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    let sender = reply_recipient(&mut tx, vault, msg).await?;
    lock_number(&mut tx, &digests).await?;
    let received = record_contact(&mut tx, (msg, sender), (now, missing)).await?;
    let listed = models::listing(&mut tx, &digests).await?.is_some();
    let outcome = match rules::classify_detected(detected, msg.provider) {
        Classified::OptOut {
            detected,
            by_provider,
        } => {
            let how = detected.map_or_else(|| "provider".to_owned(), rules::Detected::label);
            let (event, added) = record_locked(
                &mut tx,
                &digests,
                (RevokeChannel::Text, &how, Some(msg.inbox_id)),
                now,
            )
            .await?;
            let spanish = detected.is_some_and(rules::Detected::spanish);
            let answered = (by_provider, listed || !added);
            let (confirmation, email) =
                confirm(&mut tx, secret, (msg, sender), (event, spanish, answered)).await?;
            Outcome::OptedOut {
                confirmation,
                email,
                alert: alert(&mut tx, msg).await?,
            }
        }
        Classified::Resubscribe if listed => {
            resubscribe(&mut tx, &digests, msg, (now, received)).await?
        }
        Classified::Resubscribe | Classified::Other if !listed => Outcome::Open,
        Classified::Resubscribe | Classified::Other => Outcome::Suppressed {
            alert: alert(&mut tx, msg).await?,
        },
    };
    tx.commit().await.map_err(|_| OutboxError::Database)?;
    Ok(outcome)
}

/// The alert kind raised for a START whose inbox row is gone (D-5388).
const STALE_START_ALERT: &str = "messaging.stale_start";

/// The provider's START for listed number `digests`, under its opt-out lock held by the caller's
/// `tx` (CON-015, CON-022, CON-035, D-5228, D-5383, D-5388): logs the `start` event and lifts the
/// listing only if no opt-out of the number is effective after this START was received; else it
/// answers as a listed text without START does. A missing inbox row counts as received at `now`
/// or, for [`MissingInbox::FailClosed`], raises the stale-START alert and lifts nothing.
async fn resubscribe(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    msg: &InboundText<'_>,
    (now, received): (Timestamp, Option<Timestamp>),
) -> Result<Outcome, OutboxError> {
    let Some(received) = received else {
        let stale = NewAlert {
            kind: STALE_START_ALERT,
            severity: Severity::Normal,
            subject: Some(("messaging.inbox", msg.inbox_id)),
        };
        raise_alert(tx, &stale)
            .await
            .map_err(|_| OutboxError::Database)?;
        return suppressed(tx, msg).await;
    };
    if opted_out_after(tx, digests, received).await? {
        return suppressed(tx, msg).await;
    }
    let event = OptOutEvent {
        action: "start",
        channel: RevokeChannel::Text.as_str(),
        detected: "start",
        inbox: Some(msg.inbox_id),
        digest: *digests.first().ok_or(OutboxError::Database)?,
        at: now,
    };
    models::insert_optout_event(tx, &event).await?;
    models::lift_suppression(tx, digests).await?;
    Ok(Outcome::Resubscribed)
}

/// What a listed number's text without a START gets: no text, and the CON-017 alert if flagged.
async fn suppressed(tx: &mut PgConnection, msg: &InboundText<'_>) -> Result<Outcome, OutboxError> {
    Ok(Outcome::Suppressed {
        alert: alert(tx, msg).await?,
    })
}

/// Whether any opt-out event logged under one of `digests` (any key version) took effect strictly
/// after `received`, renewing the listing a START received then would lift (CON-015, D-5383).
///
/// A pending recovery can represent a refusal whose event has not been recorded
/// yet. Include it until lifted so that a delayed START cannot override a newer
/// refusal. Compare the same digest and key version in both stores, preserving
/// the pairing when the number is indexed under multiple key versions.
async fn opted_out_after(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    received: Timestamp,
) -> Result<bool, OutboxError> {
    let versions: Vec<i16> = digests
        .iter()
        .map(|(v, _)| i16::try_from(*v).map_err(|_| OutboxError::Database))
        .collect::<Result<_, _>>()?;
    let hashes: Vec<Vec<u8>> = digests.iter().map(|(_, h)| h.to_vec()).collect();
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM messaging.optout_event e \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON e.index_version = k.v AND e.digest = k.h \
         WHERE e.action = 'opt_out' AND e.effective_at > $3) \
         OR EXISTS (SELECT 1 FROM messaging.suppression_recovery p \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON p.index_version = k.v AND p.digest = k.h WHERE NOT p.lifted AND p.since > $3) AS \"later!\"",
        &versions,
        &hashes,
        received.to_sqlx() as _
    )
    .fetch_one(tx)
    .await
    .map_err(|_| OutboxError::Database)
}

/// TXT-035, CON-009, CON-018, D-6192 TR-05, TR-16: who a reply to `msg` goes to: a homeowner's
/// vault contact, or for a business phone the line it wrote from, found from its number in the
/// sender directory (`sender_line`), since `msg.contact` names only the business and the outbox
/// sender expires a business row that names no line; the business ID when no line matches.
async fn reply_recipient(
    db: &mut PgConnection,
    vault: &Vault,
    msg: &InboundText<'_>,
) -> Result<Uuid, OutboxError> {
    if msg.relation != Relation::Business {
        return Ok(msg.contact);
    }
    let line = sender_line(db, vault, msg.phone).await?;
    Ok(line.map_or(msg.contact, |(_, line)| line))
}

/// Records who sent inbound text `msg`, once (a resent delivery adds nothing): `sender`, her vault
/// contact (the inbound half of the CON-022 five-year clock, read by `messaging.last_message_at`,
/// D-3155) or a business phone's line ([`reply_recipient`]), which `keywords::reply_to_help` reads
/// back to address the HELP reply (D-6192 TR-16).
/// L-2214: after the digest lock take the contact lock in a separate statement.
/// The next snapshot sees any completed purge. Never recreate a purged contact
/// link from a real retry. Synthetic contact records retain their explicit time.
/// START ordering still prefers the stored receipt even for a synthetic caller.
async fn record_contact(
    tx: &mut PgConnection,
    (msg, sender): (&InboundText<'_>, Uuid),
    (now, missing): (Timestamp, MissingInbox),
) -> Result<Option<Timestamp>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT 1 FROM pg_advisory_xact_lock_shared(hashtextextended($1::uuid::text, 942))",
        sender
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| OutboxError::Database)?;
    let synthetic = match missing {
        MissingInbox::ReceivedNow => Some(now.to_sqlx()),
        MissingInbox::FailClosed => None,
    };
    let received = sqlx::query_scalar!(
        r#"WITH receipt AS (
               SELECT COALESCE((SELECT received_at FROM messaging.inbox WHERE id = $1),
                               $3::timestamptz) AS at
           ), recorded AS (
               INSERT INTO messaging.inbox_contact (inbox_id, contact_id, received_at)
               SELECT $1, $2, COALESCE($3, at) FROM receipt WHERE at IS NOT NULL
               ON CONFLICT (inbox_id) DO NOTHING
           )
           SELECT at AS "received?" FROM receipt"#,
        msg.inbox_id,
        sender,
        synthetic as _
    )
    .fetch_one(tx)
    .await
    .map_err(|_| OutboxError::Database)?;
    Ok(received.map(jiff_sqlx::Timestamp::to_jiff))
}

/// The app's part of the one confirmation (CON-009, CON-030): none when the number was listed
/// already or by a concurrent opt-out (`answered.1`, a repeat); while texting is paused or the
/// line is closed, the email for every new opt-out, a provider word included, since CON-030 makes
/// no word-type exception (`(None, true)`, D-3479); else none when the provider answered
/// (`answered.0`), or the CON-009 text queued once under opt-out `event` to `to` (her contact, or
/// a business phone's own line, D-6192 TR-05), in Spanish for a Spanish phrase: `(Some(row),
/// false)`.
async fn confirm(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, to): (&InboundText<'_>, Uuid),
    (event, spanish, (by_provider, repeat)): (Uuid, bool, (bool, bool)),
) -> Result<(Option<Uuid>, bool), OutboxError> {
    if repeat {
        return Ok((None, false));
    }
    if texting_paused(db).await? || line_closed(db, msg.relation).await? {
        return Ok((None, true));
    }
    if by_provider {
        return Ok((None, false));
    }
    let language = if spanish { Language::Es } else { Language::En };
    let body = Registry::embedded()
        .and_then(|r| r.render(CONFIRMATION_TEMPLATE, language, false, &[]))
        .map_err(|_| OutboxError::Template)?;
    let text = NewText {
        template_id: CONFIRMATION_TEMPLATE,
        subject: &[event],
        recipient: to,
        relation: msg.relation,
        body: &body.body,
    };
    let (id, _) = service::enqueue(db, secret, &text).await?;
    Ok((Some(id), false))
}

/// CON-030, TXT-021, D-2629: whether a homeowner's line is closed by the facts `send_on_line`
/// reads (`mode_state`'s stored homeowner line: texting switched off, the number suspended, or
/// restored and waiting for Casey), so a confirmation queued now would never go. A business
/// sender keeps the ops pause alone.
async fn line_closed(db: &mut PgConnection, relation: Relation) -> Result<bool, OutboxError> {
    if relation == Relation::Business {
        return Ok(false);
    }
    let line = load_lines(db, (None, None))
        .await
        .map_err(|_| OutboxError::Database)?
        .homeowner;
    Ok(!line.texting_on || line.state.paused())
}

/// Whether the owner paused texting, alone or with everything (OPS-003, CON-030): the `texting` or
/// `all` pause as `mode::send_on_line` reads it. The outbox sender asks it too, before a business
/// number is read, so a paused row reads nothing (D-4913).
pub(crate) async fn texting_paused(db: &mut PgConnection) -> Result<bool, OutboxError> {
    for switch in [Switch::Texting, Switch::All] {
        if is_paused(db, switch)
            .await
            .map_err(|_| OutboxError::Database)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Raises the critical alert for an emergency from a listed number (one listed before or by this
/// message), if the message has the flag (CON-017, D-870); the alert holds the inbox row's ID only
/// (PRIV-006).
async fn alert(db: &mut PgConnection, msg: &InboundText<'_>) -> Result<Option<Uuid>, OutboxError> {
    if !msg.emergency {
        return Ok(None);
    }
    let alert = NewAlert {
        kind: EMERGENCY_ALERT,
        severity: Severity::Critical,
        subject: Some(("messaging.inbox", msg.inbox_id)),
    };
    raise_alert(db, &alert)
        .await
        .map(Some)
        .map_err(|_| OutboxError::Database)
}

/// Puts `phone` on the one suppression list at `now` for a revocation by `channel`, `how` being
/// what was detected (CON-035, CON-036): the entry for help emails, email replies, form messages,
/// the portal switch and owner-recorded requests. Such a revocation is confirmed by email or on
/// screen, never by text. Returns whether the number was newly listed.
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn suppress(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    (channel, how): (RevokeChannel, &str),
    now: Timestamp,
) -> Result<bool, OutboxError> {
    let digests = digests(vault, phone)?;
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    let added = suppress_indexed(&mut tx, &digests, (channel, how), now).await?;
    tx.commit().await.map_err(|_| OutboxError::Database)?;
    Ok(added)
}

/// [`suppress`] for a number known only by its blind-index `digests` (one per key version, as
/// `privacy::api::phone_digests` gives them), inside the caller's transaction `tx`: no vault and
/// no plaintext read. Locks the number before checking all key versions (D-4418) and returns whether the
/// number was newly listed (CON-035, CON-022, D-4473). The web chat's entry (`web_chat`).
///
/// # Errors
///
/// [`OutboxError::BadPhone`] for empty `digests` (nothing is listed), or
/// [`OutboxError::Database`].
pub async fn suppress_indexed(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    (channel, how): (RevokeChannel, &str),
    now: Timestamp,
) -> Result<bool, OutboxError> {
    listed_event(tx, digests, (channel, how), now)
        .await
        .map(|(_, added)| added)
}

/// [`suppress`] inside the caller's transaction `tx`, for a caller that audit-logs the change in
/// that transaction (SEC-006, CON-035, CON-022, D-4727): lists `phone` at `now` and returns the
/// opt-out event's ID (a repeat of a listed number logs its own event) with whether the number was
/// newly listed. The owner portal's recorded opt-out.
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn suppress_logged(
    tx: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    (channel, how): (RevokeChannel, &str),
    now: Timestamp,
) -> Result<(Uuid, bool), OutboxError> {
    let digests = digests(vault, phone)?;
    listed_event(tx, &digests, (channel, how), now).await
}

/// The shared body of [`suppress_indexed`] and [`suppress_logged`]: the event's ID and whether the
/// number was newly listed; empty `digests` are a [`OutboxError::BadPhone`] (CON-035, D-4473).
async fn listed_event(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    (channel, how): (RevokeChannel, &str),
    now: Timestamp,
) -> Result<(Uuid, bool), OutboxError> {
    if digests.is_empty() {
        return Err(OutboxError::BadPhone);
    }
    lock_number(tx, digests).await?;
    let listed = models::listing(&mut *tx, digests).await?.is_some();
    let (event, added) = record_locked(tx, digests, (channel, how, None), now).await?;
    Ok((event, added && !listed))
}

/// Logs an opt-out by `channel`, detected as `how`, with the inbound text `inbox` that carried it
/// (texts only, CON-036, D-1853), and lists the number from `now` (a listed number keeps its
/// earlier time, the repeat being logged only); returns the event's ID and whether it added a
/// suppression row. The caller must hold the number's lock through commit (D-4418). A new
/// row for a rotated key can belong to an existing listing, so callers reporting a new listing
/// also check all versions under that lock before inserting (CON-009, CON-022, CON-035, D-870).
async fn record_locked(
    db: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    (channel, how, inbox): (RevokeChannel, &str, Option<Uuid>),
    now: Timestamp,
) -> Result<(Uuid, bool), OutboxError> {
    let event = OptOutEvent {
        action: "opt_out",
        channel: channel.as_str(),
        detected: how,
        inbox,
        digest: *digests.first().ok_or(OutboxError::Database)?,
        at: now,
    };
    let id = models::insert_optout_event(db, &event).await?;
    let added = models::put_suppression(db, digests, id, now).await?;
    Ok((id, added > 0))
}

/// Evidence label for a carrier refusal (CON-014). The sender keeps the claim
/// until the block is durable. Only the suppression write can be retried.
const CARRIER_REFUSAL: &str = "carrier:21610";

/// Sends outbox row `id` as `service::send` does, after checking the suppression list at `now`
/// (CON-013, CON-035): a listed number gets only the confirmation of its current listing within 5
/// minutes of it (`rules::may_send_to`), whatever the provider has blocked. A
/// carrier refusal with 21610 lists the number and blocks the row, which is never retried
/// (CON-014). A failed suppression write defers the listing. If even that fails, alert
/// and retain the known block for cleanup where storage permits (L-2309). The claim uses
/// the sender clock and the original vault read (D-2628, D-3149). Just before handoff,
/// the sender rechecks suppression and quiet hours (L-2229).
///
/// # Errors
///
/// [`OutboxError::Suppressed`], [`OutboxError::Blocked`], [`OutboxError::NotFound`],
/// [`OutboxError::BadPhone`], [`OutboxError::Recipient`] or any error of `service::send`.
pub(crate) async fn send_checked_at(
    db: &mut PgConnection,
    (secret, carrier, vault): (&SecretString, &(impl SmsAdapter + Sync), &Vault),
    id: Uuid,
    (to, from): (To<'_>, &str),
    at: crate::outbox_sender::Dispatch<'_>,
) -> Result<Option<SentText>, OutboxError> {
    let now = at.initial();
    let (recipient, template, subject) = models::outbox_target(db, id)
        .await?
        .ok_or(OutboxError::NotFound)?;
    let number = service::recipient_phone(db, to, recipient).await?;
    let digests = digests(vault, number.expose_secret())?;
    let listing = models::listing(db, &digests).await?;
    if !rules::may_send_to(listing, &template, &subject, now) {
        return Err(OutboxError::Suppressed);
    }
    let attempt = match service::send_at(
        db,
        (secret, carrier),
        id,
        (to, from),
        (Some(at), Some(&number), Some(&digests)),
    )
    .await?
    {
        service::Attempt::Done(sent) => return Ok(sent),
        service::Attempt::Blocked(n) => n,
    };
    use crate::send_cleanup::{self, Cleanup};
    if listing.is_some() {
        send_cleanup::finish(db, (id, attempt), Cleanup::Block).await?;
    } else if block_and_list(db, id, &digests, now).await.is_err() {
        // Persist the original number's digests before retrying the block. A second
        // block failure must not roll back recovery, and neither path releases the claim.
        if let Err(error) = crate::suppression_recovery::defer_suppression(
            db,
            vault,
            number.expose_secret(),
            (RevokeChannel::Carrier, CARRIER_REFUSAL),
            now,
        )
        .await
        {
            tracing::error!("carrier opt-out could not be stored or deferred");
            if raise_kind_once(db, "messaging.carrier_opt_out_failed", Severity::High)
                .await
                .is_err()
            {
                tracing::error!("carrier opt-out alert failed");
            }
            send_cleanup::defer(db, (id, attempt), Cleanup::Block).await;
            return Err(error);
        }
        send_cleanup::finish(db, (id, attempt), Cleanup::Block).await?;
    }
    Err(OutboxError::Blocked)
}

/// CON-014: either both writes commit, or the caller can defer suppression separately.
async fn block_and_list(
    db: &mut PgConnection,
    id: Uuid,
    digests: service::Digests<'_>,
    now: Timestamp,
) -> Result<(), OutboxError> {
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    lock_number(&mut tx, digests).await?;
    record_locked(
        &mut tx,
        digests,
        (RevokeChannel::Carrier, CARRIER_REFUSAL, None),
        now,
    )
    .await?;
    models::block(&mut tx, id).await?;
    tx.commit().await.map_err(|_| OutboxError::Database)
}

/// CON-028, D-3480: whether inbox row `inbox` is the text whose opt-out put `phone` on the list
/// it is on now, so a repeat STOP from a listed number (`Outcome::OptedOut` with nothing added)
/// is told apart from the opt-out that listed it, and its caller sends no second "still open"
/// email. A resend of that same text still answers `true`.
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn listed_by(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    inbox: Uuid,
) -> Result<bool, OutboxError> {
    let digests = digests(vault, phone)?;
    let Some(listing) = models::listing(db, &digests).await? else {
        return Ok(false);
    };
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM messaging.optout_event WHERE id = $1 AND inbox_id = $2) \
         AS \"listed!\"",
        listing.event,
        inbox
    )
    .fetch_one(db)
    .await
    .map_err(|_| OutboxError::Database)
}

/// The digests of `phone` under the homeowner-phone index key, one per key version, active first,
/// so a number matches during a rotation (PRIV-024).
pub(crate) fn digests(vault: &Vault, phone: &str) -> Result<Vec<(u16, [u8; 32])>, OutboxError> {
    let phone = normalize_phone(phone).map_err(|_| OutboxError::BadPhone)?;
    let digests = vault.blind_index(IndexPurpose::HomeownerPhone, &phone);
    if digests.is_empty() {
        return Err(OutboxError::Database);
    }
    Ok(digests)
}

/// Takes the per-number opt-out lock inside the caller's transaction, held to its commit: one
/// transaction-scoped advisory lock (seed 4418, used by no other lock) per distinct digest of
/// `digests`, in ascending byte order, so two transactions locking one number take its keys in the
/// same order (CON-022, CON-035, D-079, D-4418).
pub(crate) async fn lock_number(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<(), OutboxError> {
    let mut keys: Vec<[u8; 32]> = digests.iter().map(|(_, digest)| *digest).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended(encode($1::bytea, 'hex'), 4418))",
            &key[..]
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| OutboxError::Database)?;
    }
    Ok(())
}

/// A number's homeowner-phone digests, one per configured `VAULT_INDEX_KEY` version: the key the
/// consent sweep re-checks the suppression list by before it clears a vault phone (CON-022,
/// CON-035, D-079, D-4418). Built only by [`listing_key`]; `Debug` prints the versions, never a
/// digest (PRIV-002).
pub struct ListingKey {
    digests: Vec<(u16, [u8; 32])>,
}

impl std::fmt::Debug for ListingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let versions: Vec<u16> = self.digests.iter().map(|(v, _)| *v).collect();
        f.debug_struct("ListingKey")
            .field("versions", &versions)
            .finish_non_exhaustive()
    }
}

/// The [`ListingKey`] of a contact whose homeowner-phone digests, as `privacy.contact_index` holds
/// them, are `indexed`: `Some` only when it holds one digest under every version
/// `vault.index_versions()` lists, the key then being exactly those, the set `digests` computes
/// from the number; `None` when a configured version's digest is missing (a rotation not yet run
/// for it) or two differ under one version, and the sweep keeps the phone that run. Pure: no
/// database, no vault plaintext read (CON-022, CON-035, PRIV-024, D-4280, D-4418).
#[must_use]
pub fn listing_key(vault: &Vault, indexed: &[(u16, [u8; 32])]) -> Option<ListingKey> {
    let digests = vault
        .index_versions()
        .into_iter()
        .map(|version| {
            let mut held = indexed.iter().filter(|(v, _)| *v == version);
            let (_, digest) = *held.next()?;
            held.all(|(_, d)| *d == digest).then_some((version, digest))
        })
        .collect::<Option<Vec<_>>>()?;
    (!digests.is_empty()).then_some(ListingKey { digests })
}

/// Whether the number with `key` is still off the suppression list, so the consent sweep may clear
/// its vault phone (CON-022, CON-035, D-079, D-4418). It first takes the number's opt-out lock,
/// held to the caller's commit, then, in a later statement, reads whether the number has a row
/// under any of the key's digests or any row is held under a version outside the key's (refused
/// at start by `check_suppression_versions`; kept as a defense); `true` only when neither holds.
/// Call it inside a READ COMMITTED transaction, as that transaction's first statement, holding no
/// other lock, and make no outside call in that transaction: the read's snapshot is then taken
/// after the lock is granted and sees every opt-out committed before it. Not closed (D-4418): an
/// opt-out whose number was resolved before this transaction and whose writer waits on this lock
/// commits after the clear, listed by digest and refused every text, with no vault phone behind it.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn still_unlisted(tx: &mut PgConnection, key: &ListingKey) -> Result<bool, OutboxError> {
    lock_number(tx, &key.digests).await?;
    let versions: Vec<i16> = key
        .digests
        .iter()
        .map(|(v, _)| i16::try_from(*v).map_err(|_| OutboxError::Database))
        .collect::<Result<_, _>>()?;
    let hashes: Vec<Vec<u8>> = key.digests.iter().map(|(_, d)| d.to_vec()).collect();
    let held = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM messaging.suppression s \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON s.index_version = k.v AND s.digest = k.h) \
         OR EXISTS (SELECT 1 FROM messaging.suppression_recovery p \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON p.index_version = k.v AND p.digest = k.h WHERE NOT p.lifted) \
         OR EXISTS (SELECT 1 FROM messaging.suppression \
         WHERE index_version <> ALL ($1::smallint[])) AS \"held!\"",
        &versions,
        &hashes
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| OutboxError::Database)?;
    Ok(!held)
}

/// The `core.task` kind of an inbound opt-out's email follow-up (CON-016, CON-030, D-2629,
/// D-3118): payload `{"inbox", "contact", "language", "follow_up"}`, IDs and codes only.
pub const OPTOUT_FOLLOWUP_KIND: &str = "messaging.optout_followup";

/// Which email an inbound opt-out text is followed up with (D-2629).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowUp {
    /// CON-030: the opt-out was recorded while texting was off or suspended; confirm by email.
    Confirmation,
    /// CON-016: a listed homeowner wrote again without START.
    WroteAgain,
}

impl FollowUp {
    /// The payload code.
    fn code(self) -> &'static str {
        match self {
            Self::Confirmation => "confirmation",
            Self::WroteAgain => "wrote_again",
        }
    }
}

/// CON-016, CON-030, JOB-005, SEC-018, D-3118: queues one [`OPTOUT_FOLLOWUP_KIND`] task in the
/// caller's (the delivery's) transaction for homeowner `contact`'s inbox row `inbox`, in
/// `language` (the caller's choice: a Spanish opt-out phrase's confirmation, else TXT-039),
/// deduped per inbox row and follow-up; `true` when new. No address, phone or body in it.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn queue_optout_followup(
    db: &mut PgConnection,
    (inbox, contact, language): (Uuid, Uuid, Language),
    follow_up: FollowUp,
    now: Timestamp,
) -> Result<bool, OutboxError> {
    let code = if language == Language::Es { "es" } else { "en" };
    let payload = serde_json::json!({
        "inbox": inbox, "contact": contact, "language": code, "follow_up": follow_up.code(),
    });
    let mut task = NewTask::new(OPTOUT_FOLLOWUP_KIND, payload, now);
    task.dedupe_key = Some(format!(
        "{OPTOUT_FOLLOWUP_KIND}:{inbox}:{}",
        follow_up.code()
    ));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| OutboxError::Database)
}

/// The [`OPTOUT_FOLLOWUP_KIND`] handler (CON-016, CON-030, D-2629, D-3118). Without a sender (no
/// footer postal line or vault keys: dev and CI) it sends nothing and is done. Else, at the inbox
/// row's arrival: a confirmation finds the opt-out event the text recorded (`inbox_id`, migration
/// 0128) and calls `queue_optout_confirmation_email`; a wrote-again calls
/// `queue_optout_wrote_again`. Her email is read only through the vault inside those functions,
/// never logged or put in a payload. Safe to run twice: both are keyed.
///
/// # Errors
///
/// A fixed sentence for a malformed payload or a failed step (the queue tries again).
pub async fn run_optout_followup(
    pool: PgPool,
    sender: Option<Arc<OptOutEmailSender>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("opt-out follow-up could not be stored");
    let id = |k: &str| {
        task.payload[k]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
    };
    let follow_up = match task.payload["follow_up"].as_str() {
        Some("confirmation") => FollowUp::Confirmation,
        Some("wrote_again") => FollowUp::WroteAgain,
        _ => return Err(HandlerError("opt-out follow-up is malformed")),
    };
    let (Some(inbox), Some(contact)) = (id("inbox"), id("contact")) else {
        return Err(HandlerError("opt-out follow-up is malformed"));
    };
    let language = match task.payload["language"].as_str() {
        Some("es") => Language::Es,
        _ => Language::En,
    };
    let Some(sender) = sender else {
        return Ok(());
    };
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let Some((event, at)) = optout_event_of(&mut db, inbox).await? else {
        return Ok(());
    };
    let her = (contact, language);
    match (follow_up, event) {
        (FollowUp::Confirmation, Some(event)) => {
            queue_optout_confirmation_email(&mut db, &sender, her, event, at)
                .await
                .map(|_| ())
        }
        (FollowUp::Confirmation, None) => Ok(()),
        (FollowUp::WroteAgain, _) => queue_optout_wrote_again(&mut db, &sender, her, inbox, at)
            .await
            .map(|_| ()),
    }
    .map_err(|_| FAILED)
}

/// Inbox row `inbox`'s arrival time, which every follow-up is dated by, and the opt-out event it
/// recorded (none for a wrote-again text); `None` when the row is unknown (nothing to do).
async fn optout_event_of(
    db: &mut PgConnection,
    inbox: Uuid,
) -> Result<Option<(Option<Uuid>, Timestamp)>, HandlerError> {
    let row = sqlx::query!(
        r#"SELECT i.received_at, e.id AS "event?" FROM messaging.inbox i
           LEFT JOIN messaging.optout_event e ON e.inbox_id = i.id AND e.action = 'opt_out'
           WHERE i.id = $1 ORDER BY e.effective_at LIMIT 1"#,
        inbox
    )
    .fetch_optional(db)
    .await
    .map_err(|_| HandlerError("opt-out follow-up could not be read"))?;
    Ok(row.map(|r| (r.event, jiff_sqlx::Timestamp::to_jiff(r.received_at))))
}

/// Checks suppression and sends at the given caller time (CON-013, CON-035).
/// The caller checks quiet hours. The worker also supplies a live handoff check.
///
/// # Errors
///
/// Returns the suppression, recipient, storage or carrier error from [`service::send`].
pub async fn send_checked(
    db: &mut PgConnection,
    (secret, carrier, vault): (&SecretString, &(impl SmsAdapter + Sync), &Vault),
    id: Uuid,
    (to, from): (To<'_>, &str),
    now: Timestamp,
) -> Result<Option<SentText>, OutboxError> {
    let at = crate::outbox_sender::Dispatch::Fixed(now);
    send_checked_at(db, (secret, carrier, vault), id, (to, from), at).await
}
