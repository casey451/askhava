//! Twilio's inbound-text and status webhooks, de-duplicated by message ID (TXT-012, TXT-013;
//! SEC-017, SEC-039).
//!
//! Each function takes a [`VerifiedWebhook`], so only a delivery whose signature was checked is
//! ever recorded, and parses its fields once here. [`receive_inbound`] records an inbound text's
//! `MessageSid` in `messaging.webhook_event` and, on its first delivery only, makes its
//! `messaging.inbox` row; a repeat changes nothing. [`receive_status`] records a status callback
//! under (MessageSid, MessageStatus) and, on its first delivery, appends a
//! `messaging.delivery_event` that [`crate::service::delivery_status`] reads. Both open a
//! transaction (a savepoint inside the caller's own), so the dedupe row and its effect commit
//! together. Every `received_at` is `now`, which the caller takes from its injected `Clock`
//! (D-863). The contract for the routing task that wires these to Twilio's webhooks (none exists
//! yet, D-861): answer Twilio 200 whatever the outcome, except on a database error.
//!
//! A first final status (delivered, undelivered or failed) also reports its audience line's
//! failures among the line's last 50 and last 200 texts with a final status to `ops`
//! ([`report_delivery`], OPS-004, OPS-023, OPS-025, D-493), counted in the same transaction under
//! a per-line lock. The shared alert transition remains serialized in `ops` (L-2140).

use askhava_adapters::api::{VerifiedWebhook, WebhookVendor};
use askhava_core::api::{Claimed, EventKey, HandlerError, NewTask, enqueue};
use askhava_ops::api::{Audience, DeliveryCounts, record_delivery_counts};
use jiff::Timestamp;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, InboxError, OutboxError};
use crate::status::DeliveryStatus;

/// The dedupe source of an inbound text, keyed on its MessageSid (TXT-012).
const INBOUND_SOURCE: &str = "twilio_inbound";
/// The dedupe source of a status callback, keyed on (MessageSid, MessageStatus) (SEC-039).
const STATUS_SOURCE: &str = "twilio_status";

/// What a status callback did (TXT-013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callback {
    /// Its first delivery: the status was recorded.
    Recorded(DeliveryStatus),
    /// The same (MessageSid, MessageStatus) was recorded before; nothing changed (TXT-012).
    Repeat,
    /// A status that is not an outbound text's (such as `received`); nothing recorded.
    Ignored,
}

/// Records one verified inbound text (TXT-012): `Some(inbox row ID)` on its first delivery,
/// `None` when the same MessageSid came before, which changes nothing. `now` is the instant from
/// the caller's injected clock, stored as each row's `received_at` (D-863).
///
/// # Errors
///
/// [`InboxError::BadWebhook`] (not Twilio, or no well-formed MessageSid) or
/// [`InboxError::Database`].
pub async fn receive_inbound(
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Result<Option<Uuid>, InboxError> {
    let sid = message_sid(hook)?;
    let key = EventKey::new(sid).map_err(|_| InboxError::BadWebhook)?;
    let mut tx = db.begin().await.map_err(|_| InboxError::Database)?;
    let id = if models::first_event(&mut tx, (INBOUND_SOURCE, key.as_str()), now).await? {
        Some(models::insert_inbox(&mut tx, sid, now).await?)
    } else {
        None
    };
    tx.commit().await.map_err(|_| InboxError::Database)?;
    Ok(id)
}

/// Records one verified status callback (TXT-012, TXT-013): its first delivery per
/// (MessageSid, MessageStatus) appends status and error at the caller's `now` (D-863).
///
/// # Errors
///
/// [`InboxError::BadWebhook`] (not Twilio, no well-formed MessageSid or MessageStatus, or an
/// `ErrorCode` that is not a positive number) or [`InboxError::Database`].
pub async fn receive_status(
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Result<Callback, InboxError> {
    let sid = message_sid(hook)?;
    let raw = field(hook, "MessageStatus").ok_or(InboxError::BadWebhook)?;
    let key = EventKey::pair(sid, raw).map_err(|_| InboxError::BadWebhook)?;
    let error_code = error_code(hook)?;
    let Some(status) = DeliveryStatus::from_twilio(raw) else {
        return Ok(Callback::Ignored);
    };
    let mut tx = db.begin().await.map_err(|_| InboxError::Database)?;
    let outcome = if models::first_event(&mut tx, (STATUS_SOURCE, key.as_str()), now).await? {
        models::insert_delivery(&mut tx, sid, (status, error_code), now).await?;
        if status.is_final() {
            lock_sid(&mut tx, sid).await?;
            report_delivery(&mut tx, sid, Some(now)).await?;
        }
        Callback::Recorded(status)
    } else {
        Callback::Repeat
    };
    tx.commit().await.map_err(|_| InboxError::Database)?;
    Ok(outcome)
}

/// OPS-004, OPS-023, OPS-025, D-163: an unmatched SID reports nothing. A callback
/// received before its send is marked is counted when the SID is linked (L-2141).
async fn report_delivery(
    tx: &mut PgConnection,
    sid: &str,
    now: Option<Timestamp>,
) -> Result<(), InboxError> {
    let line = sqlx::query_scalar!(
        "SELECT recipient_kind FROM messaging.outbox WHERE provider_sid = $1 LIMIT 1",
        sid
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| InboxError::Database)?;
    let audience = match line.as_deref() {
        Some("homeowner") => Audience::Homeowner,
        Some("business") => Audience::Business,
        _ => return Ok(()),
    };
    // D-3910: take the line lock before the count's READ COMMITTED snapshot.
    // During rollout share the former global key, so old exclusive writers
    // still serialize with us, but separate lines can count concurrently.
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT
             pg_advisory_xact_lock_shared(hashtextextended('messaging.delivery_counts', 21)),
             pg_advisory_xact_lock(hashtextextended('messaging.delivery_counts.' || $1::text, 21))
           ) AS lock"#,
        audience.code()
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| InboxError::Database)?;
    let counts = delivery_window(tx, audience).await?;
    let at = report_time(tx, now).await?;
    record_delivery_counts(tx, counts, at)
        .await
        .map(|_| ())
        .map_err(|_| InboxError::Database)
}

/// L-2140: skip nonmatching and superseded events before limiting the window.
/// Event IDs, never timestamps, order both the final states and the window.
/// Each SID contributes at most once even with multiple outbox matches.
async fn delivery_window(
    tx: &mut PgConnection,
    audience: Audience,
) -> Result<DeliveryCounts, InboxError> {
    let row = sqlx::query!(
        r#"WITH recent AS (
             SELECT e.id, e.status FROM messaging.delivery_event e
             WHERE e.status IN ('delivered', 'undelivered', 'failed')
               AND (SELECT true FROM messaging.outbox o
                    WHERE o.provider_sid = e.provider_sid AND o.recipient_kind = $1 LIMIT 1)
               AND e.id = (SELECT f.id FROM messaging.delivery_event f
                           WHERE f.provider_sid = e.provider_sid
                             AND f.status IN ('delivered', 'undelivered', 'failed')
                           ORDER BY f.id DESC LIMIT 1)
             ORDER BY e.id DESC LIMIT 200
           ), w AS (SELECT status, row_number() OVER (ORDER BY id DESC) AS n FROM recent)
           SELECT count(*) FILTER (WHERE n <= 50 AND status <> 'delivered') AS "f50!",
                  count(*) FILTER (WHERE status <> 'delivered') AS "f200!"
           FROM w"#,
        audience.code()
    )
    .fetch_one(tx)
    .await
    .map_err(|_| InboxError::Database)?;
    let fails = |n: i64| u32::try_from(n).map_err(|_| InboxError::Database);
    DeliveryCounts::new(audience, fails(row.f50)?, fails(row.f200)?).ok_or(InboxError::Database)
}

/// The value of form field `name`, if present.
fn field<'a>(hook: &'a VerifiedWebhook, name: &str) -> Option<&'a str> {
    let found = hook.params().iter().find(|(n, _)| n == name);
    found.map(|(_, value)| value.as_str())
}

/// The delivery's MessageSid, refused unless it is Twilio's and shaped `SM`/`MM` plus 32 letters
/// or digits (TXT-012).
fn message_sid(hook: &VerifiedWebhook) -> Result<&str, InboxError> {
    if hook.vendor() != WebhookVendor::Twilio {
        return Err(InboxError::BadWebhook);
    }
    let sid = field(hook, "MessageSid").ok_or(InboxError::BadWebhook)?;
    let well_formed = sid.len() == 34
        && (sid.starts_with("SM") || sid.starts_with("MM"))
        && sid.bytes().all(|b| b.is_ascii_alphanumeric());
    well_formed.then_some(sid).ok_or(InboxError::BadWebhook)
}

/// Twilio's `ErrorCode`, if sent: a positive number, or the delivery is refused.
fn error_code(hook: &VerifiedWebhook) -> Result<Option<i32>, InboxError> {
    match field(hook, "ErrorCode") {
        None | Some("") => Ok(None),
        Some(code) => match code.parse::<i32>() {
            Ok(n) if n > 0 => Ok(Some(n)),
            _ => Err(InboxError::BadWebhook),
        },
    }
}

/// TXT-013, OPS-004, L-2141: retry delivery monitoring only, never a text.
pub const DELIVERY_REFRESH_KIND: &str = "messaging.delivery_refresh";

/// Use replay's per-SID key (D-3753) before looking for the other half of
/// the association. The later transaction reads a fresh committed snapshot.
async fn lock_sid(tx: &mut PgConnection, sid: &str) -> Result<(), InboxError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 481))",
        sid
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(|_| InboxError::Database)
}

/// The send has already returned. Associate the SID and reconcile an early
/// final under the same lock as the callback, outside all carrier I/O.
pub(crate) async fn link_sent(
    db: &mut PgConnection,
    claim: crate::send_cleanup::Key,
    sid: &str,
) -> Result<(), OutboxError> {
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    lock_sid(&mut tx, sid)
        .await
        .map_err(|_| OutboxError::Database)?;
    let at = models::mark_sent(&mut tx, claim, sid).await?;
    catch_up(&mut tx, claim.0, sid, at).await;
    tx.commit().await.map_err(|_| OutboxError::Database)
}

/// Isolate monitoring failure from the accepted send with savepoints. The
/// retry contains just the row ID, so a consent purge makes it a no-op.
pub(crate) async fn catch_up(tx: &mut PgConnection, id: Uuid, sid: &str, at: Timestamp) {
    let publish = async {
        let mut save = tx.begin().await.map_err(|_| InboxError::Database)?;
        report_early(&mut save, sid).await?;
        save.commit().await.map_err(|_| InboxError::Database)
    };
    if publish.await.is_ok() {
        return;
    }
    let mut task = NewTask::new(DELIVERY_REFRESH_KIND, serde_json::json!({"outbox":id}), at);
    task.dedupe_key = Some(format!("{DELIVERY_REFRESH_KIND}:{id}"));
    let schedule = async {
        let mut save = tx.begin().await.map_err(|_| InboxError::Database)?;
        enqueue(&mut save, &task)
            .await
            .map_err(|_| InboxError::Database)?;
        save.commit().await.map_err(|_| InboxError::Database)
    };
    if schedule.await.is_err() {
        tracing::error!(outbox_id=%id,"could not schedule delivery count refresh");
    }
}

/// Use the callback's injected instant on arrival (D-863). An association or
/// delayed retry publishes current counts, so sample the database clock under
/// the line lock instead of backdating recovery to a historical callback.
async fn report_time(
    tx: &mut PgConnection,
    now: Option<Timestamp>,
) -> Result<Timestamp, InboxError> {
    if let Some(at) = now {
        return Ok(at);
    }
    sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "at!""#)
        .fetch_one(tx)
        .await
        .map(|at| at.to_jiff())
        .map_err(|_| InboxError::Database)
}

/// Only a final event can affect delivery monitoring.
async fn report_early(tx: &mut PgConnection, sid: &str) -> Result<(), InboxError> {
    let found = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM messaging.delivery_event WHERE provider_sid=$1
           AND status IN ('delivered','undelivered','failed')) AS "found!""#,
        sid
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| InboxError::Database)?;
    if found {
        report_delivery(tx, sid, None).await?;
    }
    Ok(())
}

/// Recompute the current line counts under the normal publication locks (OPS-025).
///
/// # Errors
///
/// A malformed task or storage error is retried by the core worker.
pub async fn run_delivery_refresh(pool: sqlx::PgPool, task: Claimed) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("delivery refresh failed");
    let id = task.payload["outbox"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(FAILED)?;
    let mut tx = pool.begin().await.map_err(|_| FAILED)?;
    if let Some((_, Some(sid))) = models::outbox_state(&mut tx, id)
        .await
        .map_err(|_| FAILED)?
    {
        lock_sid(&mut tx, &sid).await.map_err(|_| FAILED)?;
        report_early(&mut tx, &sid).await.map_err(|_| FAILED)?;
    }
    tx.commit().await.map_err(|_| FAILED)
}
