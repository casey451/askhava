//! Counts tries at an outside effect in the audit log, so a retried task stops at a limit.
//!
//! `audit_once` claims an effect once for ever. [`audit_attempt`] is for an effect that may be
//! tried again when the last try is known to have had none: each try writes a row before it acts,
//! and a row with the `undone` action afterwards takes it back. A try whose outcome nobody learned,
//! a crash included, is never taken back and so stays counted.
//! Requirements: JOB-006, OPS-028, OPS-035.

use laftly_core::api::database_failure;
use sqlx::{Connection, PgConnection};

use crate::api::audit;
use crate::models::{AuditEntry, OpsError};

/// Writes `entry` unless the rows with its action about its subject, less those with the action
/// `undone`, already number `most`; returns whether it was written now. One transaction under
/// `audit_once`'s advisory lock on the action and subject, so runs at once never pass the limit.
///
/// # Errors
///
/// [`OpsError::NotACodeName`] before anything is written, or [`OpsError::Database`].
pub async fn audit_attempt(
    db: &mut PgConnection,
    entry: &AuditEntry,
    undone: &str,
    most: i64,
) -> Result<bool, OpsError> {
    entry.check()?;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let key = format!(
        "{}:{}:{}",
        entry.action, entry.subject_kind, entry.subject_id
    );
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    let open = sqlx::query_scalar!(
        r#"SELECT count(*) FILTER (WHERE action = $3) - count(*) FILTER (WHERE action = $4) AS "open!" FROM ops.audit_log WHERE subject_kind = $1 AND subject_id = $2 AND action IN ($3, $4)"#,
        entry.subject_kind,
        entry.subject_id,
        entry.action,
        undone,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if open >= most {
        return Ok(false);
    }
    audit(&mut tx, entry).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(true)
}
