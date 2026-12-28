//! Serves the buttons in business emails: `/b/a/{kind}/{object}/{token}`.
//!
//! A `GET` only reads: mail scanners open links, so opening one must never use it up. A `POST` uses
//! the link and does its action in one transaction, so a refusal leaves the link unused. Quote and
//! Hold act by the link alone, Confirm asks for a code when its person isn't signed in, and the
//! rest need that person's own session. An ended link, another person's link and a wrong ID all get
//! the same 404. Not connected yet: no email carries the Hold, Away, Busy and Pause links (see
//! `docs/status.md`).
//! Requirements: A11Y-030, BIZ-010, BIZ-028, BIZ-032, BIZ-033, BIZ-034, BIZ-038, BIZ-049, CALL-011,
//! CALL-012, PICK-007, PICK-039, PICK-040, PICK-043, PICK-052, PICK-057, SEC-004, SEC-014, SEC-025,
//! SEC-026, SEC-027, SEC-034, SEC-038, SEC-042, SEC-048.

use std::io;
use std::net::IpAddr;
use std::sync::Arc;

use laftly_adapters::api::{TwilioConfig, twilio_clients};

use axum::extract::{FromRef, Path, Request, State};
use axum::http::StatusCode;
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Extension, Router};
use jiff::Timestamp;
use laftly_businesses::api::{
    Acting, BusinessesError, Roles, TeamError, approve_phone, capabilities, pause_self,
    resume_self, set_away, set_busy, sign_in_lines, waiting_phones,
};
use laftly_calls::api::{LinkAction, link_by_action};
use laftly_core::api::{Clock, Environment, Settings, SystemClock, arizona_time};
use laftly_intake::api::{Admission, LimitError};
use laftly_jobs::api::{job_facts, job_number};
use laftly_payments::api::{JobCodes, JobFeeFacts, receipt_for, resolve_fee_facts};
use laftly_picks::api::{
    HoldAsk, PicksError, TimeRefusal, WindowRules, away_for, hold_allowed, hold_ask, hold_pick,
};
use laftly_portals::api::SensitiveChange;
use laftly_portals::api::{
    ACTION_ROUTE, ActionFacts, ActionGrant, ActionKind, ActionLinkError, ActionTarget, AwayForm,
    ChargeAsked, CookieJar, CsrfField, CsrfForm, FactsForm, LargestWarning, NotAFitChoice,
    PriceForm, QuoteFormFacts, SIGNIN_ROUTE, UseBy, WHY_CHARGED_ROUTE, WebSecurity, action_page,
    admit_quote, ask_about_charge, away_hours, away_page, business_principal, busy_days,
    busy_until_line, charge_answer, charge_reply_line, csrf_token, ensure_pre_session, fee_rule,
    job_details_page_choice, largest_job_warning, not_a_fit_action, open_action_link, parse_facts,
    prefill, quote_form_page_with_answers, quote_link_target, refuse_cross_site,
    scheduled_fee_lines, security_event_client, session_may, use_action_link,
};
use laftly_portals::api::{
    CodeAddress, CodeCheck, CodeFuture, CodeSent, CodeStep, CodeTo, ConfirmCodeProof, ConfirmCodes,
    PortalsError, VERIFY_DAILY_THRESHOLD, check_link_code, confirm_code_needed,
    confirm_link_code_page, confirm_link_session, consume_confirm_link_code, send_link_code,
};
use laftly_portals::api::{JobPageLinks, no_store};
use laftly_portals::api::{action_done_page, used_action_link};
use laftly_privacy::api::{BusinessPurpose, Vault, read_business_mailbox, read_staff_phone};
use laftly_quotes::api::{
    Bounce, NoteProblem, PageParts, Price, PriceFields, PriceProblem, QuoteForm, QuoteRules,
    Submitted, VisitSchedule, check_note, job_page, last_facts, parse_price, parse_quote,
    quote_rules, record_note_returned, record_quote_minutes, sent_card,
    submit_scheduled_quote_with_facts,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::business_signin::NoVerify;
use crate::business_signup::IdentityCodes;

mod fresh_code;

use fresh_code::{Fresh, fresh_person};

/// The Confirm link's Verify codes (SEC-004).
pub type LinkCodes = ConfirmCodes<IdentityCodes>;

/// The served action routes' state: the pool, the clock and the Confirm link's codes.
#[derive(Clone)]
struct Links {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    codes: Option<Arc<LinkCodes>>,
}

impl FromRef<Links> for WebSecurity {
    fn from_ref(links: &Links) -> Self {
        links.security.clone()
    }
}

/// The request's client address for the quote limit (SEC-014, SEC-040).
#[derive(Clone, Copy)]
struct Client(IpAddr);

/// What a handler answers when it cannot go on.
enum Stop {
    /// The one not-found answer: a bare 404 (SEC-025, SEC-037).
    NotFound,
    /// A store failed: a bare 500, logged once here.
    Failed,
}

impl IntoResponse for Stop {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND.into_response(),
            Self::Failed => {
                tracing::warn!("action link page failed");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
}

/// Any store error is [`Stop::Failed`].
fn failed<E>(_: E) -> Stop {
    Stop::Failed
}

/// A link error: an ended or refused link is not found, a store error failed.
fn link_stop(error: ActionLinkError) -> Stop {
    match error {
        ActionLinkError::Store(_) => Stop::Failed,
        ActionLinkError::NotAllowed | ActionLinkError::NoHold | ActionLinkError::Ended => {
            Stop::NotFound
        }
    }
}

/// The action routes over `pool`, timed by the system clock (BIZ-038, SEC-026, SEC-042).
pub fn routes(pool: PgPool) -> Router {
    routes_at(pool, Arc::new(SystemClock))
}

/// [`routes`] timed by `clock`: every `POST` past `refuse_cross_site`, every response `no-store`,
/// a refusal's 403 included (SEC-034).
pub fn routes_at(pool: PgPool, clock: Arc<dyn Clock>) -> Router {
    routes_with(pool, clock, None)
}

/// [`routes_at`] with the Confirm link's `codes`; `None` sends and checks no code, so a Confirm
/// link then acts only for its own person's live session (SEC-004, SEC-027).
pub fn routes_with(pool: PgPool, clock: Arc<dyn Clock>, codes: Option<LinkCodes>) -> Router {
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    Router::new()
        .route(ACTION_ROUTE, get(show).post(act))
        .with_state(Links {
            pool,
            clock,
            security: security.clone(),
            codes: codes.map(Arc::new),
        })
        .layer(from_fn(note_client))
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store))
}

/// Notes the client address the security events use (SEC-040), for `admit_quote`.
async fn note_client(mut request: Request, next: Next) -> Response {
    let ip = security_event_client(&request);
    request.extensions_mut().insert(Client(ip));
    next.run(request).await
}

/// The path's kind, object and token; an unknown kind or a bad object is not found.
fn target(
    (kind, object, token): (String, String, String),
) -> Result<(ActionKind, Uuid, String), Stop> {
    let kind = ActionKind::from_slug(&kind).ok_or(Stop::NotFound)?;
    let object = Uuid::parse_str(&object).map_err(|_| Stop::NotFound)?;
    Ok((kind, object, token))
}

/// Renders a page with the pre-session cookie set (SEC-042).
fn page(jar: CookieJar, html: Option<String>) -> Response {
    match html {
        Some(html) => (jar, Html(html)).into_response(),
        None => Stop::Failed.into_response(),
    }
}

/// `GET /b/a/{kind}/{object}/{token}` (SEC-026): shows the link's page and changes nothing.
async fn show(
    State(links): State<Links>,
    Path(raw): Path<(String, String, String)>,
    jar: CookieJar,
) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return Stop::Failed.into_response();
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    match read_page(&links, raw, &jar, &csrf).await {
        Ok(html) => page(jar, html),
        Err(stop) => stop.into_response(),
    }
}

/// The page a link opens, read in a transaction that is always rolled back.
async fn read_page(
    links: &Links,
    raw: (String, String, String),
    jar: &CookieJar,
    csrf: &str,
) -> Result<Option<String>, Stop> {
    let (kind, object, token) = target(raw)?;
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    open_action_link(&mut tx, (kind, object), &token, now)
        .await
        .map_err(link_stop)?;
    let html = if kind == ActionKind::Quote {
        let grant = use_action_link(&mut tx, (kind, object), &token, None, now).await;
        let business = grant.map_err(link_stop)?.business();
        let job = JobLink {
            job: object,
            business,
        };
        let form = read_form(&mut tx, job, false).await?;
        let fields = PriceFields::default();
        quote_form(&form, csrf, None, &price_form(form.rules, &fields, ""))
    } else {
        let at = (now, links.clock.real_now());
        let signed_in = session_check(&mut tx, (kind, object), &token, jar, at).await?;
        plain_page(kind, signed_in, csrf)
    };
    tx.rollback().await.map_err(failed)?;
    Ok(html)
}

/// A non-Quote kind's page at first render: the Away page with its hours field (BIZ-034), any
/// other kind's [`action_page`].
fn plain_page(kind: ActionKind, signed_in: bool, csrf: &str) -> Option<String> {
    let facts = ActionFacts {
        kind,
        job_number: "",
        ends_at: None,
        signed_in,
        days: None,
        csrf,
    };
    match kind {
        ActionKind::Away => away_page(&facts, away_form(None, None)).ok(),
        _ => action_page(&facts).ok(),
    }
}

/// BIZ-034: the Away form under the setting's limit, in whole hours, with a refused
/// submit's kept `hours` and `refused` reason.
fn away_form<'a>(hours: Option<&'a str>, refused: Option<&'a str>) -> AwayForm<'a> {
    AwayForm {
        max_hours: WindowRules::default().away_max_minutes / 60,
        hours,
        refused,
    }
}

/// Whether a business is signed in; for a session kind opened while one is, the link must be that
/// person's own (named by `use_action_link` in the caller's transaction, which the caller rolls
/// back), else not found. The session is read at `real` (`real_now()`), the link at `now` (SEC-004,
/// SEC-025).
async fn session_check(
    tx: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    jar: &CookieJar,
    (now, real): (Timestamp, Timestamp),
) -> Result<bool, Stop> {
    let principal = business_principal(tx, jar, real).await.map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(false);
    };
    if kind.use_by() == UseBy::Session {
        let grant = use_action_link(tx, (kind, object), token, None, now).await;
        if !grant.map_err(link_stop)?.same_person(&principal) {
            return Err(Stop::NotFound);
        }
    }
    Ok(true)
}

/// One Quote link's job and the business it was emailed to.
#[derive(Clone, Copy)]
struct JobLink {
    job: Uuid,
    business: Uuid,
}

/// What the quote form needs read: its rules and its facts (PICK-040, PICK-053, CARD-023).
struct ReadForm {
    rules: QuoteRules,
    facts: QuoteFormFacts,
    parts: PageParts,
    fees: Option<JobFeeFacts>,
    /// How the fee is set, shown while the form has no price (PICK-039).
    fee_rule: Option<String>,
}

/// The form's rules, counts and pre-fill for `link`; not found when the job has no rules for the
/// business, no sent card or no page for it (CARD-023, PICK-053).
async fn read_form(
    tx: &mut PgConnection,
    link: JobLink,
    certified: bool,
) -> Result<ReadForm, Stop> {
    let JobLink { job, business } = link;
    let rules = quote_rules(tx, job, business, certified)
        .await
        .map_err(failed)?;
    let rules = rules.ok_or(Stop::NotFound)?;
    let card = sent_card(tx, job)
        .await
        .map_err(failed)?
        .ok_or(Stop::NotFound)?;
    let parts = PageParts {
        card: card.card,
        answers: crate::job_answers::pairs(tx, job).await.map_err(failed)?,
        later: laftly_intake::api::later_details(tx, job)
            .await
            .map_err(failed)?,
    };
    let shown = job_page(tx, (job, business), &parts)
        .await
        .map_err(failed)?;
    let shown = shown.ok_or(Stop::NotFound)?;
    let number = job_number(tx, job).await.map_err(failed)?;
    let (fees, job_type) = fee_facts(tx, job).await?;
    let last = match job_type {
        Some(t) => last_facts(tx, business, &t).await.map_err(failed)?,
        None => None,
    };
    let facts = QuoteFormFacts {
        job_number: number.to_string(),
        sent: shown.sent(),
        quoted: shown.quoted(),
        fee_lines: Vec::new(),
        values: prefill(last.as_ref()),
        same_as_last: last.is_some(),
        read_back: None,
        problems: Vec::new(),
    };
    let fee_rule = fee_rule(rules.format, fees);
    Ok(ReadForm {
        rules,
        facts,
        parts,
        fees,
        fee_rule,
    })
}

/// The job's fee facts from its latest stored codes through `payments::api::resolve_fee_facts`
/// (none when unsettled), and its first job type (FEE-004, FEE-045).
async fn fee_facts(
    tx: &mut PgConnection,
    job: Uuid,
) -> Result<(Option<JobFeeFacts>, Option<String>), Stop> {
    let row = job_facts(tx, job).await.map_err(failed)?;
    let codes = row.as_ref().map(|r| JobCodes {
        category: &r.category,
        job_types: &r.job_types,
    });
    let fees = resolve_fee_facts(tx, codes).await.map_err(failed)?;
    Ok((fees, row.and_then(|r| r.job_types.into_iter().next())))
}

/// The introduction fee by job size lines for a parsed `price` on a job with settled fee facts;
/// none when the facts are unsettled or the price can't carry a fee yet. A diagnostic visit (or
/// hourly with no hours) is priced as one; a monthly price has a period (PICK-039, FEE-043).
fn fee_lines_for(
    fees: Option<JobFeeFacts>,
    price: &Price,
    schedule: Option<VisitSchedule>,
) -> Vec<String> {
    let Some(fees) = fees else {
        return Vec::new();
    };
    let diagnostic_visit = matches!(
        price,
        Price::VisitFee(_) | Price::Hourly { hours: None, .. }
    );
    let has_period = matches!(price, Price::Monthly { .. });
    scheduled_fee_lines(
        price,
        fees.period_job(diagnostic_visit, has_period),
        schedule,
    )
    .unwrap_or_default()
}

/// The price part for `rules`' format with the posted `fields` and `note`.
fn price_form<'a>(rules: QuoteRules, fields: &'a PriceFields, note: &'a str) -> PriceForm<'a> {
    PriceForm {
        format: rules.format,
        fields,
        note,
        problem: None,
        note_problem: None,
    }
}

/// The priced quote form, with the largest-job `warning` when one is due (BIZ-049).
fn quote_form(
    form: &ReadForm,
    csrf: &str,
    warning: Option<&LargestWarning>,
    price: &PriceForm<'_>,
) -> Option<String> {
    quote_form_page_with_answers(
        &form.facts,
        csrf,
        (warning, None),
        price,
        (&form.parts.answers, form.fee_rule.as_deref()),
    )
    .ok()
}

/// The quote form's posted fields (PICK-040, PICK-052, PICK-053, BIZ-049); every field optional,
/// so a missing one is the form's own error, never a 4xx. No `Debug`: the note is her business's
/// own words. Any name the quote and settings forms on `ACTION_ROUTE` do not
/// post is axum's own 4xx (SEC-010).
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Posted {
    csrf: String,
    trip_fee: String,
    parts: String,
    permit: String,
    may_change: String,
    visit_date: String,
    visit_part: String,
    spanish: String,
    minutes: String,
    amount: String,
    low: String,
    high: String,
    on_site: String,
    per: String,
    schedule: String,
    setup: String,
    tier1_name: String,
    tier1_price: String,
    tier2_name: String,
    tier2_price: String,
    tier3_name: String,
    tier3_price: String,
    notes: String,
    reviewed_fee: String,
    over_largest: String,
    certified: String,
    hours: String,
    days: String,
    /// The Confirm link's code field; absent on the first press and on "Text me a code".
    code: Option<String>,
    /// The quote form's hidden price format; the link's own job decides the format, so unread.
    #[serde(rename = "format")]
    _format: String,
    /// The auto-confirm tick, posted beside the quote; unread here.
    #[serde(rename = "auto_confirm")]
    _auto_confirm: String,
    /// The "Same as last time" button's value; unread here.
    #[serde(rename = "same")]
    _same: String,
}

impl CsrfField for Posted {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl Posted {
    /// The fact fields as `parse_facts` reads them.
    fn facts(&self) -> FactsForm {
        FactsForm {
            trip_fee: self.trip_fee.clone(),
            parts: self.parts.clone(),
            permit: self.permit.clone(),
            may_change: self.may_change.clone(),
            visit_date: self.visit_date.clone(),
            visit_part: self.visit_part.clone(),
            spanish: self.spanish.clone(),
            minutes: self.minutes.clone(),
        }
    }

    /// The price fields as `parse_price` reads them.
    fn price(&self) -> PriceFields {
        let tier = |name: &String, price: &String| (name.clone(), price.clone());
        PriceFields {
            amount: self.amount.clone(),
            low: self.low.clone(),
            high: self.high.clone(),
            on_site: self.on_site == "yes",
            per: self.per.clone(),
            schedule: self.schedule.clone(),
            setup: self.setup.clone(),
            tiers: [
                tier(&self.tier1_name, &self.tier1_price),
                tier(&self.tier2_name, &self.tier2_price),
                tier(&self.tier3_name, &self.tier3_price),
            ],
        }
    }
}

/// `POST /b/a/{kind}/{object}/{token}`: after the cross-site and CSRF checks, a Quote link acts
/// by the link alone, Pause, Resume and Ask about a charge with a business session,
/// Approve with the owner's session and a fresh step-up, Hold by the link alone,
/// Away and Busy with a business session, Confirm by [`confirm_post`]. A
/// press refused as not found, its transaction gone, asks [`replay`] whether the link was used
/// already, so a double tap shows its result (SEC-026).
async fn act(
    State(links): State<Links>,
    Extension(Client(ip)): Extension<Client>,
    Path(raw): Path<(String, String, String)>,
    jar: CookieJar,
    CsrfForm(posted): CsrfForm<Posted>,
) -> Response {
    let (kind, object, token) = match target(raw) {
        Ok(found) => found,
        Err(stop) => return stop.into_response(),
    };
    let link = (kind, object, token.as_str());
    let acted = match act_kind(&links, link, ip, &posted, jar.clone()).await {
        Err(Stop::NotFound) => replay(&links, link, jar).await,
        acted => acted,
    };
    acted.unwrap_or_else(IntoResponse::into_response)
}

/// The `POST` of one `kind`, by its own handler.
async fn act_kind(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    ip: IpAddr,
    posted: &Posted,
    jar: CookieJar,
) -> Result<Response, Stop> {
    match kind {
        ActionKind::Quote => quote_post(links, (object, token), ip, posted, jar).await,
        ActionKind::Pause | ActionKind::Resume | ActionKind::AskCharge => {
            session_post(links, (kind, object, token), &jar).await
        }
        ActionKind::Approve => approve_post(links, (object, token), &jar).await,
        ActionKind::Hold => hold_post(links, (object, token)).await,
        ActionKind::Away => away_post(links, (object, token), &jar, &posted.hours).await,
        ActionKind::Busy => busy_post(links, (object, token), &jar, &posted.days).await,
        ActionKind::LinkPhone => link_phone_post(links, (object, token), &jar).await,
        ActionKind::Confirm => {
            let code = posted.code.as_deref();
            confirm_post(links, (object, token), ip, jar, code).await
        }
    }
}

/// A refused press of a link already used, on a bare connection after the refused use rolled back;
/// it stores, sends and logs nothing. Only a link `used_action_link` names (used, in its window,
/// its member still allowed, its business not left) gets an answer: a Quote link its job's page
/// again with the quote as stored ([`quote_again`]), a Confirm link the same 303 to its Confirm
/// page, a session kind the "already used" page only for its own signed-in person, a Hold link that
/// page alone; anything else is the one not-found answer (SEC-026, SEC-025, BIZ-038).
async fn replay(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut db = links.pool.acquire().await.map_err(failed)?;
    let used = used_action_link(&mut db, (kind, object), token, now).await;
    let used = used.map_err(link_stop)?;
    match kind.use_by() {
        UseBy::LinkAndCode => Ok(Redirect::to(&confirm_path(object)).into_response()),
        UseBy::LinkAlone if kind == ActionKind::Quote => {
            quote_again(&mut db, used, token, jar).await
        }
        UseBy::LinkAlone => Ok(page(jar, action_done_page().ok())),
        UseBy::Session => {
            let principal = business_principal(&mut db, &jar, links.clock.real_now()).await;
            let own = principal
                .map_err(failed)?
                .is_some_and(|p| p.member() == used.member && p.business() == used.business);
            if !own {
                return Err(Stop::NotFound);
            }
            Ok(page(jar, action_done_page().ok()))
        }
    }
}

/// A used Quote link's job page again, read now (the quote as stored, "Not a fit for us" as after
/// the first press), when the job still passes the unused link's checks ([`read_form`]: open to
/// this business, its card sent, its page there); else the "already used" page (PICK-040, CARD-023,
/// SEC-026).
async fn quote_again(
    db: &mut PgConnection,
    used: ActionTarget,
    token: &str,
    jar: CookieJar,
) -> Result<Response, Stop> {
    let link = JobLink {
        job: used.object,
        business: used.business,
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let shown = match read_form(db, link, false).await {
        Ok(form) => {
            let action = not_a_fit_action(link.job, token);
            let choice = NotAFitChoice {
                action: &action,
                csrf: &csrf,
            };
            done_page(db, link, &form, choice).await
        }
        Err(stop) => Err(stop),
    };
    match shown {
        Ok(html) => Ok(page(jar, html)),
        Err(Stop::NotFound) => Ok(page(jar, action_done_page().ok())),
        Err(Stop::Failed) => Err(Stop::Failed),
    }
}

/// The Quote form's `POST` (PICK-040): the stored quote's page, the form again or the
/// refused quote's page.
async fn quote_post(
    links: &Links,
    (job, token): (Uuid, &str),
    ip: IpAddr,
    posted: &Posted,
    jar: CookieJar,
) -> Result<Response, Stop> {
    let csrf = csrf_token(&jar).unwrap_or_default();
    let sent = send_quote(links, (job, token), ip, posted, &csrf).await;
    match sent? {
        Sent::Page(html) => Ok(page(jar, html)),
        Sent::TryLater => Ok((StatusCode::TOO_MANY_REQUESTS, Html(TRY_LATER)).into_response()),
    }
}

/// What a session action came to: done (committed) or refused (rolled back), each with its
/// page's heading and body HTML.
enum Outcome {
    Done(&'static str, String),
    Refused(&'static str, &'static str),
}

/// A session kind's `POST`. Signed out is the 401 before any token read; the link is used in the
/// action's transaction and must be the signed-in person's own, for a kind `session_may` allows,
/// else the one not-found answer; a refusal rolls back, so the link stays unused and nothing
/// changes (BIZ-028, BIZ-032, SEC-004, SEC-025, SEC-026).
async fn session_post(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let principal = business_principal(&mut tx, jar, links.clock.real_now())
        .await
        .map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(signed_out());
    };
    let grant = use_action_link(&mut tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let business = grant.business();
    if !grant.same_person(&principal) || !session_may(&principal, kind, business) {
        return Err(Stop::NotFound);
    }
    let outcome = match kind {
        ActionKind::AskCharge => ask_charge(&mut tx, business, object, now).await?,
        _ if object != business => return Err(Stop::NotFound),
        ActionKind::Pause => paused(pause_self(&mut tx, business, now).await)?,
        _ => resumed(resume_self(&mut tx, business, now).await)?,
    };
    Ok(match outcome {
        Outcome::Done(title, body) => {
            tx.commit().await.map_err(failed)?;
            done(StatusCode::OK, title, &body)
        }
        Outcome::Refused(title, why) => {
            tx.rollback().await.map_err(failed)?;
            done(
                StatusCode::CONFLICT,
                title,
                &format!("<p id=\"why\">{why}</p>"),
            )
        }
    })
}

/// The Hold link's `POST`, by the link alone. An ended or unknown link, or a pick that no longer
/// waits, is the one not-found answer before anything is used; then `use_action_link` with the
/// pick's facts, and `hold_pick` in the same transaction, committed only when the window moved.
/// Every refusal rolls back (link unused) and answers [`not_held`]; one found before the link is
/// used is told only to the link's own current person ([`hold_person`]) (PICK-043, BIZ-038,
/// SEC-025, SEC-026).
async fn hold_post(links: &Links, (pick, token): (Uuid, &str)) -> Result<Response, Stop> {
    let now = links.clock.now();
    let kind_pick = (ActionKind::Hold, pick);
    let mut tx = links.pool.begin().await.map_err(failed)?;
    open_action_link(&mut tx, kind_pick, token, now)
        .await
        .map_err(link_stop)?;
    let found = hold_ask(&mut tx, pick, Roles::BOTH).await.map_err(failed)?;
    let (business, ask) = found.ok_or(Stop::NotFound)?;
    if let Err(refusal) = hold_allowed(ask) {
        let person = hold_person(&mut tx, (pick, token), now).await;
        tx.rollback().await.map_err(failed)?;
        person?;
        return Ok(not_held(refusal));
    }
    let grant = use_action_link(&mut tx, kind_pick, token, Some(ask), now).await;
    if grant.map_err(link_stop)?.business() != business {
        return Err(Stop::NotFound);
    }
    let rules = WindowRules::default();
    let held = match hold_pick(&mut tx, pick, Roles::BOTH, now, rules).await {
        Ok(held) => held,
        Err(PicksError::MovedOn) => Err(TimeRefusal::Ended),
        Err(_) => return Err(Stop::Failed),
    };
    match held {
        Ok(due) => {
            tx.commit().await.map_err(failed)?;
            Ok(held_page(due))
        }
        Err(refusal) => {
            tx.rollback().await.map_err(failed)?;
            Ok(not_held(refusal))
        }
    }
}

/// The Confirm link's `POST`. The link's person is named by `use_action_link` in a transaction that
/// is committed only when `confirm_code_needed` says no code is needed (that person's own live
/// session, inbox not shared): then 303 to the Confirm page. Otherwise it is rolled back, so the
/// link stays unused: with no `code` field a code is sent (`send_link_code`), with one it is
/// checked (`check_link_code`), and only a right code goes on to [`code_passed`]; every other
/// answer is the code step again. With no codes configured nothing is sent or checked and the step
/// shows `CodeSent::Failed`'s line (SEC-004, SEC-025, SEC-026, SEC-027, BIZ-038, PICK-021).
async fn confirm_post(
    links: &Links,
    (pick, token): (Uuid, &str),
    ip: IpAddr,
    jar: CookieJar,
    code: Option<&str>,
) -> Result<Response, Stop> {
    let (now, real) = (links.clock.now(), links.clock.real_now());
    let kind_pick = (ActionKind::Confirm, pick);
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, kind_pick, token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let principal = business_principal(&mut tx, &jar, real).await;
    let signed_in = principal
        .map_err(failed)?
        .is_some_and(|p| grant.same_person(&p));
    let needed = confirm_code_needed(&mut tx, grant.member(), signed_in).await;
    if !needed.map_err(failed)? {
        tx.commit().await.map_err(failed)?;
        return Ok(Redirect::to(&confirm_path(pick)).into_response());
    }
    tx.rollback().await.map_err(failed)?;
    let who = (ip, grant.member(), grant.business(), pick);
    let step = match (links.codes.as_deref(), code) {
        (None, _) => CodeStep {
            line: Some(CodeSent::Failed.line()),
            error: None,
        },
        (Some(codes), None) => code_sent(links, codes, (ip, grant.member(), pick), real).await?,
        (Some(codes), Some(code)) => {
            let checked = check_link_code(codes, &links.pool, who, code, real).await;
            match checked.map_err(failed)? {
                CodeCheck::Right(proof) => {
                    return code_passed(links, (pick, token), jar, (now, real), proof).await;
                }
                wrong => CodeStep {
                    line: None,
                    error: wrong.error(),
                },
            }
        }
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let html = confirm_link_code_page(&csrf, step).map_err(failed)?;
    let status = match step.error {
        Some(_) => StatusCode::UNPROCESSABLE_ENTITY,
        None => StatusCode::OK,
    };
    Ok((status, Html(html)).into_response())
}

/// PICK-021: the served Confirm page of `pick` (`portals::api::CONFIRM_ROUTE`).
fn confirm_path(pick: Uuid) -> String {
    format!("/b/picks/{pick}/confirm")
}

/// Sends the link's person a code for the pick through `codes` (`send_link_code`: a text, or an
/// email to a person with no texting phone) and gives the step's line; a shared inbox with no
/// texting phone gets `CodeSent::NoPhone`'s (SEC-004, SEC-014, SEC-027).
async fn code_sent(
    links: &Links,
    codes: &LinkCodes,
    to: (IpAddr, Uuid, Uuid),
    now: Timestamp,
) -> Result<CodeStep, Stop> {
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let sent = send_link_code(codes, &links.pool, to, (now, threshold)).await;
    Ok(CodeStep {
        line: Some(sent.map_err(failed)?.line()),
        error: None,
    })
}

/// After a right code, one transaction uses the link and starts its person's business session on
/// this device, then 303 to the Confirm page; a link used or ended meanwhile is the one not-found
/// answer and signs nobody in. The link is used at `now`, the session started at `real`
/// (`real_now()`) (SEC-004, SEC-026).
async fn code_passed(
    links: &Links,
    (pick, token): (Uuid, &str),
    jar: CookieJar,
    (now, real): (Timestamp, Timestamp),
    proof: ConfirmCodeProof,
) -> Result<Response, Stop> {
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, (ActionKind::Confirm, pick), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !consume_confirm_link_code(&mut tx, proof, (pick, grant.member()), real)
        .await
        .map_err(failed)?
    {
        return Err(Stop::NotFound);
    }
    let jar = confirm_link_session(&mut tx, jar, &grant, real).await;
    let jar = jar.map_err(failed)?;
    tx.commit().await.map_err(failed)?;
    Ok((jar, Redirect::to(&confirm_path(pick))).into_response())
}

/// Where the Confirm link's code goes: the member's own first texting line, else the member's own
/// sign-in address, each opened from the vault under `SignInCode` and never logged or shown; no
/// vault or a removed member: no code (SEC-004, SEC-027).
pub struct LinkCodeAddress {
    vault: Option<Arc<Vault>>,
}

impl LinkCodeAddress {
    /// Opens numbers in `vault`; none: no code goes.
    #[must_use]
    pub const fn new(vault: Option<Arc<Vault>>) -> Self {
        Self { vault }
    }
}

/// SEC-004: `member`'s own texting phone, else `member`'s sign-in address (the `mailbox`
/// of `sign_in_lines`), both read under `BusinessPurpose::SignInCode`; no vault is a refusal. The
/// one code address of the link sign-in ([`LinkCodeAddress`]) and of the business step-up
/// (`business_step_up`'s `MemberStepUpAddress`).
pub(crate) async fn member_code_to(
    db: &mut PgConnection,
    vault: Option<&Vault>,
    member: Uuid,
) -> Result<CodeTo, PortalsError> {
    let lines = sign_in_lines(db, member).await;
    let lines = lines.map_err(|_| PortalsError::Database)?;
    let lines = lines.ok_or(PortalsError::Database)?;
    let vault = vault.ok_or(PortalsError::Database)?;
    let purpose = BusinessPurpose::SignInCode;
    let to = match lines.texting_lines.first() {
        Some(line) => read_staff_phone(db, vault, purpose, *line)
            .await
            .map(CodeTo::Phone),
        None => read_business_mailbox(db, vault, purpose, lines.mailbox)
            .await
            .map(CodeTo::Email),
    };
    to.map_err(|_| PortalsError::Database)
}

impl CodeAddress for LinkCodeAddress {
    fn code_to<'a>(
        &'a self,
        db: &'a mut PgConnection,
        member: Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>> {
        Box::pin(member_code_to(db, self.vault.as_deref(), member))
    }
}

/// SEC-004: the Confirm link's codes `main` passes to
/// `RouterParts::with_confirm_link_codes`: the Twilio Verify client, the vault and
/// `LAFTLY_ID_SECRET` from `pairs`, with `NoVerify` (every send and check fails) in dev and CI
/// without Twilio settings.
///
/// # Errors
///
/// A missing `LAFTLY_ID_SECRET`, missing or bad Twilio settings in the test or live project, or
/// a bad vault key pair. Never a value.
pub fn confirm_link_codes<I>(settings: &Settings, pairs: I) -> io::Result<LinkCodes>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let secret = pairs
        .iter()
        .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    let vault = crate::vault_from(settings, pairs.clone())?.map(Arc::new);
    let verify = match TwilioConfig::from_settings(settings, pairs) {
        Ok(config) => {
            let (_, _, verify) = twilio_clients(&config).map_err(io::Error::other)?;
            IdentityCodes::new(verify)
        }
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => IdentityCodes::new(NoVerify),
            Environment::Test | Environment::Live => return Err(io::Error::other(error)),
        },
    };
    Ok(ConfirmCodes::new(
        verify,
        LinkCodeAddress::new(vault),
        secret,
    ))
}

/// SEC-025: whether the Hold link `token` for `pick` would grant (its member still
/// current with the Hold role), asked with facts that pass `hold_allowed` so the token and role
/// alone decide; else the one not-found answer. The caller rolls back, so nothing is used.
async fn hold_person(
    tx: &mut PgConnection,
    (pick, token): (Uuid, &str),
    now: Timestamp,
) -> Result<(), Stop> {
    let open = HoldAsk {
        by: Roles::BOTH,
        emergency: false,
        held: false,
        away_delayed: false,
    };
    let grant = use_action_link(tx, (ActionKind::Hold, pick), token, Some(open), now).await;
    grant.map(drop).map_err(link_stop)
}

/// The held window's new end, in Arizona time; the homeowner gets no text (PICK-043, PICK-045).
fn held_page(due: Timestamp) -> Response {
    let end = arizona_time(due)
        .strftime("%-I:%M %p on %A, %B %-d")
        .to_string();
    let body = format!(
        "<p id=\"new-end\">You now have until {end}, Arizona time, to confirm this pick.</p>\
         <p>We don't text the homeowner about this.</p>"
    );
    done(StatusCode::OK, "Pick held", &body)
}

/// PICK-043: the window can't be extended, and why (409).
fn not_held(refusal: TimeRefusal) -> Response {
    let why = match refusal {
        TimeRefusal::Emergency => "This job is an emergency, so its window can't be extended.",
        TimeRefusal::AlreadyHeld => {
            "This pick was already held once, so its window can't be extended again."
        }
        TimeRefusal::AwayDelayed => {
            "This pick's window started when your away time ended, so it can't be extended."
        }
        TimeRefusal::Role | TimeRefusal::Ended | TimeRefusal::TooFar => {
            "This pick's window isn't running, so it can't be extended."
        }
    };
    let body = format!("<p id=\"why\">{why}</p>");
    done(StatusCode::CONFLICT, "Window not extended", &body)
}

/// The Away link's `POST` (object: the business). Signed out is the 401 before any token read; the
/// link is used in the action's transaction and must be the signed-in person's own, on their own
/// business, for a person `session_may` allows, else the one not-found answer (link unused). The
/// hours are bounded with `picks::api::away_for` (1 to the setting's limit) and stored with
/// `set_away`; a refusal rolls back, so the link stays unused, and shows the page again with its
/// reason (BIZ-034, BIZ-038, SEC-004, SEC-025, SEC-026).
async fn away_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
    hours: &str,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let target = (ActionKind::Away, object, token);
    let at = (now, links.clock.real_now());
    let Some(by) = acting_by_link(&mut tx, target, jar, at).await? else {
        return Ok(signed_out());
    };
    let set = away_set(&mut tx, by, hours, now).await?;
    let csrf = csrf_token(jar).unwrap_or_default();
    match set {
        Ok(until) => {
            tx.commit().await.map_err(failed)?;
            Ok(away_done(until))
        }
        Err(refused) => {
            tx.rollback().await.map_err(failed)?;
            away_again(&csrf, hours, refused)
        }
    }
}

/// The signed-in person acting on their own business through the session link `kind` on `object`,
/// used in `tx`: `None` when signed out (before any token read); another person's link, one naming
/// another business or a kind `session_may` refuses is the one not-found answer. The session is
/// read at `real` (`real_now()`), the link at `now` (SEC-004, SEC-025, SEC-026).
async fn acting_by_link(
    tx: &mut PgConnection,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: &CookieJar,
    (now, real): (Timestamp, Timestamp),
) -> Result<Option<Acting>, Stop> {
    let principal = business_principal(tx, jar, real).await.map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(None);
    };
    let grant = use_action_link(tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let business = grant.business();
    let may = session_may(&principal, kind, business);
    if !grant.same_person(&principal) || !may || object != business {
        return Err(Stop::NotFound);
    }
    Ok(Some(Acting {
        business,
        member: principal.member(),
    }))
}

/// The Busy link's `POST` (object: the business), by the link's own person's session as
/// [`away_post`]. Days that are not 1 to 60 show the page again with `BUSY_DAYS_ERROR` (422,
/// A11Y-030); a refused `set_busy` (the business is not active) says why (409); both roll back, so
/// the link stays unused. Done, it answers with `busy_until_line` from today's Arizona date
/// (BIZ-028, BIZ-038, BIZ-010, SEC-004, SEC-025, SEC-026).
async fn busy_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
    days: &str,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let target = (ActionKind::Busy, object, token);
    let at = (now, links.clock.real_now());
    let Some(by) = acting_by_link(&mut tx, target, jar, at).await? else {
        return Ok(signed_out());
    };
    let Some(n) = busy_days(days) else {
        tx.rollback().await.map_err(failed)?;
        return busy_again(&csrf_token(jar).unwrap_or_default(), days);
    };
    match set_busy(&mut tx, by, n, now).await {
        Ok(_) => {
            tx.commit().await.map_err(failed)?;
            let line = busy_until_line(arizona_time(now).date(), n);
            let body = format!("<p id=\"busy-until\">{}</p>", escaped(&line));
            Ok(done(StatusCode::OK, "Busy set", &body))
        }
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => {
            tx.rollback().await.map_err(failed)?;
            let why = "<p id=\"why\">Only an active account can set Busy. Nothing changed.</p>";
            Ok(done(StatusCode::CONFLICT, "Busy not set", why))
        }
        Err(_) => Err(Stop::Failed),
    }
}

/// A11Y-030: the Busy page again with the posted `days` kept and `BUSY_DAYS_ERROR` by the field
/// (422); nothing changed and the link stays unused.
fn busy_again(csrf: &str, days: &str) -> Result<Response, Stop> {
    let facts = ActionFacts {
        kind: ActionKind::Busy,
        job_number: "",
        ends_at: None,
        signed_in: true,
        days: Some(days),
        csrf,
    };
    let html = action_page(&facts).map_err(failed)?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response())
}

/// BIZ-034: bounds `hours` (a whole number from 1 to the setting's limit, read as the AWAY
/// text reads it, `away_for`) and stores the end with `set_away` in `tx`; the inner error is the
/// refusal's reason (`None`: the hours themselves, which the page's field error names). Hours in
/// range always pass `away_for` for a person `session_may` allowed, so its refusal is a failure.
async fn away_set(
    tx: &mut PgConnection,
    by: Acting,
    hours: &str,
    now: Timestamp,
) -> Result<Result<Timestamp, Option<&'static str>>, Stop> {
    let rules = WindowRules::default();
    let Some(hours) = away_hours(hours, away_form(None, None).max_hours) else {
        return Ok(Err(None));
    };
    let until = away_for(Roles::BOTH, now, hours, rules).map_err(failed)?;
    match set_away(tx, by, until, now).await {
        Ok(()) => Ok(Ok(until)),
        Err(BusinessesError::Refused) => Ok(Err(Some(AWAY_REFUSED))),
        Err(_) => Err(Stop::Failed),
    }
}

/// Why a valid away time was not stored (BIZ-034, BIZ-023).
const AWAY_REFUSED: &str = "Only the owner or a \"Confirm and billing\" member can set an away time. Nothing changed. Ask one of them to set it.";

/// BIZ-034: the stored away time's answer, "Away until <time>" in Arizona time.
fn away_done(until: Timestamp) -> Response {
    let end = arizona_time(until)
        .strftime("%-I:%M %p on %A, %B %-d")
        .to_string();
    let body = format!(
        "<p id=\"away-until\">Away until {end}, Arizona time.</p>\
         <p>A new pick's time to confirm starts when you're back. Emergency picks still start right away.</p>"
    );
    done(StatusCode::OK, "Away time set", &body)
}

/// A11Y-030: the Away page again with the posted `hours` kept and the refusal's reason by the
/// field (422 for the hours, 409 for a refused person); nothing changed and the link stays unused.
fn away_again(csrf: &str, hours: &str, refused: Option<&str>) -> Result<Response, Stop> {
    let facts = ActionFacts {
        kind: ActionKind::Away,
        job_number: "",
        ends_at: None,
        signed_in: true,
        days: None,
        csrf,
    };
    let html = away_page(&facts, away_form(Some(hours), refused)).map_err(failed)?;
    let status = match refused {
        Some(_) => StatusCode::CONFLICT,
        None => StatusCode::UNPROCESSABLE_ENTITY,
    };
    Ok((status, Html(html)).into_response())
}

/// A self pause: done, or refused because the business is not active (BIZ-028, BIZ-010).
fn paused(moved: Result<impl Sized, BusinessesError>) -> Result<Outcome, Stop> {
    Ok(match moved {
        Ok(_) => Outcome::Done(
            "Job cards paused",
            "<p>We won't send you new job cards until you tap Resume.</p>".to_owned(),
        ),
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => Outcome::Refused(
            "Job cards not paused",
            "Only an active account can pause its job cards. Nothing changed.",
        ),
        Err(_) => return Err(Stop::Failed),
    })
}

/// A resume: done, or refused because the pause is not the business's own (BIZ-028, BIZ-009,
/// BIZ-010).
fn resumed(moved: Result<impl Sized, BusinessesError>) -> Result<Outcome, Stop> {
    Ok(match moved {
        Ok(_) => Outcome::Done(
            "Job cards resumed",
            "<p>We'll send you new job cards again.</p>".to_owned(),
        ),
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => Outcome::Refused(
            "Job cards not resumed",
            "Only a pause you set yourself can be resumed here. Nothing changed.",
        ),
        Err(_) => return Err(Stop::Failed),
    })
}

/// The charge of `pick` for `business` (another business's or no charge is the one not-found
/// answer), its help request queued, and the answer: its job number, amount and tier, the "Why was
/// I charged?" link and the 2-day line (BIZ-032, FEE-031, OPS-036).
async fn ask_charge(
    tx: &mut PgConnection,
    business: Uuid,
    pick: Uuid,
    now: Timestamp,
) -> Result<Outcome, Stop> {
    let receipt = receipt_for(tx, pick, business).await.map_err(failed)?;
    let receipt = receipt.ok_or(Stop::NotFound)?;
    let asked = ChargeAsked {
        business,
        charge: pick,
        job: receipt.job,
    };
    ask_about_charge(tx, asked, now).await.map_err(failed)?;
    let number = job_number(tx, receipt.job)
        .await
        .map_err(failed)?
        .to_string();
    let why = WHY_CHARGED_ROUTE.replace("{pick}", &pick.to_string());
    let answer = match receipt.tier {
        Some(tier) => charge_answer(&number, tier, &why),
        None => format!("Your charge for job {number}. {}", charge_reply_line()),
    };
    let body = format!(
        "<p id=\"charge-answer\">{}</p><p><a href=\"{why}\">Why was I charged?</a></p>",
        escaped(&answer)
    );
    Ok(Outcome::Done("We got your question", body))
}

/// `text` safe inside an HTML element.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A session action's page with `status`, heading `title` and `body` HTML.
fn done(status: StatusCode, title: &str, body: &str) -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title>\
         </head><body><main><h1>{title}</h1>{body}</main></body></html>"
    );
    (status, Html(page)).into_response()
}

/// The Approve link's `POST`. Signed out is the sign-in answer; a person who may not approve is the
/// one not-found answer; without a step-up in the last 5 minutes (`require_step_up` on its own
/// connection, so its `authz_denied` event is kept) the step-up answer; then the link is used, must
/// be the signed-in owner's own, and [`approve`] decides in the same transaction, rolled back
/// unless the phone was approved, so every refusal leaves the link unused (BIZ-033, BIZ-038,
/// SEC-004, SEC-025, SEC-038, SEC-048).
async fn approve_post(
    links: &Links,
    (line, token): (Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let change = (ActionKind::Approve, SensitiveChange::ApprovePhone);
    let principal = match fresh_person(links, jar, change, now).await? {
        Fresh::Person(principal) => principal,
        Fresh::First(page) => return Ok(page),
    };
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let kind_line = (ActionKind::Approve, line);
    let grant = use_action_link(&mut tx, kind_line, token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !grant.same_person(&principal) {
        return Err(Stop::NotFound);
    }
    Ok(match approve(&mut tx, &grant, line, now).await? {
        Outcome::Done(title, body) => {
            tx.commit().await.map_err(failed)?;
            done(StatusCode::OK, title, &body)
        }
        Outcome::Refused(title, why) => {
            tx.rollback().await.map_err(failed)?;
            let body = format!("<p id=\"why\">{why}</p>");
            done(StatusCode::CONFLICT, title, &body)
        }
    })
}

/// BIZ-033: approves `line` as the number its owner was emailed about. A link
/// issued before the phone's current `number_set_at` approves nothing (a newer email is queued).
/// A line not waiting for this business has no number to name, so `approve_phone` is
/// asked with the link's issue time and only says why (`NotWaiting` for the business's own
/// approved phone, `UnknownPhone` for a declined or another business's phone); it cannot approve.
async fn approve(
    tx: &mut PgConnection,
    grant: &ActionGrant,
    line: Uuid,
    now: Timestamp,
) -> Result<Outcome, Stop> {
    let by = Acting {
        business: grant.business(),
        member: grant.member(),
    };
    let waiting = waiting_phones(tx, by.business).await.map_err(failed)?;
    let set_at = waiting
        .iter()
        .find(|p| p.line == line)
        .map(|p| p.number_set_at);
    if set_at.is_some_and(|at| grant.issued_at() < at) {
        return Ok(Outcome::Refused(NOT_APPROVED, NEWER_EMAIL));
    }
    let named = set_at.unwrap_or_else(|| grant.issued_at());
    Ok(match approve_phone(tx, by, (line, named), now).await {
        Ok(()) => Outcome::Done(
            "Phone approved",
            "<p>This phone now works for your business.</p>".to_owned(),
        ),
        Err(TeamError::NotWaiting | TeamError::PhoneTaken | TeamError::NumberChanged) => {
            Outcome::Refused(NOT_APPROVED, COULD_NOT)
        }
        Err(TeamError::UnknownPhone | TeamError::NotAllowed) => return Err(Stop::NotFound),
        Err(_) => return Err(Stop::Failed),
    })
}

/// The heading of a refused approval.
const NOT_APPROVED: &str = "Phone not approved";
/// A refused approval: approved already, its number taken or changed (BIZ-033).
const COULD_NOT: &str = "We could not approve this phone. Nothing changed.";
/// A link from an email about an earlier number.
const NEWER_EMAIL: &str = "This phone's number changed after this email was sent, so nothing \
was approved. A newer email about the new number is on its way.";

/// The Link this phone link's `POST` (object: the blocked call's pending link). [`fresh_person`]
/// answers first, before any token read; the link is used in the action's transaction and must be
/// the signed-in person's own, else the one not-found answer; then `calls::api::link_by_action`
/// links the pending phone as that person. A refusal rolls back, so the link stays unused and
/// nothing changes; no number is read or shown (CALL-011, CALL-012, BIZ-033, BIZ-038, SEC-004,
/// SEC-025, SEC-026, SEC-038).
async fn link_phone_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let kind = ActionKind::LinkPhone;
    let change = (kind, SensitiveChange::LinkPhone);
    let principal = match fresh_person(links, jar, change, now).await? {
        Fresh::Person(principal) => principal,
        Fresh::First(page) => return Ok(page),
    };
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !grant.same_person(&principal) {
        return Err(Stop::NotFound);
    }
    let (business, member) = (grant.business(), principal.member());
    let linked = link_by_action(&mut tx, Acting { business, member }, object, now).await;
    let body = match linked.map_err(failed)? {
        LinkAction::Refused => {
            tx.rollback().await.map_err(failed)?;
            let why = format!("<p id=\"why\">{NOT_LINKED}</p>");
            return Ok(done(StatusCode::CONFLICT, "Phone not linked", &why));
        }
        LinkAction::Linked => LINKED,
        LinkAction::Waiting => LINKED_WAITING,
    };
    tx.commit().await.map_err(failed)?;
    let body = format!("<p id=\"linked\">{body}</p>");
    Ok(done(StatusCode::OK, "Phone linked", &body))
}

/// CALL-011: the owner linked the blocked phone.
const LINKED: &str = "This phone is now linked to your business account.";
/// A member linked the blocked phone; it waits for the owner (CALL-012, BIZ-033).
const LINKED_WAITING: &str = "The owner must approve this phone before it works.";
/// The Link this phone link's refusal: nothing changed and the link is unused.
const NOT_LINKED: &str = "We could not link this phone. Nothing changed.";

/// SEC-004: a session kind's `POST` with no business person: 401, a link to sign in, no detail.
fn signed_out() -> Response {
    let body = format!("<p><a href=\"{SIGNIN_ROUTE}\">Sign in</a>, then open the link again.</p>");
    done(
        StatusCode::UNAUTHORIZED,
        "Sign in to your business account",
        &body,
    )
}

/// SEC-014: the page a refused quote gets; nothing was stored.
const TRY_LATER: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>Quote not sent</title></head><body><main><h1>Your quote wasn't sent</h1><p>Your quote \
did not go out. We got too many quotes from your connection in a short time. Please try again \
in a little while.</p></main></body></html>";

/// What a Quote `POST` came to.
enum Sent {
    /// The form again with its message, or the job page after the quote was stored.
    Page(Option<String>),
    /// `admit_quote` refused it (SEC-014).
    TryLater,
}

/// Whether `admitted` let the quote through. A limit that could not be checked refuses it like a full
/// one and is logged here, so an outage does
/// not look like too many quotes (SEC-014).
fn quote_admitted(admitted: &Result<Admission, LimitError>) -> bool {
    if let Err(error) = admitted {
        tracing::error!(%error, "quote limit not checked");
    }
    matches!(admitted, Ok(Admission::Admitted))
}

/// Uses the Quote link and sends the quote in one transaction, committed only when the quote was
/// stored (SEC-026, PICK-040, BIZ-049).
async fn send_quote(
    links: &Links,
    (job, token): (Uuid, &str),
    ip: IpAddr,
    posted: &Posted,
    csrf: &str,
) -> Result<Sent, Stop> {
    // Admission commits independently of form errors and needs the lookup connection back.
    let target = {
        let mut db = links.pool.acquire().await.map_err(failed)?;
        quote_link_target(&mut db, job, token, links.clock.now())
            .await
            .map_err(link_stop)?
    };
    let business = target.business;
    let admitted = admit_quote(&links.pool, (business, Some(ip)), links.clock.real_now()).await;
    if !quote_admitted(&admitted) {
        return Ok(Sent::TryLater);
    }
    let mut tx = links.pool.begin().await.map_err(failed)?;
    // BIZ-051: departure locks the business before ending action links.
    if !laftly_businesses::api::lock_business_not_left(&mut tx, business)
        .await
        .map_err(failed)?
    {
        return Err(Stop::NotFound);
    }
    let now = links.clock.now();
    let grant = use_action_link(&mut tx, (ActionKind::Quote, job), token, None, now)
        .await
        .map_err(link_stop)?;
    if grant.business() != business || grant.member() != target.member {
        return Err(Stop::NotFound);
    }
    let link = JobLink { job, business };
    let form = read_form(&mut tx, link, posted.certified == "yes").await?;
    match checked(&mut tx, link, &form, posted).await? {
        Checked::Again(problems) => {
            tx.rollback().await.map_err(failed)?;
            note_returned(links, link, &problems).await?;
            Ok(Sent::Page(again(&form, csrf, posted, &problems)))
        }
        Checked::Ready(ready) => {
            save_quote(&mut tx, link, &ready, now).await?;
            let action = not_a_fit_action(job, token);
            let choice = NotAFitChoice {
                action: &action,
                csrf,
            };
            let shown = done_page(&mut tx, link, &form, choice).await?;
            tx.commit().await.map_err(failed)?;
            Ok(Sent::Page(shown))
        }
    }
}

/// When the form goes back with a note problem (`check_note`'s refusal or `parse_quote`'s note
/// bounce), records it with `record_note_returned` on its own connection, after the quote's
/// transaction rolled back, so the row is kept; the note's text is never stored. A price-only
/// bounce writes nothing (PICK-052, OPS-039, PRIV-028).
async fn note_returned(links: &Links, link: JobLink, problems: &Problems) -> Result<(), Stop> {
    let Some(problem) = problems.note else {
        return Ok(());
    };
    let mut db = links.pool.acquire().await.map_err(failed)?;
    let recorded = record_note_returned(&mut db, (link.job, link.business), problem).await;
    recorded.map_err(failed)
}

/// What the form shows again: the problems found and any largest-job warning.
#[derive(Default)]
struct Problems {
    facts: Vec<laftly_portals::api::FactProblem>,
    price: Option<PriceProblem>,
    note: Option<NoteProblem>,
    warning: Option<LargestWarning>,
}

/// The quote and optional pilot timing from the same checked form (PICK-040).
struct ReadyQuote {
    quote: laftly_quotes::api::Quote,
    facts: laftly_quotes::api::QuoteFacts,
    minutes: Option<i32>,
    schedule: Option<VisitSchedule>,
}

/// PICK-040: keep the timing in the link transaction, only for a saved quote.
async fn save_quote(
    tx: &mut PgConnection,
    link: JobLink,
    ready: &ReadyQuote,
    now: Timestamp,
) -> Result<(), Stop> {
    let ids = (link.job, link.business);
    let stored =
        submit_scheduled_quote_with_facts(tx, ids, &ready.quote, &ready.facts, ready.schedule, now);
    if stored.await.map_err(failed)? != Submitted::Saved {
        return Err(Stop::NotFound);
    }
    if let Some(minutes) = ready.minutes
        && !record_quote_minutes(tx, ids, minutes)
            .await
            .map_err(failed)?
    {
        return Err(Stop::Failed);
    }
    Ok(())
}

/// A checked post: ready to store, or the form again.
enum Checked {
    Ready(ReadyQuote),
    Again(Problems),
}

/// The posted price, facts and note checked, then the largest-job warning, then `parse_quote`
/// (PICK-040, PICK-052, PICK-053, PICK-007, BIZ-049).
async fn checked(
    tx: &mut PgConnection,
    link: JobLink,
    form: &ReadForm,
    posted: &Posted,
) -> Result<Checked, Stop> {
    let price = parse_price(form.rules.format, &posted.price());
    let facts = parse_facts(&posted.facts());
    let note = check_note(&posted.notes);
    let (Ok((price, schedule)), Ok((facts, minutes)), Ok(())) = (&price, &facts, &note) else {
        return Ok(Checked::Again(Problems {
            facts: facts.err().unwrap_or_default(),
            price: price.err(),
            note: note.err(),
            warning: None,
        }));
    };
    let warning = largest_warning(tx, link.business, price, posted).await?;
    if warning.is_some() {
        return Ok(Checked::Again(Problems {
            warning,
            ..Problems::default()
        }));
    }
    let quote = QuoteForm {
        price: price.clone(),
        notes: posted.notes.clone(),
        original: posted.notes.clone(),
        ai_read: false,
        earliest_visit: Some(facts.earliest_visit),
    };
    Ok(match parse_quote(quote, &form.rules) {
        Ok(quote) => {
            // PICK-039. Fixed and free fees were already shown on the first page.
            // Compare only the displayed lines. The server always computes the actual fee.
            let lines = fee_lines_for(form.fees, price, *schedule);
            if !lines.is_empty()
                && lines.first() != form.fee_rule.as_ref()
                && posted.reviewed_fee != laftly_core::api::sha256_hex(&lines.join("\n"))
            {
                return Ok(Checked::Again(Problems::default()));
            }
            Checked::Ready(ReadyQuote {
                quote,
                facts: *facts,
                minutes: *minutes,
                schedule: *schedule,
            })
        }
        Err(bounce) => Checked::Again(bounced(bounce)),
    })
}

/// BIZ-049: the warning for a price above `business`'s stored largest job, unless the
/// post confirmed this same amount; a business with no capability row is never warned.
async fn largest_warning(
    tx: &mut PgConnection,
    business: Uuid,
    price: &laftly_quotes::api::Price,
    posted: &Posted,
) -> Result<Option<LargestWarning>, Stop> {
    let stored = capabilities(tx, &[business]).await.map_err(failed)?;
    let confirmed = posted.over_largest.trim().parse::<u64>().ok();
    Ok(stored
        .get(&business)
        .and_then(|c| largest_job_warning(price, c.largest, confirmed)))
}

/// A bounce shown by the notes box or the price field (PICK-007, CARD-010, PICK-053).
fn bounced(bounce: Bounce) -> Problems {
    let (price, note) = match bounce {
        Bounce::Contact => (None, Some(NoteProblem::Contact)),
        Bounce::Restricted => (None, Some(NoteProblem::Restricted)),
        _ => (Some(PriceProblem::Amount), None),
    };
    Problems {
        price,
        note,
        ..Problems::default()
    }
}

/// The form again with the posted values and `problems` (A11Y-030); nothing was stored.
fn again(form: &ReadForm, csrf: &str, posted: &Posted, problems: &Problems) -> Option<String> {
    let fields = posted.price();
    let parsed = parse_price(form.rules.format, &fields).ok();
    let fee_lines = parsed.map(|(p, schedule)| fee_lines_for(form.fees, &p, schedule));
    let facts = QuoteFormFacts {
        fee_lines: fee_lines.unwrap_or_default(),
        values: posted.facts(),
        same_as_last: false,
        problems: problems.facts.clone(),
        ..form.facts.clone()
    };
    let price = PriceForm {
        problem: problems.price,
        note_problem: problems.note,
        ..price_form(form.rules, &fields, &posted.notes)
    };
    let price = quote_form_page_with_answers(
        &facts,
        csrf,
        (problems.warning.as_ref(), None),
        &price,
        (&form.parts.answers, form.fee_rule.as_deref()),
    );
    price.ok()
}

/// After a stored quote, the job page with the counts read now, the new quote counted, and the "Not
/// a fit for us" `choice` (served by `business_portal`) (CARD-023, PICK-057).
async fn done_page(
    tx: &mut PgConnection,
    link: JobLink,
    form: &ReadForm,
    choice: NotAFitChoice<'_>,
) -> Result<Option<String>, Stop> {
    let shown = job_page(tx, (link.job, link.business), &form.parts).await;
    let shown = shown.map_err(failed)?.ok_or(Stop::NotFound)?;
    let links = JobPageLinks {
        job_number: &form.facts.job_number,
        photos: &[],
        concept: None,
    };
    Ok(job_details_page_choice(&shown, &links, None, choice).ok())
}

#[cfg(test)]
pub(crate) mod real_time_tests {
    //! The action links read sessions at `real_now()` under an advanced test-control
    //! clock. Fake values only.

    use std::sync::Arc;

    use jiff::SignedDuration;
    use laftly_businesses::api::{add_owner, create};
    use laftly_portals::api::{ActionTarget, mint_action_link};
    use secrecy::ExposeSecret;

    use super::*;

    /// `now()` 40 days ahead and `real_now()` at system time, as the test-control offset clock
    /// (`ManualClock`'s `real_now()` equals its `now()`).
    struct Ahead;

    impl Clock for Ahead {
        fn now(&self) -> Timestamp {
            let real = Timestamp::now();
            real.saturating_add(SignedDuration::from_hours(960))
                .unwrap_or(real)
        }

        fn real_now(&self) -> Timestamp {
            Timestamp::now()
        }
    }

    /// An owner signed in at real time through a used Confirm link (a 30-day session).
    pub(crate) async fn signed_in(pool: &PgPool, at: Timestamp) -> CookieJar {
        let mut tx = pool.begin().await.expect("tx");
        let business = create(&mut tx, false, at).await.expect("business");
        let member = add_owner(&mut tx, business, Uuid::new_v4(), at).await;
        let (kind, object) = (ActionKind::Confirm, Uuid::new_v4());
        let target = ActionTarget {
            kind,
            object,
            member: member.expect("owner"),
            business,
        };
        let span = (
            at,
            at.saturating_add(SignedDuration::from_hours(2))
                .expect("end"),
        );
        let link = mint_action_link(&mut tx, target, None, span)
            .await
            .expect("link");
        let token = link
            .expose_secret()
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let grant = use_action_link(&mut tx, (kind, object), &token, None, at).await;
        let grant = grant.expect("grant");
        let jar = confirm_link_session(&mut tx, CookieJar::new(), &grant, at).await;
        let jar = jar.expect("session");
        tx.commit().await.expect("commit");
        jar
    }

    /// A session started at real time is still read on a clock whose `now()` is past its end, so an
    /// unknown session link is the not-found answer, never signed out (SEC-004, SEC-025).
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_session_issued_at_real_time_is_still_accepted(pool: PgPool) {
        let jar = signed_in(&pool, Timestamp::now()).await;
        let clock: Arc<dyn Clock> = Arc::new(Ahead);
        let links = Links {
            security: WebSecurity::new(pool.clone(), Arc::clone(&clock)),
            pool,
            clock,
            codes: None,
        };
        let away = (ActionKind::Away, Uuid::new_v4(), "not-a-token");
        let posted = session_post(&links, away, &jar).await;
        assert!(matches!(posted, Err(Stop::NotFound)));
    }
}

#[cfg(test)]
#[path = "tests/quote_limit.rs"]
mod quote_limit_tests;
