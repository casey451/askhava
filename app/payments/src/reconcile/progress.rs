//! Resume the nightly open-charge pass across worker invocations.
//!
//! Requirements: FEE-029, FEE-030. Decisions: D-1872, D-2304, D-5255.
//! Only the current step can commit a page. Its rows, running totals and successor
//! task share that commit. Stripe is called before it, under the original night's keys.

use std::time::{Duration, Instant};

use askhava_core::api::{NewTask, enqueue};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::{
    MoneyEventError, OpenWhy, RECONCILE_EVERY, RECONCILE_KIND, ReconcileReport, ReconcileStripe,
    StripeCharge, add_totals, alert_open, complete, db, listed, open_rows, record, retry_charge,
};

/// Leave over half the two-minute handler budget for the last call and the page commit.
const RETRY_BUDGET: Duration = Duration::from_secs(45);

type Attempt = (StripeCharge, Option<OpenWhy>);

/// A nightly retry resumes the unfinished pass, even after a dead continuation.
/// A null report means the Stripe listing has not yet completed.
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
        "SELECT started_at, report FROM payments.reconcile_progress WHERE step = $1",
        step,
    )
    .fetch_optional(pool)
    .await)?
    else {
        return Ok(());
    };
    let now = run.started_at.to_jiff();
    let (report, attempts) = if let Some(value) = run.report {
        // A regular night recovering a dead step must still check the checkpoint gap.
        if let Some(at) = nightly {
            super::read_from(pool, at).await?;
        }
        let mut report = serde_json::from_value(value).map_err(|_| MoneyEventError::Database)?;
        let rows = open_rows(pool, now).await?;
        let page = retry_page(pool, stripe, secret, (now, &mut report), rows).await?;
        (report, page)
    } else {
        (
            listed(pool, stripe, secret, (now, nightly.unwrap_or(now))).await?,
            Vec::new(),
        )
    };
    publish(pool, step, now, report, &attempts).await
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
    let more = more || alert_open(&mut tx, now).await?;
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
        "UPDATE payments.reconcile_progress SET report = $1, step = $2 WHERE id",
        value,
        more.then_some(next),
    )
    .execute(&mut *tx)
    .await)?;
    db(tx.commit().await)
}

/// D-1555: only the regular task schedules tomorrow. Retry pages do not shift its time.
async fn schedule_night(pool: &PgPool, now: Timestamp) -> Result<(), MoneyEventError> {
    let next = now + RECONCILE_EVERY;
    let mut task = NewTask::new(RECONCILE_KIND, json!({}), next);
    let day = next.as_second().div_euclid(86_400);
    task.dedupe_key = Some(format!("{RECONCILE_KIND}.{day}"));
    let mut conn = db(pool.acquire().await)?;
    enqueue(&mut conn, &task)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// L-0719: direct reconciliation uses one transaction per alert page. As in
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
