//! A job's own feedback for the homeowner's "Download my data" file (T820, D-5399, D-5526,
//! D-5709; PRIV-031, JOB-017).
//!
//! `feedback::shown` gives only ticked, kept feedback for the public pages. [`of_jobs`] gives
//! each job's one feedback, shared or not and removed or not, with its share tick, so her file holds
//! all she wrote; words blanked by the purge or "Delete my data" (`body_purged_at`) are not held
//! and are left out. Reached as `jobs::api::feedback::of_jobs`.

use std::collections::HashMap;

use jiff::Timestamp;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::JobsError;

/// A homeowner's feedback on one job, as she sent it. `Debug` prints no words (PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct GivenFeedback {
    /// The words exactly as written.
    pub body: String,
    /// Whether she ticked the box to share it.
    pub share: bool,
    /// When it was received.
    pub received_at: Timestamp,
}

impl std::fmt::Debug for GivenFeedback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GivenFeedback")
            .field("share", &self.share)
            .field("received_at", &self.received_at)
            .finish_non_exhaustive()
    }
}

/// PRIV-031, JOB-017, D-5526, D-7660: the feedback of each of `jobs` with its share tick, by job,
/// read in one statement; a job with none, or whose words were blanked, is absent.
///
/// # Errors
/// [`JobsError::Database`].
pub async fn of_jobs(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<HashMap<Uuid, GivenFeedback>, JobsError> {
    let rows = sqlx::query!(
        "SELECT job_id, body, share, received_at FROM jobs.feedback \
         WHERE job_id = ANY($1) AND body_purged_at IS NULL",
        jobs
    )
    .fetch_all(db)
    .await
    .map_err(|_| JobsError::Database)?;
    let given = rows.into_iter().map(|r| {
        let feedback = GivenFeedback {
            body: r.body,
            share: r.share,
            received_at: r.received_at.to_jiff(),
        };
        (r.job_id, feedback)
    });
    Ok(given.collect())
}
