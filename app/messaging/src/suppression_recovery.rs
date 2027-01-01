//! Blocks a number at once when listing its opt-out failed, then lists it properly.
//!
//! The queue holds a request ID only. Under the number's lock, recovery swaps the block for the
//! normal listing, unless START removed it first.
//! Requirements: CON-014, CON-035.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue};
use laftly_privacy::api::Vault;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{self, OptOutEvent, OutboxError};
use crate::optout::{RevokeChannel, digests, lock_number, suppress_indexed};

/// ID-only task for a held help-form or carrier opt-out.
pub const SUPPRESSION_RECOVERY_KIND: &str = "messaging.suppression_recovery";

/// CON-014, CON-035: save a hold and its recovery task together. A START received
/// since the request leaves only evidence to log. A successful but unacknowledged
/// commit needs no replay.
///
/// # Errors
///
/// Invalid number, unsupported source or storage failure. No phone is logged.
pub async fn defer_suppression(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    (channel, how): (RevokeChannel, &str),
    now: Timestamp,
) -> Result<(), OutboxError> {
    let keys = digests(vault, phone)?;
    let versions = keys
        .iter()
        .map(|(v, _)| i16::try_from(*v))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| OutboxError::Database)?;
    let hashes: Vec<Vec<u8>> = keys.iter().map(|(_, hash)| hash.to_vec()).collect();
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OutboxError::Database))?;
    lock_number(&mut tx, &keys).await?;
    let id = sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
        .fetch_one(&mut *tx)
        .await
        .map_err(database_failure(OutboxError::Database))?;
    let held = sqlx::query!(
        "WITH keys AS (SELECT * FROM UNNEST($1::smallint[], $2::bytea[]) WITH ORDINALITY AS k(v,h,n)) \
          INSERT INTO messaging.suppression_recovery \
             (request_id, ordinal, index_version, digest, channel, detected, since, lifted) \
          SELECT $3, n::integer, v, h, $4, $5, $6, EXISTS ( \
            SELECT 1 FROM messaging.optout_event e JOIN keys k ON (e.index_version,e.digest)=(k.v,k.h) \
            LEFT JOIN messaging.inbox i ON i.id=e.inbox_id \
            WHERE e.action='start' AND COALESCE(i.received_at,e.effective_at) >= $6) \
          FROM keys WHERE NOT EXISTS ( \
            SELECT 1 FROM messaging.optout_event e JOIN keys k ON (e.index_version,e.digest)=(k.v,k.h) \
            WHERE e.action='opt_out' AND e.channel=$4 AND e.detected=$5 AND e.effective_at=$6)",
        &versions, &hashes, id, channel.as_str(), how, now.to_sqlx() as _
    ).execute(&mut *tx).await.map_err(database_failure(OutboxError::Database))?;
    if held.rows_affected() != 0 {
        let payload = serde_json::json!({"request": id});
        let mut task = NewTask::new(SUPPRESSION_RECOVERY_KIND, payload, now);
        task.dedupe_key = Some(format!("{SUPPRESSION_RECOVERY_KIND}:{id}"));
        enqueue(&mut tx, &task)
            .await
            .map_err(|_| OutboxError::Database)?;
    }
    tx.commit()
        .await
        .map_err(database_failure(OutboxError::Database))
}

/// CON-015: read before locking to learn the digests. Delete only after taking
/// the lock so an intervening START or another worker wins without a replay.
/// Failed event writes roll back the delete and leave the number held.
///
/// # Errors
///
/// A malformed task or storage failure, retried by the core worker.
pub async fn run_suppression_recovery(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("opt-out recovery failed");
    let id = task.payload["request"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(FAILED)?;
    let mut tx = pool.begin().await.map_err(|_| FAILED)?;
    let rows = sqlx::query!(
        "SELECT index_version, digest, channel, detected, since, lifted \
          FROM messaging.suppression_recovery WHERE request_id = $1 ORDER BY ordinal",
        id
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| FAILED)?;
    let Some(first) = rows.first() else {
        return Ok(());
    };
    let mut keys = Vec::new();
    for row in &rows {
        let version = u16::try_from(row.index_version).map_err(|_| FAILED)?;
        let digest = row.digest.as_slice().try_into().map_err(|_| FAILED)?;
        keys.push((version, digest));
    }
    lock_number(&mut tx, &keys).await.map_err(|_| FAILED)?;
    let removed = sqlx::query!(
        "DELETE FROM messaging.suppression_recovery WHERE request_id = $1",
        id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| FAILED)?;
    if removed.rows_affected() != 0 {
        finish(
            &mut tx,
            &keys,
            &first.channel,
            &first.detected,
            first.since.to_jiff(),
            first.lifted,
        )
        .await
        .map_err(|_| FAILED)?;
    }
    tx.commit().await.map_err(|_| FAILED)
}

/// CON-022: a START received after the opt-out and before the durable handoff
/// leaves an audit event for the opt-out without renewing the listing.
async fn finish(
    tx: &mut PgConnection,
    keys: &[(u16, [u8; 32])],
    channel: &str,
    detected: &str,
    at: Timestamp,
    lifted: bool,
) -> Result<(), OutboxError> {
    let channel = match channel {
        "help_form" => RevokeChannel::HelpForm,
        "carrier" => RevokeChannel::Carrier,
        _ => return Err(OutboxError::Database),
    };
    if lifted {
        let event = OptOutEvent {
            action: "opt_out",
            channel: channel.as_str(),
            detected,
            inbox: None,
            digest: *keys.first().ok_or(OutboxError::Database)?,
            at,
        };
        models::insert_optout_event(tx, &event).await?;
    } else {
        suppress_indexed(tx, keys, (channel, detected), at).await?;
    }
    Ok(())
}
