//! Charges the stored fee once and turns Stripe's answer into the reply.
//!
//! No transaction is open here.
//! Never break: Stripe is asked first, and what it answers decides the reply even when a later
//! database step fails.
//! Requirements: FEE-014, FEE-016, FEE-020, FEE-021, FEE-037, FEE-041, FEE-047, FEE-048, PICK-044,
//! SEC-038.

use std::sync::Mutex;

use jiff::Timestamp;
use laftly_payments::api::{
    AttemptStatus, ChargeError, ChargeOutcome, IntentStripe, ReleaseSink, confirm_and_pay,
};
use secrecy::ExposeSecret;
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::access::Mine;
use super::fee_inputs::press_of;
use super::press::Attempt;
use super::press_reply::{PressReply, press_reply};
use super::routes::ConfirmRoute;
use super::save_card::{SavePlan, save_plan, store_reported, with_save};
use super::stripe_calls::{Catching, ConfirmSettings, taken};
use super::{ConfirmFailure, database};

/// Makes one charge attempt of the stored fee and builds the reply. Only a bank approval carries a
/// client secret. With the save box ticked, a paid press also stores the card (FEE-014, FEE-016,
/// FEE-041, FEE-047, FEE-048, SEC-038).
pub(super) async fn charge<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> Result<PressReply, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let pool = &route.hooks.pool;
    let plan = save_plan(pool, mine, attempt).await;
    let (outcome, client, kept) = confirm_once(route, settings, mine, (plan, attempt)).await?;
    let saved = match (&outcome, kept) {
        (ChargeOutcome::Succeeded(_), Some((method, charge))) => {
            store_reported(
                route,
                mine,
                plan,
                (&method, &charge),
                (attempt.now, &settings.secret),
            )
            .await
        }
        _ => false,
    };
    let fresh = Uuid::new_v4();
    Ok(with_save(press_reply(&outcome, fresh, client), plan, saved))
}

/// What one confirm left: the outcome, a bank approval's client secret, and the paid card's
/// `pm_…` and charge as Stripe's answer named them (only when saving).
type Confirmed = (ChargeOutcome, Option<String>, Option<(String, String)>);

/// Runs `confirm_and_pay` through [`Catching`], asking Stripe to save the card when `plan` says so
/// (FEE-014, FEE-016, FEE-048).
async fn confirm_once<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    (plan, attempt): (SavePlan, Attempt<'_>),
) -> Result<Confirmed, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    // Read first and let go: no connection is held while Stripe is asked.
    let emergency = {
        let mut db = route.hooks.pool.acquire().await.map_err(database())?;
        laftly_jobs::api::current(&mut db, mine.fee.job)
            .await
            .map_err(|_| ConfirmFailure::Pick)?
            .emergency
    };
    let press = press_of(mine, attempt.card, attempt.id, emergency).ok_or(ConfirmFailure::Terms)?;
    let catching = Catching {
        stripe: &route.hooks.stripe,
        approval: route.approval.as_ref(),
        answered: Mutex::new(None),
        saving: plan.stores(),
        kept: Mutex::new(None),
    };
    let paid = confirm_and_pay(
        &route.hooks.pool,
        &catching,
        &settings.secret,
        &press,
        attempt.now,
    );
    let paid = paid.await;
    let reconciled = reconcile_twice(&route.hooks.pool, mine.pick, attempt.now).await;
    let (intent, secret) = taken(catching.answered).unzip();
    let paid = stripes_answer(paid, intent.map(|i| (i.status, i.id)));
    let outcome = press_outcome(paid, reconciled)?;
    let client = secret.flatten().map(|kept| kept.expose_secret().to_owned());
    Ok((outcome, client, taken(catching.kept)))
}

/// Keeps Stripe's answer when the database failed after Stripe `answered` this press: a payment
/// sent, or one waiting for the bank. The attempt stays stored as sent, so the webhook or the next
/// question to Stripe settles it, and nothing is released here. Every other error stays as it is
/// (FEE-014, FEE-016, FEE-037).
pub(super) fn stripes_answer(
    paid: Result<ChargeOutcome, ChargeError>,
    answered: Option<(String, String)>,
) -> Result<ChargeOutcome, ChargeError> {
    let answered = answered.map(|(status, intent)| (AttemptStatus::from_intent(&status), intent));
    match (paid, answered) {
        (Err(ChargeError::Database), Some((status, intent))) if status.sent_or_waiting() => {
            tracing::warn!("confirm press answered; storing Stripe's answer failed");
            Ok(status.outcome(None, &intent))
        }
        (paid, _) => paid,
    }
}

/// What the press came to, decided by Stripe's answer. A failed reconcile of a pick that ended
/// meanwhile is only logged, so a bank approval keeps its client secret and a success its reply. A
/// success on an ended pick is refunded once, when its verified event reaches the release sink
/// (FEE-020, FEE-021, PICK-044).
pub(super) fn press_outcome(
    paid: Result<ChargeOutcome, ChargeError>,
    reconciled: Result<(), ConfirmFailure>,
) -> Result<ChargeOutcome, ConfirmFailure> {
    let outcome = match paid {
        Ok(outcome) => outcome,
        Err(ChargeError::Stripe) => ChargeOutcome::StripeDown,
        Err(ChargeError::Database) => return Err(ConfirmFailure::Database),
        Err(_) => return Err(ConfirmFailure::Payment),
    };
    if reconciled.is_err() {
        tracing::warn!("confirm press answered; the ended-pick reconcile after it failed");
    }
    Ok(outcome)
}

/// [`reconcile_ended_press`], tried once more when it fails.
async fn reconcile_twice(pool: &PgPool, pick: Uuid, at: Timestamp) -> Result<(), ConfirmFailure> {
    match reconcile_ended_press(pool, pick, at).await {
        Err(_) => reconcile_ended_press(pool, pick, at).await,
        done => done,
    }
}

/// Ends the PaymentIntent of a pick that ended while the press was running (FEE-020, FEE-021,
/// PICK-044).
async fn reconcile_ended_press(
    pool: &PgPool,
    pick: Uuid,
    at: Timestamp,
) -> Result<(), ConfirmFailure> {
    let mut tx = pool.begin().await.map_err(database())?;
    laftly_picks::api::end_intent_if_ended(&mut tx, pick, at)
        .await
        .map_err(|_| ConfirmFailure::Pick)?;
    tx.commit().await.map_err(database())
}
