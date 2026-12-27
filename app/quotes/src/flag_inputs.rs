//! Counts a trade's quotes per job in a month, for the owner's "too crowded" flag.
//!
//! Only confirmed quotes count, because a homeowner never sees the others. A job with none counts
//! as 0. Counts only.
//! Requirements: OPS-027, PRIV-028.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::business_numbers::median_tenths;
use crate::models::QuotesError;

/// One trade's quotes in a calendar month (OPS-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthQuotes {
    /// The jobs first carded in the month.
    pub jobs: i64,
    /// The median confirmed quotes per job, in tenths (the mean of the two middle
    /// values for an even count, rounded down).
    pub median_tenths: u32,
    /// The confirmed quotes on those jobs, for the quotes per win.
    pub confirmed_quotes: i64,
}

/// OPS-027: the [`MonthQuotes`] of `jobs` whose first card was sent in
/// `[from, to)`, counting confirmed quotes received before `to`; `None` with no such job.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn month_quotes(
    db: &mut PgConnection,
    jobs: &[Uuid],
    (from, to): (Timestamp, Timestamp),
) -> Result<Option<MonthQuotes>, QuotesError> {
    let counts = sqlx::query_scalar!(
        "SELECT (SELECT count(*) FROM quotes.quote q WHERE q.job_id = c.job_id \
           AND q.confirmed AND q.received_at < $3) AS \"quotes!\" \
         FROM quotes.shown_card c WHERE c.job_id = ANY($1) AND c.sent_at < $3 \
         GROUP BY c.job_id HAVING min(c.sent_at) >= $2",
        jobs,
        from.to_sqlx(),
        to.to_sqlx()
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let jobs = i64::try_from(counts.len()).map_err(|_| QuotesError::Database)?;
    let confirmed_quotes = counts.iter().sum();
    let per_job = counts
        .into_iter()
        .map(|n| u32::try_from(n).map_err(|_| QuotesError::Database))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(median_tenths(per_job).map(|median_tenths| MonthQuotes {
        jobs,
        median_tenths,
        confirmed_quotes,
    }))
}
