//! The public pages: home, how it works, services, coverage, help and the business pages.
//!
//! English and Spanish twins share one handler where both exist. Trades and towns come from the
//! catalog and fee amounts from `payments::api`, so those follow the product's own data. The rest
//! is fixed wording; `docs/status.md` lists the promises that are ahead of the code.
//! Never break: the home page's numbers come only from stored cards and quotes
//! (`intake::api::home_numbers`), never typed. Each page reads the outage banner before it renders.
//! Only listed paths answer; there is no catch-all here.
//! Requirements: WEB-001, WEB-002, WEB-003, WEB-004, WEB-005, WEB-007, WEB-008, WEB-009, WEB-011,
//! WEB-012, WEB-015, WEB-017, WEB-018, WEB-020, WEB-021, WEB-022, WEB-023, WEB-024, WEB-025,
//! WEB-026, WEB-028, WORD-002, WORD-009, WORD-013, WORD-017, AI-018, BIZ-030, REC-009, CON-005,
//! A11Y-020.

use std::any::Any;
use std::sync::Arc;

use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{business_texting_on, homeowner_texting_number, waitlist_counts};
use laftly_catalog::api::{CategoryListing, category_list};
use laftly_core::api::{Environment, Settings, arizona_time, brand};
use laftly_payments::api::Tier;
use sqlx::{PgConnection, PgPool};

use crate::chat::{ChatCsrf, WORDS_MAX_CHARS};
use crate::home_numbers::{Claim, HOME_NUMBERS_LIMIT, HomeNumbersCache};
use crate::legal_pages::{LegalDoc, accessibility_statement};
use crate::routes::{banner_and_ai, banner_hidden, banner_shown, banner_shown_on};

/// The home page (WEB-001).
pub const HOME_PATH: &str = "/";
/// The how-it-works page (WEB-026).
pub const HOW_IT_WORKS_PATH: &str = "/how-it-works";
/// The Spanish how-it-works page (WEB-002, WEB-026).
pub const ES_HOW_IT_WORKS_PATH: &str = "/es/how-it-works";
/// The old directory site's categories path, answered with the home page (WEB-012).
pub const OLD_CATEGORIES_PATH: &str = "/categories";
/// The old directory site's events path, answered with the home page (WEB-012).
pub const OLD_EVENTS_PATH: &str = "/events";
/// The services page, one section per switched-on trade (WEB-015).
pub const SERVICES_PATH: &str = "/services";
/// The "What we cover now" page (WEB-023).
pub const COVERAGE_PATH: &str = "/coverage";
/// The help page (WEB-008).
pub const HELP_PATH: &str = "/help";
/// The page that links on to the state's contractor complaint form (WEB-011).
pub const ROC_COMPLAINT_PATH: &str = "/help/roc-complaint";
/// The Spanish home page (WEB-002).
pub const ES_HOME_PATH: &str = "/es";
/// The business page (WEB-018, WEB-020, WEB-021).
pub const BUSINESS_PATH: &str = "/business";
/// The Spanish business page (WEB-019).
pub const ES_BUSINESS_PATH: &str = "/es/business";
/// The business help page with the safety tip for people working alone (WEB-020).
pub const BUSINESS_HELP_PATH: &str = "/business/help";
/// The accessibility statement (A11Y-020).
pub const ACCESSIBILITY_PATH: &str = "/accessibility";

/// The help form's CSRF token, which `server`'s layer on `GET /help` puts in the request's
/// extensions; the page renders it as the hidden `csrf` field, empty when absent. No
/// `Debug`, so the token cannot reach a log (R6).
#[derive(Clone)]
pub struct HelpFormCsrf(pub String);

/// WEB-021, WEB-022: the "Who runs" block's optional facts, each left out while unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WhoRuns {
    /// The LLC's mailing address (`LAFTLY_POSTAL_ADDRESS`).
    pub mailing_address: Option<String>,
    /// The LLC's public record on the Arizona Corporation Commission site.
    pub record_url: Option<String>,
    /// The Lake Havasu City business license number.
    pub city_license: Option<String>,
}

impl WhoRuns {
    /// WEB-021, WEB-022: the block's facts read from `settings`.
    #[must_use]
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            mailing_address: set(settings.postal_address().ok()),
            record_url: set(settings.llc_record_url()),
            city_license: set(settings.city_business_license_number()),
        }
    }
}

/// A setting's value, or `None` while it is unset or empty (WEB-020, WEB-021).
fn set(value: Option<&str>) -> Option<String> {
    value.filter(|v| !v.is_empty()).map(str::to_owned)
}

/// WEB-020: the city business-license guide's parts, each left out while its setting is
/// empty; the whole guide is hidden while all three are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CityGuide {
    /// What the license costs (`LAFTLY_CITY_LICENSE_COST`).
    pub cost: Option<String>,
    /// How long it takes to get (`LAFTLY_CITY_LICENSE_TIME`).
    pub time: Option<String>,
    /// The city's page for it (`LAFTLY_CITY_LICENSE_URL`).
    pub url: Option<String>,
}

impl CityGuide {
    /// WEB-020: the guide's parts read from `settings`.
    #[must_use]
    pub fn from_settings(settings: &Settings) -> Self {
        let [cost, time, url] = settings.city_license_guide().map(set);
        Self { cost, time, url }
    }

    /// WEB-020: whether any part is set, so the guide shows.
    fn shown(&self) -> bool {
        self.cost.is_some() || self.time.is_some() || self.url.is_some()
    }
}

/// TXT-035, WEB-024, WEB-017: a configured sending number (business or homeowner),
/// held type-erased because `site` may not name `messaging`'s `SendingNumber` (`kit/layers.json`);
/// the pages hand it back to `businesses::api`'s readers, which fix its type. Equal only to itself.
#[derive(Clone, Default)]
struct HeldNumber(Option<Arc<dyn Any + Send + Sync>>);

impl std::fmt::Debug for HeldNumber {
    /// Whether a number is set, never the number.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "set" } else { "unset" })
    }
}

impl PartialEq for HeldNumber {
    /// Both unset, or the same held number.
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

impl Eq for HeldNumber {}

// --- Settings of these pages --------------------------------------------------------------------
// The home page's numbers show only above a set count of jobs. The texting number shows only with
// its consent line directly after it, and only while texting is live; a failed read shows nothing.

/// The site pages' settings: WEB-028's threshold, the "Who runs" facts, the business number and
/// the homeowner number with the Gate C launch date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitePages {
    min_jobs: u32,
    who: WhoRuns,
    guide: CityGuide,
    business: HeldNumber,
    homeowner: HeldNumber,
    launch: Option<Timestamp>,
}

impl Default for SitePages {
    /// WEB-028's default threshold of 50 and no optional "Who runs" fact.
    fn default() -> Self {
        Self {
            min_jobs: 50,
            who: WhoRuns::default(),
            guide: CityGuide::default(),
            business: HeldNumber::default(),
            homeowner: HeldNumber::default(),
            launch: None,
        }
    }
}

impl SitePages {
    /// WEB-020, WEB-021, WEB-028: the pages' settings from `settings`.
    #[must_use]
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            min_jobs: settings.home_numbers_min_jobs(),
            who: WhoRuns::from_settings(settings),
            guide: CityGuide::from_settings(settings),
            business: HeldNumber::default(),
            homeowner: HeldNumber::default(),
            launch: None,
        }
    }

    /// TXT-035, WEB-024: these pages with the configured business sending number
    /// (`LAFTLY_BUSINESS_NUMBER` as `server::business_number` parses it, a
    /// `messaging::api::SendingNumber`). `None`, or a value of any other type, counts as no number,
    /// so the business page shows the switch-off line.
    #[must_use]
    pub fn with_business_number<N: Any + Send + Sync>(mut self, number: Option<N>) -> Self {
        let held = number.map(|n| Arc::new(n) as Arc<dyn Any + Send + Sync>);
        self.business = HeldNumber(held);
        self
    }

    /// WEB-017, CON-005: these pages with the configured homeowner sending number
    /// (`LAFTLY_HOMEOWNER_NUMBER`, a `messaging::api::SendingNumber`) and the Gate C launch instant
    /// (`LAFTLY_LAUNCH_DATE`). `None`, or a number of any other type, shows no texting number.
    #[must_use]
    pub fn with_homeowner_texting<N: Any + Send + Sync>(
        mut self,
        number: Option<N>,
        launch: Option<Timestamp>,
    ) -> Self {
        let held = number.map(|n| Arc::new(n) as Arc<dyn Any + Send + Sync>);
        (self.homeowner, self.launch) = (HeldNumber(held), launch);
        self
    }
}

/// WEB-028: the numbers as the home page shows them.
#[derive(Debug, Clone)]
pub(crate) struct Shown {
    requests: u32,
    wait: Option<String>,
    per_request: String,
    range: String,
    trades: String,
}

#[cfg(test)]
impl Shown {
    /// Fake numbers for the crate's page tests (no database).
    pub(crate) fn fake() -> Self {
        Self {
            requests: 64,
            wait: Some("3 hours".to_owned()),
            per_request: "2.5".to_owned(),
            range: "Mar 1, 2027 to Apr 1, 2027".to_owned(),
            trades: "4 trades".to_owned(),
        }
    }
}

/// The fee amounts in whole dollars, from the fee tiers (WEB-026).
struct Fees {
    small: u64,
    medium: u64,
    large: u64,
}

impl Fees {
    fn from_tiers() -> Self {
        Self {
            small: Tier::Small.cents() / 100,
            medium: Tier::Medium.cents() / 100,
            large: Tier::Large.cents() / 100,
        }
    }
}

/// INT-048: the market names the home page reads from `markets.yaml`: the
/// kicker's name and state, and the name in running text. Never typed into the template.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HomeMarket {
    name: String,
    short_name: String,
    state_name: String,
}

/// Why the home page has no market values: a refused markets file, no market, or a
/// market without `short_name` or `state_name`. Carries no value.
#[derive(Debug)]
struct NoMarket;

impl std::fmt::Display for NoMarket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("home page market values missing")
    }
}

impl std::error::Error for NoMarket {}

/// INT-048: the one market `catalog::api::markets` lists (a unit test fails on a
/// second one, so a second market forces the copy question), with both names it needs.
fn home_market() -> Result<HomeMarket, NoMarket> {
    let markets = laftly_catalog::api::markets().map_err(|_| NoMarket)?;
    let market = markets.markets().first().ok_or(NoMarket)?;
    let (Some(short_name), Some(state_name)) = (&market.short_name, &market.state_name) else {
        return Err(NoMarket);
    };
    Ok(HomeMarket {
        name: market.name.clone(),
        short_name: short_name.clone(),
        state_name: state_name.clone(),
    })
}

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    banner_shown: bool,
    numbers: Option<Shown>,
    who: WhoRuns,
    fees: Fees,
    market: HomeMarket,
    csrf: String,
    words_max: usize,
    texting: Option<String>,
}

#[derive(Template)]
#[template(path = "how_it_works.html")]
struct HowItWorksPage {
    banner_shown: bool,
    fees: Fees,
}

#[derive(Template)]
#[template(path = "es_how_it_works.html")]
struct EsHowItWorksPage {
    banner_shown: bool,
    fees: Fees,
}

/// WEB-015: the services page's switched-on trades, licensed or not by `license_kind`.
#[derive(Template)]
#[template(path = "services.html")]
struct ServicesPage {
    banner_shown: bool,
    trades: Vec<CategoryListing>,
}

/// WEB-023: the coverage page's open and "not yet" names.
#[derive(Template)]
#[template(path = "coverage.html")]
struct CoveragePage {
    banner_shown: bool,
    open: Vec<String>,
    not_yet: Vec<String>,
}

/// WEB-008, WEB-025, AI-018: the help page; `old_name` is the brand file's `forbidden_alone` word.
#[derive(Template)]
#[template(path = "help.html")]
struct HelpPage {
    who: WhoRuns,
    banner_shown: bool,
    ai_on: bool,
    old_name: String,
    csrf: String,
}

/// WEB-011: the ROC complaint page.
#[derive(Template)]
#[template(path = "roc_complaint.html")]
struct RocComplaintPage {
    banner_shown: bool,
}

/// WEB-002: the Spanish home page.
#[derive(Template)]
#[template(path = "es_home.html")]
struct EsHomePage {
    banner_shown: bool,
    who: WhoRuns,
    fees: Fees,
    market: HomeMarket,
    texting: Option<String>,
}

/// WEB-020: a switched-on trade's fake sample card; `guide` for a no-license trade.
struct SampleCard {
    code: String,
    name: String,
    guide: bool,
}

/// WEB-020: a switched-off trade and how many waitlisted businesses chose it.
struct Waiting {
    name: String,
    waiting: u32,
}

/// What both business pages show (WEB-018 to WEB-021, WEB-025, BIZ-030, REC-009).
struct BusinessFacts {
    cards: Vec<SampleCard>,
    later: Vec<Waiting>,
    guide: CityGuide,
    who: WhoRuns,
    fees: Fees,
    old_name: String,
}

/// WEB-018, WEB-020, WEB-021, WEB-024: the business page.
#[derive(Template)]
#[template(path = "business.html")]
struct BusinessPage {
    banner_shown: bool,
    texting_on: bool,
    facts: BusinessFacts,
}

/// WEB-019: the Spanish business page.
#[derive(Template)]
#[template(path = "es_business.html")]
struct EsBusinessPage {
    banner_shown: bool,
    texting_on: bool,
    facts: BusinessFacts,
}

/// WEB-020: the business help page.
#[derive(Template)]
#[template(path = "business_help.html")]
struct BusinessHelpPage {
    banner_shown: bool,
}

/// A11Y-020: the accessibility statement page, its text the rendered statement document.
#[derive(Template)]
#[template(path = "accessibility.html")]
struct AccessibilityPage<'a> {
    banner_shown: bool,
    doc: &'a LegalDoc,
}

/// WEB-008, WEB-011, WEB-015, WEB-023: the services, coverage, help and ROC complaint pages over
/// `pool`; `env` is the environment the AI switch is read in (AI-018).
pub fn help_routes(pool: PgPool, env: Environment) -> Router {
    help_routes_with(pool, env, &SitePages::default())
}

/// WEB-022: serve both languages on Help with the same public facts as the home pages.
pub fn help_routes_with(pool: PgPool, env: Environment, pages: &SitePages) -> Router {
    let who = pages.who.clone();
    let help = {
        let pool = pool.clone();
        move |csrf: Option<Extension<HelpFormCsrf>>| {
            let who = who.clone();
            let pool = pool.clone();
            async move {
                let csrf = csrf.map(|Extension(HelpFormCsrf(token))| token);
                respond(help_html(&pool, env, csrf.unwrap_or_default(), who).await)
            }
        }
    };
    let listed = |coverage: bool| {
        let pool = pool.clone();
        move || async move { listed_page(&pool, coverage).await }
    };
    let (services, coverage) = (listed(false), listed(true));
    let roc = move || async move {
        let banner_shown = banner_shown(&pool).await;
        respond(RocComplaintPage { banner_shown }.render())
    };
    Router::new()
        .route(SERVICES_PATH, get(services))
        .route(COVERAGE_PATH, get(coverage))
        .route(HELP_PATH, get(help))
        .route(ROC_COMPLAINT_PATH, get(roc))
}

/// WEB-008, WEB-025, WORD-009, AI-018: the help page with the AI switch read as it renders; a
/// failed read shows the switched-off wording and logs one warning with no values (R5).
async fn help_html(
    pool: &PgPool,
    env: Environment,
    csrf: String,
    who: WhoRuns,
) -> Result<String, askama::Error> {
    let (banner_shown, ai_on) = banner_and_ai(pool, env).await;
    HelpPage {
        who,
        banner_shown,
        ai_on,
        old_name: old_name(),
        csrf,
    }
    .render()
}

/// WEB-025: the brand file's `forbidden_alone` word, never typed.
fn old_name() -> String {
    brand()
        .forbidden_alone()
        .first()
        .cloned()
        .unwrap_or_default()
}

/// WEB-015 (services, when not `coverage`) or WEB-023 (coverage), read from the catalog's list;
/// a failed read is a bare 500 with one warning and no values (R5), never an empty list.
async fn listed_page(pool: &PgPool, coverage: bool) -> Response {
    let read = async {
        let mut db = pool.acquire().await.ok()?;
        let list = category_list(&mut db).await.ok()?;
        Some((list, banner_shown_on(&mut db).await))
    };
    let Some((list, banner_shown)) = read.await else {
        tracing::warn!("category list read failed; the page is not shown");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let (on, off): (Vec<_>, Vec<_>) = list.categories.into_iter().partition(|c| c.enabled);
    if !coverage {
        return respond(
            ServicesPage {
                banner_shown,
                trades: on,
            }
            .render(),
        );
    }
    let off = off.into_iter().map(|c| c.name);
    let page = CoveragePage {
        banner_shown,
        open: on.into_iter().map(|c| c.name).collect(),
        not_yet: off.chain(list.not_offered).collect(),
    };
    respond(page.render())
}

mod routes;

use routes::respond;
#[cfg(test)]
pub(crate) use routes::{es_home_page, home_page, shown_number};
pub use routes::{home_html, page_routes, page_routes_with};

/// WEB-026: the how-it-works page, in Spanish when `spanish` (WEB-002).
///
/// # Errors
///
/// The template's error.
pub async fn how_it_works_html(pool: &PgPool, spanish: bool) -> Result<String, askama::Error> {
    let (banner_shown, fees) = (banner_shown(pool).await, Fees::from_tiers());
    if spanish {
        EsHowItWorksPage { banner_shown, fees }.render()
    } else {
        HowItWorksPage { banner_shown, fees }.render()
    }
}

/// WEB-028: the computed numbers (`Some(None)` below `min_jobs`), or `None` when the read
/// fails (one warning, no values, R5).
async fn numbers(db: &mut PgConnection, min_jobs: u32) -> Option<Option<Shown>> {
    let read = laftly_intake::api::home_numbers(db, min_jobs).await;
    let Some(found) = read
        .map_err(|_| tracing::warn!("home numbers read failed; the page shows none"))
        .ok()?
    else {
        return Some(None);
    };
    let day = |at| arizona_time(at).strftime("%b %-d, %Y").to_string();
    Some(Some(Shown {
        requests: found.requests,
        wait: found.median_first_quote.map(wait_words),
        per_request: format!(
            "{}.{}",
            found.quotes_per_request_tenths / 10,
            found.quotes_per_request_tenths % 10
        ),
        range: format!("{} to {}", day(found.cards_from), day(found.cards_to)),
        trades: plural(found.trades, "trade"),
    }))
}

/// WEB-028: a median wait in words: whole minutes under two hours, else the nearest hour.
fn wait_words(wait: SignedDuration) -> String {
    let minutes = u32::try_from(wait.as_secs().max(0) / 60).unwrap_or(u32::MAX);
    if minutes < 120 {
        plural(minutes, "minute")
    } else {
        plural(minutes.saturating_add(30) / 60, "hour")
    }
}

/// `n` and `word`, with an "s" unless `n` is 1.
fn plural(n: u32, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

#[cfg(test)]
mod tests;
