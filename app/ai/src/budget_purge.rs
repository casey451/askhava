//! The daily delete of AI call budgets no call has used for a week.
//! Requirements: PRIV-010, AI-028, AI-021. Decisions: D-7658.
//!
//! A counter ages from its last use (`ai.call_budget.last_used_at`), so today's caps and the budget
//! of a job still being worked on are never deleted. A refused call is a use too, noted at most once
//! a day per row (`budget::touch`), so a spent budget that is still asked for stays spent; its row
//! can go up to a day short of 7 days after the last refusal. A request or job that asks for no AI
//! call for 7 days starts its budgets again; the per-day limits and the daily cap still hold it.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;

use crate::models::AiError;

/// PRIV-010, D-7658: deletes every budget row last used or last refused more than 7 days before `now`, at most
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
        .map_err(|_| AiError::Database)?
        .rows_affected();
        total += gone;
        if gone == 0 || u64::try_from(most).is_ok_and(|most| gone < most) {
            return Ok(total);
        }
    }
}
