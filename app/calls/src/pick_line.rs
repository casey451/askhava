//! Says whether one pick already has its own masked line.
//!
//! `calls.number_pool` has no pick column, so a pick's line is the one given to its job, business
//! and homeowner at or after its release. `picks` asks before it opens a line again: a job that
//! connects a second time gets a second line, and a closed line from an earlier connection is never
//! reopened.
//! Requirements: CALL-001, CALL-009.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::CallsError;

/// CALL-001, CALL-009: whether job `job` has a masked line, open or closed, between
/// business `business` and homeowner contact `homeowner` given at or after `released` (the
/// pick's `released_at`): the pick's own line. A line of an earlier connection, given before this
/// release, does not count, so the retry opens the reconnected job's line; once this pick's line
/// exists, closed or not, the retry opens nothing more.
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn pick_has_line(
    db: &mut PgConnection,
    (job, business, homeowner): (Uuid, Uuid, Uuid),
    released: Timestamp,
) -> Result<bool, CallsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM calls.number_pool WHERE job_id = $1 AND business_id = $2
             AND homeowner_id = $3 AND assigned_at >= $4) AS "has!""#,
        job,
        business,
        homeowner,
        released.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(CallsError::Database))
}
