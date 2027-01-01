//! Not connected yet: stores the email provider's events, such as a bounce or a complaint.
//!
//! No route receives these events, so nothing calls `receive_email_event` (see `docs/status.md`).
//! When one does, each event is stored once, a complaint raises an alert, and a bounce on an update
//! email sets the homeowner's updates back to text. The hourly check for missing events does run.
//! Requirements: BIZ-045, OPS-004, SEC-050, SEC-051, TXT-018.

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{VerifiedWebhook, WebhookVendor};
use laftly_core::api::database_failure;
use laftly_ops::api::{NewAlert, Severity, raise_alert, raise_kind_once};
use sqlx::{Connection, PgConnection};

use crate::models::{self, EmailError};
use crate::update_emails::bounced;

/// The ops alert kind raised for every provider spam complaint (SEC-050).
pub const COMPLAINT_ALERT: &str = "messaging.email_complaint";
/// The ops alert kind raised when emails were sent but no webhook came for 24 hours (SEC-051).
pub const WEBHOOKS_SILENT_ALERT: &str = "messaging.email_webhooks_silent";
/// The `messaging.webhook_event` source of an email-provider event (SEC-051).
const RESEND_SOURCE: &str = "resend";

/// What [`receive_email_event`] did with a verified provider webhook (SEC-051).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailEvent {
    /// Stored for the first time; acknowledge it.
    Recorded,
    /// Its message ID was stored before; acknowledge it and change nothing.
    Repeat,
    /// A well-formed event that is not about an email (not `email.*`, such as `contact.created`
    /// or `domain.updated`); acknowledge it and store nothing, so it is not sent again.
    Ignored,
}

/// The fields read from a Resend event body.
#[derive(serde::Deserialize)]
struct ResendEvent {
    #[serde(rename = "type")]
    kind: String,
    created_at: String,
    data: ResendData,
}

/// The email a Resend event is about; empty when the event has none (a `contact.*` or
/// `domain.*` event).
#[derive(serde::Deserialize)]
struct ResendData {
    #[serde(default)]
    email_id: String,
}

/// Not connected yet: no route receives these (see `docs/status.md`). Stores one verified
/// email-provider webhook at `now` (SEC-050, SEC-051): deduplicated by its Svix message ID and
/// stored with the provider's event time in one transaction, so `Ok` (and only `Ok`) may be
/// acknowledged; a complaint raises the [`COMPLAINT_ALERT`] in that transaction. An event whose
/// type is not `email.*` is [`EmailEvent::Ignored`] before anything is written, so the table's
/// checks never turn a valid provider event into a 500 sent again forever. The signature,
/// constant-time comparison and 5-minute tolerance are `adapters`'. An `email.bounced` event on an
/// update email to a homeowner's current update address sets their channel back to text and marks
/// the address bounced in the same transaction (TXT-018).
///
/// # Errors
///
/// [`EmailError::BadWebhook`] (not Resend's, no message ID, an unreadable body, or an `email.*`
/// event with a malformed type or an empty or over-long email ID; nothing is stored) or
/// [`EmailError::Database`] (answer 500 so the provider sends it again).
pub async fn receive_email_event(
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Result<EmailEvent, EmailError> {
    let key = hook
        .event_key()
        .filter(|_| hook.vendor() == WebhookVendor::Resend);
    let key = key.ok_or(EmailError::BadWebhook)?;
    let Some((event, event_at)) = parse_event(hook.body())? else {
        return Ok(EmailEvent::Ignored);
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(EmailError::Database))?;
    let first = models::first_event(&mut tx, (RESEND_SOURCE, key.as_str()), now)
        .await
        .map_err(|_| EmailError::Database)?;
    if !first {
        return Ok(EmailEvent::Repeat);
    }
    let fields = (event.data.email_id.as_str(), event.kind.as_str());
    let about = models::insert_email_event(&mut tx, fields, (event_at, now)).await?;
    if event.kind == "email.complained" {
        let alert = NewAlert {
            kind: COMPLAINT_ALERT,
            severity: Severity::High,
            subject: about.map(|id| ("messaging.email_outbox", id)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| EmailError::Database)?;
    }
    if let (Some(email), "email.bounced") = (about, event.kind.as_str()) {
        bounced(&mut tx, email, now).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(EmailError::Database))?;
    Ok(EmailEvent::Recorded)
}

/// The longest provider email ID `messaging.email_event` stores (its `provider_id` check).
pub(super) const MAX_PROVIDER_ID: usize = 128;
/// The longest event name after `email.` that `messaging.email_event` stores (its `kind` check).
const MAX_EVENT_NAME: usize = 32;

/// Reads a Resend event body and checks it against `messaging.email_event`'s checks (SEC-051):
/// `None` for a type outside `email.*`, the event and its time otherwise.
fn parse_event(body: &[u8]) -> Result<Option<(ResendEvent, Timestamp)>, EmailError> {
    let event: ResendEvent = serde_json::from_slice(body).map_err(|_| EmailError::BadWebhook)?;
    let Some(name) = event.kind.strip_prefix("email.") else {
        return Ok(None);
    };
    let name_ok = (1..=MAX_EVENT_NAME).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let id = event.data.email_id.as_str();
    if !name_ok || id.is_empty() || id.len() > MAX_PROVIDER_ID {
        return Err(EmailError::BadWebhook);
    }
    let event_at = event
        .created_at
        .parse()
        .map_err(|_| EmailError::BadWebhook)?;
    Ok(Some((event, event_at)))
}

/// The latest provider event of email `provider_id` by the provider's event time, such as
/// `email.delivered` or `email.bounced` (SEC-051, BIZ-045); a late-arriving earlier event never
/// replaces a later one.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn email_status(
    db: &mut PgConnection,
    provider_id: &str,
) -> Result<Option<String>, EmailError> {
    models::latest_email_event(db, provider_id).await
}

/// How long a sent email has to produce a provider webhook before its silence counts (SEC-051):
/// an email sent more recently than this says nothing about whether webhooks arrive.
pub const WEBHOOK_GRACE: SignedDuration = SignedDuration::from_hours(1);

/// Raises the [`WEBHOOKS_SILENT_ALERT`] when no provider webhook arrived in the 24 hours before
/// `now` while emails were sent in them (SEC-051, OPS-004); returns whether it raised a new one.
/// Only emails sent at least [`WEBHOOK_GRACE`] before `now` count, so an email sent minutes ago
/// never raises it. A scheduled task calls it, so it raises through `ops::api::raise_kind_once`:
/// while webhooks stay silent one alert stays open and a later run raises none; a new
/// one opens only after that one is resolved.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn check_webhook_silence(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<bool, EmailError> {
    let since = now - SignedDuration::from_hours(24);
    let sent = models::emails_sent_between(db, (since, now - WEBHOOK_GRACE)).await?;
    if sent == 0 || models::email_events_since(db, since).await? > 0 {
        return Ok(false);
    }
    let raised = raise_kind_once(db, WEBHOOKS_SILENT_ALERT, Severity::High)
        .await
        .map_err(|_| EmailError::Database)?;
    Ok(raised.is_some())
}
