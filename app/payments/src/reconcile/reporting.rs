//! Reads owner totals and business statements from the ledger alone.
//! Requirements: FEE-030, FEE-046, FEE-051.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::{Statement, StatementLine, db, fold};
use crate::models::{MoneyEventError, MoneyView};

/// FEE-030, FEE-046, FEE-051: the owner money view over `[from, to)`, from the ledger only.
///
/// # Errors
/// [`MoneyEventError::Database`] on read failure or [`MoneyEventError::Ledger`] on overflow.
pub async fn money_view(
    pool: &PgPool,
    (from, to): (Timestamp, Timestamp),
) -> Result<MoneyView, MoneyEventError> {
    let rows = db(sqlx::query!(
        "SELECT kind, amount_cents FROM payments.ledger_entry
          WHERE recorded_at >= $1 AND recorded_at < $2",
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(pool)
    .await)?;
    let entries = rows.iter().filter_map(|r| fold(&r.kind, r.amount_cents));
    MoneyView::from_entries(entries).map_err(Into::into)
}

/// FEE-030: one business's statement over `[from, to)`, from the ledger only.
///
/// # Errors
/// [`MoneyEventError::Database`] on read failure or [`MoneyEventError::Ledger`] on overflow.
pub async fn business_statement(
    pool: &PgPool,
    business: Uuid,
    (from, to): (Timestamp, Timestamp),
) -> Result<Statement, MoneyEventError> {
    let rows = db(sqlx::query!(
        "SELECT kind, job_id, amount_cents, recorded_at FROM payments.ledger_entry
          WHERE business_id = $1 AND recorded_at >= $2 AND recorded_at < $3 ORDER BY seq",
        business,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(pool)
    .await)?;
    let lines: Vec<StatementLine> = rows
        .into_iter()
        .filter_map(|r| {
            let (kind, amount_cents) = fold(&r.kind, r.amount_cents)?;
            Some(StatementLine {
                kind,
                job: r.job_id,
                amount_cents,
                recorded_at: r.recorded_at.to_jiff(),
            })
        })
        .collect();
    let totals = MoneyView::from_entries(lines.iter().map(|l| (l.kind, l.amount_cents)))?;
    Ok(Statement { lines, totals })
}
