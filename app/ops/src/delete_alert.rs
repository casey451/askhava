//! Records failed deletion alerts once, including recovery after a failed alert write.
//!
//! The calling crate owns the provider operation and its retry policy. This module takes
//! only task IDs and fixed codes. Recovery never reads a contact or calls a provider.
//! Requirements: PRIV-009, PRIV-027, OPS-001, OPS-004.

use laftly_core::api::{HandlerError, claim_task_alert, pending_task_alerts};
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{NewAlert, Severity};
use crate::service::raise_alert;

/// A delete task and the subjectless High alert for its last failed attempt.
pub struct DeleteAlert {
    /// The task kind used for both the claim and the recovery scan.
    pub task_kind: &'static str,
    /// The code shown in the owner's alerts.
    pub alert_kind: &'static str,
    /// The same retry limit used to enqueue the task.
    pub attempts: i32,
    /// The calling module's fixed failure message for the alert store.
    pub failure: HandlerError,
}

impl DeleteAlert {
    /// Return the original outcome after recording any terminal failure.
    ///
    /// # Errors
    /// Returns the task's error, or the alert store error if recording failed.
    pub async fn finish(
        &self,
        pool: &PgPool,
        (id, attempt): (i64, i32),
        outcome: Result<(), HandlerError>,
    ) -> Result<(), HandlerError> {
        if outcome.is_err() && attempt >= self.attempts {
            let mut db = pool.acquire().await.map_err(|_| self.failure)?;
            self.store(&mut db, id).await?;
        }
        outcome
    }

    /// Retry only the missing alerts for a bounded batch of dead tasks.
    ///
    /// # Errors
    /// Returns the fixed failure message on a queue or alert database error.
    pub async fn recover(&self, db: &mut PgConnection) -> Result<(), HandlerError> {
        let pending = pending_task_alerts(db, self.task_kind)
            .await
            .map_err(|_| self.failure)?;
        for (id, _) in pending {
            self.store(db, id).await?;
        }
        Ok(())
    }

    /// If the alert fails, roll back the marker so a later sweep can recover it.
    async fn store(&self, db: &mut PgConnection, id: i64) -> Result<(), HandlerError> {
        let mut tx = db.begin().await.map_err(|_| self.failure)?;
        if !claim_task_alert(&mut tx, id, self.task_kind)
            .await
            .map_err(|_| self.failure)?
        {
            return Ok(());
        }
        let alert = NewAlert {
            kind: self.alert_kind,
            severity: Severity::High,
            subject: None,
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| self.failure)?;
        tx.commit().await.map_err(|_| self.failure)
    }
}
