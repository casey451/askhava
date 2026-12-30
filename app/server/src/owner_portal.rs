//! Serves the owner's home and settings pages, and the switches that run the service.
//!
//! Each `POST` passes the same checks in the same order: not from another site, the form's token,
//! the owner's session, then a fresh code where the change needs one. Pausing needs no fresh code,
//! so it is quick in an emergency. A refused change shows its page again with the reason. The
//! release button only sends again a release that already stands; it never makes one. Record IDs
//! travel in the form body, never in a path. Never log a typed phone number.
//! Requirements: BIZ-012, BIZ-027, CALL-019, CALL-022, JOB-016, OPS-001, OPS-003, PICK-022,
//! PICK-023, SEC-006, SEC-034, SEC-042, SEC-043, SEC-048, TXT-035, TXT-039, TXT-043.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Extension, FromRef, MatchedPath, State};
use axum::http::StatusCode;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use jiff::Timestamp;
use laftly_core::api::{Clock, SystemClock};
use laftly_portals::api::{
    BridgeForm, ChangeForm, CookieJar, CsrfField, CsrfForm, OWNER_ALERT_ACK_ROUTE,
    OWNER_AWAY_ROUTE, OWNER_BANNER_ROUTE, OWNER_BRIDGE_ROUTE, OWNER_CATEGORY_ROUTE,
    OWNER_FEE_MODE_ROUTE, OWNER_HOME_ROUTE, OWNER_OPT_OUT_ROUTE, OWNER_PAUSE_ROUTE,
    OWNER_RELEASE_ROUTE, OWNER_SAFETY_CALL_ROUTE, OWNER_SETTINGS_ROUTE, OWNER_SPANISH_ROUTE,
    OWNER_STRIPE_ANSWER_ROUTE, OWNER_TEXTING_ROUTE, OptOutForm, OwnerPrincipal, OwnerToolError,
    ReleaseForm, ReleaseScreen, SafetyCallForm, SettingsError, SettingsNotice, SpanishForm,
    StripeAnswerForm, SwitchInput, WebSecurity, apply_owner_change, csrf_token, no_store,
    owner_bridge_press, owner_file_stripe_answer, owner_home_page, owner_record_opt_out,
    owner_release_page, owner_release_resend, owner_safety_call, owner_settings_page_refused,
    owner_settings_page_with, owner_signed_out, owner_spanish, owner_switch_refused, parse_change,
    refuse_cross_site,
};
use laftly_portals::api::{
    BusinessTextingForm, OWNER_BUSINESS_TEXTING_ROUTE, owner_business_texting,
};
use laftly_portals::api::{
    CountRefused, OWNER_PROBLEM_COMPLAINT_ROUTE, OWNER_PROBLEM_REPORTS_ROUTE, PressRefused,
    count_problem_as_complaint, current_session, owner_problem_reports_page, problem_reports,
};
use laftly_privacy::api::{OwnerSessionProof, Vault};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::business_portal::see_other;
use crate::inbound_text::Webhooks;
use crate::owner_signin::{OwnerSite, note_owner_site, require_owner, stale_factor};

/// Where the opt-out's vault comes from: `main`'s own, else the Twilio webhooks', else none (the
/// opt-out then answers 500 and lists nothing).
#[derive(Clone)]
enum OwnerVault {
    None,
    Own(Arc<Vault>),
    Hooks(Arc<Webhooks>),
}

impl OwnerVault {
    fn get(&self) -> Option<&Vault> {
        match self {
            Self::None => None,
            Self::Own(vault) => Some(vault),
            Self::Hooks(hooks) => Some(&hooks.vault),
        }
    }
}

/// The owner tools' state.
#[derive(Clone)]
struct Tools {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    vault: OwnerVault,
    review_days: u32,
}

impl FromRef<Tools> for WebSecurity {
    fn from_ref(tools: &Tools) -> Self {
        tools.security.clone()
    }
}

/// A change form with its CSRF token; every field may be missing, so a bare CSRF post reaches the
/// CSRF and owner checks.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    change: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    to: String,
}

/// The bridge press with its CSRF token.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BridgeBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    alert: String,
    #[serde(default)]
    press: String,
}

/// The opt-out form with its CSRF token. No `Debug`: it holds a phone number (PRIV-016).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct OptOutBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    phone: String,
}

/// The Stripe-answer form with its CSRF token.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StripeBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    answered_on: String,
    #[serde(default)]
    reference: String,
    #[serde(default)]
    allows: String,
}

impl CsrfField for ChangeBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for BridgeBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for OptOutBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for StripeBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The safety voice call form with its CSRF token (CALL-019).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SafetyBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    approved_on: String,
    #[serde(default)]
    reference: String,
}

impl CsrfField for SafetyBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// Only replay typed values for a validation error, after the owner and factor checks.
async fn switch_answer(
    tools: &Tools,
    jar: &CookieJar,
    made: Result<SettingsNotice, OwnerToolError>,
    input: SwitchInput,
) -> Response {
    let notice = match made {
        Ok(done) if done.refused() => Some(done),
        Ok(done) => {
            return page_answer(tools, jar, (Page::Settings, Some(done)), StatusCode::OK).await;
        }
        Err(OwnerToolError::Refused) => None,
        Err(error) => return not_made(tools, jar, &error, (Page::Settings, None)).await,
    };
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    match owner_switch_refused(&mut db, &csrf, notice, input).await {
        Ok(html) => (StatusCode::BAD_REQUEST, Html(html)).into_response(),
        Err(_) => failed("owner page"),
    }
}

/// The "Spanish conversations" form with its CSRF token (TXT-039, TXT-043).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanishBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    reviewed_on: String,
    #[serde(default)]
    reviewer: String,
    #[serde(default)]
    versions: String,
    #[serde(default)]
    note_on: String,
    #[serde(default)]
    note_reference: String,
    #[serde(default)]
    sample: String,
}

impl CsrfField for SpanishBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The business texting form with its CSRF token (TXT-035).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BusinessBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    answered_on: String,
    #[serde(default)]
    reference: String,
    #[serde(default)]
    answer: String,
    #[serde(default)]
    allowed: String,
    #[serde(default)]
    campaign_reference: String,
}

impl CsrfField for BusinessBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The release press with its CSRF token.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    job: String,
    #[serde(default)]
    press: String,
}

impl CsrfField for ReleaseBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The "Count as a complaint" press with its
/// CSRF token; the alert ID and kind in the body.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ProblemBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    alert: String,
    #[serde(default)]
    kind: String,
}

impl CsrfField for ProblemBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// Which owner page a refusal shows again.
#[derive(Clone, Copy)]
enum Page {
    Home,
    Settings,
}

/// The routes `build_router` merges: `main`'s own `vault`, else the Twilio webhooks' vault, for
/// the opt-out (CON-035); `review_days` is the checked BIZ-027 sign-up setting.
pub fn routes(
    pool: PgPool,
    vault: Option<Arc<Vault>>,
    webhooks: Option<&Arc<Webhooks>>,
    review_days: u32,
) -> Router {
    let vault = match (vault, webhooks) {
        (Some(vault), _) => OwnerVault::Own(vault),
        (None, Some(hooks)) => OwnerVault::Hooks(Arc::clone(hooks)),
        (None, None) => OwnerVault::None,
    };
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Tools {
        pool,
        clock,
        security: security.clone(),
        vault,
        review_days,
    };
    Router::new()
        .route(OWNER_HOME_ROUTE, get(home))
        .route(OWNER_SETTINGS_ROUTE, get(settings))
        .route(OWNER_AWAY_ROUTE, post(save_away))
        .route(OWNER_PAUSE_ROUTE, post(change))
        .route(OWNER_FEE_MODE_ROUTE, post(change))
        .route(OWNER_CATEGORY_ROUTE, post(change))
        .route(OWNER_TEXTING_ROUTE, post(change))
        .route(OWNER_BANNER_ROUTE, post(change))
        .route(OWNER_ALERT_ACK_ROUTE, post(change))
        .route(OWNER_BRIDGE_ROUTE, post(bridge))
        .route(OWNER_OPT_OUT_ROUTE, post(opt_out))
        .route(OWNER_STRIPE_ANSWER_ROUTE, post(stripe_answer))
        .route(OWNER_SAFETY_CALL_ROUTE, post(safety_call))
        .route(OWNER_SPANISH_ROUTE, post(spanish))
        .route(OWNER_BUSINESS_TEXTING_ROUTE, post(business_texting))
        .route(OWNER_RELEASE_ROUTE, get(release_page).post(release_press))
        .route(OWNER_PROBLEM_REPORTS_ROUTE, get(problem_page))
        .route(OWNER_PROBLEM_COMPLAINT_ROUTE, post(problem_press))
        .route_layer(from_fn(note_owner_site))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store))
}

/// A failed read or render: a bare 500, logged once here without values.
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "owner tools failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// The live owner at `now`, else the owner door's answer (SEC-005, SEC-006, SEC-048).
async fn owner(
    tools: &Tools,
    jar: &CookieJar,
    site: &OwnerSite,
) -> Result<(OwnerPrincipal, Timestamp), Box<Response>> {
    let now = tools.clock.now();
    let principal = require_owner(&tools.pool, jar, site, now).await?;
    Ok((principal, now))
}

/// `page` for the owner's `jar` at `now`, with `notice` on the settings page, answering `status`
/// (OPS-003, OPS-035, CON-024, BIZ-027, LIC-002; reads only).
async fn page_answer(
    tools: &Tools,
    jar: &CookieJar,
    (page, notice): (Page, Option<SettingsNotice>),
    status: StatusCode,
) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let now = tools.clock.now();
    let built = match page {
        Page::Home => owner_home_page(&mut db, &csrf, tools.review_days, now).await,
        Page::Settings => owner_settings_page_with(&mut db, &csrf, notice).await,
    };
    match built {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("owner page"),
    }
}

/// The answer to a change `portals` did not make (SEC-043): a stale factor is a 401 with
/// the step-up form (its `authz_denied` event already recorded by `portals`), a refusal a 400 with
/// `page` again, a database failure a 500. None links to the sign-in page. The caller gives its
/// connection back first, since the page takes its own. A refusal with `kept`
/// shows the settings page's A11Y-030 error form, the typed values kept and never logged.
async fn not_made(
    tools: &Tools,
    jar: &CookieJar,
    error: &OwnerToolError,
    (page, kept): (Page, Option<&SettingsError>),
) -> Response {
    match error {
        OwnerToolError::NeedsFreshFactor => stale_factor(&tools.pool, jar, tools.clock.now()).await,
        OwnerToolError::Refused => match kept {
            Some(kept) => settings_refused(tools, jar, kept).await,
            None => page_answer(tools, jar, (page, None), StatusCode::BAD_REQUEST).await,
        },
        OwnerToolError::Database => failed("owner change"),
    }
}

/// A11Y-030: the settings page for a refused opt-out or Stripe answer, a 400 naming the
/// field `kept` names, its typed values kept.
async fn settings_refused(tools: &Tools, jar: &CookieJar, kept: &SettingsError) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    match owner_settings_page_refused(&mut db, &csrf, kept).await {
        Ok(html) => (StatusCode::BAD_REQUEST, Html(html)).into_response(),
        Err(_) => failed("owner page"),
    }
}

/// `GET` [`OWNER_HOME_ROUTE`]: the owner home, for the owner only (SEC-006, SEC-034, OPS-001,
/// OPS-003, BIZ-027).
async fn home(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    if let Err(refused) = owner(&tools, &jar, &site).await {
        return *refused;
    }
    page_answer(&tools, &jar, (Page::Home, None), StatusCode::OK).await
}

mod controls;
use controls::{
    bridge, business_texting, change, opt_out, release_page, release_press, safety_call, settings,
    spanish, stripe_answer,
};

/// The owner session's read proof (SEC-046), else the owner door's signed-out answer.
async fn session_proof(
    db: &mut PgConnection,
    jar: &CookieJar,
    now: Timestamp,
) -> Result<OwnerSessionProof, Box<Response>> {
    match current_session(db, jar, now).await {
        Ok(session) => session
            .and_then(|s| s.owner_proof(crate::session_minter()))
            .ok_or_else(|| Box::new(owner_signed_out())),
        Err(_) => Err(Box::new(failed("owner session"))),
    }
}

/// The problem reports page at `now`: with `refused`'s summary a 400, else a 200 (JOB-016,
/// PRIV-006, SEC-046; reads only, through the session's owner proof).
async fn reports_answer(
    tools: &Tools,
    jar: &CookieJar,
    now: Timestamp,
    refused: Option<PressRefused<'_>>,
) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let proof = match session_proof(&mut db, jar, now).await {
        Ok(proof) => proof,
        Err(refused) => return *refused,
    };
    let Ok(reports) = problem_reports(&mut db, &proof, now).await else {
        return failed("problem reports");
    };
    let status = if refused.is_some() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    match owner_problem_reports_page(&csrf, &reports, refused) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("problem reports page"),
    }
}

/// `GET` [`OWNER_PROBLEM_REPORTS_ROUTE`]: the last 30 days' PROBLEM reports, for the owner only,
/// with no fresh factor (SEC-043 does not list it; JOB-016, SEC-006, PRIV-006).
async fn problem_page(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    let now = match owner(&tools, &jar, &site).await {
        Ok((_, now)) => now,
        Err(refused) => return *refused,
    };
    reports_answer(&tools, &jar, now, None).await
}

/// `POST` [`OWNER_PROBLEM_COMPLAINT_ROUTE`] (JOB-016, BIZ-012, SEC-006): counts the
/// posted alert's PROBLEM report as one complaint of the posted kind through `portals`'
/// `count_problem_as_complaint` (which writes the audit row), then a 303 to the list, a second
/// press too. A refusal records nothing and shows the list again with its line.
async fn problem_press(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<ProblemBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let alert = Uuid::parse_str(body.alert.trim()).ok();
    let refused = |why| PressRefused {
        why,
        alert,
        kind: &body.kind,
    };
    let Some(id) = alert else {
        return reports_answer(&tools, &jar, now, Some(refused(CountRefused::NotProblem))).await;
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let proof = match session_proof(&mut db, &jar, now).await {
        Ok(proof) => proof,
        Err(refused) => return *refused,
    };
    let press = (id, body.kind.as_str());
    let counted =
        count_problem_as_complaint(&mut db, &proof, press, (principal.owner(), now)).await;
    drop(db);
    match counted {
        Ok(_) => see_other(OWNER_PROBLEM_REPORTS_ROUTE),
        Err(CountRefused::Database) => failed("problem complaint"),
        Err(why) => reports_answer(&tools, &jar, now, Some(refused(why))).await,
    }
}

/// OPS-026: only an explicit empty field clears a saved date.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AwayBody {
    #[serde(default)]
    csrf: String,
    until: Option<String>,
}

impl CsrfField for AwayBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// OPS-026, SEC-043: show the saved date or point to the invalid field.
async fn save_away(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<AwayBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Some(until) = body.until else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let made = laftly_portals::api::owner_away(&mut db, &principal, &until, now).await;
    drop(db);
    match made {
        Ok(notice) => {
            let status = if notice.refused() {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::OK
            };
            page_answer(&tools, &jar, (Page::Settings, Some(notice)), status).await
        }
        Err(error) => not_made(&tools, &jar, &error, (Page::Settings, None)).await,
    }
}

#[cfg(test)]
mod tests {
    //! SEC-010: each owner form refuses a field its served page does not post.

    use super::*;
    use crate::owner_tools::tests::{check, parses};

    /// SEC-010: the change, bridge, opt-out, Stripe, safety, Spanish, business texting, release
    /// and problem-complaint forms take their served names (`owner_home.html`,
    /// `owner_settings.html`, `owner_release.html`, `owner_problem_reports.html`) and refuse an
    /// unknown one.
    #[test]
    fn each_owner_form_refuses_an_unknown_field() {
        check(&[
            (parses::<ChangeBody>, &["csrf", "change", "target", "to"]),
            (parses::<BridgeBody>, &["csrf", "alert", "press"]),
            (parses::<AwayBody>, &["csrf", "until"]),
            (parses::<OptOutBody>, &["csrf", "phone"]),
            (
                parses::<StripeBody>,
                &["csrf", "answered_on", "reference", "allows"],
            ),
            (
                parses::<SafetyBody>,
                &["csrf", "to", "approved_on", "reference"],
            ),
            (
                parses::<SpanishBody>,
                &[
                    "csrf",
                    "to",
                    "reviewed_on",
                    "reviewer",
                    "versions",
                    "note_on",
                    "note_reference",
                    "sample",
                ],
            ),
            (
                parses::<BusinessBody>,
                &[
                    "csrf",
                    "to",
                    "answered_on",
                    "reference",
                    "answer",
                    "allowed",
                    "campaign_reference",
                ],
            ),
            (parses::<ReleaseBody>, &["csrf", "press", "job"]),
            (parses::<ProblemBody>, &["csrf", "alert", "kind"]),
        ]);
    }
}
