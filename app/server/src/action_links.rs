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
        certification: rules.handyman.then_some(rules.certified),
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
struct ActionLinkForm {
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

impl CsrfField for ActionLinkForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl ActionLinkForm {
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

mod submission;
pub(crate) use submission::member_code_to;
#[cfg(test)]
use submission::session_post;
#[allow(
    unused_imports,
    reason = "integration tests compile this file as a private module and use only part of its public API"
)]
pub use submission::{LinkCodeAddress, confirm_link_codes};
use submission::{Outcome, act};

mod actions;
#[cfg(test)]
use actions::quote_admitted;
use actions::{
    Problems, ReadyQuote, Sent, TRY_LATER, acting_by_link, approve_post, ask_charge, away_again,
    away_done, away_set, busy_post, done, link_phone_post, paused, resumed, send_quote, signed_out,
};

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
    posted: &ActionLinkForm,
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
        Err(bounce) => Checked::Again(bounced(bounce, matches!(price, Price::Range { .. }))),
    })
}

/// BIZ-049: the warning for a price above `business`'s stored largest job, unless the
/// post confirmed this same amount; a business with no capability row is never warned.
async fn largest_warning(
    tx: &mut PgConnection,
    business: Uuid,
    price: &laftly_quotes::api::Price,
    posted: &ActionLinkForm,
) -> Result<Option<LargestWarning>, Stop> {
    let stored = capabilities(tx, &[business]).await.map_err(failed)?;
    let confirmed = posted.over_largest.trim().parse::<u64>().ok();
    Ok(stored
        .get(&business)
        .and_then(|c| largest_job_warning(price, c.largest, confirmed)))
}

/// A bounce shown by the notes box or the price field (PICK-007, CARD-010, PICK-053).
fn bounced(bounce: Bounce, range: bool) -> Problems {
    use laftly_licensing::api::QuoteRefusal;
    let (price, note) = match bounce {
        Bounce::Contact => (None, Some(NoteProblem::Contact)),
        Bounce::Restricted => (None, Some(NoteProblem::Restricted)),
        Bounce::Handyman(QuoteRefusal::NotCertified) => (Some(PriceProblem::Certification), None),
        Bounce::Handyman(QuoteRefusal::OverHandymanLimit) => {
            (Some(PriceProblem::HandymanLimit { range }), None)
        }
        _ => (Some(PriceProblem::Amount), None),
    };
    Problems {
        price,
        note,
        ..Problems::default()
    }
}

/// The form again with the posted values and `problems` (A11Y-030); nothing was stored.
fn again(
    form: &ReadForm,
    csrf: &str,
    posted: &ActionLinkForm,
    problems: &Problems,
) -> Option<String> {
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
