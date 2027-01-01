//! Says whether `payments` still holds a pick whose job waits in Payment pending.
//!
//! `payments` runs the real waits on its own timers and ends the pick itself. So the job's own
//! timer never returns a job alone: `picks` asks [`payment_held`] first, and ends only a pick that
//! nothing holds, through [`end_pick_intent`]. [`press_may_charge`] is the one question a Confirm
//! press asks before it moves a job.
//! `picks` must never read safe mode or the charging switch: it asks here.
//! Requirements: FEE-018, FEE-020, FEE-021, FEE-038, JOB-014, OPS-001, OPS-024, PICK-022.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::{EndReason, charges_paused, end_pick};
use crate::models::ChargeError;
use crate::pick_fee::pick_fee;
use crate::release_proof::{ReleaseError, no_fee_release};
use jiff::Timestamp;

/// What `payments` holds for a pick (JOB-014, FEE-020, FEE-038, PICK-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentHold {
    /// Nothing holds the pick: no running or stopped pay timer, no attempt in flight or
    /// succeeded, no $0 decision and charges not paused; the wait may end it.
    Free,
    /// A pay timer runs or is stopped, an attempt is `sent`, `processing` or `needs_action`,
    /// charges are paused (safe mode or the owner's charging switch, FEE-038), or a `succeeded`
    /// attempt's refund has succeeded while its PaymentIntent is unended (FEE-052).
    Held,
    /// A `succeeded` attempt or a recorded $0 decision: the pick is to be settled and released
    /// (PICK-022), never ended as failed.
    Success,
}

/// JOB-014, FEE-018, FEE-020, FEE-038, OPS-024, PICK-022: what `payments` holds for pick
/// `pick`. A recorded $0 decision or a `succeeded` attempt on an unended PaymentIntent is
/// [`PaymentHold::Success`], unless that attempt's refund has succeeded (FEE-052): the
/// fraud end is the pick's, so it is [`PaymentHold::Held`] (never `Success`, which would queue a
/// release refused each hour, nor `Free`, which would end it as `payment_failed`), and a stuck one
/// is caught by `picks`' 24-hour held alert. Then paused charges, an unended pay timer (running or
/// stopped) or an attempt still `sent`, `processing` or `needs_action` is [`PaymentHold::Held`];
/// anything else, an intent `payments` already ended included, is [`PaymentHold::Free`].
///
/// # Errors
/// [`ChargeError::Database`].
pub async fn payment_held(conn: &mut PgConnection, pick: Uuid) -> Result<PaymentHold, ChargeError> {
    if free_decided(conn, pick).await? {
        return Ok(PaymentHold::Success);
    }
    let row = sqlx::query!(
        r#"SELECT
             EXISTS (SELECT 1 FROM payments.charge_attempt a
                     WHERE a.pick_id = i.pick_id AND a.status = 'succeeded') AS "paid!",
             EXISTS (SELECT 1 FROM payments.charge_attempt a WHERE a.pick_id = i.pick_id
                     AND a.status IN ('sent', 'processing', 'needs_action')) AS "in_flight!",
             EXISTS (SELECT 1 FROM payments.pay_timer t
                     WHERE t.pick_id = i.pick_id AND t.ended_at IS NULL) AS "timer!",
             EXISTS (SELECT 1 FROM payments.refund r
                     WHERE r.pick_id = i.pick_id AND r.status = 'succeeded') AS "refunded!"
           FROM payments.pick_intent i WHERE i.pick_id = $1 AND i.ended_at IS NULL"#,
        pick
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database_failure(ChargeError::Database))?;
    if let Some(r) = row.as_ref().filter(|r| r.paid) {
        return Ok(if r.refunded {
            PaymentHold::Held
        } else {
            PaymentHold::Success
        });
    }
    if charges_paused(conn).await? || row.is_some_and(|r| r.in_flight || r.timer) {
        return Ok(PaymentHold::Held);
    }
    Ok(PaymentHold::Free)
}

/// Whether the ledger holds the $0 decision for pick `pick`'s own business and job, through
/// `no_fee_release`'s check (FEE-010, FEE-013, FEE-045).
async fn free_decided(conn: &mut PgConnection, pick: Uuid) -> Result<bool, ChargeError> {
    let fee = pick_fee(conn, pick).await;
    let Some(fee) = fee.map_err(|_| ChargeError::Database)? else {
        return Ok(false);
    };
    match no_fee_release(conn, pick, (fee.business.0, fee.job)).await {
        Ok(_) => Ok(true),
        Err(ReleaseError::NoFeeDecision) => Ok(false),
        Err(_) => Err(ChargeError::Database),
    }
}

/// OPS-024, FEE-038: whether a Confirm press may charge now: false while charges are
/// paused by safe mode or the owner's charging switch (the press asks before it moves a job).
///
/// # Errors
/// [`ChargeError::Database`].
pub async fn press_may_charge(conn: &mut PgConnection) -> Result<bool, ChargeError> {
    charges_paused(conn).await.map(|paused| !paused)
}

/// FEE-021, FEE-020: ends pick `pick`'s PaymentIntent through `payments`'
/// own pick end at `at`, in the caller's transaction, whatever attempt is in flight: a success
/// stored before it gets its one late-success refund here, and one recorded after it gets it in
/// `record`. Returns false, changing nothing, for a pick already ended or with no PaymentIntent.
/// The reason is the card-fix end: the pick had its Confirm window and no payment came.
///
/// # Errors
/// [`ChargeError::Database`].
pub async fn end_pick_intent(
    tx: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<bool, ChargeError> {
    end_pick(tx, pick, EndReason::CardFix, at).await
}

/// The cleanup task for an unconfirmed payment after a pick ended during a page load.
pub const CANCEL_UNCONFIRMED_KIND: &str = "payments.cancel_unconfirmed";

/// In the transaction holding the ended pick, stop new attempts and leave a retry even
/// if the create answer was lost. Attempts already in flight keep their normal lifecycle.
///
/// # Errors
/// [`ChargeError::Database`] if the payment or queue cannot be updated.
pub async fn queue_ended_open(
    tx: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<(), ChargeError> {
    use laftly_core::api::{NewTask, enqueue};
    if !crate::pick_fee::end_intent_unless_charging(tx, pick, at)
        .await
        .map_err(|_| ChargeError::Database)?
    {
        return Ok(());
    }
    let mut task = NewTask::new(
        CANCEL_UNCONFIRMED_KIND,
        serde_json::json!({"pick":pick}),
        at,
    );
    task.dedupe_key = Some(format!("{CANCEL_UNCONFIRMED_KIND}.{pick}"));
    enqueue(tx, &task)
        .await
        .map(drop)
        .map_err(|_| ChargeError::Database)
}

/// The intent must be either locally ended or absent after a lost answer. Refuse even
/// a single attempt, including one whose outcome was uncertain.
async fn safe_open(pool: &sqlx::PgPool, pick: Uuid) -> Result<bool, ChargeError> {
    crate::charge::db(sqlx::query_scalar!(
        r#"SELECT NOT EXISTS (SELECT 1 FROM payments.pick_intent WHERE pick_id=$1 AND ended_at IS NULL)
           AND NOT EXISTS (SELECT 1 FROM payments.charge_attempt WHERE pick_id=$1)
           AND NOT EXISTS (SELECT 1 FROM payments.charge_evidence WHERE pick_id=$1) AS "safe!""#,
        pick,
    ).fetch_one(pool).await)
}

/// Find a lost create answer without ever creating a replacement. A list with
/// multiple live matches is ambiguous and must be retried for review.
async fn find_open(
    stripe: &impl crate::charge::IntentStripe,
    pick: Uuid,
    customer: &str,
    started: Timestamp,
) -> Result<Option<String>, ChargeError> {
    let since = started
        .saturating_sub(jiff::SignedDuration::from_hours(24))
        .unwrap_or(started);
    let listed = stripe
        .customer_intents(customer, since)
        .await
        .map_err(|_| ChargeError::Stripe)?;
    let pick = pick.to_string();
    let matches = listed
        .into_iter()
        .filter(|i| i.pick_id.as_deref() == Some(&pick));
    let mut found = None;
    let mut canceled = false;
    for item in matches {
        if item.status == "canceled" {
            canceled = true;
        } else if found.replace(item.id).is_some() {
            return Err(ChargeError::Stripe);
        }
    }
    if found.is_none() && !canceled {
        return Err(ChargeError::Stripe);
    }
    Ok(found)
}

/// FEE-047: after the caller verifies the pick ended, cancel only its unconfirmed
/// payment. The provider read and cancellation hold no database connections.
///
/// # Errors
/// [`ChargeError`] on a failed read, conflicting facts or an uncertain cancellation.
pub async fn cancel_ended_open(
    pool: &sqlx::PgPool,
    stripe: &impl crate::charge::IntentStripe,
    secret: &secrecy::SecretString,
    pick: Uuid,
) -> Result<(), ChargeError> {
    use laftly_adapters::api::IdempotencyKey;
    if !safe_open(pool, pick).await? {
        return Ok(());
    }
    let Some((id, customer, amount)) = open_target(pool, stripe, pick).await? else {
        return Ok(());
    };
    let intent = stripe
        .fetch_payment_intent(&id)
        .await
        .map_err(|_| ChargeError::Stripe)?;
    let label = pick.to_string();
    if intent.id != id
        || intent.metadata.pick_id != label
        || intent.customer != customer
        || intent.amount != amount
        || intent.currency != "usd"
    {
        return Err(ChargeError::FeeMismatch);
    }
    if intent.latest_charge.is_some()
        || !matches!(
            intent.status.as_str(),
            "requires_payment_method" | "requires_confirmation"
        )
    {
        return Ok(());
    }
    if !safe_open(pool, pick).await? {
        return Ok(());
    }
    let key = IdempotencyKey::derive(secret, CANCEL_UNCONFIRMED_KIND, &[&label, &id]);
    stripe
        .cancel_intent(&key, &id)
        .await
        .map_err(|_| ChargeError::Stripe)
}

/// Read the stored intent ID or recover the lost answer against this business's customer.
async fn open_target(
    pool: &sqlx::PgPool,
    stripe: &impl crate::charge::IntentStripe,
    pick: Uuid,
) -> Result<Option<(String, String, i64)>, ChargeError> {
    let row = crate::charge::db(
        sqlx::query!(
            r#"SELECT f.amount_cents AS "amount_cents!", c.stripe_customer_id AS "stripe_customer_id!", i.stripe_intent_id AS "intent?",
                  s.started_at AS "started?: jiff_sqlx::Timestamp"
             FROM payments.pick_fee f
             JOIN payments.customer c ON c.business_id = f.business_id
             LEFT JOIN payments.pick_intent i ON i.pick_id = f.pick_id
             LEFT JOIN payments.intent_start s ON s.pick_id = f.pick_id
            WHERE f.pick_id = $1 AND f.kind = 'charged'"#,
            pick
        )
        .fetch_one(pool)
        .await,
    )?;
    let customer = &row.stripe_customer_id;
    let id = match (row.intent, row.started) {
        (Some(id), _) => Some(id),
        (None, Some(at)) => find_open(stripe, pick, customer, at.to_jiff()).await?,
        (None, None) => None,
    };
    Ok(id.map(|id| (id, row.stripe_customer_id, row.amount_cents)))
}
