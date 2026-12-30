//! Picking a quote: the review step, the code, and the page shown once it is picked.
//!
//! The most important thing a homeowner does here: it decides which business may pay for the
//! introduction.
//! Never break: nothing is picked without a right code and a ticked share box; a page never says a
//! pick was made when it wasn't; and "By picking, you agree to the Terms" is the only small print
//! beside the final button.
//! Tested by `src/tests/pick_flow.rs` and `tests/e2e/pick_flow.spec.ts`.
//! Requirements: PICK-008, PICK-012, PICK-013, PICK-014, PICK-016, PICK-017, PICK-018, PICK-021,
//! PICK-032, PICK-042, PICK-045, PICK-047, PICK-049, PICK-053, PICK-054, A11Y-010, A11Y-011,
//! A11Y-012, A11Y-013, A11Y-014, A11Y-015, A11Y-016, A11Y-031, A11Y-032, CON-029, PRIV-001,
//! PRIV-003, PRIV-005, TERMS-016, SEC-014, SEC-020.

use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use askama::Template;
use axum::Router;
use axum::extract::{ConnectInfo, FromRef, FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::post;
use axum_extra::extract::cookie::CookieJar;
use jiff::Timestamp;
use laftly_adapters::api::{CodeChannel, VerifyAdapter};
use laftly_businesses::api::{homeowner_texting_number, public_names};
use laftly_core::api::{ClientIpPolicy, Clock, IdSecret, LinkToken};
use laftly_intake::api::{Admission, job_homeowner, job_language, paused_by_homeowner};
use laftly_jobs::api::quote_token::resolve;
use laftly_jobs::api::{JobStatus, current, job_number};
use laftly_messaging::api::{Language, SendWindow, SendingNumber, contact_unlisted, send_window};
use laftly_picks::api::rules::{CodeVia, SendAsk, SendRefused, Stage, parse_code, stage};
use laftly_picks::api::{
    Browser, ChosenTier, CodeCheck, CodeSent, PageCodeKeys, ask_backup, backup_changed,
    check_page_code, conversation_address, page_code_channel, send_email_code, send_page_code,
    share_ticked, store_backup, tick_share, waiting_quote,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;

use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;
use sqlx::{Connection, PgPool, Postgres};

use crate::limits::{admit_code_send, admit_code_try, admit_pick_choice_on};
use crate::moved_link::{MovedLinks, browser, follow_moved};
use crate::pick_code_words::{
    CALL_OFFER, CALL_SENT, CALL_UNAVAILABLE, CANT_TEXT, CAPPED, CODE_SENT, CODE_UNAVAILABLE,
    CONFIRMED, COOLING_DOWN, EMAIL_SENT, NOT_OPEN, NOT_SENT, PageLine, TAKEN, TOO_MANY,
};
use crate::quote_cards::review_price;
use crate::quote_page::{Numbered, QUOTE_PAGE_ROUTE, quote_packages, shown_page, token_expired};
use crate::security::{CsrfField, CsrfForm, WebSecurity, no_store, refuse_cross_site};
use crate::session::csrf_token;

mod package;
mod submission;

pub(crate) use package::tier_value;
use package::{Package, posted_tier, read_tier, tier_cookie};
use submission::{Asked, Stored, store};

// --- How a pick goes ----------------------------------------------------------------------------
// 1. A quote card's Pick button posts to the quote page's own address and gets the review step:
// what happens next, an optional backup quote, the box that agrees to share contact details, and
// the Terms line beside the final button.
// 2. The final Pick posts to [`PICK_ROUTE`], which texts a code and shows the code step. With
// texting off or not possible the code goes by email, or by a call when there is no address.
// 3. "Finish my pick" posts to [`CODE_ROUTE`] with the code and how the business may reach the
// homeowner. A right code starts the submission transaction. The page can still return
// to the quote if its package changed, or report that the pick is no longer available.
// Only a committed pick reaches the result page. See submission::store for the lock order
// and the terms, contact choice and notice saved with that pick.
//
// Until a business has confirmed, a new pick replaces the waiting one. Every step works without
// JavaScript, and pressing a button twice changes nothing the first press didn't.

/// The final Pick's route on the review step (PICK-016, PICK-017).
pub const PICK_ROUTE: &str = "/q/{token}/pick";

/// The code-and-contact step's route (PICK-013, PICK-018).
pub const CODE_ROUTE: &str = "/q/{token}/code";

/// The language of the review step's Terms line (PICK-016: English and Spanish).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageLanguage {
    /// English.
    En,
    /// Spanish.
    Es,
}

impl PageLanguage {
    /// The page language for the request's language `language` (`intake::api::job_language`):
    /// the one rule the review step, the code step and the stored acceptance all read, so the
    /// acceptance names the line the page showed (PICK-016, TERMS-016).
    pub(crate) const fn of(language: Language) -> Self {
        match language {
            Language::En => Self::En,
            Language::Es => Self::Es,
        }
    }

    /// The `lang` code, the words before the link and the link's word (PICK-016).
    const fn terms(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::En => ("en", "By picking, you agree to the", "Terms"),
            Self::Es => ("es", "Al elegir, usted acepta los", "Términos"),
        }
    }
}

/// The posted Pick form: the CSRF token, the quote's number on the page (PICK-008), the
/// backup's number, empty for "No backup" (PICK-047), the share box, `yes` when ticked
/// (PICK-049), a tiers quote's package as [`tier_value`] writes it (PICK-053), and the business
/// the number was shown for, optional so a post without it resolves the number.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PickForm {
    #[serde(default)]
    csrf: String,
    quote: usize,
    #[serde(default)]
    backup: String,
    #[serde(default)]
    share: String,
    #[serde(default)]
    tier: String,
    #[serde(default)]
    business: String,
}

impl CsrfField for PickForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The review step or the result (`templates/pick_review.html`).
#[derive(Template)]
#[template(path = "pick_review.html")]
pub(crate) struct ReviewView {
    /// The request (job) number.
    pub(crate) request: i64,
    /// The quote's number on the page.
    pub(crate) quote: usize,
    /// The quote page's token, for "Go back" and the final form's address.
    pub(crate) token: String,
    /// The final form's CSRF token (SEC-042).
    pub(crate) csrf: String,
    /// `lang`, lead words and link word of the Terms line.
    pub(crate) terms: (&'static str, &'static str, &'static str),
    /// `true` once the pick is stored: the result shows instead of the review.
    pub(crate) done: bool,
    /// `true` when the final Pick was pressed before the page pick exists: the review shows again
    /// under "Nothing was picked".
    pub(crate) not_open: bool,
    /// The result's acceptance end time, worded by the caller (PICK-045, the window).
    pub(crate) accept_by: Option<String>,
    /// The other available quotes' numbers in arrival order, the backup's choices (PICK-047).
    pub(crate) others: Vec<usize>,
    /// The backup she posted, kept selected when the review shows again (A11Y-012).
    backup: Option<usize>,
    /// `true` when the final Pick came with the share box unticked (PICK-049, A11Y-011).
    share_error: bool,
    /// The share box's language (PICK-049).
    language: PageLanguage,
    /// The code and the news of the pick go by text; else the page names no channel (PICK-029).
    texted: bool,
    /// The type and amount of the quote she is picking (PICK-002, PICK-017); none leaves both out.
    price: Option<[String; 2]>,
    package: Option<Package>,
    /// The picked business's name for the share box; `None` names it by its quote number.
    business: Option<String>,
    /// The business quote `quote` was shown for, carried by the final form (PICK-008).
    pub(crate) bound: String,
}

impl ReviewView {
    /// The review step for quote `quote` of request `request` (PICK-017).
    pub(crate) fn review(request: i64, quote: usize, token: String, csrf: String) -> Self {
        let terms = PageLanguage::En.terms();
        Self {
            request,
            quote,
            token,
            csrf,
            terms,
            done: false,
            not_open: false,
            accept_by: None,
            others: Vec::new(),
            backup: None,
            share_error: false,
            language: PageLanguage::En,
            texted: true,
            price: None,
            package: None,
            business: None,
            bound: String::new(),
        }
    }

    /// PICK-049: the share box's label, "Share my first name and the job address with
    /// <Business> once they accept.", in the page's language.
    fn share_label(&self) -> String {
        let quote = self.quote;
        match (self.language, self.business.as_deref()) {
            (PageLanguage::En, Some(name)) => {
                format!("Share my first name and the job address with {name} once they accept.")
            }
            (PageLanguage::En, None) => format!(
                "Share my first name and the job address with the business for quote #{quote} once they accept."
            ),
            (PageLanguage::Es, Some(name)) => format!(
                "Compartir mi nombre de pila y la dirección del trabajo con {name} cuando acepte."
            ),
            (PageLanguage::Es, None) => format!(
                "Compartir mi nombre de pila y la dirección del trabajo con la empresa de la cotización #{quote} cuando acepte."
            ),
        }
    }

    /// PICK-049, A11Y-011: the error beside the unticked share box.
    const fn share_error_text(&self) -> &'static str {
        match self.language {
            PageLanguage::En => {
                "Tick the box to pick this quote. They get your first name and job address only if they accept."
            }
            PageLanguage::Es => {
                "Marque la casilla para elegir esta cotización. Solo reciben su nombre de pila y la dirección del trabajo si aceptan."
            }
        }
    }

    /// Whether quote `n` is the backup she posted (A11Y-012).
    fn chosen(&self, n: &usize) -> bool {
        self.backup == Some(*n)
    }

    /// The same view with the Terms line and the share box in `language` (PICK-016, PICK-049);
    /// [`review_view`] gives it the request's language.
    #[must_use]
    pub(crate) fn in_language(mut self, language: PageLanguage) -> Self {
        self.terms = language.terms();
        self.language = language;
        self
    }

    /// The same view naming `business` in the share box (PICK-049); [`review_view`]
    /// gives it the business's public name.
    #[must_use]
    pub(crate) fn for_business(mut self, business: &str) -> Self {
        self.business = Some(business.to_owned());
        self
    }
}

/// The page shown once a page pick of quote `quote` on request `request` is stored, with `token`
/// for the link back to the quote page: its heading takes focus (A11Y-014), then PICK-045's next
/// steps and, when `accept_by` is given, "The business has until <accept_by> to accept." (PICK-045:
/// the portal shows the acceptance end time; the Confirm window supplies it), the "Add
/// Laftly to your contacts" card and the after-Done line (PICK-054). The stored page pick
/// calls it. Only the review step hides the end time (TD-PICK-28).
///
/// # Errors
///
/// [`askama::Error`] when the template fails to render.
pub fn result_page(
    request: i64,
    quote: usize,
    token: String,
    accept_by: Option<String>,
) -> Result<String, askama::Error> {
    let mut view = ReviewView::review(request, quote, token, String::new());
    view.done = true;
    view.accept_by = accept_by;
    view.render()
}

/// The global daily Verify count at which page codes stop and the High alert goes (PICK-055);
/// [`PickCodeKeys::new`] uses it until a setting names another.
pub const VERIFY_DAILY_THRESHOLD: i64 = 500;

// --- What sending a code needs ------------------------------------------------------------------
// Without these keys (local development and the browser tests) the page says that no code was sent,
// and nothing is picked. This crate never sees the homeowner's phone: `picks::api` reads it from
// the vault and sends the code.

/// What the page pick needs beyond the pool: the Verify client, the vault `picks` reads
/// the phone from, the `ID_SECRET` for the send's idempotency key, the published homeowner Terms
/// a pick accepts (version and exact text, TERMS-016), the global daily Verify threshold and the
/// client-IP policy the per-IP code limits read (SEC-040; the default one until set).
/// `server` builds it as it builds the job-text keys; no `Debug`, it holds keys.
pub struct PickCodeKeys<V> {
    verify: V,
    vault: Vault,
    secret: SecretString,
    terms: (String, &'static str),
    threshold: i64,
    client_ip: Option<ClientIpPolicy>,
    texting: (Option<SendingNumber>, Option<Timestamp>),
}

impl<V> PickCodeKeys<V> {
    /// The keys over `verify`, `vault` and `secret`, accepting the Terms `terms` (version, exact
    /// published text), with [`VERIFY_DAILY_THRESHOLD`].
    #[must_use]
    pub fn new(
        verify: V,
        vault: Vault,
        secret: SecretString,
        terms: (String, &'static str),
    ) -> Self {
        Self {
            verify,
            vault,
            secret,
            terms,
            threshold: VERIFY_DAILY_THRESHOLD,
            client_ip: ClientIpPolicy::from_pairs(std::iter::empty()).ok(),
            texting: (None, None),
        }
    }

    /// The same keys with another global daily Verify threshold (PICK-055).
    #[must_use]
    pub fn with_threshold(mut self, threshold: i64) -> Self {
        self.threshold = threshold;
        self
    }

    /// The same keys reading the client IP for the per-IP code limits through `policy` (SEC-014,
    /// SEC-020, SEC-040); `server` sets it from the settings.
    #[must_use]
    pub fn with_client_ip(mut self, policy: ClientIpPolicy) -> Self {
        self.client_ip = Some(policy);
        self
    }

    /// PICK-029, TXT-034: the configured homeowner number and Gate C instant.
    #[must_use]
    pub fn with_homeowner_texting(
        mut self,
        number: Option<SendingNumber>,
        launch: Option<Timestamp>,
    ) -> Self {
        self.texting = (number, launch);
        self
    }

    fn code_keys(&self) -> PageCodeKeys<'_, V> {
        PageCodeKeys {
            verify: &self.verify,
            vault: &self.vault,
            secret: &self.secret,
        }
    }
}

/// The client IP the per-IP code limits count (SEC-014, SEC-020, SEC-040): the keys'
/// `ClientIpPolicy` over the headers and the socket peer (`0.0.0.0` when served without connect
/// info, or the peer itself without keys).
struct ClientIp(IpAddr);

impl<V: Send + Sync> FromRequestParts<PickFlow<V>> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, flow: &PickFlow<V>) -> Result<Self, Infallible> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |info| info.0.ip());
        let policy = flow.keys.as_ref().and_then(|keys| keys.client_ip.as_ref());
        Ok(Self(
            policy.map_or(peer, |p| p.client_ip(&parts.headers, peer)),
        ))
    }
}

/// The routes' state: the pool, the clock the 30-day rule reads, the refusals' state and the
/// page pick's keys (`None` in dev, `Ci` and the end-to-end runs).
struct PickFlow<V> {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    keys: Option<Arc<PickCodeKeys<V>>>,
}

impl<V> Clone for PickFlow<V> {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            clock: Arc::clone(&self.clock),
            security: self.security.clone(),
            keys: self.keys.clone(),
        }
    }
}

impl<V> FromRef<PickFlow<V>> for WebSecurity {
    fn from_ref(flow: &PickFlow<V>) -> Self {
        flow.security.clone()
    }
}

/// The pick flow's router over `pool`, timed by `clock` (PICK-013, PICK-016, PICK-017):
/// `POST /q/{token}` (the review step), `POST` [`PICK_ROUTE`] and `POST` [`CODE_ROUTE`], behind
/// the cross-site refusal and `no-store`. With `keys` the final Pick sends the code and "Finish my
/// pick" stores the pick; without them nothing is sent or stored and the page says so.
/// `server::build_router` merges it beside the quote page's `GET`.
pub fn pick_flow_routes<V>(
    pool: PgPool,
    clock: Arc<dyn Clock>,
    keys: Option<PickCodeKeys<V>>,
) -> Router
where
    V: VerifyAdapter + Send + Sync + 'static,
{
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    // `None` too for an `ID_SECRET` too short to key a token.
    let secret = keys
        .as_ref()
        .and_then(|k| IdSecret::new(1, k.secret.clone()).ok());
    let links = MovedLinks {
        pool: pool.clone(),
        secret: secret.map(Arc::new),
    };
    let state = PickFlow {
        pool,
        clock,
        security: security.clone(),
        keys: keys.map(Arc::new),
    };
    Router::new()
        .route(QUOTE_PAGE_ROUTE, post(review::<V>))
        .route(PICK_ROUTE, post(final_pick::<V>))
        .route(CODE_ROUTE, post(code_step::<V>))
        .with_state(state)
        .layer(from_fn_with_state(links, follow_moved))
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

// --- Steps 1 and 2: the review, and the final Pick ----------------------------------------------
// Both check the link and the quote again. The final Pick is refused with the reason beside the box
// when the share box is not ticked, and then nothing is sent or stored.

/// `POST /q/{token}`: the review step for a quote that can still be picked (PICK-017); a bad link
/// is a bare 404 (SEC-037), a quote that can't be picked goes back to the quote page.
async fn review<V>(
    State(flow): State<PickFlow<V>>,
    Path(raw): Path<String>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<PickForm>,
) -> Response {
    let (job, request, bound, others, quotes) = match pickable(&flow, &raw, &form).await {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            backups,
            quotes,
        }) => (job, request, bound, numbers(&backups), quotes),
        Ok(Pickable::Confirmed { .. } | Pickable::No) => return back(&raw, form.quote),
        Err(status) => return status.into_response(),
    };
    let given = read_tier(&form.tier);
    let tier = match tier_or_again(&flow, (job, form.quote, &quotes), given).await {
        Ok(tier) => tier,
        Err(no) => return no.answer(&raw, form.quote),
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let cookie = (tier.as_ref()).map(|t| tier_cookie(&raw, form.quote, t));
    let place = (job, request, &bound);
    let mut view = review_view(&flow, place, (form.quote, tier), (raw, csrf)).await;
    view.others = others;
    match cookie {
        Some(cookie) => (jar.add(cookie), render(view)).into_response(),
        None => render(view),
    }
}

mod review;
use review::NoTier;
use review::{Start, again, final_pick, review_view, started, tier_or_again, will_text};

mod delivery;
use delivery::bound_in;

#[cfg(test)]
pub(crate) use delivery::takes_pick;
use delivery::{
    Bound, PAGE_ASK, Pickable, back, backup_place, delivery, done, failed, numbers, pickable,
    render, route_off_text, send_admitted, try_admitted,
};

mod codes;
use codes::{CodeForm, CodeView, code_language, code_step};
#[cfg(test)]
use codes::{code_problem, email_problem, reach_problem};

#[cfg(test)]
#[path = "tests/pick_flow_code.rs"]
mod code_tests;

#[cfg(test)]
#[path = "tests/pick_flow_share.rs"]
mod share_tests;

#[cfg(test)]
#[path = "tests/pick_flow_real_time.rs"]
mod real_time_tests;
