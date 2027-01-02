//! Alerts the owner when a 911 text went out late, may not have gone, or will never go.
//!
//! The 911 text must go within 5 minutes of the homeowner's message, at any hour. The message's
//! own arrival counts, not the moment its text was queued: a delivery that was stored late is late
//! all the same. The text is already gone when the late check runs, so a failure there only logs,
//! and never has the text sent again. A 911 text whose send had an unknown outcome, was refused by
//! the carrier, or expired because texting was off raises the critical paused-emergency alert at
//! once, on the message it answers, so the owner's page offers the call. Every alert names a row
//! or message ID, never the phone or the words.
//! Requirements: INT-004, PRIV-006, TXT-011, TXT-024.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::database_failure;
use laftly_ops::api::{Severity, raise_alert_once};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::mode::PAUSED_EMERGENCY_ALERT;
use crate::mode_state::{INT_004_HURT_TEMPLATE, INT_004_TEMPLATE};
use crate::models::{Due, OutboxError};

/// The two safety texts (INT-004): the only templates sent once more after an unknown outcome
/// (TXT-011).
pub(crate) const SAFETY_TEMPLATES: [&str; 2] = [INT_004_TEMPLATE, INT_004_HURT_TEMPLATE];

/// How long after the homeowner's message the 911 text may take to go, at any hour (INT-004).
pub const SAFETY_WITHIN: SignedDuration = SignedDuration::from_mins(5);
/// The High alert raised once per 911 text sent after [`SAFETY_WITHIN`], on its outbox row (INT-004).
pub const SAFETY_LATE_ALERT: &str = "messaging.safety_text_late";

/// Whether a 911 text sent at `sent_at` for a message received at `received_at` went within
/// [`SAFETY_WITHIN`] (INT-004).
#[must_use]
pub fn sent_in_time(received_at: Timestamp, sent_at: Timestamp) -> bool {
    let took = sent_at.duration_since(received_at);
    took >= SignedDuration::ZERO && took <= SAFETY_WITHIN
}

/// Whether `template_id` is one of the two safety texts, [`SAFETY_TEMPLATES`] (INT-004, TXT-011).
#[must_use]
pub(crate) fn is_safety(template_id: &str) -> bool {
    SAFETY_TEMPLATES.contains(&template_id)
}

/// Raises the critical [`PAUSED_EMERGENCY_ALERT`] once for safety text `id` that may not have
/// gone, was refused or will never go (TXT-011, TXT-024): on the inbox message it answers, the
/// subject `raise_emergency` uses, so a second alert is never raised; on the outbox row when it
/// answers none.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub(crate) async fn alert_not_sent(db: &mut PgConnection, id: Uuid) -> Result<(), OutboxError> {
    let subject = match answered(db, id).await? {
        Some((message, _)) => ("messaging.inbox", message),
        None => ("messaging.outbox", id),
    };
    raise_alert_once(db, PAUSED_EMERGENCY_ALERT, Severity::Critical, subject)
        .await
        .map(|_| ())
        .map_err(|_| OutboxError::Database)
}

/// Raises [`SAFETY_LATE_ALERT`] when `row`, just sent at `sent_at`, is a 911 text that went late
/// (INT-004).
pub(crate) async fn alert_if_late(db: &mut PgConnection, row: &Due, sent_at: Timestamp) {
    if !is_safety(&row.template_id) {
        return;
    }
    if alert(db, row, sent_at).await.is_err() {
        tracing::error!(outbox_id = %row.id, "could not check or alert on a late 911 text");
    }
}

async fn alert(db: &mut PgConnection, row: &Due, sent_at: Timestamp) -> Result<(), OutboxError> {
    let received_at = answered(db, row.id)
        .await?
        .map_or(row.queued_at, |(_, at)| at);
    // Two machines' clocks may differ a little: a text "sent before" its message is not late.
    if sent_at < received_at || sent_in_time(received_at, sent_at) {
        return Ok(());
    }
    let subject = ("messaging.outbox", row.id);
    raise_alert_once(db, SAFETY_LATE_ALERT, Severity::High, subject)
        .await
        .map(|_| ())
        .map_err(|_| OutboxError::Database)
}

/// The inbox message that text `id` answers and when it arrived; `None` for one from the web chat,
/// which has no inbox row.
async fn answered(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<(Uuid, Timestamp)>, OutboxError> {
    sqlx::query!(
        "SELECT i.id, i.received_at FROM messaging.outbox o \
         JOIN messaging.inbox i ON i.id = ANY(o.subject_ids) \
         WHERE o.id = $1 ORDER BY i.received_at LIMIT 1",
        id
    )
    .fetch_optional(db)
    .await
    .map(|row| row.map(|r| (r.id, r.received_at.to_jiff())))
    .map_err(database_failure(OutboxError::Database))
}
