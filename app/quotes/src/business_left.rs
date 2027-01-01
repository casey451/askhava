//! Withdraws the open quotes of a business that is leaving.
//!
//! Each job is locked first, as for every quote change. The quote is marked withdrawn whatever the
//! job's status, so no one can pick it even if the job comes back for a second pick. Unlike the
//! business's own withdrawal, a waiting pick does not stop it: the caller ends those first. No row
//! is deleted.
//! Requirements: BIZ-051, PICK-051.

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_jobs::api::lock_for_quote_change;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::QuotesError;

/// BIZ-051, PICK-051: inside the caller's transaction, withdraws every unwithdrawn quote of
/// `business`, on any job, at `now`; returns how many it withdrew.
///
/// # Errors
///
/// [`QuotesError::Job`] or [`QuotesError::Database`] (roll back).
pub async fn withdraw_for_leaving(
    tx: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<u64, QuotesError> {
    LeavingQuotes::lock(tx, business, [])
        .await?
        .withdraw(tx, now)
        .await
}

/// BIZ-051, PICK-051: unwithdrawn quote jobs for one departing business.
/// Use only in the transaction that holds the business and waiting pick locks.
pub struct LeavingQuotes {
    business: Uuid,
    jobs: Vec<Uuid>,
}

impl LeavingQuotes {
    /// Lock all jobs affected by the departure in UUID order, including jobs
    /// with a waiting pick but no open quote. End picks only after this returns.
    ///
    /// # Errors
    ///
    /// [`QuotesError::Job`] or [`QuotesError::Database`] (roll back).
    pub async fn lock(
        tx: &mut PgConnection,
        business: Uuid,
        pick_jobs: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self, QuotesError> {
        let jobs = sqlx::query_scalar!(
            "SELECT job_id FROM quotes.quote WHERE business_id = $1 AND withdrawn_at IS NULL \
         ORDER BY job_id",
            business
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database_failure(QuotesError::Database))?;
        let affected: BTreeSet<_> = jobs.iter().copied().chain(pick_jobs).collect();
        for job in affected {
            lock_for_quote_change(tx, job)
                .await
                .map_err(|_| QuotesError::Job)?;
        }
        Ok(Self { business, jobs })
    }

    /// Withdraw the business's open quotes after handling its waiting picks.
    /// Pass the same transaction used for [`Self::lock`].
    ///
    /// # Errors
    ///
    /// [`QuotesError::Database`] if any withdrawal fails (roll back).
    pub async fn withdraw(self, tx: &mut PgConnection, now: Timestamp) -> Result<u64, QuotesError> {
        let Self { business, jobs } = self;
        let mut withdrawn = 0;
        for job in jobs {
            let done = sqlx::query!(
                "UPDATE quotes.quote SET withdrawn_at = $3 \
             WHERE job_id = $1 AND business_id = $2 AND withdrawn_at IS NULL",
                job,
                business,
                now.to_sqlx()
            )
            .execute(&mut *tx)
            .await
            .map_err(database_failure(QuotesError::Database))?;
            withdrawn += done.rows_affected();
        }
        Ok(withdrawn)
    }
}
