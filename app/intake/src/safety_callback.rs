//! Raises the callback alert for a refused safety text and retries a failed alert.
//!
//! The initial alert runs in a savepoint. Its failure must leave the safety hold intact
//! and the retry in the same transaction as the hold.
//! Requirements: INT-004, TXT-023.

use jiff::Timestamp;
use laftly_core::api::{
    Claimed, HandlerError, NewTask, database_failure as dberr, enqueue as enqueue_task,
};
use laftly_messaging::api::CALL_BACK_ALERT;
use laftly_ops::api::{Severity, raise_alert_once};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{self, IntakeError};

/// The `core.task` kind that raises the call-back alert of a refused INT-004 text again when
/// raising it with the hold failed (TXT-023); payload `{"inbox": <event inbox>}`.
pub const SAFETY_CALL_BACK_KIND: &str = "intake.safety_call_back";

/// TXT-023: raises the High [`CALL_BACK_ALERT`] on her contact once
/// (`ops::api::raise_alert_once`) in a savepoint; when that fails only the savepoint rolls back,
/// one fixed line with the event's inbox ID is logged and one [`SAFETY_CALL_BACK_KIND`] task,
/// keyed by that inbox ID, is queued in the hold's transaction so the queue retries it.
pub(crate) async fn call_back(
    tx: &mut PgConnection,
    (contact, inbox): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let mut sp = tx.begin().await.map_err(dberr(IntakeError::Database))?;
    let subject = ("privacy.contact", contact);
    if raise_alert_once(&mut sp, CALL_BACK_ALERT, Severity::High, subject)
        .await
        .is_ok()
    {
        return sp.commit().await.map_err(dberr(IntakeError::Database));
    }
    sp.rollback().await.map_err(dberr(IntakeError::Database))?;
    tracing::warn!(%inbox, "intake: a refused 911 text's call-back alert failed; retry queued");
    let payload = serde_json::json!({ "inbox": inbox });
    let mut task = NewTask::new(SAFETY_CALL_BACK_KIND, payload, at);
    task.dedupe_key = Some(format!("{SAFETY_CALL_BACK_KIND}.{inbox}"));
    enqueue_task(tx, &task)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Database)
}

/// The [`SAFETY_CALL_BACK_KIND`] handler (TXT-023): raises the High call-back alert on
/// the contact of the request whose hold is the payload's inbox ID, once per open alert.
///
/// # Errors
///
/// [`HandlerError`] for a bad payload, an unknown hold or a failed raise (the queue retries).
pub async fn run_safety_call_back(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("safety call-back alert not raised");
    let inbox = task
        .payload
        .get("inbox")
        .and_then(serde_json::Value::as_str);
    let inbox = inbox
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(HandlerError("bad safety call-back payload"))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let contact = models::event_contact(&mut db, inbox)
        .await
        .map_err(|_| FAILED)?;
    let subject = ("privacy.contact", contact.ok_or(FAILED)?);
    raise_alert_once(&mut db, CALL_BACK_ALERT, Severity::High, subject)
        .await
        .map(|_| ())
        .map_err(|_| FAILED)
}
