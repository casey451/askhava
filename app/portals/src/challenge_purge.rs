//! Deletes old code challenges once a day.
//!
//! A challenge is live for 10 minutes. Its row, IDs and times only, is kept 30 days from the day it
//! was made, whoever it was for, so "Delete my data" leaves none behind for longer either.
//! Requirements: PRIV-010, PRIV-011, SEC-055.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgPool;

use crate::session::PortalsError;

/// PRIV-010: deletes every `portals.code_challenge` made more than 30 days before `now`,
/// used or not, at most `most` rows a statement; returns how many went. Safe to run twice.
///
/// # Errors
///
/// [`PortalsError::Database`]; the batches already deleted stay deleted.
pub async fn purge_challenges(
    pool: &PgPool,
    now: Timestamp,
    most: i64,
) -> Result<u64, PortalsError> {
    let mut total = 0;
    loop {
        let gone = sqlx::query!(
            "DELETE FROM portals.code_challenge WHERE id IN (SELECT id FROM portals.code_challenge \
             WHERE sent_at < $1::timestamptz - interval '30 days' LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(database_failure(PortalsError::Database))?
        .rows_affected();
        total += gone;
        if gone == 0 || u64::try_from(most).is_ok_and(|most| gone < most) {
            return Ok(total);
        }
    }
}
