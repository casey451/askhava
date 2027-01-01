//! Counts one business's picks for the "Your numbers" panel in its portal.
//!
//! [`pick_numbers`] counts the picks made in a month, how many were confirmed and how many ran out
//! of time. [`connections`] lists when this business's picks connected the given jobs, so `jobs`
//! can count the homeowners' answers; the caller names the jobs, so the read does not grow with the
//! business's history. It returns IDs, times and counts only.
//! Requirements: BIZ-025.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;
use crate::status::{PickStatus, confirmed};

/// One business's pick counts for one month (BIZ-025).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickNumbers {
    /// Picks of this business made in the month.
    pub picks: u32,
    /// Of those, the picks the business confirmed.
    pub confirms: u32,
    /// Of those, the picks that ran out of time.
    pub lapsed: u32,
}

/// BIZ-025: `business`'s picks, confirms and lapsed picks made in `[from, to)`.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn pick_numbers(
    db: &mut PgConnection,
    business: Uuid,
    (from, to): (Timestamp, Timestamp),
) -> Result<PickNumbers, PicksError> {
    let done: Vec<String> = PickStatus::ALL
        .into_iter()
        .filter(|s| confirmed(*s))
        .map(|s| s.code().to_owned())
        .collect();
    let row = sqlx::query!(
        r#"SELECT count(*) AS "picks!",
                  count(*) FILTER (WHERE status = ANY($4::text[])) AS "confirms!",
                  count(*) FILTER (WHERE status = $5) AS "lapsed!"
             FROM picks.pick
            WHERE business_id = $1 AND picked_at >= $2 AND picked_at < $3"#,
        business,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
        &done,
        PickStatus::Expired.code(),
    )
    .fetch_one(&mut *db)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(PickNumbers {
        picks: count(row.picks),
        confirms: count(row.confirms),
        lapsed: count(row.lapsed),
    })
}

/// BIZ-025: `(job, connected_at)` for every release of `business` on one of `jobs`,
/// whenever it was made: a job connected long ago may finish this month.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn connections(
    db: &mut PgConnection,
    business: Uuid,
    jobs: &[Uuid],
) -> Result<Vec<(Uuid, Timestamp)>, PicksError> {
    let rows = sqlx::query!(
        "SELECT job_id, released_at FROM picks.release
          WHERE business_id = $1 AND job_id = ANY($2) ORDER BY released_at",
        business,
        jobs,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| (r.job_id, r.released_at.to_jiff()))
        .collect())
}

/// A database count as a panel number, saturating.
fn count(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
