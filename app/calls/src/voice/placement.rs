//! Records that a safety call was dialed, and repairs a missing audit row without calling again.
//! Requirements: CALL-019, CALL-022.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_ops::api::{AuditEntry, Change, Severity, audit_once, raise_alert_once};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use super::{
    CallsError, SAFETY_CALL_ACTION, SAFETY_FAILED_ACTION, SAFETY_SCRIPT_VERSION,
    SAFETY_UNKNOWN_ACTION, SAFETY_UNSENT_ACTION, SafetyCall, log,
};

/// The existing at-most-once claim and its audit inputs survive or roll back together.
/// A repeat can repair a lost audit, but a bare claim is never proof of placement.
pub(super) async fn claim(
    db: &mut PgConnection,
    entry: &AuditEntry,
    call: &SafetyCall,
    at: Timestamp,
    plan_ready: bool,
) -> Result<bool, CallsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let fresh = audit_once(&mut tx, entry)
        .await
        .map_err(|_| CallsError::Ops)?;
    if fresh {
        sqlx::query!(
            "INSERT INTO calls.safety_dial (alert_id, message_id, script_version, dialed_at)
             VALUES ($1, $2, $3, $4)",
            entry.subject_id,
            call.message,
            SAFETY_SCRIPT_VERSION,
            at.to_sqlx() as _
        )
        .execute(&mut *tx)
        .await
        .map_err(database_failure(CallsError::Database))?;
        // Before any provider request, a bad script is a known non-send.
        // Its claim cannot stand alone if the refusal audit fails.
        if !plan_ready {
            observe(&mut tx, call, SAFETY_UNSENT_ACTION).await?;
        }
    }
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    if !fresh {
        flush(db, entry.subject_id).await?;
    }
    Ok(fresh)
}

/// The server verifies the callback including the query. Require actual progress or
/// machine detection evidence before promoting a pending or uncertain attempt.
pub(super) async fn callback(
    db: &mut PgConnection,
    call: &SafetyCall,
    status: Option<&str>,
    detected: Option<&str>,
) -> Result<(), CallsError> {
    let progress = matches!(
        status,
        Some(
            "queued"
                | "initiated"
                | "ringing"
                | "in-progress"
                | "answered"
                | "completed"
                | "no-answer"
                | "busy"
                | "failed"
                | "canceled"
        )
    );
    let detection = matches!(
        detected,
        Some(
            "human"
                | "fax"
                | "machine_start"
                | "machine_end_beep"
                | "machine_end_silence"
                | "machine_end_other"
                | "unknown"
        )
    );
    if progress || detection {
        observe(db, call, SAFETY_CALL_ACTION).await?;
    }
    Ok(())
}

/// Commit the observation before trying the audit. A racing provider response cannot
/// undo confirmation, and a repeated callback cannot reset an already audited placement.
pub(super) async fn observe(
    db: &mut PgConnection,
    call: &SafetyCall,
    action: &'static str,
) -> Result<(), CallsError> {
    sqlx::query!(
        "UPDATE calls.safety_dial SET outcome = $3, audited = false
         WHERE alert_id = $1 AND message_id = $2 AND
           (outcome IS NULL OR (outcome = $4 AND $3 = $5))",
        call.alert,
        call.message,
        action,
        SAFETY_UNKNOWN_ACTION,
        SAFETY_CALL_ACTION
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(CallsError::Database))?;
    flush(db, call.alert).await
}

/// Changing the marker and writing the audit share one transaction. The original
/// dial time remains on the claim even if this audit is written hours later.
async fn flush(db: &mut PgConnection, alert: Uuid) -> Result<(), CallsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let row = sqlx::query!(
        "UPDATE calls.safety_dial SET audited = true
         WHERE alert_id = $1 AND outcome IS NOT NULL AND NOT audited
         RETURNING message_id, script_version, outcome",
        alert
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(CallsError::Database))?;
    if let Some(row) = row {
        let action = [
            SAFETY_CALL_ACTION,
            SAFETY_FAILED_ACTION,
            SAFETY_UNKNOWN_ACTION,
            SAFETY_UNSENT_ACTION,
        ]
        .into_iter()
        .find(|&name| Some(name) == row.outcome.as_deref())
        .ok_or(CallsError::Database)?;
        // Keep previous versions here when the script changes.
        let version = match row.script_version.as_str() {
            "safety_script_v1" => "safety_script_v1",
            _ => return Err(CallsError::Database),
        };
        log(&mut tx, action, row.message_id, Change::Field(version)).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))
}

/// Runs every hour: writes the audit row of a dial that was recorded without one, even after the
/// calling window closed. Raises missing evidence once, for a person to review (CALL-022).
///
/// # Errors
/// Database or audit failure. Other selected rows are still processed.
pub async fn recover_safety_dials(db: &mut PgConnection, now: Timestamp) -> Result<(), CallsError> {
    let cutoff = now
        .checked_sub(SignedDuration::from_mins(30))
        .map_err(|_| CallsError::Database)?;
    let alerts = sqlx::query_scalar!(
        "SELECT alert_id FROM calls.safety_dial
         WHERE (outcome IS NOT NULL AND NOT audited)
            OR (NOT flagged AND (outcome IS NULL OR outcome = $1) AND dialed_at <= $2)
         ORDER BY dialed_at, alert_id LIMIT 64",
        SAFETY_UNKNOWN_ACTION,
        cutoff.to_sqlx() as _
    )
    .fetch_all(&mut *db)
    .await
    .map_err(database_failure(CallsError::Database))?;
    let mut result = Ok(());
    for alert in alerts {
        result = result.and(flush(db, alert).await);
        result = result.and(flag(db, alert, cutoff).await);
    }
    result
}

/// A missing response warrants investigation, never another automated dial.
async fn flag(db: &mut PgConnection, alert: Uuid, cutoff: Timestamp) -> Result<(), CallsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let update = sqlx::query!(
        "UPDATE calls.safety_dial SET flagged = true
         WHERE alert_id = $1 AND NOT flagged AND dialed_at <= $2
           AND (outcome IS NULL OR outcome = $3)",
        alert,
        cutoff.to_sqlx() as _,
        SAFETY_UNKNOWN_ACTION
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(CallsError::Database))?;
    if update.rows_affected() > 0 {
        raise_alert_once(
            &mut tx,
            "calls.safety_call_unverified",
            Severity::High,
            ("ops.alert", alert),
        )
        .await
        .map_err(|_| CallsError::Ops)?;
    }
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))
}
