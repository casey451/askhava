//! The press of the Confirm button, from the posted form to the $0 release or the charge.
//!
//! `press` checks the form, the code and the Stripe customer, all before any transaction opens.
//! `pressed` then does the rest in one transaction and hands over to `decide_and_pay`.
//! Never break: every check that can end the pick runs before any money moves.
//! Requirements: CON-029, FEE-007, FEE-010, FEE-013, FEE-014, FEE-015, FEE-016, FEE-036, FEE-041,
//! FEE-045, JOB-014, OPS-024, PICK-020, PICK-022, PICK-046, PICK-050, SEC-010, SEC-027, SEC-042,
//! TERMS-033.

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_businesses::api::{ConfirmTerms, record_confirm_terms};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    AUTHORIZATION_TEXT, ChargeOutcome, ConfirmError, FreeWinError, IntentStripe, ReleaseSink,
    accept_authorization, end_intent_unless_charging, ensure_customer, fee_terms_in_force,
    may_confirm as fee_terms_accepted,
};
use laftly_picks::api::{Backup, end_for_fee_terms};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::access::{Mine, failed, mine};
use super::charge::charge;
use super::fee_inputs::{confirmed, her_jobs, pressed_of};
use super::pick_state::{attempt_state, waiting};
use super::press_code::{code_gate, consume_press_code};
use super::press_reply::{PORTAL_LINK, PressReply, press_reply, review_fee, said};
use super::routes::{ConfirmRoute, Served};
use super::save_card::{plan_and_save_unpaid, with_save};
use super::stripe_calls::ConfirmSettings;
use super::wording::{CARD_OFF_REPLY, CODE_LINE, CONFIRMED_LINE, FEE_TERMS_ENDED, NO_CARD_LINE};
use super::{ConfirmFailure, database};
use crate::code_challenge::ConfirmCodeProof;
use crate::confirm_moves::{Stop, press_move, recheck};
use crate::confirm_waiver::{ConfirmFee, ConfirmWaiverError, decide_at_confirm, release_no_fee};
use crate::security::{CsrfField, CsrfForm, RequestSite as Site};

/// The Confirm form's fields (FEE-016, SEC-042); an unknown field is a 422 (SEC-010).
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct PressForm {
    csrf: String,
    press: String,
    payment_method: String,
    code: String,
    save_card: String,
    terms_hash: String,
    /// The $0 form sets this flag so that a saved card is never used to pay
    /// after the fee changes. It can only stop a charge. The amount and
    /// eligibility still come from the server on every submission.
    free_preview: bool,
}

impl CsrfField for PressForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// One press: its ID, the posted card (used only for the charge or the $0 SetupIntent, never
/// stored), whether the save box was ticked (FEE-014, FEE-015) and the time.
#[derive(Clone, Copy)]
pub(super) struct Attempt<'a> {
    pub(super) terms: ConfirmTerms<'static, &'static str>,
    pub(super) id: Uuid,
    pub(super) card: &'a str,
    pub(super) save: bool,
    /// The page offered a no-fee confirmation.
    pub(super) free_preview: bool,
    pub(super) now: Timestamp,
    /// The business has a Stripe customer (asked before the press's transaction).
    pub(super) customer: bool,
    /// This press's own shared-inbox code was checked right (SEC-027).
    pub(super) code_passed: Option<ConfirmCodeProof>,
}

/// `POST` [`CONFIRM_ROUTE`] (FEE-014, FEE-016, FEE-041, CON-029, SEC-027, TERMS-033):
/// one press, answered as JSON; without the settings part nothing is charged.
pub(super) async fn press<S, R>(
    State(served): State<Served<S, R>>,
    jar: CookieJar,
    Extension(site): Extension<Site>,
    Path(pick): Path<String>,
    CsrfForm(form): CsrfForm<PressForm>,
) -> Response
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    let route = &served.route;
    let now = route.hooks.clock.now();
    let mine = match mine(&route.hooks.pool, &jar, (&pick, site), &*route.hooks.clock).await {
        Ok(mine) => mine,
        Err(answer) => return *answer,
    };
    let Ok(id) = Uuid::try_parse(&form.press) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Some(settings) = &route.settings else {
        return Json(said("try_later", CARD_OFF_REPLY, None)).into_response();
    };
    // The form names the terms the page showed. A page opened before they changed is refused.
    let Some(terms) = served.terms.filter(|t| t.digest() == form.terms_hash) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    // Before the Stripe customer: a press without its code must not reach Stripe at all.
    let code_passed = match code_gate(&served, &mine, (site, &form.code)).await {
        Ok(Ok(passed)) => passed,
        Ok(Err(reply)) => return Json(reply).into_response(),
        Err(reason) => return failed(reason),
    };
    // Used for this press alone. What the browser posts here is never stored.
    let card = form.payment_method.as_str();
    // Outside the transaction below, because it may call Stripe.
    let customer = match customer_for(route, &settings.secret, &mine, card).await {
        Ok(Some(customer)) => customer,
        Ok(None) => return Json(said("try_later", CARD_OFF_REPLY, None)).into_response(),
        Err(reason) => return failed(reason),
    };
    let attempt = Attempt {
        terms,
        id,
        card,
        save: form.save_card == "yes",
        free_preview: form.free_preview,
        now,
        customer,
        code_passed,
    };
    match pressed(route, settings, &mine, attempt).await {
        Ok(reply) => Json(reply).into_response(),
        Err(reason) => failed(reason),
    }
}

/// Makes sure the business has a Stripe customer, before the press's transaction opens. One is
/// needed when the press carries a card or the business still owes the current card authorization,
/// which is stored against a customer. `None` when the authorization is owed and Stripe failed:
/// nothing is charged and the page says to try later. Otherwise, whether a card press has its
/// customer (FEE-014, FEE-015, FEE-036).
async fn customer_for<S, R>(
    route: &ConfirmRoute<S, R>,
    secret: &SecretString,
    mine: &Mine,
    card: &str,
) -> Result<Option<bool>, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let hooks = &route.hooks;
    let paid = card.starts_with("pm_");
    let mut db = hooks.pool.acquire().await.map_err(database())?;
    let checked = fee_terms_accepted(&mut db, mine.fee.business, mine.pick).await;
    drop(db);
    let owed = matches!(checked, Err(ConfirmError::NewAuthorizationNeeded));
    if !owed && !paid {
        return Ok(Some(false));
    }
    let made = ensure_customer(&hooks.pool, &hooks.stripe, secret, mine.fee.business).await;
    let made = made.is_ok();
    Ok((made || !owed).then_some(paid && made))
}

/// The press after the checks above, in one transaction up to the charge. In order: the pick still
/// waits and is not paused (CON-029); the code proof is used up (SEC-027); the fee terms are
/// accepted, and a fee-mode switch ends the pick (FEE-007, FEE-015); license and account are
/// checked again, and a refusal ends the pick (PICK-020); the accepted terms are recorded
/// (TERMS-033); then the $0 decision or the charge.
async fn pressed<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> Result<PressReply, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let now = attempt.now;
    let mut tx = route.hooks.pool.begin().await.map_err(database())?;
    let at = waiting(&mut tx, mine).await?;
    // Not waiting, or paused: say where the last attempt stands and change nothing.
    let Some((job, false)) = at else {
        let reply = attempt_state(&mut tx, mine.pick, (at, now)).await?;
        tx.rollback().await.map_err(database())?;
        return Ok(reply);
    };
    if !consume_press_code(
        &mut tx,
        mine,
        attempt.code_passed,
        route.hooks.clock.real_now(),
    )
    .await
    .map_err(|_| ConfirmFailure::Code)?
    {
        return Ok(said("ended", CODE_LINE, None));
    }
    // Fee terms first: a changed fee mode ends the pick before any acceptance is stored.
    match authorized(&mut tx, mine, now).await {
        Ok(()) => {}
        Err(ConfirmError::FeeModeChanged) => return fee_terms_changed(tx, mine, job, now).await,
        Err(_) => return Err(ConfirmFailure::Terms),
    }
    // A lapsed license or suspended account ends the pick here, before any money moves.
    let mut tx = match recheck(tx, pressed_of(mine, job, now))
        .await
        .map_err(|()| ConfirmFailure::Pick)?
    {
        Ok(tx) => tx,
        Err(outcome) => return Ok(press_reply(&outcome, Uuid::new_v4(), None)),
    };
    let people = (mine.fee.business.0, mine.who.member());
    let stored = record_confirm_terms(&mut tx, people, mine.pick, attempt.terms, now).await;
    stored.map_err(|_| ConfirmFailure::Terms)?;
    decide_and_pay(route, settings, mine, tx, attempt).await
}

/// Whether the business has accepted the fee terms, paid or $0. When only the card authorization is
/// missing, this press accepts it: the page shows [`AUTHORIZATION_TEXT`] above its button. The
/// acceptance is stored in the press's own transaction and checked again (FEE-007, FEE-015,
/// FEE-036).
async fn authorized(
    tx: &mut PgConnection,
    mine: &Mine,
    now: Timestamp,
) -> Result<(), ConfirmError> {
    let (business, pick) = (mine.fee.business, mine.pick);
    match fee_terms_accepted(tx, business, pick).await {
        Err(ConfirmError::NewAuthorizationNeeded) => {}
        other => return other.map(|_| ()),
    }
    let terms = fee_terms_in_force(tx).await;
    let terms = terms.map_err(|_| ConfirmError::Database)?;
    let accepted = accept_authorization(tx, business, terms, AUTHORIZATION_TEXT, now).await;
    accepted.map_err(|_| ConfirmError::Database)?;
    let again = fee_terms_accepted(tx, business, pick).await;
    again.map(|_| ()).map_err(|_| ConfirmError::Database)
}

/// The reply when `confirm_moves::press_move` stopped the press: no card, charges paused (OPS-024),
/// no Stripe customer, or a job that moved on.
pub(super) fn stopped(stop: Stop) -> PressReply {
    let outcome = match stop {
        Stop::NoCard => return said("declined", NO_CARD_LINE, None),
        Stop::Paused => ChargeOutcome::Paused,
        Stop::NoCustomer => ChargeOutcome::StripeDown,
        Stop::Ended => ChargeOutcome::MovedOn,
    };
    press_reply(&outcome, Uuid::new_v4(), None)
}

/// Ends the pick with no fee because the fee mode changed after it, and charges nothing. The
/// homeowner is texted when no backup takes the job. If the pick had already ended, the attempt's
/// state is answered instead (PICK-046, PICK-050).
async fn fee_terms_changed(
    mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
    mine: &Mine,
    job: Uuid,
    now: Timestamp,
) -> Result<PressReply, ConfirmFailure> {
    let by = (Actor::Business(mine.fee.business.0), now);
    let ended = end_for_fee_terms(&mut tx, (mine.pick, job), false, by).await;
    if matches!(ended.map_err(|_| ConfirmFailure::Pick)?, Backup::Done) {
        let reply = attempt_state(&mut tx, mine.pick, (Some((job, false)), now)).await?;
        tx.rollback().await.map_err(database())?;
        return Ok(reply);
    }
    tx.commit().await.map_err(database())?;
    Ok(said("ended", FEE_TERMS_ENDED, None))
}

/// Ends the PaymentIntent that showing the page opened, when the press turns out to be $0. No
/// Stripe call is needed: it is unconfirmed and holds no money. `false` when a charge may still
/// succeed; the caller then rolls the $0 decision back, so no pick is both charged and free
/// (FEE-010, FEE-013, FEE-016, PICK-022).
async fn intent_ended(
    tx: &mut PgConnection,
    pick: Uuid,
    now: Timestamp,
) -> Result<bool, ConfirmFailure> {
    let ended = end_intent_unless_charging(tx, pick, now).await;
    ended.map_err(|_| ConfirmFailure::Pick)
}

/// Decides between $0 and the charge, then does it. The $0 decision, the end of any open
/// PaymentIntent and the job's move to Payment pending commit together. After the commit a $0 pick
/// is released once, and a paid one goes to [`charge`] (FEE-010 to FEE-013, FEE-016, FEE-045,
/// PICK-022, JOB-014, OPS-024).
async fn decide_and_pay<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
    attempt: Attempt<'_>,
) -> Result<PressReply, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let jobs = her_jobs(&mut tx, mine.fee.job).await?;
    let pick = confirmed(mine, &jobs);
    let decided = decide_at_confirm(&mut tx, &settings.secret, pick, Some(settings.launch)).await;
    let paid = match decided {
        Ok(ConfirmFee::NoFee(_)) => None,
        // A card entered to save on a $0 page is not a paid confirmation.
        Ok(ConfirmFee::Charge) if attempt.free_preview => return Ok(review_fee()),
        Ok(ConfirmFee::Charge) => Some((attempt.card, attempt.customer)),
        Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => return Ok(review_fee()),
        Err(_) => return Err(ConfirmFailure::Terms),
    };
    // $0, but an earlier charge may still go through: undo the $0 decision and say so.
    if paid.is_none() && !intent_ended(&mut tx, mine.pick, attempt.now).await? {
        let reply = attempt_state(&mut tx, mine.pick, (None, attempt.now)).await?;
        tx.rollback().await.map_err(database())?;
        return Ok(reply);
    }
    let pressed = pressed_of(mine, mine.fee.job, attempt.now);
    // Commits the press and moves the job to Payment pending, unless no charge will be attempted.
    if let Some(stop) = press_move(tx, &route.hooks.pool, pressed, paid)
        .await
        .map_err(|()| ConfirmFailure::Pick)?
    {
        return Ok(stopped(stop));
    }
    if paid.is_some() {
        return charge(route, settings, mine, attempt).await;
    }
    let mut db = route.hooks.pool.acquire().await.map_err(database())?;
    let released = release_no_fee(&mut db, &route.hooks.sink, pick).await;
    released.map_err(|_| ConfirmFailure::Payment)?;
    drop(db);
    let (plan, saved) = plan_and_save_unpaid(route, settings, mine, attempt).await;
    let reply = said("confirmed", CONFIRMED_LINE, Some(PORTAL_LINK));
    Ok(with_save(reply, plan, saved))
}
