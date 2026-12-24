//! A job by the number its texts carry (JOB-024; T540, D-3892), and the newest number of some jobs.
//!
//! [`job_by_number`] is the reverse of `job_number`: the owner types a job number on the release
//! page and `portals` resolves it here, since neither `portals` nor `picks` may read the `jobs`
//! schema. An unknown number is `None`, never an error. [`newest_job_number`] reads the highest number
//! of a list of jobs in one query, for the owner's alert call (OPS-035, D-7664).

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;

/// The job whose number is `number`, or `None` when no job has it (JOB-024, D-3892).
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn job_by_number(db: &mut PgConnection, number: i64) -> Result<Option<Uuid>, JobsError> {
    sqlx::query_scalar!(
        "SELECT job_id FROM jobs.job_number WHERE number = $1",
        number
    )
    .fetch_optional(db)
    .await
    .map_err(|_| JobsError::Database)
}

/// The highest job number among `jobs`, or `None` for no jobs (JOB-024, OPS-035): one query however
/// many jobs a homeowner has (Hermes L-1470).
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn newest_job_number(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<Option<i64>, JobsError> {
    sqlx::query_scalar!(
        "SELECT max(number) FROM jobs.job_number WHERE job_id = ANY($1)",
        jobs
    )
    .fetch_one(db)
    .await
    .map_err(|_| JobsError::Database)
}

#[cfg(test)]
mod tests {
    //! JOB-024, OPS-035 (L-1470): made-up jobs in a fresh database.

    use jiff::Timestamp;
    use laftly_ops::api::Actor;
    use sqlx::PgPool;

    use super::*;
    use crate::service::{create, job_number};

    /// L-1470: the newest number is the highest of the named jobs only, whatever their order.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn l1470_the_newest_number_is_the_highest_of_the_jobs_named(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let mut jobs = Vec::new();
        for _ in 0..4 {
            let job = create(&mut db, Timestamp::UNIX_EPOCH, false, Actor::System).await;
            jobs.push(job.expect("job"));
        }
        let second = job_number(&mut db, jobs[1]).await.expect("number");
        let third = job_number(&mut db, jobs[2]).await.expect("number");
        assert!(second < third);
        for (named, newest) in [
            (vec![jobs[2], jobs[0], jobs[1]], Some(third)),
            (vec![jobs[0], jobs[1], Uuid::nil()], Some(second)),
            (Vec::new(), None),
        ] {
            let found = newest_job_number(&mut db, &named).await;
            assert_eq!(found.expect("read"), newest);
        }
    }
}
