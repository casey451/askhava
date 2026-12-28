//! Lets the nightly reconcile carry on where it stopped, across several worker runs.
//!
//! Only the current step can commit a page. The page's rows, running totals and next task share
//! that commit. Stripe is called before it, under the original night's keys, so a repeated step
//! never refunds twice.
//! Requirements: FEE-029, FEE-030.

use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::{NewTask, enqueue};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::{
    MoneyEventError, OpenWhy, RECONCILE_KIND, ReconcileReport, ReconcileStripe, StripeCharge,
    add_totals, alert_open, complete, db, next_reconcile_task, open_rows, record, retry_charge,
};

/// Leave over half the two-minute handler budget for the last call and the page commit.
const RETRY_BUDGET: Duration = Duration::from_secs(45);

type Attempt = (StripeCharge, Option<OpenWhy>);

/// A nightly retry resumes the unfinished pass, even after a dead continuation.
/// A null report starts a listing. A saved cursor continues it.
pub(super) async fn start(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    secret: &SecretString,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    schedule_night(pool, now).await?;
    let step = db(sqlx::query_scalar!(
        r#"INSERT INTO payments.reconcile_progress AS p (started_at, step)
           VALUES ($1, gen_random_uuid()) ON CONFLICT (id) DO UPDATE SET
             started_at = CASE WHEN p.step IS NULL THEN EXCLUDED.started_at ELSE p.started_at END,
             report = CASE WHEN p.step IS NULL THEN NULL ELSE p.report END,
             step = coalesce(p.step, EXCLUDED.step)
           RETURNING step AS "step!""#,
        now.to_sqlx() as _,
    )
    .fetch_one(pool)
    .await)?;
    advance(pool, stripe, secret, step, Some(now)).await
}

/// Load an IDs-only continuation. A stale task has already been accounted for.
pub(super) async fn advance(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    secret: &SecretString,
    step: Uuid,
    nightly: Option<Timestamp>,
) -> Result<(), MoneyEventError> {
    let Some(run) = db(sqlx::query!(
        "SELECT started_at, report, listing_cursors FROM payments.reconcile_progress WHERE step = $1",
        step,
    )
    .fetch_optional(pool)
    .await)?
    else {
        return Ok(());
    };
    let now = run.started_at.to_jiff();
    let listing = run.report.is_none() || run.listing_cursors.is_some();
    let mut report = run
        .report
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| MoneyEventError::Database)?
        .unwrap_or_default();
    let mut cursors = run.listing_cursors.unwrap_or_default();
    let attempts = if listing {
        // Only a regular night checks the gap. Keep the original cutoff on every step.
        let since = super::read_from(pool, now, nightly).await?;
        listing_batch(
            pool,
            stripe,
            secret,
            (now, since),
            &mut report,
            &mut cursors,
        )
        .await?
    } else {
        if let Some(at) = nightly {
            super::read_from(pool, now, Some(at)).await?;
        }
        let rows = open_rows(pool, now).await?;
        retry_page(pool, stripe, secret, (now, &mut report), rows).await?
    };
    publish(pool, step, now, report, &attempts, &cursors).await
}

/// FEE-029: a disputed charge can cost another provider read and an unknown
/// charge can require a refund. Limit each read to two charges, checking the
/// time between reads. Keep provider cursors even for empty filtered pages.
async fn listing_batch(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    secret: &SecretString,
    (now, since): (Timestamp, Timestamp),
    report: &mut ReconcileReport,
    cursors: &mut Vec<String>,
) -> Result<Vec<Attempt>, MoneyEventError> {
    let began = Instant::now();
    let mut attempts = Vec::new();
    for _ in 0..4 {
        let page = super::read_page(stripe, since, cursors, 2).await?;
        attempts.extend(super::one_page(pool, stripe, secret, (&page.charges, now), report).await?);
        let Some(next) = page.next else {
            cursors.clear();
            break;
        };
        cursors.push(next);
        if began.elapsed() >= RETRY_BUDGET {
            break;
        }
    }
    Ok(attempts)
}

/// Only a bounded page of Stripe facts is retained. A slow prefix is cut short,
/// then last_tried excludes the committed prefix from the next step.
pub(super) async fn retry_page(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    secret: &SecretString,
    (now, report): (Timestamp, &mut ReconcileReport),
    rows: Vec<StripeCharge>,
) -> Result<Vec<Attempt>, MoneyEventError> {
    let began = Instant::now();
    let mut attempts = Vec::new();
    let mut known = Vec::new();
    for charge in rows {
        let attempt = (&charge, now);
        let why = retry_charge(pool, stripe, secret, attempt, report, &mut known).await?;
        attempts.push((charge, why));
        if began.elapsed() >= RETRY_BUDGET {
            break;
        }
    }
    add_totals(pool, &known, report).await?;
    Ok(attempts)
}

/// Mark even missing and unreadable charges as tried for this run.
pub(super) async fn record_page(
    conn: &mut PgConnection,
    attempts: &[Attempt],
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    for (charge, why) in attempts {
        record(conn, charge, *why, now).await?;
    }
    Ok(())
}

/// Fence a replay before writing the retry cursor. A failed enqueue or finish
/// rolls back the whole page, leaving the same step available for retry.
async fn publish(
    pool: &PgPool,
    step: Uuid,
    now: Timestamp,
    mut report: ReconcileReport,
    attempts: &[Attempt],
    cursors: &[String],
) -> Result<(), MoneyEventError> {
    let mut tx = db(pool.begin().await)?;
    let next = db(sqlx::query_scalar!(
        r#"UPDATE payments.reconcile_progress SET step = gen_random_uuid()
           WHERE step = $1 RETURNING step AS "next!""#,
        step
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(next) = next else {
        return Ok(());
    };
    record_page(&mut tx, attempts, now).await?;
    let more = db(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.reconcile_open
           WHERE settled_at IS NULL AND last_tried < $1) AS "more!""#,
        now.to_sqlx() as _
    )
    .fetch_one(&mut *tx)
    .await)?;
    // Only alert after all provider retries. A full page and its continuation
    // share the same step fence, so the next page sees only unmarked rows.
    let more = !cursors.is_empty() || more || alert_open(&mut tx, now).await?;
    if more {
        let mut task = NewTask::new(RECONCILE_KIND, json!({"step": next}), now);
        task.dedupe_key = Some(format!("{RECONCILE_KIND}.{next}"));
        enqueue(&mut tx, &task)
            .await
            .map_err(|_| MoneyEventError::Database)?;
    } else {
        complete(&mut tx, now, &mut report).await?;
    }
    let value = serde_json::to_value(report).map_err(|_| MoneyEventError::Database)?;
    db(sqlx::query!(
        "UPDATE payments.reconcile_progress SET report = $1, step = $2, listing_cursors = $3 WHERE id",
        value,
        more.then_some(next),
        (!cursors.is_empty()).then_some(cursors),
    )
    .execute(&mut *tx)
    .await)?;
    db(tx.commit().await)
}

/// Only the regular task schedules the next 10 UTC run. Retry pages do not shift its time.
async fn schedule_night(pool: &PgPool, now: Timestamp) -> Result<(), MoneyEventError> {
    let task = next_reconcile_task(now).map_err(|_| MoneyEventError::Database)?;
    let mut conn = db(pool.acquire().await)?;
    enqueue(&mut conn, &task)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// Direct reconciliation uses one transaction per alert page. As in
/// the worker, the final page and the checkpoint are committed together.
pub(super) async fn finish_direct(
    pool: &PgPool,
    now: Timestamp,
    mut report: ReconcileReport,
) -> Result<ReconcileReport, MoneyEventError> {
    loop {
        let mut tx = db(pool.begin().await)?;
        if !alert_open(&mut tx, now).await? {
            complete(&mut tx, now, &mut report).await?;
            db(tx.commit().await)?;
            return Ok(report);
        }
        db(tx.commit().await)?;
    }
}

/// Count every unsettled row, including rows already alerted and those too young.
pub(super) async fn count_open(conn: &mut PgConnection) -> Result<usize, MoneyEventError> {
    let open = db(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM payments.reconcile_open WHERE settled_at IS NULL"#
    )
    .fetch_one(conn)
    .await)?;
    Ok(usize::try_from(open).unwrap_or(usize::MAX))
}
