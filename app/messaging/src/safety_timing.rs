//! Alerts the owner when a 911 text went out late.
//!
//! The 911 text must go within 5 minutes of the homeowner's message, at any hour. The message's
//! own arrival counts, not the moment its text was queued: a delivery that was stored late is late
//! all the same. The text is already gone when this runs, so a failure here only logs, and never
//! has the text sent again. The alert names the text's row, never the phone or the words.
//! Requirements: INT-004, PRIV-006.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::database_failure;
use laftly_ops::api::{Severity, raise_alert_once};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::mode_state::{INT_004_HURT_TEMPLATE, INT_004_TEMPLATE};
use crate::models::{Due, OutboxError};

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

/// Raises [`SAFETY_LATE_ALERT`] when `row`, just sent at `sent_at`, is a 911 text that went late
/// (INT-004).
pub(crate) async fn alert_if_late(db: &mut PgConnection, row: &Due, sent_at: Timestamp) {
    if ![INT_004_TEMPLATE, INT_004_HURT_TEMPLATE].contains(&row.template_id.as_str()) {
        return;
    }
    if alert(db, row, sent_at).await.is_err() {
        tracing::error!(outbox_id = %row.id, "could not check or alert on a late 911 text");
    }
}

async fn alert(db: &mut PgConnection, row: &Due, sent_at: Timestamp) -> Result<(), OutboxError> {
    let received_at = message_at(db, row.id).await?.unwrap_or(row.queued_at);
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

/// When the message that text `id` answers arrived; `None` for one from the web chat, which has no
/// inbox row.
async fn message_at(db: &mut PgConnection, id: Uuid) -> Result<Option<Timestamp>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT i.received_at FROM messaging.outbox o \
         JOIN messaging.inbox i ON i.id = ANY(o.subject_ids) \
         WHERE o.id = $1 ORDER BY i.received_at LIMIT 1",
        id
    )
    .fetch_optional(db)
    .await
    .map(|at| at.map(|at| at.to_jiff()))
    .map_err(database_failure(OutboxError::Database))
}
