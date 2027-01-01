//! Reads the newest audit row of one kind.
//! The portal and the weekly digest use it for the last backup result, since they may not ask
//! `recovery`.
//! Requirements: OPS-008, OPS-013, PRIV-028.

use laftly_core::api::database_failure;
use sqlx::PgConnection;

use crate::audit_subjects::AuditSubject;
use crate::models::OpsError;

/// The audit action of a nightly encrypted export that was stored (OPS-013, PRIV-018); its
/// subject is the `recovery.backup_check` row. `recovery` writes it, the health page reads it.
pub const BACKUP_EXPORTED_ACTION: &str = "recovery.export_stored";

/// The audit action of a nightly export that failed (OPS-013); subject as above.
pub const BACKUP_EXPORT_FAILED_ACTION: &str = "recovery.export_failed";

/// OPS-013: the newest audit row with `action` (latest `at`, ties by row ID), or `None`
/// when there is none.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn latest_audit(
    db: &mut PgConnection,
    action: &str,
) -> Result<Option<AuditSubject>, OpsError> {
    let row = sqlx::query!(
        "SELECT subject_kind, subject_id, field, at FROM ops.audit_log \
         WHERE action = $1 ORDER BY at DESC, id DESC LIMIT 1",
        action,
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(row.map(|r| AuditSubject {
        subject_kind: r.subject_kind,
        subject_id: r.subject_id,
        field: r.field,
        at: r.at.to_jiff(),
    }))
}
