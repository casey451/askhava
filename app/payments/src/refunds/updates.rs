//! Records refund outcomes and schedules checks for pending refunds.
//! Requirements: FEE-026, FEE-028, FEE-042, FEE-053, JOB-006.

use super::*;

/// FEE-026, FEE-028, FEE-053: whether `pick`'s succeeded refund may be announced
/// as "refunded in full" (`picks`' `unreachable_refunded`). `false` only on positive evidence that
/// it is not the whole charge in `usd`: the ledger holds its refund at another amount, or a re-read
/// of its `re_…` reports another currency or another `usd` amount, or reports the refund in any
/// state but `succeeded`. `true` when there is no succeeded
/// refund, or the re-read reports no amount or no currency, or answers [`AdapterError::NotSent`]
/// (the provided `read_refund`): a missing amount's notice goes.
///
/// # Errors
/// [`MoneyEventError::Stripe`] for another PaymentIntent or any other read error.
/// [`MoneyEventError::Database`] if the stored refund cannot be read.
pub async fn refund_in_full(
    pool: &PgPool,
    stripe: &impl RefundStripe,
    pick: Uuid,
) -> Result<bool, MoneyEventError> {
    let mut conn = db(pool.acquire().await)?;
    let Some(stored) = succeeded_refund(&mut conn, pick).await? else {
        return Ok(true);
    };
    let (refunds, reversals) = held(&mut conn, pick).await?;
    let booked = last_refund(&mut conn, pick).await?;
    drop(conn);
    if refunds > reversals && booked.is_some_and(|a| a != stored.charged) {
        return Ok(false);
    }
    match stripe.fetch_refund(&stored.refund).await {
        Ok(read) if read.payment_intent != stored.stripe_intent_id => Err(MoneyEventError::Stripe),
        Ok(read) => Ok(matches!(
            read.succeeded_against(stored.charged),
            Some(RefundAmount::Full | RefundAmount::Missing)
        )),
        Err(AdapterError::NotSent) => Ok(true),
        Err(_) => Err(MoneyEventError::Stripe),
    }
}

/// The succeeded refund ID and the charge's amount and PaymentIntent from FEE-042 evidence.
struct SucceededRefund {
    pub(super) refund: String,
    pub(super) charged: i64,
    pub(super) stripe_intent_id: String,
}

async fn succeeded_refund(
    conn: &mut PgConnection,
    pick: Uuid,
) -> Result<Option<SucceededRefund>, MoneyEventError> {
    db(sqlx::query_as!(
        SucceededRefund,
        r#"SELECT r.stripe_refund_id AS "refund!", e.amount_cents AS charged, e.stripe_intent_id
             FROM payments.refund r JOIN payments.charge_evidence e ON e.pick_id = r.pick_id
            WHERE r.pick_id = $1 AND r.status = $2 AND r.stripe_refund_id IS NOT NULL"#,
        pick,
        RefundStatus::Succeeded.code(),
    )
    .fetch_optional(conn)
    .await)
}

/// FEE-026, P13: Stripe's `refund.failed` for `re_…`, after it took the refund or while it was
/// pending. The refund is marked failed, the owner alerted on its first failure, a retry queued an
/// hour on, and a `refund` entry the ledger still holds unreversed (from `succeeded`, or the nightly
/// reconcile's while the row was `pending`) gets one `refund-reversal` entry.
///
/// # Errors
/// [`MoneyEventError::Database`] or `Ledger`.
pub async fn refund_failed(
    pool: &PgPool,
    refund: &str,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    refund_ended(pool, refund, None, RefundStatus::Failed, now).await
}

/// FEE-026: Stripe canceled the refund `re_…`; as [`refund_failed`], stored `canceled`.
///
/// # Errors
/// [`MoneyEventError::Database`] or `Ledger`.
pub async fn refund_canceled(
    pool: &PgPool,
    refund: &str,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    refund_ended(pool, refund, None, RefundStatus::Canceled, now).await
}

/// FEE-026: apply a re-read only to its own charge, including when Stripe now says
/// the refund failed or was canceled. Check the intent under the same lock as the write.
pub(crate) async fn apply_refund_read(
    pool: &PgPool,
    read: &Refund,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let to = match read.state {
        RefundState::Succeeded => return refund_succeeded(pool, read, now).await,
        RefundState::Failed => RefundStatus::Failed,
        RefundState::Canceled => RefundStatus::Canceled,
        RefundState::Pending | RefundState::RequiresAction => return Ok(false),
    };
    refund_ended(pool, &read.id, Some(&read.payment_intent), to, now).await
}

async fn refund_ended(
    pool: &PgPool,
    refund: &str,
    intent: Option<&str>,
    to: RefundStatus,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let mut tx = db(pool.begin().await)?;
    let row = refund_row(&mut tx, refund, RefundStatus::may_fail).await?;
    let Some((pick, from, charged)) = row else {
        return Ok(false);
    };
    if intent.is_some_and(|id| id != charged.intent) {
        return Ok(false);
    }
    let (refunds, reversals) = held(&mut tx, pick).await?;
    if refunds > reversals {
        let key = format!("refund-reversal.{pick}.{refund}");
        let amount = last_refund(&mut tx, pick).await?.unwrap_or(charged.amount);
        append(&mut tx, &charged, (&key, amount), true).await?;
    }
    let tries = failed(&mut tx, pick, (from, None), to, now)
        .await?
        .ok_or(MoneyEventError::Database)?;
    queue_retry(
        &mut tx,
        pick,
        tries,
        now + RETRY_EVERY,
        &format!(".{}", to.code()),
    )
    .await?;
    db(tx.commit().await)?;
    Ok(true)
}

/// The [`REFUND_CHECK_KIND`] handler (FEE-026, JOB-006): asks Stripe about a refund still
/// `pending` and moves it on by Stripe's answer; while Stripe still holds it pending, or cannot be
/// read, the next check is queued [`REFUND_CHECK_EVERY`] on. A refund no longer pending is left alone.
/// No pooled connection is held across the Stripe read or while a step takes its own.
///
/// # Errors
/// A fixed sentence when the payload is malformed or the database fails.
pub async fn run_refund_check(
    pool: &PgPool,
    stripe: &impl RefundStripe,
    payload: &Value,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let refund = payload["refund"]
        .as_str()
        .ok_or(HandlerError("refund check task is malformed"))?;
    let failed = HandlerError("refund check could not be recorded");
    let mut conn = pool.acquire().await.map_err(|_| failed)?;
    let row = refund_row(&mut conn, refund, RefundStatus::is_pending).await;
    drop(conn);
    let Some((_, _, charged)) = row.map_err(|_| failed)? else {
        return Ok(());
    };
    let moved = match stripe.fetch_refund(refund).await {
        Ok(read) if read.payment_intent == charged.intent => {
            apply_refund_read(pool, &read, now).await
        }
        _ => Ok(false),
    };
    if !moved.map_err(|_| failed)? {
        let mut conn = pool.acquire().await.map_err(|_| failed)?;
        queue_check(&mut conn, refund, now + REFUND_CHECK_EVERY)
            .await
            .map_err(|_| failed)?;
    }
    Ok(())
}

impl StoredRefund {
    /// Every writer reads under the pick lock. Invalid data must never start another send.
    pub(super) fn decode(
        code: &str,
        tries: i32,
        stripe_refund_id: Option<String>,
    ) -> Result<Self, MoneyEventError> {
        Ok(Self {
            status: RefundStatus::from_stored(code).ok_or(MoneyEventError::Database)?,
            tries,
            stripe_refund_id,
        })
    }
}
