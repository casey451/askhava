//! A job's business of record at a time (JOB-016, BIZ-011, D-4423, D-7421): [`settled_pick`]
//! answers the job's newest pick picked at or before a given time, by `picked_at`, whose status is
//! `paid`, `free` or `no_show`, ended or not, so the business a PROBLEM report is about is found
//! also after the pick became a no-show, and a later re-pick of the job (a no-show sends it back
//! to Quotes ready) never takes the report (L-0445). A `fraud_refunded` pick was never released,
//! so it is never the business of record. `settle::accepted_pick` answers only an unended `paid` or
//! `free` pick and so misses the no-show case.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;
use crate::status::PickStatus;

/// A job's settled pick: the pick and the business it went to (JOB-016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledPick {
    /// The pick, `paid`, `free` or `no_show`.
    pub pick: Uuid,
    /// The business picked.
    pub business: Uuid,
}

/// The statuses of a pick that settled and was released (D-4423).
const SETTLED: [PickStatus; 3] = [PickStatus::Paid, PickStatus::Free, PickStatus::NoShow];

/// JOB-016, BIZ-011, D-4423, D-7421: `job`'s newest pick picked at or before `at`, by
/// `picked_at` (ties by ID), that is `paid`, `free` or `no_show`, ended or not; `None` when the
/// job has none by then. Reads only.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn settled_pick(
    db: &mut PgConnection,
    job: Uuid,
    at: Timestamp,
) -> Result<Option<SettledPick>, PicksError> {
    Ok(settled_picks(db, &[(job, at)]).await?.pop().flatten())
}

/// JOB-016, D-7421, D-7660: [`settled_pick`] of each `(job, at)` of `asked`, in that order, read in
/// one statement. Reads only.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn settled_picks(
    db: &mut PgConnection,
    asked: &[(Uuid, Timestamp)],
) -> Result<Vec<Option<SettledPick>>, PicksError> {
    let codes: Vec<&str> = SETTLED.iter().map(|s| s.code()).collect();
    let jobs: Vec<Uuid> = asked.iter().map(|(job, _)| *job).collect();
    let times: Vec<_> = asked.iter().map(|(_, at)| at.to_sqlx()).collect();
    let rows = sqlx::query!(
        r#"SELECT p.id AS "id?", p.business_id AS "business_id?"
           FROM unnest($1::uuid[], $2::timestamptz[]) WITH ORDINALITY AS asked (job, at, n)
           LEFT JOIN LATERAL (
             SELECT id, business_id FROM picks.pick
             WHERE job_id = asked.job AND status = ANY($3) AND picked_at <= asked.at
             ORDER BY picked_at DESC, id DESC LIMIT 1) p ON true
           ORDER BY asked.n"#,
        &jobs,
        &times as _,
        &codes as &[&str],
    )
    .fetch_all(db)
    .await
    .map_err(|_| PicksError::Database)?;
    let picks = rows.into_iter().map(|r| {
        let (pick, business) = r.id.zip(r.business_id)?;
        Some(SettledPick { pick, business })
    });
    Ok(picks.collect())
}
