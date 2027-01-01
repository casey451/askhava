//! Checks once a day how full the database disk is.
//!
//! Below 70% nothing happens. From 70% there is a low alert in the portal and the digest, and from
//! 85% a High alert in the daytime push. Neither starts safe mode. Each level keeps one open alert,
//! and the next run closes it when the level no longer holds. The disk's size is the setting
//! `LAFTLY_DB_VOLUME_BYTES`; `server` owns the schedule.
//! Requirements: OPS-032, OPS-052.

use laftly_core::api::database_failure;
use sqlx::{Connection, PgConnection};

use crate::alerts::VOLUME_HIGH_ALERT;
use crate::api::{ALERT_ACKNOWLEDGED_ACTION, audit};
use crate::models::{Actor, AuditEntry, Change, OpsError, Severity};
use crate::service::raise_kind_once;

/// OPS-052: the Low alert kind, a database at 70% or more of its volume (stored `normal`).
pub const VOLUME_LOW_ALERT: &str = "ops.volume_low";

/// OPS-052: how full the database volume is, as the check sorts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeLevel {
    /// Below 70%: nothing is raised.
    Fine,
    /// 70% or more, below 85%: a Low alert.
    Low,
    /// 85% or more: a High alert.
    High,
}

/// OPS-052, TD-OPS-09: sorts `size` bytes on a `volume` of bytes: 69% is [`VolumeLevel::Fine`],
/// 70% [`VolumeLevel::Low`], 85% [`VolumeLevel::High`]. Exact integer arithmetic (no rounding up);
/// a volume of 0 is full.
#[must_use]
pub fn volume_level(size: u64, volume: u64) -> VolumeLevel {
    let (size, volume) = (u128::from(size) * 100, u128::from(volume));
    if size >= volume * 85 {
        VolumeLevel::High
    } else if size >= volume * 70 {
        VolumeLevel::Low
    } else {
        VolumeLevel::Fine
    }
}

/// OPS-052: compares this database's size with `volume` bytes and raises the level's
/// alert once while it lasts (Low as `normal` [`VOLUME_LOW_ALERT`], High as `high`
/// `ops.volume_high`), resolving the ones that no longer hold: below 70% both, below 85% the High
/// one; at 85% or more an open Low one stays beside the High one. Returns the level.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn check_volume(db: &mut PgConnection, volume: u64) -> Result<VolumeLevel, OpsError> {
    let size = sqlx::query_scalar!(r#"SELECT pg_database_size(current_database()) AS "size!""#)
        .fetch_one(&mut *db)
        .await
        .map_err(database_failure(OpsError::Database))?;
    let level = volume_level(u64::try_from(size).unwrap_or(0), volume);
    match level {
        VolumeLevel::Fine => {
            resolve_kind(db, VOLUME_HIGH_ALERT).await?;
            resolve_kind(db, VOLUME_LOW_ALERT).await?;
        }
        VolumeLevel::Low => {
            resolve_kind(db, VOLUME_HIGH_ALERT).await?;
            raise_kind_once(db, VOLUME_LOW_ALERT, Severity::Normal).await?;
        }
        VolumeLevel::High => {
            raise_kind_once(db, VOLUME_HIGH_ALERT, Severity::High).await?;
        }
    }
    Ok(level)
}

/// OPS-052: resolves every open unscoped alert of `kind` as the system, in one
/// transaction under the kind's `raise_kind_once` lock: its `resolved_at`, a `system`
/// `ops.alert_ack` row and one [`ALERT_ACKNOWLEDGED_ACTION`] audit row each. Returns how many.
async fn resolve_kind(db: &mut PgConnection, kind: &'static str) -> Result<usize, OpsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let key = format!("ops.alert_kind:{kind}");
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    let done = sqlx::query_scalar!(
        "WITH done AS (UPDATE ops.alert SET resolved_at = now() WHERE kind = $1 \
           AND subject_kind IS NULL AND resolved_at IS NULL RETURNING id) \
         INSERT INTO ops.alert_ack (alert_id, acknowledged_by, at) \
         SELECT id, 'system', now() FROM done RETURNING alert_id",
        kind,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    for id in &done {
        let entry = AuditEntry {
            actor: Actor::System,
            action: ALERT_ACKNOWLEDGED_ACTION,
            subject_kind: "ops.alert",
            subject_id: *id,
            change: Change::Action,
        };
        audit(&mut tx, &entry).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(done.len())
}
