//! Lists recent Stripe calls and whether each failed, for the owner's alert on Stripe errors.
//!
//! [`stripe_calls`] reads the charge attempts and refunds of a window in one query. A declined card
//! is a call that worked; `unreachable`, or an answer that never came, is a failure. Times and
//! outcomes only: never an amount, a Stripe ID, a pick or a business.
//! Calls that leave no row are not seen, such as making a customer or the nightly reconcile's
//! reads. A row is judged by its current status, so an attempt decided again later moves in time.
//! Requirements: OPS-004, OPS-023, PRIV-005.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;

/// Why the Stripe-call read failed. No variant carries a value (R5, R6).
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum StripeCallError {
    /// The database refused or dropped the statement.
    #[error("the payments Stripe-call read failed")]
    Database,
}

/// One recorded Stripe call: when it was decided and whether it failed (OPS-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripeCall {
    /// When the call's outcome was recorded.
    pub at: Timestamp,
    /// True for an unreachable or unanswered charge attempt or a failed refund.
    pub failed: bool,
}

/// OPS-004: every recorded Stripe call timed at or after `from` and before `to`,
/// oldest first (a failure before a success at the same time).
///
/// # Errors
///
/// [`StripeCallError::Database`] when the rows cannot be read.
pub async fn stripe_calls(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
) -> Result<Vec<StripeCall>, StripeCallError> {
    let rows = sqlx::query!(
        r#"SELECT at AS "at!", failed AS "failed!" FROM (
             SELECT coalesce(decided_at, started_at) AS at, status IN ('unreachable', 'sent') AS failed
               FROM payments.charge_attempt
              WHERE status IN ('unreachable', 'sent')
                 OR (decided_at IS NOT NULL
                     AND status IN ('succeeded', 'declined', 'needs_action', 'processing'))
             UNION ALL
             SELECT coalesce(decided_at, requested_at), status = 'failed'
               FROM payments.refund
              WHERE status = 'failed' OR (status = 'succeeded' AND decided_at IS NOT NULL)
           ) calls
           WHERE at >= $1 AND at < $2
           ORDER BY at, failed DESC"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(StripeCallError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| StripeCall {
            at: r.at.to_jiff(),
            failed: r.failed,
        })
        .collect())
}
