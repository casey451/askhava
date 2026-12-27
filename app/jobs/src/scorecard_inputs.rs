//! Counts requests for the owner's pilot scorecard. Read only; counts and IDs.
//!
//! [`requests_per_week`] counts the requests started in each Arizona week, by trade.
//! [`jobs_by_trade`] lists the requests that reached businesses, by trade; the counts of quotes,
//! calls and texts are then taken over those jobs. Nothing here changes a card or who receives one.
//! Requirements: OPS-039, OPS-046.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;

/// The requests started in one Arizona week, for one trade or for none yet (OPS-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekRequests {
    /// The week's start: Monday 00:00 Arizona time.
    pub week: Timestamp,
    /// The trade code, `None` for requests that have not reached their cards.
    pub trade: Option<String>,
    /// The requests started that week.
    pub requests: i64,
}

/// One trade's routable requests in the window (OPS-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeJobs {
    /// The trade code (the job's catalog category).
    pub trade: String,
    /// The jobs of that trade, oldest first; their count is the trade's routable requests.
    pub jobs: Vec<Uuid>,
}

/// OPS-039: the requests created at or after `from` and before `to`, per Arizona week and trade,
/// weeks oldest first, then trades in code order with the no-trade row last.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn requests_per_week(
    db: &mut PgConnection,
    (from, to): (Timestamp, Timestamp),
) -> Result<Vec<WeekRequests>, JobsError> {
    let rows = sqlx::query!(
        r#"SELECT date_trunc('week', j.created_at AT TIME ZONE 'America/Phoenix')
                    AT TIME ZONE 'America/Phoenix' AS "week!: jiff_sqlx::Timestamp",
                  f.category AS "trade?", count(*) AS "requests!"
           FROM jobs.job j LEFT JOIN jobs.job_facts f ON f.job_id = j.id AND f.seq = 1
           WHERE j.created_at >= $1 AND j.created_at < $2
           GROUP BY 1, 2 ORDER BY 1, 2 NULLS LAST"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| WeekRequests {
            week: r.week.to_jiff(),
            trade: r.trade,
            requests: r.requests,
        })
        .collect())
}

/// OPS-039: the jobs created at or after `from` and before `to` that reached their cards,
/// per trade, trades in code order; a trade with none is absent.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn jobs_by_trade(
    db: &mut PgConnection,
    (from, to): (Timestamp, Timestamp),
) -> Result<Vec<TradeJobs>, JobsError> {
    sqlx::query_as!(
        TradeJobs,
        r#"SELECT f.category AS "trade!",
                  array_agg(j.id ORDER BY j.created_at, j.id) AS "jobs!"
           FROM jobs.job j JOIN jobs.job_facts f ON f.job_id = j.id AND f.seq = 1
           WHERE j.created_at >= $1 AND j.created_at < $2
           GROUP BY f.category ORDER BY f.category"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(JobsError::Database))
}
