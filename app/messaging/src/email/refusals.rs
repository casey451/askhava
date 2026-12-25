//! The High alert of an email the provider refused, raised once even when its first try is lost.
//! Requirements: SEC-018, OPS-038, PRIV-016 (D-4327, D-7494, Hermes L-2117).
//!
//! A refused row is dropped, and that is committed, before its alert is tried, so a failed alert
//! never puts the email back in the queue (D-7494). The drop records `refusal = 'alert_due'`
//! (`models::drop_email`, migration 0272); [`raise_refusal`] raises the alert and marks the row
//! `alerted` in one transaction, and the email drain calls [`raise_missed`] each run for the rows
//! whose alert failed or whose process died in between. Nothing here sends an email.

use laftly_ops::api::{NewAlert, Severity, raise_alert};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use super::delivery::{EMAIL_ROW, REFUSED_ALERT};
use crate::models::EmailError;

/// The most missed alerts one drain run raises; the next run, a minute later, takes the rest.
const MISSED_PER_RUN: i64 = 20;

/// D-4327: raises refused row `id`'s one [`REFUSED_ALERT`], unless it was raised already. The mark
/// and the alert commit together, so a failed alert stays due and two callers at once raise one.
pub(super) async fn raise_refusal(db: &mut PgConnection, id: Uuid) -> Result<(), EmailError> {
    let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
    let due = sqlx::query!(
        "UPDATE messaging.email_outbox SET refusal = 'alerted' \
         WHERE id = $1 AND refusal = 'alert_due'",
        id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| EmailError::Database)?;
    if due.rows_affected() == 0 {
        return Ok(());
    }
    let alert = NewAlert {
        kind: REFUSED_ALERT,
        severity: Severity::High,
        subject: Some((EMAIL_ROW, id)),
    };
    raise_alert(&mut tx, &alert)
        .await
        .map_err(|_| EmailError::Database)?;
    tx.commit().await.map_err(|_| EmailError::Database)
}

/// L-2117: raises the alert of each refused row that still has none, oldest first. A failure is
/// logged and left for the next run; it stops neither the rows after it nor the drain's own sends.
pub(crate) async fn raise_missed(db: &mut PgConnection) {
    if raise_due(db).await.is_err() {
        tracing::warn!("a refused email's alert is still due");
    }
}

async fn raise_due(db: &mut PgConnection) -> Result<(), EmailError> {
    let due = sqlx::query_scalar!(
        "SELECT id FROM messaging.email_outbox WHERE refusal = 'alert_due' \
         ORDER BY queued_at, id LIMIT $1",
        MISSED_PER_RUN
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| EmailError::Database)?;
    let mut all = Ok(());
    for id in due {
        all = raise_refusal(db, id).await.and(all);
    }
    all
}
