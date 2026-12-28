//! Reject photos that were fetched or cleaned before a deletion committed.
//!
//! A job without a prior deletion starts at zero. The final check and the purge both lock its
//! counter, including on its first insert. Neither a snapshot nor a fetch holds this lock.
//! Requirements: PRIV-009, PRIV-011, PRIV-014.

use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::models::PhotoError;

/// A snapshot for one job, taken before fetching, decoding or generating an image.
#[derive(Clone, Copy)]
pub struct PhotoAdmission {
    pub(crate) job: Uuid,
    generation: i64,
}

/// Read the deletion counter and release the connection before an asynchronous fetch.
///
/// # Errors
/// Returns a database error if the counter cannot be read.
pub async fn admit_photo(pool: &PgPool, job: Uuid) -> Result<PhotoAdmission, PhotoError> {
    let mut db = pool.acquire().await.map_err(|_| PhotoError::Database)?;
    snapshot(&mut db, job).await
}

/// Read an admission on the caller's connection, without taking a row lock.
pub(crate) async fn snapshot(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<PhotoAdmission, PhotoError> {
    let generation = sqlx::query_scalar!(
        "SELECT generation FROM privacy.photo_generation WHERE job_id = $1",
        job
    )
    .fetch_optional(db)
    .await
    .map_err(|_| PhotoError::Database)?
    .unwrap_or_default();
    Ok(PhotoAdmission { job, generation })
}

/// Serialize the final write with any purge, even when the job previously had no photos.
pub(crate) async fn current(
    db: &mut PgConnection,
    admission: PhotoAdmission,
) -> Result<bool, PhotoError> {
    sqlx::query!(
        "INSERT INTO privacy.photo_generation(job_id) VALUES ($1) ON CONFLICT DO NOTHING",
        admission.job
    )
    .execute(&mut *db)
    .await
    .map_err(|_| PhotoError::Database)?;
    let generation = sqlx::query_scalar!(
        "SELECT generation FROM privacy.photo_generation WHERE job_id = $1 FOR UPDATE",
        admission.job
    )
    .fetch_one(db)
    .await
    .map_err(|_| PhotoError::Database)?;
    Ok(generation == admission.generation)
}
