//! Not connected yet: charges a saved card without a press, for a business that agreed in advance.
//!
//! Only `picks::auto_confirm` calls [`charge_off_session`], and nothing calls that (see
//! `docs/status.md`). It charges nothing unless Stripe's written answer is on file and the card is
//! still the one the business agreed with. Then it goes through [`confirm_and_pay`], so it passes
//! every check a press passes. The pick's ID is its press ID, so a second call never charges again.
//! A decline, or a card whose bank must approve, leaves the pick to the normal Confirm step.
//! Requirements: FEE-014, FEE-016, FEE-017, FEE-041, PICK-019, PICK-048, PICK-056.

use std::future::Future;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{
    AdapterError, Charge, IdempotencyKey, ListedIntent, PaymentIntent, PaymentsAdapter,
    StripeRefund,
};
use laftly_core::api::database_failure;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::charge::{IntentStripe, confirm_and_pay, intent_of, latest, press_status, repeat_press};
use crate::models::{BusinessId, ChargeError, ChargeOutcome, PickNow, Press};

/// The off-session confirm a PICK-048 charge needs beyond [`IntentStripe`]: Stripe's confirm with
/// `off_session=true` (the merchant-initiated charge of a card saved with `usage=off_session`). The
/// adapter writes the HTTP body; tests use a fake.
pub trait OffSessionStripe: IntentStripe {
    /// Confirms `intent` off-session with the saved `payment_method` under one attempt's key.
    fn confirm_off_session(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send;
}

/// `stripe` with its confirm made off-session, so [`confirm_and_pay`]'s checks and reservation
/// run unchanged for the one PICK-048 charge. Crate-private: no other caller can build it.
struct OffSession<'a, S>(&'a S);

impl<S: OffSessionStripe + Sync> PaymentsAdapter for OffSession<'_, S> {
    fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send {
        self.0.create_customer(idempotency, business_id)
    }

    fn create_payment_intent(
        &self,
        idempotency: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send {
        self.0.create_payment_intent(idempotency, charge)
    }

    fn fetch_payment_intent(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send {
        self.0.fetch_payment_intent(id)
    }

    fn create_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send {
        self.0.create_refund(idempotency, payment_intent)
    }

    fn send_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<StripeRefund, AdapterError>> + Send {
        self.0.send_refund(idempotency, payment_intent)
    }

    async fn send_pick_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
        expected: (&str, i64),
    ) -> Result<StripeRefund, AdapterError> {
        self.0.send_pick_refund(key, intent, expected).await
    }

    fn read_refund(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<StripeRefund, AdapterError>> + Send {
        self.0.read_refund(id)
    }
}

impl<S: OffSessionStripe + Sync> IntentStripe for OffSession<'_, S> {
    fn create_intent(
        &self,
        idempotency: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send {
        self.0
            .create_intent(idempotency, customer, amount_cents, pick_id)
    }

    fn customer_intents(
        &self,
        customer: &str,
        since: Timestamp,
    ) -> impl Future<Output = Result<Vec<ListedIntent>, AdapterError>> + Send {
        self.0.customer_intents(customer, since)
    }

    fn confirm_intent(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send {
        self.0
            .confirm_off_session(idempotency, intent, payment_method)
    }
}

/// FEE-014, FEE-015, PICK-048: the business's saved card, `pm_…`: its latest card not removed;
/// `None` when it has none. Only the ID, never card data.
///
/// # Errors
/// [`ChargeError::Database`].
pub async fn saved_card_of(
    conn: &mut PgConnection,
    business: BusinessId,
) -> Result<Option<String>, ChargeError> {
    sqlx::query_scalar!(
        "SELECT stripe_payment_method_id FROM payments.payment_method
         WHERE business_id = $1 AND removed_at IS NULL
         ORDER BY saved_at DESC, stripe_payment_method_id LIMIT 1",
        business.0
    )
    .fetch_optional(conn)
    .await
    .map_err(database_failure(ChargeError::Database))
}

/// One PICK-048 charge: the pick, its business and job, the fee fixed at the pick and the saved
/// card the box was ticked with.
#[derive(Debug, Clone, Copy)]
pub struct OffSessionCharge<'a> {
    /// The pick of the ticked quote; also the attempt's one press ID.
    pub pick: Uuid,
    /// The picked business.
    pub business: BusinessId,
    /// The pick's job.
    pub job: Uuid,
    /// The fee fixed at the pick, in cents (FEE-005), equal to the fee shown at the tick.
    pub amount_cents: u32,
    /// The saved card the box was ticked with, `pm_…`.
    pub payment_method: &'a str,
    /// The job was chosen as an emergency (PICK-044).
    pub emergency: bool,
    /// The caller read Stripe's written answer filed and allowing the charge just now
    /// (`quotes::api::stripe_answer_filed`, PICK-048).
    pub answer_filed: bool,
}

/// What a PICK-048 charge came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OffSessionOutcome {
    /// Stripe's written answer is not filed, or says no: nothing charged, no Stripe call.
    NotFiled,
    /// The card the box was ticked with is not the saved card now: nothing charged (PICK-056).
    CardChanged,
    /// The pick's PaymentIntent succeeded through either a manual or an automatic
    /// confirm. Release still waits on the verified event (PICK-022).
    Charged(String),
    /// Stripe has not decided or could not be reached; the 30-minute check asks it (FEE-019).
    Undecided,
    /// Over the monthly fee limit: nothing charged and the pick ended, as for a press (FEE-041).
    OverLimit,
    /// Declined, needs the bank's approval, paused or moved on: nothing charged, and the pick
    /// waits for the normal Confirm step and window (PICK-048, PICK-019).
    FellBack,
}

/// Reconcile an existing attempt before checking eligibility for a new automatic
/// charge (PICK-048, FEE-016). This can read Stripe but never confirms an intent.
/// Only an automatic attempt can end a legacy automatic repair window.
///
/// # Errors
/// [`ChargeError::Database`] when the attempt or its outcome cannot be read or stored.
pub async fn prior_auto_outcome(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    pick: Uuid,
    at: Timestamp,
) -> Result<Option<OffSessionOutcome>, ChargeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(database_failure(ChargeError::Database))?;
    let Some(last) = latest(&mut conn, pick).await? else {
        return Ok(None);
    };
    let automatic = press_status(&mut conn, pick, pick).await?;
    drop(conn);
    if automatic.is_none() && !last.status.undecided() && !last.status.paid() {
        return Ok(Some(OffSessionOutcome::FellBack));
    }
    // A later manual press can supersede an automatic decline. Reconcile
    // the latest attempt on the pick's one intent, regardless of who paid.
    let answer = repeat_press(pool, stripe, pick, last.status, at).await?;
    let outcome = match answer {
        ChargeOutcome::Succeeded(intent) => OffSessionOutcome::Charged(intent),
        ChargeOutcome::Pending | ChargeOutcome::StripeDown => OffSessionOutcome::Undecided,
        ChargeOutcome::Declined(_) | ChargeOutcome::NeedsApproval(_) if automatic.is_some() => {
            stop_card_fix(pool, pick, at).await?;
            OffSessionOutcome::FellBack
        }
        _ => OffSessionOutcome::FellBack,
    };
    Ok(Some(outcome))
}

/// PICK-048. Another caller may have finished a manual or automatic press between
/// our first read and the intent lock. Report its result without changing any repair window.
async fn held_outcome(pool: &PgPool, pick: Uuid) -> Result<OffSessionOutcome, ChargeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(database_failure(ChargeError::Database))?;
    let Some(last) = latest(&mut conn, pick).await? else {
        return Ok(OffSessionOutcome::Undecided);
    };
    if last.status.paid() {
        return intent_of(&mut conn, pick)
            .await?
            .map(OffSessionOutcome::Charged)
            .ok_or(ChargeError::Database);
    }
    if last.status.needs_card_fix()
        || (!last.status.undecided() && press_status(&mut conn, pick, pick).await?.is_none())
    {
        return Ok(OffSessionOutcome::FellBack);
    }
    Ok(OffSessionOutcome::Undecided)
}

/// PICK-048, PICK-056, FEE-014, FEE-016, FEE-041: the one off-session charge of
/// `charge`'s pick (see the module docs for the order of checks). Never retried here.
///
/// # Errors
/// The errors of [`confirm_and_pay`]; [`ChargeError::Database`].
pub async fn charge_off_session(
    pool: &PgPool,
    stripe: &(impl OffSessionStripe + Sync),
    secret: &SecretString,
    charge: &OffSessionCharge<'_>,
    at: Timestamp,
) -> Result<OffSessionOutcome, ChargeError> {
    if let Some(outcome) = prior_auto_outcome(pool, stripe, charge.pick, at).await? {
        return Ok(outcome);
    }
    if !charge.answer_filed {
        return Ok(OffSessionOutcome::NotFiled);
    }
    let mut conn = pool
        .acquire()
        .await
        .map_err(database_failure(ChargeError::Database))?;
    let saved = saved_card_of(&mut conn, charge.business).await?;
    if saved.as_deref() != Some(charge.payment_method) {
        return Ok(OffSessionOutcome::CardChanged);
    }
    drop(conn);
    let press = Press {
        pick: charge.pick,
        business: charge.business,
        job: charge.job,
        amount_cents: charge.amount_cents,
        payment_method: charge.payment_method,
        press: charge.pick,
        emergency: charge.emergency,
        now: PickNow::Payable,
    };
    let outcome = confirm_and_pay(pool, &OffSession(stripe), secret, &press, at).await?;
    Ok(match outcome {
        ChargeOutcome::Succeeded(intent) => OffSessionOutcome::Charged(intent),
        ChargeOutcome::Pending | ChargeOutcome::AlreadyPaid => {
            held_outcome(pool, charge.pick).await?
        }
        ChargeOutcome::StripeDown => OffSessionOutcome::Undecided,
        ChargeOutcome::OverLimit => OffSessionOutcome::OverLimit,
        ChargeOutcome::Declined(_) | ChargeOutcome::NeedsApproval(_) => {
            stop_card_fix(pool, charge.pick, at).await?;
            OffSessionOutcome::FellBack
        }
        ChargeOutcome::MovedOn => moved_on(pool, charge).await?,
        ChargeOutcome::Paused => OffSessionOutcome::FellBack,
    })
}

/// PICK-048: repair a legacy open window on replay only while this off-session
/// attempt is still the latest. New declines record a closed window atomically
/// and queue no card-fix notice.
async fn stop_card_fix(pool: &PgPool, pick: Uuid, at: Timestamp) -> Result<(), ChargeError> {
    sqlx::query!(
        "UPDATE payments.pay_timer SET ended_at = $2
         WHERE pick_id = $1 AND kind = 'card-fix' AND ended_at IS NULL
           AND (SELECT press_id FROM payments.charge_attempt WHERE pick_id = $1
                ORDER BY try_no DESC LIMIT 1) = $1",
        pick,
        at.to_sqlx() as _,
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(database_failure(ChargeError::Database))
}

/// PICK-056: a charge that moved on reads the saved card again: the attempt's own
/// check stops on a card that is no longer the one ticked ([`OffSessionOutcome::CardChanged`], so
/// the tick is voided); anything else moved on falls back to the normal Confirm step.
async fn moved_on(
    pool: &PgPool,
    charge: &OffSessionCharge<'_>,
) -> Result<OffSessionOutcome, ChargeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(database_failure(ChargeError::Database))?;
    let saved = saved_card_of(&mut conn, charge.business).await?;
    Ok(if saved.as_deref() == Some(charge.payment_method) {
        OffSessionOutcome::FellBack
    } else {
        OffSessionOutcome::CardChanged
    })
}
