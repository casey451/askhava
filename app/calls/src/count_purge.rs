//! The daily delete of old PIN-try and refused-LINK counts.
//! Requirements: PRIV-010, CALL-025. Decisions: D-7658.
//!
//! `calls.pin_try` and `calls.link_reply_refusal` are read for the current Arizona day only, and
//! `calls.pin_call` only while its call is on. Each row stays 7 days, then goes.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;

use crate::models::CallsError;

/// PRIV-010, D-7658: deletes every PIN try and refused LINK count of an Arizona day more than 7
/// days before the one `now` is in, and every recorded try of a call more than 7 days before
/// `now`, at most `most` rows a statement; returns how many went. Safe to run twice. Every table is
/// purged even when another one's purge fails.
///
/// # Errors
///
/// [`CallsError::Database`] when any table's purge failed; what was deleted stays deleted.
pub async fn purge_counts(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, CallsError> {
    let done = [
        purge_tries(pool, now, most).await,
        purge_call_tries(pool, now, most).await,
        purge_refusals(pool, now, most).await,
    ];
    done.into_iter().sum()
}

/// Whether a batch of `gone` rows filled its limit `most`, so another may be waiting.
fn full(gone: u64, most: i64) -> bool {
    gone > 0 && u64::try_from(most).is_ok_and(|most| gone >= most)
}

async fn purge_tries(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, CallsError> {
    let mut total = 0;
    loop {
        let gone = sqlx::query!(
            "DELETE FROM calls.pin_try WHERE (caller_digest, pool_number, az_day) IN \
             (SELECT caller_digest, pool_number, az_day FROM calls.pin_try \
             WHERE az_day < ($1::timestamptz AT TIME ZONE 'America/Phoenix')::date - 7 LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(|_| CallsError::Database)?
        .rows_affected();
        total += gone;
        if !full(gone, most) {
            return Ok(total);
        }
    }
}

async fn purge_call_tries(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, CallsError> {
    let mut total = 0;
    loop {
        let gone = sqlx::query!(
            "DELETE FROM calls.pin_call WHERE (call_sid, try_no) IN \
             (SELECT call_sid, try_no FROM calls.pin_call \
             WHERE recorded_at < $1::timestamptz - interval '7 days' LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(|_| CallsError::Database)?
        .rows_affected();
        total += gone;
        if !full(gone, most) {
            return Ok(total);
        }
    }
}

async fn purge_refusals(pool: &PgPool, now: Timestamp, most: i64) -> Result<u64, CallsError> {
    let mut total = 0;
    loop {
        let gone = sqlx::query!(
            "DELETE FROM calls.link_reply_refusal WHERE (key_version, digest, az_day) IN \
             (SELECT key_version, digest, az_day FROM calls.link_reply_refusal \
             WHERE az_day < ($1::timestamptz AT TIME ZONE 'America/Phoenix')::date - 7 LIMIT $2)",
            now.to_sqlx() as _,
            most
        )
        .execute(pool)
        .await
        .map_err(|_| CallsError::Database)?
        .rows_affected();
        total += gone;
        if !full(gone, most) {
            return Ok(total);
        }
    }
}
