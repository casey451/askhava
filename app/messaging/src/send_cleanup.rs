//! Records that a text certainly did not go out, after a failure on our side.
//!
//! The carrier is never called here. A text whose outcome is unknown takes the other path, in
//! `outbox_sender`. If the database can't be reached, an error with IDs only is logged.
//! Requirements: CON-014, TXT-011, TXT-014.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::HandlerError;
use laftly_core::api::database_failure as dberr;
use laftly_ops::api::{Severity, raise_kind_once};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, Due, OutboxError};
use crate::outbox_sender::{self, FAILED, OutboxSender};
use crate::retries::{self, Step};

/// The outbox ID and its monotonically increasing claim count.
pub(crate) type Key = (Uuid, i32);

/// Only known dispositions. No provider body or destination is recorded.
#[derive(Clone, Copy)]
pub(crate) enum Cleanup {
    Release,
    Carrier,
    Rate,
    Expire,
    Block,
    Hold(Timestamp),
}

impl Cleanup {
    fn record(self) -> (&'static str, Option<Timestamp>) {
        match self {
            Self::Release => ("release", None),
            Self::Carrier => ("carrier", None),
            Self::Rate => ("rate", None),
            Self::Expire => ("expire", None),
            Self::Block => ("block", None),
            Self::Hold(until) => ("hold", Some(until)),
        }
    }
}

/// Lock before checking markers, so a concurrently committed recovery is
/// visible even to a worker whose stale batch was read before the marker.
pub(crate) async fn known(db: &mut PgConnection, id: Uuid) -> Result<bool, OutboxError> {
    let Some(attempt) = locked(db, id).await? else {
        return Ok(true);
    };
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM messaging.send_cleanup WHERE outbox_id=$1 AND attempt=$2) AS "known!""#,
        id, attempt
    )
    .fetch_one(db)
    .await
    .map_err(dberr(OutboxError::Database))
}

async fn locked(db: &mut PgConnection, id: Uuid) -> Result<Option<i32>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT attempts FROM messaging.outbox WHERE id=$1 AND status='sending' FOR UPDATE",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(dberr(OutboxError::Database))
}

/// Retry once without ever releasing another attempt. A durable marker
/// retains the original reason if the status update keeps failing.
pub(crate) async fn finish(
    db: &mut PgConnection,
    key: Key,
    how: Cleanup,
) -> Result<(), OutboxError> {
    for _ in 0..2 {
        match finish_once(db, key, how).await {
            Ok(()) => return Ok(()),
            Err(OutboxError::NotFound) => return Err(OutboxError::NotFound),
            Err(_) => {}
        }
    }
    defer(db, key, how).await;
    Err(OutboxError::Database)
}

async fn finish_once(
    db: &mut PgConnection,
    (id, attempt): Key,
    how: Cleanup,
) -> Result<(), OutboxError> {
    let mut tx = db.begin().await.map_err(dberr(OutboxError::Database))?;
    if locked(&mut tx, id).await? != Some(attempt) {
        return Err(OutboxError::NotFound);
    }
    if matches!(how, Cleanup::Block) {
        models::block(&mut tx, id).await?;
    } else {
        models::release(&mut tx, id).await?;
        if let Cleanup::Hold(until) = how {
            models::hold(&mut tx, id, until).await?;
        }
    }
    tx.commit().await.map_err(dberr(OutboxError::Database))
}

/// A failed suppression write is still a known carrier block. Its separate
/// CON-014 alert and suppression recovery are owned by optout.
pub(crate) async fn defer(db: &mut PgConnection, (id, attempt): Key, how: Cleanup) {
    let (kind, until) = how.record();
    let saved =
        sqlx::query!(
        "INSERT INTO messaging.send_cleanup (outbox_id, attempt, disposition, held_until, retry_at)
         SELECT id, attempts, $3, $4, sending_since FROM messaging.outbox
         WHERE id=$1 AND attempts=$2 AND status='sending' FOR UPDATE
         ON CONFLICT (outbox_id) DO NOTHING",
        id, attempt, kind, until.map(|t| t.to_sqlx()) as _
    )
        .execute(&mut *db)
        .await;
    let alert = raise_kind_once(db, "messaging.send_cleanup_failed", Severity::High).await;
    tracing::error!(outbox_id=%id, attempt,kind,marker_written=saved.is_ok_and(|r|r.rows_affected()==1),alert_failed=alert.is_err(),"text settlement deferred");
}

/// One bounded batch. A repeatedly failing row yields to the rest of the queue.
pub(crate) async fn drain<C, G, P>(
    db: &mut PgConnection,
    sender: &OutboxSender<C, G, P>,
    now: Timestamp,
    limit: i64,
) -> Result<(), HandlerError> {
    let rows = sqlx::query!(
        "SELECT outbox_id, attempt FROM messaging.send_cleanup WHERE retry_at <= $1 ORDER BY retry_at, outbox_id LIMIT $2",
        now.to_sqlx() as _, limit
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| FAILED)?;
    for row in rows {
        if recover(db, sender, (row.outbox_id, row.attempt))
            .await
            .is_err()
        {
            let until = now + SignedDuration::from_mins(5);
            let delay = sqlx::query!(
                "UPDATE messaging.send_cleanup SET retry_at=$3 WHERE outbox_id=$1 AND attempt=$2",
                row.outbox_id,
                row.attempt,
                until.to_sqlx() as _
            )
            .execute(&mut *db)
            .await;
            tracing::warn!(outbox_id=%row.outbox_id,delay_failed=delay.is_err(),"text settlement still pending");
        }
    }
    Ok(())
}

/// Consume a marker in the same transaction as the state change. Retry timing
/// starts at the original attempt, not the later repair. The final homeowner
/// fallback needs a vault read outside a transaction, so it keeps the protected
/// sending row and marker until give_up makes that claim terminal.
async fn recover<C, G, P>(
    db: &mut PgConnection,
    sender: &OutboxSender<C, G, P>,
    (id, attempt): Key,
) -> Result<(), OutboxError> {
    let mut tx = db.begin().await.map_err(dberr(OutboxError::Database))?;
    let current = locked(&mut tx, id).await?;
    let pending = sqlx::query!(
        "DELETE FROM messaging.send_cleanup WHERE outbox_id=$1 AND attempt=$2 RETURNING disposition,held_until",
        id, attempt
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(OutboxError::Database))?;
    let Some(pending) = pending.filter(|_| current == Some(attempt)) else {
        return tx.commit().await.map_err(dberr(OutboxError::Database));
    };
    let r = sqlx::query!(
        r#"SELECT recipient_kind='business' AS "business!", recipient_id, template_id,created_at,language,sending_since AS "since!" FROM messaging.outbox WHERE id=$1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(dberr(OutboxError::Database))?;
    let at = r.since.to_jiff();
    let row = Due {
        id,
        business: r.business,
        template_id: r.template_id,
        recipient: r.recipient_id,
        queued_at: r.created_at.to_jiff(),
        exempt: false,
        language: r.language,
    };
    let how = (
        pending.disposition.as_str(),
        pending.held_until.map(|t| t.to_jiff()),
    );
    if apply(&mut tx, &row, how, at, sender.postal.is_some()).await? {
        return tx.commit().await.map_err(dberr(OutboxError::Database));
    }
    tx.rollback().await.map_err(dberr(OutboxError::Database))?;
    outbox_sender::refused(db, sender, &row, at).await
}

/// True when the transition is ready to commit. False requests the existing
/// out-of-transaction give-up path, which performs its own guarded transition.
async fn apply(
    db: &mut PgConnection,
    row: &Due,
    (how, held_until): (&str, Option<Timestamp>),
    at: Timestamp,
    can_email: bool,
) -> Result<bool, OutboxError> {
    let id = row.id;
    if how == "block" {
        models::block(db, id).await?;
        return Ok(true);
    }
    models::release(db, id).await?;
    match how {
        "expire" => outbox_sender::expire(db, id).await?,
        "rate" => outbox_sender::rate_limited(db, row, at).await?,
        "hold" => models::hold(db, id, held_until.ok_or(OutboxError::Database)?).await?,
        "carrier" => match retries::record_failure(db, id, at).await? {
            Step::RetryAt(until) => models::hold(db, id, until).await?,
            Step::GiveUp if row.business => outbox_sender::expire(db, id).await?,
            Step::GiveUp if !can_email => {
                models::hold(db, id, at + outbox_sender::RETRY_LAST).await?
            }
            Step::GiveUp => return Ok(false),
        },
        "release" => {}
        _ => return Err(OutboxError::Database),
    }
    Ok(true)
}
