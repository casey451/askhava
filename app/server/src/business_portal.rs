//! Serves the signed-in business portal: home, jobs, billing, notices, complaints, job types.
//!
//! Every route reads the signed-in person first. No session is a 401 with a sign-in link; anything
//! the person may not see is the one not-found page and a security event. Facts come through each
//! module's `api`, never from its tables. The billing page shows the business's saved monthly
//! fee limit. The notice page offers texts only while business texting is switched on.
//! Requirements: BIZ-004, BIZ-007, BIZ-013, BIZ-015, BIZ-025, BIZ-029, BIZ-036, BIZ-038, BIZ-045, BIZ-049,
//! BIZ-050, BIZ-052, CARD-022, FEE-014, FEE-031, OPS-026, PICK-024, PICK-057, SEC-004, SEC-009,
//! SEC-019, SEC-024, SEC-034, SEC-042, SEC-048, TXT-035.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::{io, net::IpAddr};

use axum::Router;
use axum::extract::{Extension, FromRef, MatchedPath, Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, HeaderValue, LOCATION};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use jiff::Timestamp;
use laftly_adapters::api::PoolNumber;
use laftly_businesses::api::{
    Acting, BusinessesError, Complaint, ComplaintError, EMERGENCY_YES_LIFE, GuardedOpener,
    LinkRefusal, NoticeChannel, NoticePurpose, SwitchError, after_hours_box, complaints,
    may_get_notices, notice_addresses, notice_channel, open_cards_times, returned_mailboxes,
    review_links, sign_in_lines, switch_off_warns, switch_state,
};
use laftly_catalog::api::category_names;
use laftly_core::api::{Clock, Settings, SystemClock, arizona_time};
use laftly_jobs::api::{JobsError, finished_counts, job_number, job_numbers, left_connected};
use laftly_messaging::api::{NoticeEntry, SendingNumber, load_lines, still_away};
use laftly_ops::api::away_until;
use laftly_payments::api::{
    BusinessId, Statement, StoredPickFee, business_statement, fee_limit, pick_fee, receipt_for,
    saved_cards,
};
use laftly_picks::api::{FeeSetBy, connections, fee_shown, pick_numbers, waiting_confirms};
use laftly_portals::api::{
    ACTION_ROUTE, ActionKind, AfterHoursBox, BILLING_ROUTE, BUSINESS_HOME_ROUTE, Basis,
    BusinessPrincipal, COMPLAINT_REPLY_ROUTE, COMPLAINTS_ROUTE, CONFIRM_ROUTE, ChannelChangeError,
    ChannelFacts, CookieJar, CsrfField, CsrfForm, EMERGENCY_SWITCH_ROUTE, HomeExtras, InboxSwitch,
    JOB_RELEASE_ROUTE, JOB_TYPES_ROUTE, JobNumbers, LinksChangeError, MONTHLY_EMAIL_ROUTE,
    NOT_A_FIT_ROUTE, NOTICE_SETTINGS_ROUTE, Need, NotAFitChoice, NotAFitOutcome, NotAFitState,
    NoticeAddress, OPEN_CARDS_ROUTE, PaymentMethod, REVIEW_LINKS_ROUTE, Refusal, RefusedReply,
    SESSION_COOKIE, STATEMENT_ROUTE, SecurityEventKind, SwitchStep, WHY_CHARGED_ROUTE, WebSecurity,
    WhyCharged, YourNumbers, answer_not_a_fit, billing_page, business_home_page_with,
    business_principal, change_channel, complaints_page, csrf_token,
    emergency_switch_page_with_box, inbox_shared, job_release_page, no_store, not_a_fit_action,
    not_a_fit_page, notice_log_entries, notice_log_view, notice_settings_page, parse_reason,
    post_step, record_refusal, refuse_cross_site, reply_to_complaint, save_home_links,
    save_open_cards_times, security_event_client, signed_out, statement_csv, why_charged_page,
    why_charged_page_without_basis,
};
use laftly_privacy::api::{BusinessContactError, BusinessPurpose, Vault, read_business_mailbox};
use laftly_quotes::api::{accepted_quote, card_holders, quote_numbers};
use secrecy::ExposeSecret;
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::inbound_text::Webhooks;
use crate::inbound_voice::VoiceHooks;
use crate::job_page_route::{JOB_PAGE_ROUTE, JOB_PAGE_TOKEN};

mod home_retry;
mod job_types;
use job_types::{job_types_get, job_types_post};

/// BIZ-045: the job page's notice log, under the caller's own pick (the pick gives the job
/// and its number, since the door probe fills `{pick}` and no `{job}`).
pub const NOTICE_LOG_ROUTE: &str = "/b/picks/{pick}/notices";

/// Whether business texting is on, read now and failing closed: the stored switch
/// (`messaging::api::load_lines`) is on and `number`, the configured business sending number, is
/// set. The switch off, no number or a failed read is `false`, so the notice channel is email alone
/// (TXT-035, BIZ-036).
pub(crate) async fn business_texting_on(
    db: &mut PgConnection,
    number: Option<&SendingNumber>,
) -> bool {
    load_lines(db, (None, number.cloned()))
        .await
        .is_ok_and(|lines| lines.business.texting_on && lines.business.number.is_some())
}

/// Where the vault the released job's page and the notice page read comes from: `main`'s own
/// (`RouterParts::with_vault`) or the Twilio webhooks' (the same keys), else none.
#[derive(Clone)]
pub enum PortalVault {
    /// No vault keys: the two vault pages answer 500 to a signed-in person.
    None,
    /// The vault `main` built from `VAULT_KEY` and `VAULT_INDEX_KEY`.
    Own(Arc<Vault>),
    /// The webhooks' vault, built from the same keys.
    Hooks(Arc<Webhooks>),
}

impl PortalVault {
    fn get(&self) -> Option<&Vault> {
        match self {
            Self::None => None,
            Self::Own(vault) => Some(vault),
            Self::Hooks(hooks) => Some(&hooks.vault),
        }
    }
}

/// The portal routes' state.
#[derive(Clone)]
struct Portal {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    vault: PortalVault,
    numbers: Arc<[PoolNumber]>,
    business_number: Option<SendingNumber>,
}

impl FromRef<Portal> for WebSecurity {
    fn from_ref(portal: &Portal) -> Self {
        portal.security.clone()
    }
}

/// The route template, request ID and client address of a request, for its security events; the
/// address only keys the cap and is never stored (SEC-048, SEC-040).
#[derive(Clone)]
struct Site {
    route: String,
    request_id: Option<Uuid>,
    client: IpAddr,
}

/// The portal's routes over `pool`, reading the vault from `vault` and listing the masked
/// `numbers` on the home page's calls card (BIZ-046), behind the cross-site refusal and, outside
/// it, `no-store`, so a refusal's 403 is `no-store` too (SEC-034, SEC-042, TD-SEC-49).
pub fn routes(
    pool: PgPool,
    (vault, business_number): (PortalVault, Option<SendingNumber>),
    numbers: &[PoolNumber],
) -> Router {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Portal {
        pool,
        clock,
        security: security.clone(),
        vault,
        numbers: numbers.into(),
        business_number,
    };
    Router::new()
        .route(BUSINESS_HOME_ROUTE, get(home))
        .route(OPEN_CARDS_ROUTE, post(save_times))
        .route(MONTHLY_EMAIL_ROUTE, post(save_monthly_email))
        .route(REVIEW_LINKS_ROUTE, post(save_links))
        .route(JOB_RELEASE_ROUTE, get(job_page))
        .route(BILLING_ROUTE, get(billing))
        .route(STATEMENT_ROUTE, get(statement))
        .route(NOTICE_SETTINGS_ROUTE, get(notices).post(save_channel))
        .route(NOTICE_LOG_ROUTE, get(notice_log))
        .route(WHY_CHARGED_ROUTE, get(why_charged))
        .route(COMPLAINTS_ROUTE, get(complaints_get))
        .route(COMPLAINT_REPLY_ROUTE, post(complaint_reply))
        .route(EMERGENCY_SWITCH_ROUTE, get(switch_get).post(switch_post))
        .route(JOB_TYPES_ROUTE, get(job_types_get).post(job_types_post))
        .route(NOT_A_FIT_ROUTE, post(not_a_fit))
        .route_layer(from_fn(note_site))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store))
}

/// The routes `build_router` merges: `main`'s own `vault`, else the Twilio webhooks' vault, and
/// the voice hooks' masked pool numbers, else none (BIZ-046); `business_number` is the configured
/// business sending number the notice settings read the texting switch with (TXT-035).
pub fn served(
    pool: PgPool,
    (vault, business_number): (Option<Arc<Vault>>, Option<SendingNumber>),
    (webhooks, voice): (Option<&Arc<Webhooks>>, Option<&Arc<VoiceHooks>>),
) -> Router {
    let vault = match (vault, webhooks) {
        (Some(vault), _) => PortalVault::Own(vault),
        (None, Some(hooks)) => PortalVault::Hooks(Arc::clone(hooks)),
        (None, None) => PortalVault::None,
    };
    let numbers = voice.map(|v| v.pool.numbers().to_vec()).unwrap_or_default();
    routes(pool, (vault, business_number), &numbers)
}

/// The vault `main` passes to `RouterParts::with_vault`, from `VAULT_KEY` and `VAULT_INDEX_KEY`
/// in `pairs` (PRIV-002): `None` with neither in dev and CI.
///
/// # Errors
///
/// A bad or half-set key pair, or none in the test or live project. Never a value.
pub fn vault_from_settings<I>(settings: &Settings, pairs: I) -> io::Result<Option<Vault>>
where
    I: IntoIterator<Item = (String, String)>,
{
    crate::vault_from(settings, pairs)
}

/// Notes the matched route, the request ID and the client address for the handlers.
async fn note_site(mut request: Request, next: Next) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|id| Uuid::try_parse_ascii(id.as_bytes()).ok());
    let client = security_event_client(&request);
    request.extensions_mut().insert(Site {
        route,
        request_id,
        client,
    });
    next.run(request).await
}

/// SEC-019: the business portal's one not-found answer, the same for every refusal and unknown ID
/// on this file's routes and on every business route that imports it (address changes, guarded
/// changes, step-up, can't take, job page, phone approval); it never says which, and links to the
/// portal home.
pub(crate) fn not_found() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Page not found</title></head><body><main>\
         <h1>We can't find that page</h1><p>The link may be old, or it may be for a different \
         business account. <a href=\"{BUSINESS_HOME_ROUTE}\">Go to your business home</a>.</p>\
         </main></body></html>"
    );
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}

/// A failed read or render: a bare 500, logged once here without values.
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "business portal page failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// A 303 to the fixed `path` after a stored change; also the business settings and owner portal
/// and sign-in routes' one 303 to a route constant.
pub(crate) fn see_other(path: &'static str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(LOCATION, HeaderValue::from_static(path))],
    )
        .into_response()
}

/// SEC-048: records a `kind` event for `site` with `actor`, under the per-client cap; a failure to
/// record is logged once and never changes the answer.
async fn event(portal: &Portal, site: &Site, kind: SecurityEventKind, actor: Option<Uuid>) {
    let refusal = Refusal {
        kind,
        route: site.route.clone(),
        request_id: site.request_id,
        client: site.client,
        actor_ref: actor,
    };
    record_refusal(&portal.pool, refusal, portal.clock.now()).await;
}

/// [`not_found`] for `who`, recorded as an `authz_denied` event (SEC-019, SEC-048).
async fn denied(portal: &Portal, site: &Site, who: &BusinessPrincipal) -> Response {
    event(
        portal,
        site,
        SecurityEventKind::AuthzDenied,
        Some(who.member()),
    )
    .await;
    not_found()
}

/// The signed-in business person, else the answer to send: a session that is not a current business
/// member's is recorded as an `authz_denied` event (SEC-004, SEC-006, SEC-024).
async fn signed_in(
    portal: &Portal,
    site: &Site,
    jar: &CookieJar,
) -> Result<BusinessPrincipal, Box<Response>> {
    let Ok(mut db) = portal.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match business_principal(&mut db, jar, portal.clock.now()).await {
        Ok(Some(who)) => Ok(who),
        Ok(None) => {
            drop(db);
            if jar.get(SESSION_COOKIE).is_some() {
                event(portal, site, SecurityEventKind::AuthzDenied, None).await;
            }
            Err(Box::new(signed_out()))
        }
        Err(_) => Err(Box::new(failed("business principal"))),
    }
}

/// This Arizona month so far: from the 1st at midnight to `now` (BIZ-015, BIZ-025).
fn this_month(now: Timestamp) -> (Timestamp, Timestamp) {
    let local = arizona_time(now);
    let first = local
        .date()
        .first_of_month()
        .to_zoned(local.time_zone().clone());
    (first.map_or(now, |z| z.timestamp()), now)
}

/// The business's statement for `month`, from the ledger (BIZ-015, FEE-030).
async fn month_statement(
    portal: &Portal,
    business: Uuid,
    month: (Timestamp, Timestamp),
) -> Option<Statement> {
    business_statement(&portal.pool, business, month).await.ok()
}

/// BIZ-025: the panel's numbers for `business` this month, from
/// `quotes`', `picks`' and `jobs`' readers and the month's statement.
async fn your_numbers(
    db: &mut PgConnection,
    business: Uuid,
    month: (Timestamp, Timestamp),
    statement: &Statement,
) -> Option<YourNumbers> {
    let quotes = quote_numbers(db, business, month).await.ok()?;
    let picks = pick_numbers(db, business, month).await.ok()?;
    let left = left_connected(db, month).await.ok()?;
    let mine = connections(db, business, &left).await.ok()?;
    let finished = finished_counts(db, &mine, month).await.ok()?;
    let codes: Vec<String> = quotes.typical_quotes.iter().map(|t| t.0.clone()).collect();
    let names = category_names(db, &codes).await.ok()?;
    let named = |(code, tenths)| (names.get(&code).cloned().unwrap_or(code), tenths);
    Some(YourNumbers {
        cards: quotes.cards,
        cards_without_quote: quotes.cards_without_quote,
        quotes: quotes.quotes,
        picks: picks.picks,
        confirms: picks.confirms,
        fees_cents: u64::try_from(statement.totals.charges).unwrap_or(0),
        lapsed_picks: picks.lapsed,
        finished: (finished.done, finished.no, finished.other),
        typical_quotes: quotes.typical_quotes.into_iter().map(named).collect(),
    })
}

/// The links just refused, as sent, and why (BIZ-052).
type Refused<'a> = Option<(&'a LinksForm, LinkRefusal)>;

/// BIZ-038, PICK-033: each job whose pick waits for `who`'s Confirm, by number, with the path of
/// its Confirm page; none for a person who may not confirm.
async fn waiting_links(
    db: &mut PgConnection,
    who: &BusinessPrincipal,
) -> Option<Vec<(i64, String)>> {
    if !who.may(who.business(), Need::ConfirmAndBilling) {
        return Some(Vec::new());
    }
    let picks = waiting_confirms(db, who.business()).await.ok()?;
    let jobs: Vec<Uuid> = picks.iter().map(|(_, job)| *job).collect();
    let numbers = job_numbers(db, &jobs).await.ok()?;
    let link = |(pick, job): &(Uuid, Uuid)| {
        let path = CONFIRM_ROUTE.replace("{pick}", &pick.to_string());
        Some((*numbers.get(job)?, path))
    };
    picks.iter().map(link).collect()
}

/// The home page for `who`; `too_many` shows the times error and `refused` the links error with the
/// links as sent (BIZ-025, CARD-022, BIZ-046, SEC-027, OPS-026, BIZ-052).
async fn home_html(
    portal: &Portal,
    who: &BusinessPrincipal,
    (too_many, refused): (bool, Refused<'_>),
    csrf: &str,
) -> Option<String> {
    let now = portal.clock.now(); // One clock reading keeps every figure in the same month.
    let month = this_month(now);
    let statement = month_statement(portal, who.business(), month).await?;
    let mut db = portal.pool.acquire().await.ok()?;
    let times = open_cards_times(&mut db, who.member()).await.ok()?;
    let lines = sign_in_lines(&mut db, who.member()).await.ok()?;
    let inbox = InboxSwitch {
        shared: inbox_shared(&mut db, who.member()).await.ok()?,
        text_phone: lines.is_some_and(|l| !l.texting_lines.is_empty()),
    };
    let numbers = your_numbers(&mut db, who.business(), month, &statement).await?;
    let saved = review_links(&mut db, who.business()).await.ok()?;
    let waiting = waiting_links(&mut db, who).await?;
    let extras = HomeExtras {
        retry_only: None,
        monthly_email: if who.is_owner() {
            Some(
                laftly_businesses::api::missed_cards_email_on(&mut db, who.business())
                    .await
                    .ok()?,
            )
        } else {
            None
        },
        may_edit_job_types: who.may(who.business(), Need::ConfirmAndBilling),
        away_until: still_away(away_until(&mut db).await.ok()?, now),
        google: refused.map_or(saved.google(), |(f, _)| Some(f.google.as_str())),
        yelp: refused.map_or(saved.yelp(), |(f, _)| Some(f.yelp.as_str())),
        refused: refused.map(|(_, r)| r),
        waiting: &waiting,
    };
    let pool = &portal.numbers;
    business_home_page_with(&numbers, (times, too_many), (pool, &inbox), &extras, csrf).ok()
}

/// `GET` [`BUSINESS_HOME_ROUTE`]: the portal home (BIZ-025, CARD-022). Changes nothing.
async fn home(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failed("csrf token");
    };
    match home_html(&portal, &who, (false, None), &csrf).await {
        Some(html) => Html(html).into_response(),
        None => failed("home page"),
    }
}

/// The open-cards times form: its CSRF token and each ticked `time` (CARD-022). Any other field
/// name fails the parse, a 422 that stores nothing (SEC-010).
#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Vec<(String, String)>")]
struct TimesForm {
    csrf: String,
    times: Vec<String>,
}

impl TryFrom<Vec<(String, String)>> for TimesForm {
    type Error = String;

    /// Splits the posted pairs into the token and the ticked times; refuses an unknown field
    /// name (SEC-010).
    fn try_from(pairs: Vec<(String, String)>) -> Result<Self, String> {
        let mut form = Self {
            csrf: String::new(),
            times: Vec::new(),
        };
        for (name, value) in pairs {
            match name.as_str() {
                "csrf" => form.csrf = value,
                "time" => form.times.push(value),
                _ => return Err(format!("unknown field `{name}`")),
            }
        }
        Ok(form)
    }
}

impl CsrfField for TimesForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`OPEN_CARDS_ROUTE`] (CARD-022, SEC-009, SEC-042): stores `who`'s own times and goes
/// home; more than two times or an unknown value stores nothing and shows the form's error (422).
async fn save_times(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<TimesForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    match save_open_cards_times(&mut db, &who, &form.times, portal.clock.now()).await {
        Ok(Some(_)) => see_other(BUSINESS_HOME_ROUTE),
        Ok(None) => {
            drop(db);
            let csrf = csrf_token(&jar).unwrap_or_default();
            match home_html(&portal, &who, (true, None), &csrf).await {
                Some(html) => (StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response(),
                None => home_retry::render(&form.times, None, &csrf),
            }
        }
        Err(_) => failed("open-cards times"),
    }
}

/// The Google and Yelp links form (BIZ-052): its CSRF token and both links; any other field is
/// refused (SEC-010).
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LinksForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    google: String,
    #[serde(default)]
    yelp: String,
}

impl CsrfField for LinksForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`REVIEW_LINKS_ROUTE`] (BIZ-052, SEC-041, SEC-009, SEC-042): the owner's Google
/// and Yelp links, checked and stored, then home; a refused link stores nothing and shows its
/// reason (422); anyone but the owner gets the not-found answer with a security event.
async fn save_links(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<LinksForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let links = (Some(form.google.as_str()), Some(form.yelp.as_str()));
    let refusal = match save_home_links(&portal.pool, &GuardedOpener, &who, links).await {
        Ok(_) => return see_other(BUSINESS_HOME_ROUTE),
        Err(LinksChangeError::Role) => return denied(&portal, &site, &who).await,
        Err(LinksChangeError::Database) => return failed("review links"),
        Err(LinksChangeError::Refused(refusal)) => refusal,
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    match home_html(&portal, &who, (false, Some((&form, refusal))), &csrf).await {
        Some(html) => (StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response(),
        None => home_retry::render(&[], Some((&form, refusal)), &csrf),
    }
}

mod account;
use account::{
    billing, complaint_reply, complaints_get, job_page, notices, save_channel, statement,
};

mod history;
use history::{not_a_fit, notice_log, switch_get, switch_post, why_charged};

/// Keep each address at its first position, in team order followed by
/// returned-only addresses. Even an earlier team entry can be returned.
fn notice_ids(team: Vec<Uuid>, returned: Vec<Uuid>) -> impl Iterator<Item = (Uuid, bool)> {
    let flagged: BTreeSet<_> = returned.iter().copied().collect();
    let mut seen = BTreeSet::new();
    team.into_iter()
        .chain(returned)
        .filter(move |id| seen.insert(*id))
        .map(move |id| (id, flagged.contains(&id)))
}

#[cfg(test)]
mod notice_order {
    use super::{Uuid, notice_ids};

    /// The indexes must not reorder entries or lose a returned flag.
    #[test]
    fn notice_ids_keep_first_positions_and_returned_flags() {
        let [a, b, c, d] = [4, 2, 3, 1].map(Uuid::from_u128);
        let overlapping = notice_ids(vec![a, b, a], vec![c, b, c, d]);
        let expected = [(a, false), (b, true), (c, true), (d, true)];
        assert_eq!(overlapping.collect::<Vec<_>>(), expected);
        let separate = notice_ids(vec![a], vec![b, c, d]);
        assert_eq!(separate.collect::<Vec<_>>(), expected);
    }
}

#[cfg(test)]
mod money_review_edges {
    //! The home page's numbers and billing facts (BIZ-015, BIZ-025); fake data only.
    use super::{Timestamp, this_month};

    /// Arizona's month changes at 07:00 UTC, and the end is the supplied instant.
    #[test]
    fn this_month_changes_at_arizona_midnight() {
        for (now, start) in [
            ("2026-11-01T06:59:59Z", "2026-10-01T07:00:00Z"),
            ("2026-11-01T07:00:00Z", "2026-11-01T07:00:00Z"),
        ] {
            let now: Timestamp = now.parse().expect("now");
            let start: Timestamp = start.parse().expect("start");
            assert_eq!(this_month(now), (start, now));
        }
    }
}

#[cfg(test)]
#[path = "tests/month_end.rs"]
mod month_end_tests;

/// BIZ-044: each submit sets the desired state, so a repeated click cannot reverse it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MonthlyEmailForm {
    #[serde(default)]
    csrf: String,
    enabled: Option<bool>,
}

impl CsrfField for MonthlyEmailForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// BIZ-044, BIZ-051: the current owner controls only their own business's monthly summary.
async fn save_monthly_email(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<MonthlyEmailForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    if !who.is_owner() {
        return denied(&portal, &site, &who).await;
    }
    let Some(enabled) = form.enabled else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let result = {
        let Ok(mut db) = portal.pool.acquire().await else {
            return failed("connection");
        };
        laftly_businesses::api::set_missed_cards_email(&mut db, who.acting(), enabled).await
    };
    match result {
        Ok(()) => see_other(BUSINESS_HOME_ROUTE),
        Err(BusinessesError::Refused) => denied(&portal, &site, &who).await,
        Err(_) => failed("monthly email setting"),
    }
}
