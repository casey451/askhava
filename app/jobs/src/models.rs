//! The `jobs` tables and the queries on them.
//!
//! A stored status code that names no known status is a fault, never guessed at.
//! Requirements: JOB-001, JOB-002, JOB-005.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

use crate::status::JobStatus;

/// Why a `jobs` call failed. No variant carries a value or the database's message (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum JobsError {
    /// The move has no arrow; it was refused, logged as a bug and changed nothing (JOB-002).
    #[error("a job cannot move from {0} to {1}")]
    RefusedMove(&'static str, &'static str),
    /// No job has this ID.
    #[error("no such job")]
    NotFound,
    /// The database refused or dropped the statement, or the audit row could not be written.
    #[error("the jobs database statement failed")]
    Database,
}

/// A job's current state, as the timer handler re-checks it (JOB-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobRow {
    /// The job's one status (JOB-001).
    pub status: JobStatus,
    /// Bumped on every move; a timer for another version is stale (JOB-006).
    pub version: i32,
    /// Whether the job was chosen as an emergency (PICK-044).
    pub emergency: bool,
    /// When the job entered its status.
    pub status_at: Timestamp,
    /// The instant the status's wait counts from: the entry, or a later restart.
    pub timer_from: Timestamp,
    /// Bumped on every restart of the wait; a timer for another timer version is stale.
    pub timer_version: i32,
}

/// What a guarded update returns: the job's version, timer version and emergency flag.
pub(crate) type Fenced = (i32, i32, bool);

/// Inserts a job in Intake at `at` and returns its ID (JOB-001).
pub(crate) async fn insert_job(
    db: &mut PgConnection,
    at: Timestamp,
    emergency: bool,
) -> Result<Uuid, JobsError> {
    sqlx::query_scalar!(
        "INSERT INTO jobs.job (status, emergency, created_at, status_at, timer_from) \
         VALUES ($1, $2, $3, $3, $3) RETURNING id",
        JobStatus::Intake.code(),
        emergency,
        at.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(JobsError::Database))
}

/// Reads job `id`'s current status, version and entry time (JOB-006).
pub(crate) async fn load(db: &mut PgConnection, id: Uuid) -> Result<JobRow, JobsError> {
    let row = sqlx::query!(
        "SELECT status, version, emergency, status_at, timer_from, timer_version \
         FROM jobs.job WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(JobsError::Database))?
    .ok_or(JobsError::NotFound)?;
    Ok(JobRow {
        status: JobStatus::from_code(&row.status).ok_or(JobsError::Database)?,
        version: row.version,
        emergency: row.emergency,
        status_at: row.status_at.to_jiff(),
        timer_from: row.timer_from.to_jiff(),
        timer_version: row.timer_version,
    })
}

/// Reads the jobs `ids` (each once) as [`load`] reads one, by ID; one that is missing is an error.
pub(crate) async fn load_all(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, JobRow)>, JobsError> {
    let rows = sqlx::query!(
        "SELECT id, status, version, emergency, status_at, timer_from, timer_version \
         FROM jobs.job WHERE id = ANY($1) ORDER BY id",
        ids
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    if rows.len() != ids.len() {
        return Err(JobsError::NotFound);
    }
    rows.into_iter()
        .map(|row| {
            let status = JobStatus::from_code(&row.status).ok_or(JobsError::Database)?;
            let job = JobRow {
                status,
                version: row.version,
                emergency: row.emergency,
                status_at: row.status_at.to_jiff(),
                timer_from: row.timer_from.to_jiff(),
                timer_version: row.timer_version,
            };
            Ok((row.id, job))
        })
        .collect()
}

/// Moves job `id` to `to` only if it is still in `from` (and at the timer's `(version,
/// timer_version)`, when given), restarting its wait at `at`; none when it moved on (JOB-004,
/// JOB-006).
pub(crate) async fn guarded_move(
    db: &mut PgConnection,
    id: Uuid,
    (from, fence): (JobStatus, Option<(i32, i32)>),
    to: JobStatus,
    at: Timestamp,
) -> Result<Option<Fenced>, JobsError> {
    let (version, timer) = fence.unzip();
    let row = sqlx::query!(
        "UPDATE jobs.job SET status = $3, version = version + 1, status_at = $4, timer_from = $4 \
         WHERE id = $1 AND status = $2 AND ($5::integer IS NULL OR version = $5) \
         AND ($6::integer IS NULL OR timer_version = $6) \
         RETURNING version, timer_version, emergency",
        id,
        from.code(),
        to.code(),
        at.to_sqlx() as _,
        version,
        timer,
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    Ok(row.map(|r| (r.version, r.timer_version, r.emergency)))
}

/// Restarts job `id`'s wait in `status` to count from `from`, only if it is still in `status` and
/// `from` is not before the current start; returns the new fence, none otherwise.
pub(crate) async fn restart_wait(
    db: &mut PgConnection,
    id: Uuid,
    status: JobStatus,
    from: Timestamp,
) -> Result<Option<Fenced>, JobsError> {
    let row = sqlx::query!(
        "UPDATE jobs.job SET timer_from = $3, timer_version = timer_version + 1 \
         WHERE id = $1 AND status = $2 AND timer_from <= $3 \
         RETURNING version, timer_version, emergency",
        id,
        status.code(),
        from.to_sqlx() as _,
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    Ok(row.map(|r| (r.version, r.timer_version, r.emergency)))
}

/// Appends the move to `jobs.status_history` (JOB-005).
pub(crate) async fn insert_history(
    db: &mut PgConnection,
    id: Uuid,
    version: i32,
    (from, to): (JobStatus, JobStatus),
    at: Timestamp,
) -> Result<(), JobsError> {
    sqlx::query!(
        "INSERT INTO jobs.status_history (job_id, version, from_status, to_status, at) \
         VALUES ($1, $2, $3, $4, $5)",
        id,
        version,
        from.code(),
        to.code(),
        at.to_sqlx() as _,
    )
    .execute(db)
    .await
    .map_err(database_failure(JobsError::Database))?;
    Ok(())
}
