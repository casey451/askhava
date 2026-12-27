//! Deletes, once a day, the AI call budgets that no call has used for a week.
//!
//! A budget ages from its last use, so today's caps and the budget of a job still being worked on
//! are never deleted. A refused call counts as a use, noted at most once a day, so a spent budget
//! that is still asked for stays spent. A request that asks for no AI call for 7 days starts its
//! budgets again; the daily limits still hold it.
//! Requirements: AI-021, AI-028, PRIV-010.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgPool;

use crate::models::AiError;

/// PRIV-010: deletes every budget row last used or last refused more than 7 days before `now`, at most
/// `most` rows a statement; returns how many went. Safe to run twice.
///
/// # Errors
///
/// [`AiError::Database`]; the batches already deleted stay deleted.
pub async fn purge_budgets(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, AiError> {
    let mut total = 0;
    loop {
        // The outer condition is read again on a row a call uses meanwhile, so that row stays.
        let gone = sqlx::query!(
            "DELETE FROM ai.call_budget WHERE key IN (SELECT key FROM ai.call_budget \
             WHERE last_used_at < $1::timestamptz - interval '7 days' LIMIT $2) \
             AND last_used_at < $1::timestamptz - interval '7 days'",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(database_failure(AiError::Database))?
        .rows_affected();
        total += gone;
        if gone == 0 || u64::try_from(most).is_ok_and(|most| gone < most) {
            return Ok(total);
        }
    }
}
