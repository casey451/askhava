//! The subjects of one audit action's rows in a window (OPS-039, D-3844, D-3882): a read-only
//! reader for modules that may not query `ops.audit_log` themselves. Each row gives its subject
//! kind, subject ID, field code name, if any, and time only (record IDs and code names, PRIV-028;
//! D-4037), oldest first.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OpsError;

/// One audit row's subject, field code name and time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSubject {
    /// The kind of record, a code name such as `jobs.job`.
    pub subject_kind: String,
    /// The record's ID.
    pub subject_id: Uuid,
    /// The row's field code name, if any, such as `day3_no` (never a value, PRIV-028; D-4037).
    pub field: Option<String>,
    /// When the row was written (its transaction's start).
    pub at: Timestamp,
}

/// OPS-039, D-3844, D-3882: the subject of every `action` row written at or after `from` and
/// before `to`, oldest first (ties by row ID).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn audit_subjects(
    db: &mut PgConnection,
    action: &str,
    from: Timestamp,
    to: Timestamp,
) -> Result<Vec<AuditSubject>, OpsError> {
    let rows = sqlx::query!(
        "SELECT subject_kind, subject_id, field, at FROM ops.audit_log \
         WHERE action = $1 AND at >= $2 AND at < $3 ORDER BY at, id",
        action,
        from.to_sqlx(),
        to.to_sqlx()
    )
    .fetch_all(db)
    .await
    .map_err(|_| OpsError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| AuditSubject {
            subject_kind: r.subject_kind,
            subject_id: r.subject_id,
            field: r.field,
            at: r.at.to_jiff(),
        })
        .collect())
}

/// OPS-039, D-3844: how many `action` rows about the `kind` records `ids` were written at or after
/// `from` and before `to`, counted by the database, so no row is read (L-3037).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn audit_count(
    db: &mut PgConnection,
    action: &str,
    (kind, ids): (&str, &[Uuid]),
    (from, to): (Timestamp, Timestamp),
) -> Result<i64, OpsError> {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM ops.audit_log WHERE subject_kind = $1 AND action = $2 \
         AND subject_id = ANY($3) AND at >= $4 AND at < $5",
        kind,
        action,
        ids,
        from.to_sqlx(),
        to.to_sqlx()
    )
    .fetch_one(db)
    .await
    .map_err(|_| OpsError::Database)
}

/// JOB-006: the subset of these record IDs with an audit mark for this action
/// and subject kind. Multiple matching marks still return the ID only once.
///
/// # Errors
/// [`OpsError::Database`] if the read fails.
pub async fn audited_ids(
    db: &mut PgConnection,
    action: &str,
    (kind, ids): (&str, &[Uuid]),
) -> Result<Vec<Uuid>, OpsError> {
    sqlx::query_scalar!(
        "SELECT DISTINCT subject_id FROM ops.audit_log
         WHERE subject_kind = $1 AND action = $2 AND subject_id = ANY($3)",
        kind,
        action,
        ids
    )
    .fetch_all(db)
    .await
    .map_err(|_| OpsError::Database)
}

impl crate::models::AuditRow {
    /// PRIV-031: IDs of audit rows for this action by a homeowner on their own record.
    ///
    /// # Errors
    /// [`OpsError::Database`] if the read fails.
    pub async fn homeowner_action_ids(
        db: &mut PgConnection,
        action: &str,
        (kind, contact): (&str, Uuid),
    ) -> Result<Vec<i64>, OpsError> {
        sqlx::query_scalar!(
            "SELECT id FROM ops.audit_log
             WHERE subject_kind = $1 AND subject_id = $2 AND action = $3
               AND actor_kind = 'homeowner' AND actor_id = $2",
            kind,
            contact,
            action
        )
        .fetch_all(db)
        .await
        .map_err(|_| OpsError::Database)
    }
}
