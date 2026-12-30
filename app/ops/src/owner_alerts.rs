//! Lists the alerts that went to the owner's phone, and records "I've seen it".
//!
//! [`acknowledge_pushed_alert`] closes an alert and stops its clock toward safe mode. It refuses
//! the text-delivery alert, which only better delivery closes. [`waiting_alerts`] lists the open
//! ones that were never pushed. IDs, code names and times only, never a contact detail.
//! Requirements: INT-023, OPS-032, OPS-001, OPS-025, OPS-029, OPS-035, OPS-052, PRIV-006.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::alerts::DELIVERY_ALERT;
use crate::models::{Actor, AuditEntry, Change, OpsError};

/// The audit action of an alert the owner acknowledged in the owner portal (OPS-001).
pub const OWNER_ACK_ACTION: &str = "ops.alert_owner_acknowledged";

/// One alert as the owner sees it: kind, severity and subject by code name and ID (PRIV-006).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertSubject {
    /// The alert kind, a code name.
    pub kind: String,
    /// `critical`, `high` or `normal`.
    pub severity: String,
    /// The kind of record it is about, a code name, if any.
    pub subject_kind: Option<String>,
    /// That record's ID, if any.
    pub subject_id: Option<Uuid>,
}

/// One pushed alert with its times (OPS-035).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushedAlert {
    /// The alert's ID.
    pub id: Uuid,
    /// Its kind, severity and subject.
    pub subject: AlertSubject,
    /// When it was raised.
    pub raised_at: Timestamp,
    /// When it was pushed to the owner's phone.
    pub pushed_at: Timestamp,
    /// When it was acknowledged or resolved, if it was: its `ops.alert_ack` time, else its
    /// `resolved_at` (a safety call answered through `acknowledge_alert` writes no ack row).
    pub acknowledged_at: Option<Timestamp>,
}

/// OPS-035: every alert with an `ops.alert_push` row, newest push first;
/// one resolved without an ack row counts as acknowledged at its `resolved_at`.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn pushed_alerts(db: &mut PgConnection) -> Result<Vec<PushedAlert>, OpsError> {
    let rows = sqlx::query!(
        r#"SELECT a.id, a.kind, a.severity, a.subject_kind, a.subject_id, a.raised_at,
             p.pushed_at, coalesce(k.at, a.resolved_at) AS "acknowledged_at?"
           FROM ops.alert a JOIN ops.alert_push p ON p.alert_id = a.id
           LEFT JOIN ops.alert_ack k ON k.alert_id = a.id
           ORDER BY p.pushed_at DESC, a.id"#
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| PushedAlert {
            id: r.id,
            subject: AlertSubject {
                kind: r.kind,
                severity: r.severity,
                subject_kind: r.subject_kind,
                subject_id: r.subject_id,
            },
            raised_at: r.raised_at.to_jiff(),
            pushed_at: r.pushed_at.to_jiff(),
            acknowledged_at: r.acknowledged_at.map(|t| t.to_jiff()),
        })
        .collect())
}

/// The most open unpushed alerts [`waiting_alerts`] returns.
pub const WAITING_ALERTS_MAX: i64 = 50;

/// One open alert that never pushed to the owner's phone (OPS-029): it waits in the owner portal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingAlert {
    /// The alert's ID.
    pub id: Uuid,
    /// Its kind, severity and subject.
    pub subject: AlertSubject,
    /// When it was raised.
    pub raised_at: Timestamp,
}

/// OPS-029, OPS-052: the open alerts with no `ops.alert_push` row, newest first, at most
/// [`WAITING_ALERTS_MAX`]; IDs, code names and times only (PRIV-006).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn waiting_alerts(db: &mut PgConnection) -> Result<Vec<WaitingAlert>, OpsError> {
    let rows = sqlx::query!(
        "SELECT a.id, a.kind, a.severity, a.subject_kind, a.subject_id, a.raised_at \
         FROM ops.alert a WHERE a.resolved_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM ops.alert_push p WHERE p.alert_id = a.id) \
         ORDER BY a.raised_at DESC, a.id LIMIT $1",
        WAITING_ALERTS_MAX,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| WaitingAlert {
            id: r.id,
            subject: AlertSubject {
                kind: r.kind,
                severity: r.severity,
                subject_kind: r.subject_kind,
                subject_id: r.subject_id,
            },
            raised_at: r.raised_at.to_jiff(),
        })
        .collect())
}

/// The kind, severity and subject of alert `alert`, or `None` for an unknown ID.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn alert_subject(
    db: &mut PgConnection,
    alert: Uuid,
) -> Result<Option<AlertSubject>, OpsError> {
    sqlx::query_as!(
        AlertSubject,
        "SELECT kind, severity, subject_kind, subject_id FROM ops.alert WHERE id = $1",
        alert,
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OpsError::Database))
}

/// JOB-016: when alert `alert` was raised, or `None` for an unknown ID, so a count of the
/// report it names is bound to the business picked at that time. Reads only.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn alert_raised_at(
    db: &mut PgConnection,
    alert: Uuid,
) -> Result<Option<Timestamp>, OpsError> {
    let raised = sqlx::query_scalar!("SELECT raised_at FROM ops.alert WHERE id = $1", alert)
        .fetch_optional(db)
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(raised.map(|at| at.to_jiff()))
}

/// Records that the `owner` has seen the open pushed alert `alert` at `at`, and closes it: its
/// `resolved_at`, one `ops.alert_ack` row and one [`OWNER_ACK_ACTION`] audit row commit together
/// (OPS-001, OPS-023). Returns false, writing nothing, for an unknown, unpushed, resolved or
/// text-delivery alert, so a second press is safe.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn acknowledge_pushed_alert(
    db: &mut PgConnection,
    alert: Uuid,
    owner: Uuid,
    at: Timestamp,
) -> Result<bool, OpsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let done = sqlx::query_scalar!(
        "WITH done AS (UPDATE ops.alert a SET resolved_at = $2 WHERE a.id = $1 \
           AND a.resolved_at IS NULL AND a.kind <> $3 \
           AND EXISTS (SELECT 1 FROM ops.alert_push p WHERE p.alert_id = a.id) RETURNING a.id) \
         INSERT INTO ops.alert_ack (alert_id, acknowledged_by, at) \
         SELECT id, 'casey', $2 FROM done RETURNING alert_id",
        alert,
        at.to_sqlx() as _,
        DELIVERY_ALERT,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if done.is_none() {
        return Ok(false);
    }
    let entry = AuditEntry {
        actor: Actor::Owner(owner),
        action: OWNER_ACK_ACTION,
        subject_kind: "ops.alert",
        subject_id: alert,
        change: Change::Action,
    };
    crate::api::audit(&mut tx, &entry).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(true)
}

/// INT-023, OPS-032: put an existing open call-back in the daytime summary without
/// opening a second alert or reopening a completed one. Keep the original alert ID.
///
/// # Errors
/// [`OpsError::Database`] if either the change or its audit fails.
pub async fn promote_call_back(db: &mut PgConnection, request: Uuid) -> Result<bool, OpsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let id = sqlx::query_scalar!(
        "UPDATE ops.alert SET kind = 'intake.call_back_urgent'
         WHERE kind = 'intake.call_back' AND subject_kind = 'intake.conversation'
         AND subject_id = $1 AND resolved_at IS NULL RETURNING id",
        request
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if let Some(id) = id {
        crate::api::audit(
            &mut tx,
            &AuditEntry {
                actor: Actor::System,
                action: "ops.call_back_urgent",
                subject_kind: "ops.alert",
                subject_id: id,
                change: Change::Action,
            },
        )
        .await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(id.is_some())
}
