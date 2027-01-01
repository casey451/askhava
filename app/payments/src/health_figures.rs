//! Counts payment and refund errors for the owner's health page.
//!
//! [`payment_errors`] counts, in one query, the charge attempts in a window that failed, those
//! still undecided at its end, and the refunds that failed. Counts only: never an amount, a Stripe
//! ID or a business.
//! It is exact only for a window that ends now, which is how the page asks. A charge or refund is
//! judged by its latest status, so asking about an older window can give a different answer later.
//! Requirements: OPS-008, PRIV-005.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;

/// Why a health-figure read failed. No variant carries a value (R5, R6).
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum HealthFigureError {
    /// The database refused or dropped the statement.
    #[error("the payments health-figure read failed")]
    Database,
}

/// The payment errors of one window (OPS-008).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaymentErrors {
    /// Charge attempts started in the window and, before its end, declined, needing action or
    /// unreachable.
    pub failed_charges: i64,
    /// Charge attempts started in the window and not decided by its end (`decided_at` unset or at
    /// or after `to`); for a window ending now, one sent seconds ago counts too.
    pub undecided_charges: i64,
    /// Refunds requested in the window that are `failed` or `canceled` (both the failure path,
    /// `migrations/0124_payments_refunds_and_events.sql`).
    pub failed_refunds: i64,
}

/// OPS-008: the [`PaymentErrors`] of `[from, to)`.
///
/// # Errors
///
/// [`HealthFigureError::Database`] when the counts cannot be read.
pub async fn payment_errors(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
) -> Result<PaymentErrors, HealthFigureError> {
    let r = sqlx::query!(
        r#"SELECT
             (SELECT count(*) FROM payments.charge_attempt
               WHERE started_at >= $1 AND started_at < $2
                 AND status IN ('declined', 'needs_action', 'unreachable')
                 AND decided_at < $2) AS "failed!",
             (SELECT count(*) FROM payments.charge_attempt
               WHERE started_at >= $1 AND started_at < $2
                 AND (decided_at IS NULL OR decided_at >= $2)) AS "undecided!",
             (SELECT count(*) FROM payments.refund
               WHERE requested_at >= $1 AND requested_at < $2
                 AND status IN ('failed', 'canceled')) AS "refunds!""#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(HealthFigureError::Database))?;
    Ok(PaymentErrors {
        failed_charges: r.failed,
        undecided_charges: r.undecided,
        failed_refunds: r.refunds,
    })
}
