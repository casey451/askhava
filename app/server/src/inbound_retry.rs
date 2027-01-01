//! Runs an inbound text again after a module error stopped it.
//!
//! The body is not stored, so the retry reads it back from Twilio and repeats the webhook's steps
//! in one transaction. An opt-out or HELP always runs. The rest is skipped when a newer text from
//! the same sender was handled, and waits until morning at night, except an emergency text, which
//! always runs. There are three tries: after 5 minutes, 30 minutes and 2 hours. After the last, the
//! owner's alert stays open. Never store or log the body.
//! Requirements: CON-008, CON-018, CON-031, INT-004, QH-001, QH-004, TXT-012, TXT-020, TXT-039.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::{MessageBody, SmsBodyRead};
use laftly_core::api::{Claimed, Clock, HandlerError, Registry};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_messaging::api::{
    AreaCodes, ProviderKeyword, SendWindow, inbox_after, inbox_message, window,
};
use laftly_ops::api::{Actor, AuditEntry, Change, audit_once, unmarked_open_alerts};
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::inbound_text::{
    Ctx, FAILED_ALERT, Fields, RETRY_KIND, Reach, Rerun, queue_held, queue_next_try, rerun,
};

/// How many newer inbox rows rule (b) checks, newest first; more count as processed.
const NEWER_LIMIT: usize = 50;
/// [`NEWER_LIMIT`] plus one, the rows read to see whether there are more.
const NEWER_READ: i64 = 51;
/// The audit action a retry that ran every step writes once about its inbox row, so rule (b)
/// counts the row as processed although the alert stays open.
pub const HANDLED: &str = "messaging.inbound_retry_done";
const INBOX: &str = "messaging.inbox";
const DB_FAILED: HandlerError = HandlerError("inbound retry database call failed");
const VENDOR_FAILED: HandlerError = HandlerError("inbound retry message read failed");
const BAD_PAYLOAD: HandlerError = HandlerError("inbound retry task payload has no inbox row ID");

/// What rule (b) found among the newer inbox rows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Newer {
    /// No processed newer row is hers.
    None,
    /// A processed newer row is hers, or there were too many to check.
    Processed,
    /// A newer row's `From` could not be read: run (a) only, then fail the claim.
    Unread,
}

/// What the retry needs besides the pool: the keys and settings the route's steps use and the
/// clock. No `Debug`: it holds secrets.
pub struct RetryKeys {
    /// The `ID_SECRET` for outbox keys (SEC-018).
    pub id_secret: SecretString,
    /// The vault (PRIV-002).
    pub vault: Vault,
    /// The owner settings `intake` reads; both switches in it are replaced per message by the
    /// stored ones (`calls::api::safety_switch` and `messaging::api::spanish_switch`), read by
    /// `inbound_text::rerun` as the route reads them (CON-031, TXT-039).
    pub intake: IntakeSettings,
    /// The worker's clock.
    pub clock: Arc<dyn Clock>,
}

/// Registers `messaging.inbound_retry` over the Twilio reader `reader` and `keys`
/// (`worker_registry`, under the Twilio settings).
pub fn register<R>(registry: &mut Registry, reader: Arc<R>, keys: Arc<RetryKeys>)
where
    R: SmsBodyRead + Send + Sync + 'static,
{
    registry.register(RETRY_KIND, move |pool, task| {
        let (reader, keys) = (Arc::clone(&reader), Arc::clone(&keys));
        async move { run_retry(&pool, &*reader, &keys, &task).await }
    });
}

/// One try of the retry of the task's inbox row (see the module comment), its time read after the
/// newer-row reads. Safe to run twice: each step is keyed per inbox row or MessageSid; the next try
/// and held run once (TXT-012, TXT-020, CON-008, CON-018, QH-001).
///
/// # Errors
///
/// A fixed [`HandlerError`] for a bad payload, a database error or a failed Twilio read.
pub async fn run_retry<R: SmsBodyRead + Sync>(
    pool: &PgPool,
    reader: &R,
    keys: &RetryKeys,
    task: &Claimed,
) -> Result<(), HandlerError> {
    let (inbox, provider, media) = payload(task)?;
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    let found = inbox_message(&mut conn, inbox).await;
    let Some((sid, received_at)) = found.map_err(|_| DB_FAILED)? else {
        return Ok(());
    };
    // Return the checkout before reading Twilio’s copy.
    drop(conn);
    let read = reader.fetch_message_body(&sid).await;
    let MessageBody::Body(message) = read.map_err(|_| VENDOR_FAILED)? else {
        return Ok(());
    };
    let attempt_media = crate::inbound_text::Media::from_sids(sid, media.clone());
    let found = (inbox, received_at, message.from.as_str());
    let (mut tx, newer) = admit(pool, reader, &keys.vault, found).await?;
    let now = keys.clock.now();
    let held = night(&message.from, now);
    let fields = Fields {
        from: Some(&message.from),
        to: Some(&message.to),
        body: message.body.expose_secret(),
        provider,
    };
    let reach = match (newer, held) {
        (Newer::Processed | Newer::Unread, _) => Reach::Screen,
        (Newer::None, Some(_)) => Reach::Night,
        (Newer::None, None) => Reach::All,
    };
    let ctx = Ctx {
        id_secret: &keys.id_secret,
        vault: &keys.vault,
        intake: keys.intake,
    };
    let outcome = rerun(&ctx, &mut tx, &fields, (inbox, now, reach, &attempt_media)).await;
    let run = Run {
        inbox,
        provider,
        reach,
        held,
        now,
        media,
    };
    settle(&mut tx, outcome, &run).await?;
    tx.commit().await.map_err(|_| DB_FAILED)?;
    if newer == Newer::Unread {
        return Err(VENDOR_FAILED);
    }
    Ok(())
}

/// The task's inbox row ID, `OptOutType` and media SIDs (CON-030).
fn payload(task: &Claimed) -> Result<(Uuid, ProviderKeyword, Vec<String>), HandlerError> {
    let inbox = task.payload["inbox"]
        .as_str()
        .and_then(|id| id.parse::<Uuid>().ok())
        .ok_or(BAD_PAYLOAD)?;
    let provider = ProviderKeyword::from_opt_out_type(task.payload["opt_out_type"].as_str());
    let media = task.payload["media"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Ok((inbox, provider, media))
}

/// One try's facts for [`settle`].
struct Run {
    inbox: Uuid,
    provider: ProviderKeyword,
    reach: Reach,
    held: Option<Timestamp>,
    now: Timestamp,
    media: Vec<String>,
}

/// What follows a run: a database error fails the claim (the transaction rolls
/// back); a module error is logged with the step and variant name only and queues the next try
/// unless the sender is listed; a run its night reach stopped queues the rest once for `held`; a
/// run that went as far as it could, not stale, writes the [`HANDLED`] mark once.
async fn settle(db: &mut PgConnection, outcome: Rerun, run: &Run) -> Result<(), HandlerError> {
    match outcome {
        Rerun::Database => Err(DB_FAILED),
        Rerun::Failed(step, error, retry) => {
            tracing::warn!(step, error, "inbound retry step failed");
            if retry {
                queue_next_try(db, (run.inbox, run.provider, &run.media), run.now)
                    .await
                    .map_err(|_| DB_FAILED)?;
            }
            Ok(())
        }
        Rerun::Stopped => match (run.reach, run.held) {
            (Reach::Night, Some(until)) => {
                queue_held(db, (run.inbox, run.provider, &run.media), until)
                    .await
                    .map(|_| ())
                    .map_err(|_| DB_FAILED)
            }
            _ => Ok(()),
        },
        Rerun::Done if run.reach == Reach::Screen => Ok(()),
        Rerun::Done => mark_handled(db, run.inbox).await,
    }
}

/// The one [`HANDLED`] audit row about inbox row `inbox` (record IDs and code names
/// only, PRIV-028).
async fn mark_handled(db: &mut PgConnection, inbox: Uuid) -> Result<(), HandlerError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: HANDLED,
        subject_kind: INBOX,
        subject_id: inbox,
        change: Change::Action,
    };
    audit_once(db, &entry)
        .await
        .map(|_| ())
        .map_err(|_| DB_FAILED)
}

/// Read the processed set under the same sender
/// lock as live delivery. Release the transaction before looking up any From,
/// then take the lock again and check for new rows and newly handled retries.
/// Only the final transaction survives through rerun and its HANDLED mark.
async fn admit<R: SmsBodyRead + Sync>(
    pool: &PgPool,
    reader: &R,
    vault: &Vault,
    (inbox, after, from): (Uuid, Timestamp, &str),
) -> Result<(Transaction<'static, Postgres>, Newer), HandlerError> {
    let mut checked = std::collections::HashSet::new();
    let mut found = Newer::None;
    loop {
        let mut tx = pool.begin().await.map_err(|_| DB_FAILED)?;
        laftly_messaging::api::lock_inbound_sender(
            &mut tx,
            vault,
            laftly_messaging::api::InboundDelivery::Retry,
            from,
        )
        .await
        .map_err(|_| DB_FAILED)?;
        if found == Newer::Processed {
            return Ok((tx, found));
        }
        let rows = inbox_after(&mut tx, after, NEWER_READ)
            .await
            .map_err(|_| DB_FAILED)?;
        if rows.len() > NEWER_LIMIT {
            return Ok((tx, Newer::Processed));
        }
        let mut pending = rows;
        pending.retain(|(id, _)| *id != inbox && !checked.contains(id));
        if !pending.is_empty() {
            keep_processed(&mut tx, &mut pending).await?;
        }
        if checked.len() + pending.len() > NEWER_LIMIT {
            return Ok((tx, Newer::Processed));
        }
        if pending.is_empty() {
            return Ok((tx, found));
        }
        tx.rollback().await.map_err(|_| DB_FAILED)?;
        for (id, sid) in pending {
            checked.insert(id);
            match reader.fetch_message_from(&sid).await {
                Ok(Some(newer)) if newer == from => {
                    found = Newer::Processed;
                    break;
                }
                Ok(_) => {}
                Err(_) => found = Newer::Unread,
            }
        }
    }
}

/// Keep the original newest-first order. Only an open [`FAILED_ALERT`]
/// without a [`HANDLED`] mark means the newer text is still unprocessed.
async fn keep_processed(
    db: &mut PgConnection,
    pending: &mut Vec<(Uuid, String)>,
) -> Result<(), HandlerError> {
    let ids: Vec<_> = pending.iter().map(|(id, _)| *id).collect();
    let failed = unmarked_open_alerts(db, FAILED_ALERT, HANDLED, (INBOX, &ids))
        .await
        .map_err(|_| DB_FAILED)?;
    let unprocessed: std::collections::HashSet<_> = failed.into_iter().collect();
    pending.retain(|(id, _)| !unprocessed.contains(id));
    Ok(())
}

/// Rule (c), QH-001, QH-006: the next instant both Arizona and `from`'s area-code time are open,
/// when `now` is outside them; `None` inside them or for a number the table cannot place (the
/// steps' own sends refuse it).
fn night(from: &str, now: Timestamp) -> Option<Timestamp> {
    let table = AreaCodes::embedded().ok()?;
    match window(&table, from, now) {
        Ok(SendWindow::Hold { until }) => Some(until),
        _ => None,
    }
}
