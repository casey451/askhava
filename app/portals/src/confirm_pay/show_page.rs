//! Answers a request to see the Confirm page, gathering what the page needs.
//!
//! `load` answers the `GET`, `page` puts the page together, and `card_section` decides between the
//! card form, a $0 Confirm and a line saying why cards are off. The first `GET` also opens the
//! pick's one PaymentIntent.
//! Never break: nothing here confirms a charge, and showing the page again after "Text me a code"
//! opens no PaymentIntent.
//! Requirements: CON-029, FEE-010, FEE-013, FEE-047, OPS-037, PICK-021, SEC-012, SEC-027.

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::header::VARY;
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{Html, IntoResponse, Response};
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_jobs::api::job_number;
use laftly_payments::api::{
    FreeWinError, IntentStripe, ReleaseSink, Waiver, ensure_customer, fee_terms_in_force,
    open_intent,
};
use laftly_picks::api::{FeeShown, fee_shown};
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::access::{CodeStep, Mine, confirm_code_needed, failed, mine, open_confirm_page};
use super::fee_inputs::{confirmed, her_jobs, press_of, shown_fee};
use super::fee_words::FeeWords;
use super::job_answers::bank_answer_pairs;
use super::page_view::{ConfirmFacts, NoFee, PageTerms, moved_on_page, render_page};
use super::pick_state::{moved_on_line, state_json, waiting, wants_json};
use super::routes::{ConfirmRoute, Served};
use super::stripe_calls::ConfirmSettings;
use super::wording::{CARD_OFF_LINE, FEE_TERMS_LINE};
use super::{ConfirmFailure, database};
use crate::confirm_waiver::{ConfirmFee, ConfirmWaiverError, decide_at_confirm};
use crate::security::{RequestSite as Site, StripeConfirmCsp};
use crate::session::csrf_token;

/// `GET` [`CONFIRM_ROUTE`] (PICK-021, CON-029, FEE-047, OPS-037): the page, or with
/// `Accept: application/json` the attempt's state, which opens nothing and stores nothing.
pub(super) async fn load<S, R>(
    State(served): State<Served<S, R>>,
    jar: CookieJar,
    headers: HeaderMap,
    Extension(site): Extension<Site>,
    Path(pick): Path<String>,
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
    let answer = if wants_json(&headers) {
        state_json(&route.hooks.pool, &mine, now).await
    } else {
        page(&served, &mine, &jar, now, Visit::OPENING).await
    };
    let mut response = answer.unwrap_or_else(failed);
    response
        .headers_mut()
        .insert(VARY, HeaderValue::from_static("accept"));
    response
}

/// What the page shows beside the facts: the line in place of the card section and a waiver.
type Shown = (Option<&'static str>, Option<NoFee>);

/// One showing of the page: whether it is the `GET`, which stamps the opening and opens
/// the PaymentIntent, and the last "Text me a code" line for the code step.
#[derive(Clone, Copy)]
pub(super) struct Visit {
    opening: bool,
    sent: Option<&'static str>,
}

impl Visit {
    /// The `GET`: it stamps and opens, and no code was asked for yet.
    pub(super) const OPENING: Self = Self {
        opening: true,
        sent: None,
    };
}

impl Visit {
    pub(super) fn after_code(sent: Option<&'static str>) -> Self {
        Self {
            opening: false,
            sent,
        }
    }
}

/// The page for `mine` (PICK-021, CON-029, OPS-037, SEC-027): on the `GET` a waiting pick stamps
/// the pick notice's first opening; a paused one gets the refusal; one that moved on shows only
/// where it stands, with no fee and no form; the code step shows whenever [`confirm_code_needed`] says a code is owed.
pub(super) async fn page<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    jar: &CookieJar,
    now: Timestamp,
    visit: Visit,
) -> Result<Response, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let (route, terms) = (&served.route, served.terms.ok_or(ConfirmFailure::Terms)?);
    let mut tx = route.hooks.pool.begin().await.map_err(database())?;
    let at = waiting(&mut tx, mine).await?;
    let Some(at) = at else {
        let line = moved_on_line(&mut tx, mine.pick, now).await?;
        let number = job_number(&mut tx, mine.fee.job)
            .await
            .map_err(|_| ConfirmFailure::Pick)?;
        tx.rollback().await.map_err(database())?;
        let html = moved_on_page(number, line).map_err(|_| ConfirmFailure::Page)?;
        return Ok(Html(html).into_response());
    };
    // Two cases left: waiting (stamp the opening, choose the card section) or paused.
    let (shown, paused) = match at {
        (job, false) => {
            if visit.opening {
                let member = mine.who.member();
                let opened = open_confirm_page(&mut tx, (mine.fee.business.0, job, member), now);
                opened.await.map_err(|_| ConfirmFailure::Pick)?;
            }
            tx.commit().await.map_err(database())?;
            (card_section(route, mine, now, visit.opening).await?, false)
        }
        (_, true) => {
            // Ends the job's lock and gives the connection back before the next one.
            tx.rollback().await.map_err(database())?;
            ((None, None), true)
        }
    };
    let mut db = route.hooks.pool.acquire().await.map_err(database())?;
    let number = job_number(&mut db, mine.fee.job)
        .await
        .map_err(|_| ConfirmFailure::Pick)?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    let code = owed.map_err(|_| ConfirmFailure::Code)?.then_some(CodeStep {
        line: visit.sent,
        error: None,
    });
    let key = route.settings.as_ref().map(|s| s.publishable_key.clone());
    let csrf = csrf_token(jar).ok_or(ConfirmFailure::Page)?;
    let csrf_key = (csrf, key.unwrap_or_default(), PageTerms::from(terms));
    let answers = bank_answer_pairs(&mut db, mine.fee.job).await;
    let fee = fee_shown(&mut db, mine.pick, &mine.fee).await;
    let read = (
        answers.map_err(|_| ConfirmFailure::Pick)?,
        fee.map_err(|_| ConfirmFailure::Terms)?,
    );
    served_page(mine, (number, paused, code), shown, csrf_key, read)
}

/// Renders the served page with the Confirm route's CSP marker (SEC-012).
fn served_page(
    mine: &Mine,
    (job_number, paused, code): (i64, bool, Option<CodeStep>),
    (card_off, waived): Shown,
    (csrf, stripe_key, terms): (String, String, PageTerms),
    (answers, fee): (Vec<(String, String)>, FeeShown),
) -> Result<Response, ConfirmFailure> {
    let facts = ConfirmFacts {
        pick: mine.pick,
        job_number,
        fee: shown_fee(&mine.fee),
        waived,
        terms_version: mine.fee.terms_version,
        paused,
        press: Uuid::new_v4(),
        csrf,
        stripe_key,
    };
    let words = FeeWords::new(&fee, facts.fee);
    let html = render_page((&facts, terms), (code, words), card_off, &answers)
        .map_err(|_| ConfirmFailure::Page)?;
    Ok((StripeConfirmCsp, Html(html)).into_response())
}

/// What goes in the card section, and the $0 decision as it stands now. A line replaces the card
/// form when the fee mode changed since the pick, when there are no card settings, or when Stripe
/// can't be reached. Only `opening` (the `GET`) opens the PaymentIntent (FEE-047).
async fn card_section<S, R>(
    route: &ConfirmRoute<S, R>,
    mine: &Mine,
    now: Timestamp,
    opening: bool,
) -> Result<Shown, ConfirmFailure>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let pool = &route.hooks.pool;
    let mut db = pool.acquire().await.map_err(database())?;
    let terms = fee_terms_in_force(&mut db)
        .await
        .map_err(|_| ConfirmFailure::Terms)?;
    let emergency = laftly_jobs::api::current(&mut db, mine.fee.job)
        .await
        .map_err(|_| ConfirmFailure::Pick)?
        .emergency;
    drop(db);
    if terms.mode() != mine.fee.mode {
        return Ok((Some(FEE_TERMS_LINE), None));
    }
    let Some(settings) = &route.settings else {
        return Ok((Some(CARD_OFF_LINE), None));
    };
    // What a press would decide now. The press decides again, so this only shapes the page.
    let waived = waiver_now(pool, mine, settings).await?;
    if waived.is_some() || !mine.fee.charged || !opening {
        return Ok((None, waived));
    }
    // No card yet: this press only names the pick and the amount for the PaymentIntent.
    let press = press_of(mine, "", Uuid::nil(), emergency).ok_or(ConfirmFailure::Terms)?;
    let (stripe, secret) = (&route.hooks.stripe, &settings.secret);
    let opened = match ensure_customer(pool, stripe, secret, mine.fee.business).await {
        Ok(_) => open_intent(pool, stripe, secret, &press, now).await.is_ok(),
        Err(_) => false,
    };
    let ended = laftly_picks::api::finish_confirm_open(pool, mine.pick, now)
        .await
        .map_err(|_| ConfirmFailure::Pick)?;
    if ended {
        // The transaction already committed a retry. Never hold its locks across a provider call.
        let payload = serde_json::json!({"pick": mine.pick});
        if laftly_picks::api::run_ended_open(pool, stripe, secret, &payload)
            .await
            .is_err()
        {
            tracing::warn!("ended Confirm payment awaits cleanup");
        }
    }
    Ok((
        if opened && !ended {
            None
        } else {
            Some(CARD_OFF_LINE)
        },
        None,
    ))
}

/// FEE-010, FEE-013: the waiver a press would record now, decided in a rolled-back transaction.
async fn waiver_now(
    pool: &PgPool,
    mine: &Mine,
    settings: &ConfirmSettings,
) -> Result<Option<NoFee>, ConfirmFailure> {
    let mut tx = pool.begin().await.map_err(database())?;
    let jobs = her_jobs(&mut tx, mine.fee.job).await?;
    let decided = decide_at_confirm(
        &mut tx,
        &settings.secret,
        confirmed(mine, &jobs),
        Some(settings.launch),
    );
    // Only a look: any $0 row it wrote is rolled back on the next line.
    let decided = decided.await;
    tx.rollback().await.map_err(database())?;
    Ok(match decided {
        Ok(ConfirmFee::NoFee(Waiver::FreeFirstWin { .. })) => Some(NoFee::FreeFirstWin),
        Ok(ConfirmFee::NoFee(Waiver::Repeat(_))) => Some(NoFee::RepeatCustomer),
        Ok(_) | Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => None,
        Err(_) => return Err(ConfirmFailure::Terms),
    })
}
