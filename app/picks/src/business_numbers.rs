//! One business's pick counts for the portal's "Your numbers" panel (BIZ-025; D-250, D-284;
//! T451).
//!
//! [`pick_numbers`] counts, for one business and one Arizona month `[from, to)` the caller gives,
//! the picks made in the month, how many of those were confirmed (a status only a Confirm reaches,
//! `status::confirmed`) and how many ran out of time ([`PickStatus::Expired`], D-284).
//! [`connections`] lists `(job, connected_at)` for this business's releases of the jobs the caller
//! names, whatever their month, so that `jobs::api::finished_counts` can count the homeowner's DONE,
//! NO and other replies (D-250): the release is the moment the business's pick connected the job.
//! The jobs are the month's from `jobs::api::left_connected`, so the read does not grow with the
//! business's history (L-3107). IDs and counts only.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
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
    /// Of those, the picks that ran out of time (D-284).
    pub lapsed: u32,
}

/// BIZ-025, D-284: `business`'s picks, confirms and lapsed picks made in `[from, to)`.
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
    .map_err(|_| PicksError::Database)?;
    Ok(PickNumbers {
        picks: count(row.picks),
        confirms: count(row.confirms),
        lapsed: count(row.lapsed),
    })
}

/// BIZ-025, D-250, L-3107: `(job, connected_at)` for every release of `business` on one of `jobs`,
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
    .map_err(|_| PicksError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| (r.job_id, r.released_at.to_jiff()))
        .collect())
}

/// A database count as a panel number, saturating.
fn count(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
