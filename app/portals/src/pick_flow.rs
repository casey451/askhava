//! The quote page's pick review step and the pick result (PICK-016, PICK-017, PICK-045, PICK-054,
//! A11Y-014, A11Y-031; T055, D-1248 to D-1251).
//!
//! A quote card's Pick form posts to the quote page's own address (`POST /q/{token}`); the answer
//! is the review step (`templates/pick_review.html`): what happens next, "or reply <n> YES", a
//! "Go back" link to the card, and the final Pick form posting to [`PICK_ROUTE`] with only "By
//! picking, you agree to the Terms" directly beside its button (PICK-016) and no Confirm end time
//! (TD-PICK-28). The review lists the Verify code step (PICK-013, T187) the final Pick starts;
//! until it and the stored page pick exist, the final POST re-checks the link and the quote and
//! shows the review again under "Nothing was picked", so no page claims a pick that was not made
//! (D-1248, D-1251). A quote can be picked from the first quote (PICK-012) until the business
//! confirms: in Awaiting confirm a new page pick replaces the waiting one (PICK-032, PICK-045,
//! D-1251). [`result_page`] renders the page shown once a pick is stored: its heading takes focus
//! on load (A11Y-014), it shows the acceptance end time when the caller has it (PICK-045), the Ask
//! Hava contact card and the after-Done line (PICK-054). Both routes are POST only,
//! behind the cross-site refusal, read through [`CsrfForm`], `no-store` and `noindex`; neither
//! changes anything, so a double submit is harmless (A11Y-031). No name, phone or address is read.
//!
//! T187 adds the code-and-contact step (`templates/pick_code.html`, `POST` [`CODE_ROUTE`]): how the
//! business reaches her, a call through the masked number or an email she shares (PICK-018; the
//! accepted-quote copy goes to that email, PICK-042), and
//! one `autocomplete="one-time-code"` code field that takes paste (PICK-014, A11Y-013, A11Y-032).
//! Labels and hints come before each input (A11Y-010); a failed submit gets an "Error: " title, a
//! focused summary linking each field and kept values (A11Y-011, A11Y-012); the code's 10-minute
//! limit is said up front in plain words, with "Send a new code" in the same form keeping her
//! choices (A11Y-015, A11Y-016). Without [`PickCodeKeys`] (dev, `Ci` and the end-to-end runs) the
//! page says no code was sent and nothing is picked, word for word as before (D-1248, D-1264).
//!
//! T246 (D-1516) builds the page pick with the keys: the final Pick is the code step. It
//! re-checks the link and [`JobStatus::takes_pick`]; picking the quote that already waits shows
//! the result and sends no code; a job paused by the homeowner (CON-029) or a number
//! `messaging::api::send_window` says can't be texted gets no code and a line saying nothing was
//! picked; otherwise `picks::api::send_page_code` texts the code to her vaulted phone, which
//! `portals` never sees (PICK-013, PRIV-003). "Finish my pick" checks the fields, then the code
//! (`picks::api::check_page_code`; a malformed code counts no try), and on a passed code runs one
//! transaction: `picks::api::page_pick` and the terms acceptance with channel `quote_page`
//! (PICK-016, TERMS-016), then the result page (PICK-045). From Payment pending on the page shows
//! the confirmed line and stores nothing. T266 (D-1761): the same transaction stores her contact
//! choice (`picks::api::record_contact_choice`) and, for email, seals the address into her vault
//! contact only (`privacy::api::store_shared_email`); a failed code keeps both on the page and
//! stores nothing (PICK-018, PICK-042, PRIV-001). A text pick stores no choice: a masked call.
//!
//! T157 (PICK-047, D-400): the review step lists the other available quotes in arrival order under
//! "If the business for quote #<n> can't take it, move my pick to:", "No backup" selected and
//! nothing else preselected.
//! The final Pick stores what she asked for with `picks::api::store_backup`, tied to her
//! browser (the SHA256 of the page's CSRF token); it counts only once `store` binds it with
//! `picks::api::bind_backup` in the pick's transaction after her code passed (D-2661). Pressing
//! Pick again on the waiting quote with a different backup (`picks::api::backup_changed`) sends a
//! code instead of the result, and the change counts after it passes. Laftly never fills it in.
//!
//! T214 (PICK-049, D-3032): the review step's share box (`share`, value `yes`) starts unticked and
//! sits before the final Pick button. Unticked or missing, the final Pick shows the review again
//! with a focused error summary and the error beside the box, her backup kept, and sends and stores
//! nothing; ticked, `picks::api::tick_share` logs it with the backup, `store` stores no pick for a
//! quote this browser never ticked, and `picks::api::bind_share` logs the tick with the pick.
//!
//! T440 (PICK-053, PICK-021, D-2332, D-3626): a tiers quote's card posts one package (`tier`, its
//! place, cents and hex name as [`tier_value`] writes them). The review step checks it against the
//! quote's packages now and keeps it in the `__Host-laftly-tier` cookie, bound to this link and
//! quote, which the final Pick and the code step read (their templates carry no package). No
//! package or a stale one sends the card back with the choices and an error (`?choose=<n>`);
//! [`store`] calls `picks::api::page_pick_tier`, whose [`TierPick::Choose`] rolls back too.
//!
//! T441 (PICK-008, PRIV-005, D-2632, D-3878, D-3879): the page, its packages and the forms number
//! quotes by their kept shown number (`quote_page::shown_page`), and the review, pick and code
//! forms carry `business`, the business that number was shown for (optional: a post without it
//! resolves the number). A number that no longer maps to that business is a quote that can't be
//! picked: back to the card, or rolled back. [`store`] picks through `picks::api::bound_pick`;
//! a package pick goes through `page_pick_tier` at the business's list place and is re-checked in
//! its transaction ([`still_bound`]). The backup, share and waiting-pick calls take the list place.
//!
//! T363 (SEC-014, SEC-020, D-2634, D-3144, D-3880): every pick code send (the final Pick and "Send
//! a new code") first passes `crate::limits::admit_code_send` with no contact (`picks` already
//! counts the per-number and global caps), and every shaped "Finish my pick" code first passes
//! `admit_code_try`, both for the client IP [`ClientIp`] reads through the keys' `ClientIpPolicy`
//! ([`PickCodeKeys::with_client_ip`]). A refusal, or a threshold that does not fit an `i32`, shows
//! the daily-cap line and Verify is not called.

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
use axum_extra::extract::cookie::{Cookie, CookieJar};
use jiff::Timestamp;
use laftly_adapters::api::{CodeChannel, VerifyAdapter};
use laftly_businesses::api::{homeowner_texting_number, public_names};
use laftly_core::api::{ClientIpPolicy, Clock, IdSecret, LinkToken};
use laftly_intake::api::{
    Admission, JobHomeowner, TermsAcceptance, TermsChannel, job_homeowner, job_language,
    locked_jobs_of, paused_by_homeowner, paused_under_lock, record_terms_acceptance,
    replace_quote_links,
};
use laftly_jobs::api::quote_token::resolve;
use laftly_jobs::api::{JobStatus, JobsError, current, job_number, lock_for_quote_change};
use laftly_messaging::api::{Language, SendWindow, SendingNumber, send_window};
use laftly_ops::api::Actor;
use laftly_picks::api::rules::{CodeVia, SendAsk, SendRefused, Stage, parse_code, stage};
use laftly_picks::api::{
    Browser, ChosenTier, CodeCheck, CodeSent, ContactChoice, PageCodeKeys, PagePick, TierPick,
    ask_backup, backup_changed, bind_backup, bind_share, bound_pick, check_page_code,
    conversation_address, lock_waiting_picks_on, page_code_channel, page_pick_tier,
    queue_page_pick_done, record_contact_choice, send_email_code, send_page_code, share_ticked,
    store_backup, tick_share, waiting_quote,
};
use laftly_privacy::api::{Vault, replaces_shared_email, store_shared_email};
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;
use sqlx::{Connection, PgPool, Postgres};

use crate::limits::{admit_code_send, admit_code_try, admit_pick_choice_on};
use crate::moved_link::{MovedLinks, browser, follow_moved};
use crate::pick_code_words::{
    CALL_OFFER, CALL_SENT, CALL_UNAVAILABLE, CANT_TEXT, CAPPED, CODE_SENT, CODE_UNAVAILABLE,
    CONFIRMED, COOLING_DOWN, EMAIL_SENT, NOT_OPEN, NOT_SENT, PageLine, TAKEN, TOO_MANY,
};
use crate::quote_page::{Numbered, QUOTE_PAGE_ROUTE, quote_packages, shown_page, token_expired};
use crate::security::{CsrfField, CsrfForm, WebSecurity, no_store, refuse_cross_site};
use crate::session::csrf_token;

/// The final Pick's route on the review step (PICK-016, PICK-017).
pub const PICK_ROUTE: &str = "/q/{token}/pick";

/// The code-and-contact step's route (PICK-013, PICK-018, T187).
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
    /// acceptance names the line the page showed (PICK-016, TERMS-016, D-7418, L-0496).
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
/// the number was shown for, optional so a post without it resolves the number (D-3879).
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
    /// under "Nothing was picked" (D-1251).
    pub(crate) not_open: bool,
    /// The result's acceptance end time, worded by the caller (PICK-045, T063's window).
    pub(crate) accept_by: Option<String>,
    /// The other available quotes' numbers in arrival order, the backup's choices (PICK-047).
    pub(crate) others: Vec<usize>,
    /// The backup she posted, kept selected when the review shows again (A11Y-012).
    backup: Option<usize>,
    /// `true` when the final Pick came with the share box unticked (PICK-049, A11Y-011).
    share_error: bool,
    /// The share box's language (PICK-049).
    language: PageLanguage,
    /// The picked business's name for the share box; `None` names it by its quote number.
    business: Option<String>,
    /// The business quote `quote` was shown for, carried by the final form (PICK-008, D-2632).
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
            business: None,
            bound: String::new(),
        }
    }

    /// PICK-049, D-3032: the share box's label, "Share my first name and the job address with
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
    /// [`review_view`] gives it the request's language (D-4052 item B42).
    #[must_use]
    pub(crate) fn in_language(mut self, language: PageLanguage) -> Self {
        self.terms = language.terms();
        self.language = language;
        self
    }

    /// The same view naming `business` in the share box (PICK-049, D-3032); [`review_view`]
    /// gives it the business's public name (D-4052 item B42).
    #[must_use]
    pub(crate) fn for_business(mut self, business: &str) -> Self {
        self.business = Some(business.to_owned());
        self
    }
}

/// The page shown once a page pick of quote `quote` on request `request` is stored, with `token`
/// for the link back to the quote page: its heading takes focus (A11Y-014), then PICK-045's next
/// steps and, when `accept_by` is given, "The business has until <accept_by> to accept." (PICK-045:
/// the portal shows the acceptance end time; T063's Confirm window supplies it, D-1251), the "Add
/// Laftly to your contacts" card and the after-Done line (PICK-054). The stored page pick (T187)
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

/// The global daily Verify count at which page codes stop and the High alert goes (PICK-055,
/// D-1244); [`PickCodeKeys::new`] uses it until a setting names another (D-1603).
pub const VERIFY_DAILY_THRESHOLD: i64 = 500;

/// What the page pick needs beyond the pool (D-1516): the Verify client, the vault `picks` reads
/// the phone from, the `ID_SECRET` for the send's idempotency key, the published homeowner Terms
/// a pick accepts (version and exact text, TERMS-016), the global daily Verify threshold and the
/// client-IP policy the per-IP code limits read (SEC-040; the default one until set).
/// `server` builds it as it builds the job-text keys (D-1302); no `Debug`, it holds keys.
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
    /// SEC-020, SEC-040, D-3144); `server` sets it from the settings.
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

/// The pick flow's router over `pool`, timed by `clock` (PICK-013, PICK-016, PICK-017, D-1516):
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
    // D-7605: `None` too for an `ID_SECRET` too short to key a token.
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
    let cookie = tier.map(|t| tier_cookie(&raw, form.quote, &t));
    let mut view = review_view(&flow, (job, request, &bound), form.quote, (raw, csrf)).await;
    view.others = others;
    match cookie {
        Some(cookie) => (jar.add(cookie), render(view)).into_response(),
        None => render(view),
    }
}

/// `POST /q/{token}/pick`: the final Pick, the code step (PICK-013, D-1516). It re-checks the link
/// and the quote; an unticked share box shows the review again with its error, keys or not, and
/// sends and stores nothing (PICK-049, D-3032); without keys it shows the review again under
/// "Nothing was picked" (D-1248, D-1251); with them [`start_code`] decides; from Payment pending on it shows the confirmed line.
async fn final_pick<V>(
    State(flow): State<PickFlow<V>>,
    Path(raw): Path<String>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<PickForm>,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let csrf = csrf_token(&jar).unwrap_or_default();
    let found = pickable(&flow, &raw, &form).await;
    if let (
        Ok(Pickable::Open {
            job,
            request,
            bound,
            backups,
            ..
        }),
        false,
    ) = (&found, form.share == "yes")
    {
        let view = review_view(&flow, (*job, *request, bound), form.quote, (raw, csrf)).await;
        return render(refused(view, &form, backups));
    }
    let Some(keys) = flow.keys.clone() else {
        return without_keys(&flow, found, form.quote, (raw, csrf)).await;
    };
    let (job, request, bound, backups, quotes) = match found {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            backups,
            quotes,
        }) => (job, request, bound, backups, quotes),
        Ok(Pickable::Confirmed { job, request }) => {
            let link = (code_language(&flow, job).await, raw);
            return render(CodeView::line_only(request, form.quote, link, CONFIRMED));
        }
        Ok(Pickable::No) => return back(&raw, form.quote),
        Err(status) => return status.into_response(),
    };
    let given = cookie_tier(&jar, &raw, form.quote);
    let choices = (job, bound, backup_place(&form.backup, &backups));
    let tiered = match prepare(&flow, (&csrf, ip), choices, (given, &quotes)).await {
        Ok(tier) => tier.is_some(),
        Err(NoTier::Capped) => {
            let link = (code_language(&flow, job).await, raw);
            return render(CodeView::line_only(request, form.quote, link, TOO_MANY));
        }
        Err(no) => return no.answer(&raw, form.quote),
    };
    let mut view = CodeView::arrival(request, form.quote, raw, csrf);
    view.bound = bound.business.to_string();
    view.language = code_language(&flow, job).await;
    started(&flow, (&keys, ip), (job, bound, tiered), view).await
}

/// The final Pick of quote `quote` without Verify keys: the review again, in the request's
/// language, under "Nothing was picked" (D-1248, D-1251, D-4052 item B42); a quote that can't be
/// picked goes back to the quote page, a bad link is its bare status.
async fn without_keys<V>(
    flow: &PickFlow<V>,
    found: Result<Pickable, StatusCode>,
    quote: usize,
    link: (String, String),
) -> Response {
    match found {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            ..
        }) => {
            let mut view = review_view(flow, (job, request, &bound), quote, link).await;
            view.not_open = true;
            render(view)
        }
        Ok(Pickable::Confirmed { .. } | Pickable::No) => back(&link.0, quote),
        Err(status) => status.into_response(),
    }
}

/// The final Pick's checks before a code: the package she chose, when the quote has packages
/// (PICK-053, D-2332: none or a stale one is the card again), then her backup and share tick
/// ([`keep_backup`], `backup` the backup's list place). `quotes` are the page's quotes as
/// [`pickable`] read them (L-0488). The package it answers is `None` for any
/// other quote.
async fn prepare<V>(
    flow: &PickFlow<V>,
    (csrf, ip): (&str, IpAddr),
    (job, bound, backup): (Uuid, Bound, Option<usize>),
    (given, quotes): (Option<ChosenTier>, &[Numbered]),
) -> Result<Option<ChosenTier>, NoTier> {
    let tier = tier_or_again(flow, (job, bound.number, quotes), given).await?;
    let kept = keep_backup(flow, (job, bound), backup, (&browser(csrf), ip)).await;
    match kept.map_err(NoTier::Failed)? {
        true => Ok(tier),
        false => Err(NoTier::Capped),
    }
}

/// The cookie that keeps the package she chose on the card for the final Pick and the code step:
/// `__Host-` attributes, an hour long, its value bound to this link (a SHA256 prefix of `raw`)
/// and to quote `quote` (PICK-053, SEC-009, D-3626). It holds no contact detail.
fn tier_cookie(raw: &str, quote: usize, tier: &ChosenTier) -> Cookie<'static> {
    let value = tier_value(tier.index, &tier.name, tier.cents);
    let tag = link_tag(raw);
    Cookie::parse(format!(
        "{TIER_COOKIE}={tag}.{quote}.{value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=3600"
    ))
    .unwrap_or_else(|_| unreachable!("hex, digits and dots always make a valid cookie"))
}

/// The package cookie's name (D-3626).
const TIER_COOKIE: &str = "__Host-laftly-tier";

/// The first 8 bytes of the SHA256 of link `raw`, in hex: the cookie names the link without
/// holding it.
fn link_tag(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The package the cookie holds for quote `quote` behind link `raw`, if any (PICK-053).
fn cookie_tier(jar: &CookieJar, raw: &str, quote: usize) -> Option<ChosenTier> {
    let value = jar.get(TIER_COOKIE)?.value();
    read_tier(value.strip_prefix(&format!("{}.{quote}.", link_tag(raw)))?)
}

/// A package as the card's radio posts it: `<place>.<cents>.<hex of the name>` (PICK-053).
pub(crate) fn tier_value(index: usize, name: &str, cents: u64) -> String {
    let hex: String = name.bytes().map(|b| format!("{b:02x}")).collect();
    format!("{index}.{cents}.{hex}")
}

/// The package [`tier_value`] wrote, or `None` for anything else (an empty or forged value).
fn read_tier(value: &str) -> Option<ChosenTier> {
    let mut parts = value.splitn(3, '.');
    let index = parts.next()?.parse().ok()?;
    let cents = parts.next()?.parse().ok()?;
    let hex = parts.next()?;
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    let name = String::from_utf8(bytes).ok()?;
    Some(ChosenTier { index, name, cents })
}

/// PICK-053, D-2332: the package `given` for quote `quote` of `job` when the quote has packages
/// and `given` is one of them now, at the same place, name and price; `None` for a quote without
/// packages. No package or a stale one is `Err`: the card again with its choices and an error,
/// nothing sent or stored. A failed read is a bare 500, logged once. `quotes` are the page's quotes
/// as [`pickable`] read them for the same press; the packages are read here (L-0488).
async fn tier_or_again<V>(
    flow: &PickFlow<V>,
    (job, quote, quotes): (Uuid, usize, &[Numbered]),
    given: Option<ChosenTier>,
) -> Result<Option<ChosenTier>, NoTier> {
    let busy = |step| NoTier::Failed(failed(step));
    let mut db = flow.pool.acquire().await.map_err(|_| busy("pool"))?;
    let packages = quote_packages(&mut db, job, quotes)
        .await
        .map_err(|_| busy("packages"))?;
    let Some((_, tiers)) = packages.into_iter().find(|(n, _)| *n == quote) else {
        return Ok(None);
    };
    match given {
        Some(t) if tiers.get(t.index) == Some(&(t.name.clone(), t.cents)) => Ok(Some(t)),
        _ => Err(NoTier::Again),
    }
}

/// Quote `quote`'s card again with its packages and the error saying to choose one (a 303).
fn again(raw: &str, quote: usize) -> Response {
    Redirect::to(&format!("/q/{raw}?choose={quote}#quote-{quote}")).into_response()
}

/// Why the final Pick stops before a code: no package or a stale one (the card again), too many new
/// choices, or a failed step.
enum NoTier {
    /// No package, or one the quote no longer has: [`again`].
    Again,
    /// This address stored too many new choices this hour (L-3104): the `TOO_MANY` line, no form.
    Capped,
    /// A failed read or write: its bare status.
    Failed(StatusCode),
}

impl NoTier {
    /// The answer for quote `quote` behind link `raw`.
    fn answer(self, raw: &str, quote: usize) -> Response {
        match self {
            Self::Again => again(raw, quote),
            Self::Capped => StatusCode::TOO_MANY_REQUESTS.into_response(),
            Self::Failed(status) => status.into_response(),
        }
    }
}

/// PICK-016, PICK-049, TXT-039, CON-026, D-4052 (B42): the review step for quote `quote` of
/// job `job` (request number `request`) bound to `bound`, behind link and CSRF token `link`, in
/// the request's language (`intake::api::job_language`) and naming the business's public name in
/// the share box; a failed read keeps the English page with the generic wording, never an error.
async fn review_view<V>(
    flow: &PickFlow<V>,
    (job, request, bound): (Uuid, i64, &Bound),
    quote: usize,
    link: (String, String),
) -> ReviewView {
    let mut view = ReviewView::review(request, quote, link.0, link.1);
    view.bound = bound.business.to_string();
    let Some((language, name)) = review_reads(flow, job, bound.business).await else {
        return view;
    };
    view = view.in_language(PageLanguage::of(language));
    match name {
        Some(name) => view.for_business(&name),
        None => view,
    }
}

/// The review step's reads for job `job` and business `business`: the request's language and the
/// business's public name (`None` when it has none that passes the screen); `None` when a read
/// fails (D-4052 item B42).
async fn review_reads<V>(
    flow: &PickFlow<V>,
    job: Uuid,
    business: Uuid,
) -> Option<(Language, Option<String>)> {
    let mut db = flow.pool.acquire().await.ok()?;
    let language = job_language(&mut db, job).await.ok()?;
    let names = public_names(&mut db, &[business]).await.ok()?;
    Some((language, names.into_iter().next().map(|(_, name)| name)))
}

/// PICK-049, A11Y-011, A11Y-012, D-3032: `view`, the review shown again after a final Pick with
/// the share box unticked: nothing sent or stored, the posted backup kept, the box unticked with
/// its error.
fn refused(mut view: ReviewView, form: &PickForm, backups: &[(usize, usize)]) -> ReviewView {
    let others = numbers(backups);
    view.backup = form
        .backup
        .trim()
        .parse()
        .ok()
        .filter(|n| others.contains(n));
    view.others = others;
    view.share_error = true;
    view
}

/// PICK-047, PICK-049, D-400, D-2661, D-3032: stores the backup posted with the final Pick of the
/// quote `bound` on `job` from `browser` (`None` is "No backup"; `ask_backup`
/// keeps only another available quote) and logs the ticked share box; both count only once bound
/// after her code, and both are stored or neither (L-0489). The backup is named by list place, the
/// share tick by its business. A failed write is a bare 500, logged once with no value. SEC-014,
/// L-3104: a press that repeats what this browser last chose stores nothing; a new choice counts
/// against `ip` first, committed before either is stored, and past `PICK_CHOICES_PER_IP` it is
/// `false`: nothing stored, and the caller sends no code, so an older choice is never bound in its
/// place.
async fn keep_backup<V>(
    flow: &PickFlow<V>,
    (job, bound): (Uuid, Bound),
    named: Option<usize>,
    (browser, ip): (&Browser, IpAddr),
) -> Result<bool, StatusCode> {
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let now = flow.clock.now();
    let asked = ask_backup(&mut db, (job, bound.place), (named, browser))
        .await
        .map_err(|_| failed("backup"))?;
    let new = asked.is_some_and(|(_, new)| new)
        || !share_ticked(&mut db, (job, bound.business), browser)
            .await
            .map_err(|_| failed("share"))?;
    if new {
        let admitted = admit_pick_choice_on(&mut db, ip, flow.clock.real_now()).await;
        if admitted.map_err(|_| failed("choice limit"))? != Admission::Admitted {
            return Ok(false);
        }
    }
    let mut tx = db.begin().await.map_err(|_| failed("pick choices"))?;
    if let Some((want, _)) = asked {
        store_backup(&mut tx, want, browser, now)
            .await
            .map_err(|_| failed("backup"))?;
    }
    tick_share(&mut tx, (job, bound.business), browser, now)
        .await
        .map_err(|_| failed("share"))?;
    tx.commit().await.map_err(|_| failed("pick choices"))?;
    Ok(true)
}

/// Starts the code for `quote` of `job` and renders what happened in `view`: the result page for
/// the quote already waiting, else the code step with its line, in the language `view` came with.
async fn started<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, bound, tiered): (Uuid, Bound, bool),
    mut view: CodeView,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let browser = browser(&view.csrf);
    match start_code(
        flow,
        (keys, ip),
        (job, bound.place, tiered),
        (&browser, view.call_tapped),
    )
    .await
    {
        Ok(Start::Same) => done(view.request, bound.number, view.token),
        Ok(Start::Delivery(line, form, channel)) => {
            view.line = Some(line);
            view.form = form;
            view.channel = channel;
            view.call_offer = !form && channel == Some(CodeChannel::Call);
            view.call_help = !form && line == CALL_UNAVAILABLE;
            render(view)
        }
        Ok(Start::Line(line, form)) => {
            view.line = Some(line);
            view.form = form;
            render(view)
        }
        Err(status) => status.into_response(),
    }
}

/// What the code step's start found.
enum Start {
    /// The quote is already the waiting pick: no code (TD-PICK-47).
    Same,
    /// The line to show, and whether the form shows under it.
    Line(PageLine, bool),
    /// The delivery line, form state and channel used for the page copy.
    Delivery(PageLine, bool, Option<CodeChannel>),
}

/// Sends the page code for the quote at list place `quote` of `job`, unless that quote already waits with the backup
/// `browser` last asked for (no code; a different backup needs one, D-2661; a package choice,
/// `tiered`, always needs one, as the waiting pick may hold another package, D-3626), the
/// homeowner paused the job (CON-029) or her number can't be texted (`send_window`): then a
/// line saying nothing was picked and no form (PICK-013, PICK-055, D-1516). Failures are a bare
/// 500, logged once with no value.
async fn start_code<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, quote, tiered): (Uuid, usize, bool),
    (browser, call_tapped): (&Browser, bool),
) -> Result<Start, StatusCode>
where
    V: VerifyAdapter + Send + Sync,
{
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let same = !tiered
        && waiting_quote(&mut db, job)
            .await
            .map_err(|_| failed("pick"))?
            == Some(quote);
    if same
        && !backup_changed(&mut db, (job, quote), browser)
            .await
            .map_err(|_| failed("backup"))?
    {
        return Ok(Start::Same);
    }
    let paused = paused_by_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("pause"))?;
    let owner = job_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("homeowner"))?;
    let now = flow.clock.now();
    let Some(owner) = owner.filter(|_| !paused) else {
        return Ok(Start::Line(refusal_line(keys, now), false));
    };
    let window = send_window(&mut db, &keys.vault, owner.contact, now)
        .await
        .map_err(|_| failed("window"))?;
    route_code(
        flow,
        db,
        (keys, ip),
        (job, owner.contact),
        (window, call_tapped),
    )
    .await
}

/// PICK-029, CON-029: the line for a pick that gets no code (a paused job, an opted-out number,
/// or before Gate C one that can't be texted, L-3228):
/// `CANT_TEXT` before Gate C, as before T863; after it `CODE_UNAVAILABLE`, which never
/// says "text", so email mode and suspended texting stay truthful (D-6749).
fn refusal_line<V>(keys: &PickCodeKeys<V>, now: Timestamp) -> PageLine {
    if keys.texting.1.is_none_or(|launch| launch > now) {
        CANT_TEXT
    } else {
        CODE_UNAVAILABLE
    }
}

/// PICK-029, TXT-034, CON-013: use the same Gate C and sender predicate as the home page. `db` is
/// given back before the send limit and the code send, which take their own connections, so no
/// pooled connection waits on a second or on Verify (D-2349, D-3041; L-0494).
async fn route_code<V: VerifyAdapter>(
    flow: &PickFlow<V>,
    mut db: PoolConnection<Postgres>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    ids: (Uuid, Uuid),
    (window, tapped): (SendWindow, bool),
) -> Result<Start, StatusCode> {
    let now = flow.clock.now();
    let opted_out = matches!(window, SendWindow::OptedOut);
    let before_gate = keys.texting.1.is_none_or(|launch| launch > now);
    let live = before_gate
        || homeowner_texting_number(&mut db, keys.texting.clone(), now)
            .await
            .map_err(|_| failed("texting mode"))?
            .is_some();
    let when = (now, keys.threshold);
    if !opted_out && live && !matches!(window, SendWindow::NotTextable) {
        drop(db);
        if tapped {
            return Ok(Start::Line(CODE_UNAVAILABLE, false));
        }
        if !send_admitted(flow, keys, ip).await? {
            return Ok(Start::Line(CAPPED, true));
        }
        let sent = send_page_code(&flow.pool, &keys.code_keys(), ids, PAGE_ASK, when).await;
        return Ok(delivery(sent, CodeChannel::Sms));
    }
    let refused = refusal_line(keys, now);
    if !opted_out && before_gate {
        return Ok(Start::Line(refused, false));
    }
    route_off_text(
        flow,
        db,
        (keys, ip),
        ids,
        (opted_out.then_some(refused), tapped),
    )
    .await
}

/// PICK-029, PICK-013, SEC-014, TD-PICK-76, D-6749: with texting off, her conversation address
/// first, behind the same per-IP send limit and `CAPPED` line (with the form) as the SMS path; with
/// none, the call offer (no send, so not counted) or, on her tap, the counted call. Opted out
/// (`opted_out` holds the refusal line: `CANT_TEXT` before Gate C, as before T863, else
/// `CODE_UNAVAILABLE`) with no address: that line, nothing sent.
async fn route_off_text<V: VerifyAdapter>(
    flow: &PickFlow<V>,
    mut db: PoolConnection<Postgres>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    ids: (Uuid, Uuid),
    (opted_out, tapped): (Option<PageLine>, bool),
) -> Result<Start, StatusCode> {
    let when = (flow.clock.now(), keys.threshold);
    let code_keys = keys.code_keys();
    let address = conversation_address(&mut db, &code_keys, ids.1)
        .await
        .map_err(|_| failed("conversation address"))?;
    drop(db);
    if let Some(to) = address {
        if !send_admitted(flow, keys, ip).await? {
            return Ok(Start::Delivery(CAPPED, true, Some(CodeChannel::Email)));
        }
        let verify = (code_keys.verify, code_keys.secret);
        let sent = send_email_code(&flow.pool, verify, ids, &to, when).await;
        return Ok(delivery(sent, CodeChannel::Email));
    }
    if let Some(line) = opted_out {
        return Ok(Start::Line(line, false));
    }
    if !tapped {
        return Ok(Start::Delivery(CALL_OFFER, false, Some(CodeChannel::Call)));
    }
    if !send_admitted(flow, keys, ip).await? {
        return Ok(Start::Delivery(CALL_UNAVAILABLE, false, None));
    }
    let ask = SendAsk {
        via: CodeVia::CallTapped,
        ..PAGE_ASK
    };
    let sent = send_page_code(&flow.pool, &code_keys, ids, ask, when).await;
    Ok(delivery(sent, CodeChannel::Call))
}

/// PICK-013, PICK-055: explain the actual delivery result, without a destination value. A send
/// that failed is logged once by its fixed error text, never a phone, address or code (PRIV-016).
fn delivery(sent: Result<CodeSent, laftly_picks::api::PicksError>, channel: CodeChannel) -> Start {
    if let Err(error) = &sent {
        tracing::warn!(step = "code send", %error, "pick flow step failed");
    }
    let line = match sent {
        Ok(CodeSent::Sent) => match channel {
            CodeChannel::Email => EMAIL_SENT,
            CodeChannel::Call => CALL_SENT,
            _ => CODE_SENT,
        },
        Ok(CodeSent::Refused(SendRefused::CoolingDown(_))) => COOLING_DOWN,
        Ok(CodeSent::Refused(_)) if channel == CodeChannel::Call => {
            return Start::Delivery(CALL_UNAVAILABLE, false, None);
        }
        Ok(CodeSent::Refused(_)) => CAPPED,
        Err(_) if channel == CodeChannel::Call => {
            return Start::Delivery(CALL_UNAVAILABLE, false, None);
        }
        Err(_) => NOT_SENT,
    };
    Start::Delivery(line, true, Some(channel))
}

/// SEC-014, PICK-055, D-2634, D-3144, D-3880: whether one pick code send from `ip` passes the
/// per-IP send limit, with no contact (`picks` counts the per-number and global caps itself). A
/// threshold that does not fit an `i32` refuses the send; a failed count is a bare 500. Counted
/// at `real_now()` (D-5836); `send_page_code`'s per-number cap stays on `now()` (C2).
async fn send_admitted<V>(
    flow: &PickFlow<V>,
    keys: &PickCodeKeys<V>,
    ip: IpAddr,
) -> Result<bool, StatusCode> {
    let Ok(threshold) = i32::try_from(keys.threshold) else {
        return Ok(false);
    };
    let when = (flow.clock.real_now(), threshold);
    match admit_code_send(&flow.pool, (ip, None), when).await {
        Ok(admission) => Ok(!matches!(admission, Admission::Refused(_))),
        Err(_) => Err(failed("send limit")),
    }
}

/// SEC-020, D-2634: whether one shaped pick code try from `ip` passes the per-IP try limit,
/// counted at `real_now()` (D-5836); a failed count is a bare 500.
async fn try_admitted<V>(flow: &PickFlow<V>, ip: IpAddr) -> Result<bool, StatusCode> {
    match admit_code_try(&flow.pool, (ip, None), flow.clock.real_now()).await {
        Ok(admission) => Ok(!matches!(admission, Admission::Refused(_))),
        Err(_) => Err(failed("try limit")),
    }
}

/// The page code's send: a text, outside any session, no local-hour rule (PICK-013, D-1516).
const PAGE_ASK: SendAsk = SendAsk {
    via: CodeVia::Text,
    own_session: false,
    local_hour: 0,
};

/// A bare 500 for a failed `step`, logged once with the step's name only (R5, PRIV-016).
fn failed(step: &'static str) -> StatusCode {
    tracing::warn!(step, "pick flow step failed");
    StatusCode::INTERNAL_SERVER_ERROR
}

/// The result page for quote `quote` of request `request` (PICK-045).
fn done(request: i64, quote: usize, token: String) -> Response {
    match result_page(request, quote, token, None) {
        Ok(html) => page(html),
        Err(_) => failed("result").into_response(),
    }
}

/// `view` as a `noindex` page, or a bare 500 (logged once) when the template fails.
fn render(view: impl Template) -> Response {
    match view.render() {
        Ok(html) => page(html),
        Err(_) => {
            tracing::warn!("pick review template failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// True while the job takes a page pick: [`JobStatus::takes_pick`], Quotes ready and Awaiting
/// confirm, where a new pick replaces the waiting one until the business confirms (PICK-012,
/// PICK-032, PICK-045, D-1516).
pub(crate) const fn takes_pick(status: JobStatus) -> bool {
    status.takes_pick()
}

/// What a quote behind a token is to the pick flow.
enum Pickable {
    /// The job takes a pick and the quote is on the page and available.
    Open {
        /// The job.
        job: Uuid,
        /// Its request number.
        request: i64,
        /// The quote's number, business and list place.
        bound: Bound,
        /// The other available quotes' `(number, list place)`, by number (PICK-047's choices).
        backups: Vec<(usize, usize)>,
        /// The page's quotes this answer was read from.
        quotes: Vec<Numbered>,
    },
    /// The business already confirmed a pick (Payment pending on, before a final status).
    Confirmed {
        /// The job.
        job: Uuid,
        /// The request number.
        request: i64,
    },
    /// Nothing to pick: back to the card.
    No,
}

/// Whether the posted quote behind token `raw` can be picked now: the link opens (SEC-037,
/// PICK-011), the job takes a pick ([`takes_pick`]: PICK-012, PICK-032) and the shown number is on
/// the page, available and, when the form names one, shown for that business (PICK-008, PRIV-005,
/// D-2632, D-3879); a confirmed job is [`Pickable::Confirmed`]. `Err(404)` for a bad link,
/// `Err(500)` on a failed read (logged once, with no value).
async fn pickable<V>(
    flow: &PickFlow<V>,
    raw: &str,
    form: &impl Posted,
) -> Result<Pickable, StatusCode> {
    let token = LinkToken::parse(raw).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let job = resolve(&mut db, &token)
        .await
        .map_err(|_| failed("token"))?;
    let job = job.ok_or(StatusCode::NOT_FOUND)?;
    let row = current(&mut db, job).await.map_err(|_| failed("job"))?;
    if token_expired(row.status.is_final(), row.status_at, flow.clock.now()) {
        return Err(StatusCode::NOT_FOUND);
    }
    if matches!(stage(row.status), Stage::Accepted) {
        let request = job_number(&mut db, job)
            .await
            .map_err(|_| failed("number"))?;
        return Ok(Pickable::Confirmed { job, request });
    }
    if !takes_pick(row.status) {
        return Ok(Pickable::No);
    }
    let quotes = shown_page(&mut db, job)
        .await
        .map_err(|_| failed("quotes"))?;
    let (quote, posted) = form.posted();
    let arrival = arrival(&quotes);
    let Some(bound) = bound_at(&quotes, &arrival, (quote, posted)).filter(|b| b.open) else {
        return Ok(Pickable::No);
    };
    let request = job_number(&mut db, job)
        .await
        .map_err(|_| failed("number"))?;
    let backups = quotes
        .iter()
        .filter(|q| q.number != quote)
        .filter_map(|q| bound_at(&quotes, &arrival, (q.number, "")).filter(|b| b.open))
        .map(|b| (b.number, b.place))
        .collect();
    Ok(Pickable::Open {
        job,
        request,
        bound,
        backups,
        quotes,
    })
}

/// The businesses of `quotes` in arrival order, whose places `picks`' page calls resolve.
fn arrival(quotes: &[Numbered]) -> Vec<Uuid> {
    let mut arrival: Vec<_> = quotes
        .iter()
        .map(|q| (q.quote.received_at, q.quote.business))
        .collect();
    arrival.sort_unstable();
    arrival.into_iter().map(|(_, business)| business).collect()
}

/// PICK-008, PRIV-005, D-2632, D-3878: shown number `number` among `quotes`, the business it was
/// shown for and that business's list place in arrival order (the place `picks`' page calls still
/// resolve); `None` when no quote has that number or `posted`, when not empty, names another
/// business, which is `Taken`: nothing is stored, notified or charged for another business.
fn bound_in(quotes: &[Numbered], number: usize, posted: &str) -> Option<Bound> {
    bound_at(quotes, &arrival(quotes), (number, posted))
}

/// [`bound_in`] with the [`arrival`] order of `quotes` worked out once for many numbers.
fn bound_at(
    quotes: &[Numbered],
    arrival: &[Uuid],
    (number, posted): (usize, &str),
) -> Option<Bound> {
    let quote = &quotes.iter().find(|q| q.number == number)?.quote;
    let posted = posted.trim();
    if !posted.is_empty() && posted.parse::<Uuid>().ok() != Some(quote.business) {
        return None;
    }
    let place = arrival.iter().position(|b| *b == quote.business)? + 1;
    Some(Bound {
        number,
        business: quote.business,
        place,
        open: !quote.unavailable,
    })
}

/// A quote as a pick form names it (PICK-008, D-2632): its shown number, the business it was
/// shown for and that business's list place in arrival order.
#[derive(Debug, Clone, Copy)]
struct Bound {
    /// The shown number, never changed (D-084).
    number: usize,
    /// The business the number was shown for.
    business: Uuid,
    /// Its list place, what `picks`' page calls other than `bound_pick` still take (D-3878).
    place: usize,
    /// It can be picked: not withdrawn or unavailable.
    open: bool,
}

/// A posted pick form: its shown number and the business it carries, empty when none (D-3879).
trait Posted {
    /// `(quote, business)` as posted.
    fn posted(&self) -> (usize, &str);
}

impl Posted for PickForm {
    fn posted(&self) -> (usize, &str) {
        (self.quote, &self.business)
    }
}

impl Posted for CodeForm {
    fn posted(&self) -> (usize, &str) {
        (self.quote, &self.business)
    }
}

/// The backup choices' shown numbers (PICK-047).
fn numbers(backups: &[(usize, usize)]) -> Vec<usize> {
    backups.iter().map(|&(n, _)| n).collect()
}

/// The list place of the backup posted as shown number `backup` among `backups`; `None` ("No
/// backup") for an empty, unreadable or unavailable one (PICK-047).
fn backup_place(backup: &str, backups: &[(usize, usize)]) -> Option<usize> {
    let n = backup.trim().parse::<usize>().ok()?;
    backups
        .iter()
        .find(|&&(b, _)| b == n)
        .map(|&(_, place)| place)
}

/// Back to quote `quote`'s card on the quote page (a 303, so a reload never re-posts).
fn back(raw: &str, quote: usize) -> Response {
    Redirect::to(&format!("/q/{raw}#quote-{quote}")).into_response()
}

/// A rendered page with PICK-010's `X-Robots-Tag: noindex, nofollow`.
fn page(html: String) -> Response {
    let robots = HeaderValue::from_static("noindex, nofollow");
    let name = HeaderName::from_static("x-robots-tag");
    ([(name, robots)], Html(html)).into_response()
}

/// The posted code-and-contact form. No `Debug`: it carries her email (PRIV-016).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeForm {
    #[serde(default)]
    csrf: String,
    quote: usize,
    #[serde(default)]
    code: String,
    #[serde(default)]
    reach: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    send: String,
    /// The review form's backup choice, accepted so that form posted here is not refused
    /// (PICK-047, D-2661) and never read: only the final Pick stores a backup.
    #[serde(default, rename = "backup")]
    _backup: String,
    /// The review form's share box, accepted and never read here: only the final Pick logs it
    /// (PICK-049, D-3032).
    #[serde(default, rename = "share")]
    _share: String,
    /// The business the number was shown for; optional, as on [`PickForm`] (D-3879).
    #[serde(default)]
    business: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The code-and-contact step (`templates/pick_code.html`): what she entered, kept but for the
/// code, and the message for each field that failed (A11Y-011, A11Y-012, SEC-033).
#[derive(Template)]
#[template(path = "pick_code.html")]
struct CodeView {
    /// The request (job) number.
    request: i64,
    /// The quote's number on the page.
    quote: usize,
    /// The quote page's token, for the form's address and "Go back".
    token: String,
    /// The form's CSRF token (SEC-042).
    csrf: String,
    /// The code as typed or pasted, for the server's checks only: not kept, the template never
    /// renders it, so the code field is always empty (SEC-033, D-6870).
    code: String,
    /// `call` or `email` when chosen (PICK-018).
    reach: String,
    /// The email she typed, kept after an error.
    email: String,
    /// The code field's message.
    code_error: Option<String>,
    /// Whether that message is Spanish (A11Y-004).
    code_error_spanish: bool,
    /// The contact choice's message.
    reach_error: Option<&'static str>,
    /// The email field's message.
    email_error: Option<&'static str>,
    /// `true` when any field failed: the title starts "Error: " and the summary shows.
    failed: bool,
    /// The line at the top when no field failed.
    line: Option<PageLine>,
    /// Whether the form shows (not after a line saying no code can come).
    form: bool,
    /// The business the quote was shown for, carried by the form (PICK-008, D-2632).
    bound: String,
    language: PageLanguage,
    channel: Option<CodeChannel>,
    call_offer: bool,
    call_help: bool,
    call_tapped: bool,
}

impl CodeView {
    fn emailed(&self) -> bool {
        self.channel == Some(CodeChannel::Email)
    }
    fn called(&self) -> bool {
        self.channel == Some(CodeChannel::Call)
    }
    /// PICK-029 (D-6807): "from our text" only when the code went by SMS; with no attempt
    /// (a failed or capped send, then Finish) the hint names no channel.
    fn texted(&self) -> bool {
        self.channel == Some(CodeChannel::Sms)
    }
    fn spanish(&self) -> bool {
        self.language == PageLanguage::Es
    }
    /// A11Y-004: the code field's message in parts, each with whether it is Spanish. An English
    /// message on a Spanish page names the new-code button in Spanish.
    fn code_error_parts(&self) -> Vec<(&str, bool)> {
        let Some(message) = self.code_error.as_deref() else {
            return Vec::new();
        };
        if self.code_error_spanish {
            return vec![(message, true)];
        }
        let label = self.new_code_label();
        match message.split_once(label).filter(|_| self.spanish()) {
            Some((before, after)) => vec![(before, false), (label, true), (after, false)],
            None => vec![(message, false)],
        }
    }
    /// PICK-029, PICK-013: the "new code" button's words for the channel the code went by.
    fn new_code_label(&self) -> &'static str {
        match (self.channel, self.spanish()) {
            (Some(CodeChannel::Email), true) => "Enviar otro código por correo",
            (Some(CodeChannel::Email), false) => "Send a new code by email",
            (Some(CodeChannel::Call), true) => "Llámenme con otro código",
            (Some(CodeChannel::Call), false) => "Call me with a new code",
            (_, true) => "Enviar otro código",
            (_, false) => "Send a new code",
        }
    }
    fn line_words(&self, line: &PageLine) -> &'static str {
        if *line == NOT_SENT && self.emailed() {
            return if self.spanish() {
                "No pudimos mandar el código por correo. Toque \"Enviar otro código por correo\" para intentarlo otra vez."
            } else {
                "We couldn't email the code. Press \"Send a new code by email\" to try again."
            };
        }
        if *line == COOLING_DOWN && self.emailed() {
            return if self.spanish() {
                "Ya van 5 códigos incorrectos. Espere 15 minutos y pida otro por correo."
            } else {
                "That's 5 wrong codes. Wait 15 minutes, then ask for a new code by email."
            };
        }
        if *line == COOLING_DOWN && self.called() {
            return if self.spanish() {
                "Ya van 5 códigos incorrectos, así que los códigos nuevos están en pausa por 15 minutos. Después, toque \"Llámenme con otro código\"."
            } else {
                "That code didn't match 5 times, so new codes are paused for 15 minutes. After that, press \"Call me with a new code\"."
            };
        }
        if self.spanish() { line.2 } else { line.1 }
    }

    /// The step on arrival from the final Pick: no check, no line yet.
    fn arrival(request: i64, quote: usize, token: String, csrf: String) -> Self {
        let form = CodeForm {
            csrf: String::new(),
            quote,
            code: String::new(),
            reach: String::new(),
            email: String::new(),
            send: String::new(),
            _backup: String::new(),
            _share: String::new(),
            business: String::new(),
        };
        Self::checked(request, token, csrf, form)
    }

    /// Only `line`, no form, in the request's language: nothing can be picked here now.
    fn line_only(
        request: i64,
        quote: usize,
        (language, token): (PageLanguage, String),
        line: PageLine,
    ) -> Self {
        let mut view = Self::arrival(request, quote, token, String::new());
        view.language = language;
        view.line = Some(line);
        view.form = false;
        view
    }

    /// The step for `form` (PICK-013, PICK-018, A11Y-010 to A11Y-012, A11Y-015): on arrival no
    /// check; "Send a new code" clears only the code; "Finish my pick" checks every field.
    fn checked(request: i64, token: String, csrf: String, form: CodeForm) -> Self {
        let mut view = Self {
            request,
            quote: form.quote,
            token,
            csrf,
            code: form.code,
            reach: form.reach,
            email: form.email,
            code_error: None,
            code_error_spanish: false,
            reach_error: None,
            email_error: None,
            failed: false,
            line: None,
            form: true,
            bound: form.business,
            language: PageLanguage::En,
            channel: None,
            call_offer: false,
            call_help: false,
            call_tapped: form.send == "call",
        };
        match form.send.as_str() {
            "new" | "call" => view.code.clear(),
            "pick" => {
                view.code_error = code_problem(&view.code).map(str::to_owned);
                view.reach_error = reach_problem(&view.reach);
                view.email_error = (view.reach == "email")
                    .then(|| email_problem(&view.email))
                    .flatten();
                view.failed = view.code_error.is_some()
                    || view.reach_error.is_some()
                    || view.email_error.is_some();
            }
            _ => {}
        }
        view
    }

    /// The code field failed with `message` after Verify's answer (A11Y-011).
    fn code_failed(mut self, message: String) -> Self {
        self.code_error = Some(message.replace("Send a new code", self.new_code_label()));
        self.failed = true;
        self
    }
}

/// The code field's message for a code that is not six digits (PICK-014).
const MALFORMED_CODE: &str = "The code must be 6 numbers, like 123456.";

/// The code field's message, if any (PICK-014: spaces and dashes are allowed, as when pasted).
fn code_problem(code: &str) -> Option<&'static str> {
    if code.trim().is_empty() {
        Some("Enter the 6-digit code.")
    } else if parse_code(code).is_none() {
        Some(MALFORMED_CODE)
    } else {
        None
    }
}

/// The contact choice's message, if any (PICK-018: a masked call or a shared email).
fn reach_problem(reach: &str) -> Option<&'static str> {
    (!matches!(reach, "call" | "email")).then_some("Choose how the business should reach you.")
}

/// The email field's message when email was chosen: one `@`, a dotted domain, no spaces.
fn email_problem(email: &str) -> Option<&'static str> {
    let email = email.trim();
    let shaped = email.len() <= 254
        && !email.contains(char::is_whitespace)
        && email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.contains('@')
                && domain.split('.').all(|p| !p.is_empty())
                && domain.contains('.')
        });
    (!shaped).then_some("Enter your email address, like name@example.com.")
}

/// The code field's message for Verify's answer (PICK-013, D-015), `None` for a passed code.
fn check_message(check: CodeCheck) -> Option<String> {
    match check {
        CodeCheck::Accepted => None,
        CodeCheck::Wrong { left: 1 } => {
            Some("That code didn't match. You have 1 try left.".to_owned())
        }
        CodeCheck::Wrong { left } => Some(format!(
            "That code didn't match. You have {left} tries left."
        )),
        CodeCheck::Expired => {
            Some("That code has expired. Codes work for 10 minutes. Press \"Send a new code\" to get another one.".to_owned())
        }
        CodeCheck::CoolingDown(_) => Some(COOLING_DOWN.1.to_owned()),
        CodeCheck::Malformed => Some(MALFORMED_CODE.to_owned()),
        CodeCheck::NoCode => {
            Some("We haven't sent a code for this pick yet. Press \"Send a new code\" to get one.".to_owned())
        }
    }
}

/// PICK-013 (D-5848): an empty code names the channel the code went by, email or call.
fn empty_code_line(view: &mut CodeView) {
    if !view.code.trim().is_empty() {
        return;
    }
    let line = match (view.channel, view.spanish()) {
        (Some(CodeChannel::Email), true) => "Ingrese el código de 6 dígitos del correo.",
        (Some(CodeChannel::Email), false) => "Enter the 6-digit code from our email.",
        (Some(CodeChannel::Call), true) => "Ingrese el código de 6 dígitos que escuchó.",
        (Some(CodeChannel::Call), false) => "Enter the 6-digit code you heard.",
        _ => return,
    };
    view.code_error = Some(line.to_owned());
    view.code_error_spanish = view.spanish();
}

/// `POST /q/{token}/code`: the code-and-contact step for a quote that can still be picked
/// (PICK-013, PICK-018); a bad link is a bare 404, a quote that can't be picked goes back to its
/// card. Without keys it sends and stores nothing and says so (D-1264); with them "Send a new
/// code" sends one and "Finish my pick" checks the fields, then the code, then stores the pick.
async fn code_step<V>(
    State(flow): State<PickFlow<V>>,
    Path(raw): Path<String>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<CodeForm>,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let csrf = csrf_token(&jar).unwrap_or_default();
    let quote = form.quote;
    let found = pickable(&flow, &raw, &form).await;
    let (job, request, bound, quotes) = match (found, flow.keys.is_some()) {
        (
            Ok(Pickable::Open {
                job,
                request,
                bound,
                quotes,
                ..
            }),
            _,
        ) => (job, request, bound, quotes),
        (Ok(Pickable::Confirmed { job, request }), true) => {
            let link = (code_language(&flow, job).await, raw);
            return render(CodeView::line_only(request, quote, link, CONFIRMED));
        }
        (Ok(_), _) => return back(&raw, quote),
        (Err(status), _) => return status.into_response(),
    };
    let send = form.send.clone();
    let given = cookie_tier(&jar, &raw, quote);
    let mut view = CodeView::checked(request, raw, csrf, form);
    view.bound = bound.business.to_string();
    view.language = code_language(&flow, job).await;
    let Some(keys) = flow.keys.clone() else {
        if !view.failed {
            view.line = Some(NOT_OPEN);
        }
        return render(view);
    };
    if send == "pick" {
        if view.failed {
            view = worded(&flow, job, view).await;
        }
        empty_code_line(&mut view);
    }
    let tiered = given.is_some();
    match send.as_str() {
        "new" | "call" => started(&flow, (&keys, ip), (job, bound, tiered), view).await,
        "pick" if !view.failed => match tier_or_again(&flow, (job, quote, &quotes), given).await {
            Ok(tier) => finish(&flow, (&keys, ip), (job, bound, tier), view).await,
            Err(no) => no.answer(&view.token, quote),
        },
        _ => render(view),
    }
}

/// PICK-029: `view`, about to show its form again, in the words of the last code's channel. Copy
/// only, so a failed read (logged) falls to the words that name no channel (L-3234), and a Finish
/// that shows no form never reads it (L-3233).
async fn worded<V>(flow: &PickFlow<V>, job: Uuid, mut view: CodeView) -> CodeView {
    view.channel = latest_channel(flow, job).await.unwrap_or(None);
    view
}

/// PICK-029: use stored attempt channel only for copy; picks independently checks the binding.
async fn latest_channel<V>(
    flow: &PickFlow<V>,
    job: Uuid,
) -> Result<Option<CodeChannel>, StatusCode> {
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let Some(owner) = job_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("homeowner"))?
    else {
        return Ok(None);
    };
    page_code_channel(&mut db, (job, owner.contact))
        .await
        .map_err(|_| failed("code channel"))
}

/// CON-026: the language of this request's code page, English when the read fails.
async fn code_language<V>(flow: &PickFlow<V>, job: Uuid) -> PageLanguage {
    let Ok(mut db) = flow.pool.acquire().await else {
        return PageLanguage::En;
    };
    job_language(&mut db, job)
        .await
        .map_or(PageLanguage::En, PageLanguage::of)
}

/// "Finish my pick" with every field shaped: past the per-IP try limit ([`try_admitted`]; refused,
/// the daily-cap line and no Verify call), checks the code against her vaulted phone, then
/// stores the pick, her contact choice and the terms acceptance in one transaction (PICK-013,
/// PICK-016, PICK-018, TERMS-016, D-1516, D-1761).
async fn finish<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, bound, tier): (Uuid, Bound, Option<ChosenTier>),
    mut view: CodeView,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    match try_admitted(flow, ip).await {
        Ok(true) => {}
        Ok(false) => {
            view.line = Some(CAPPED);
            return render(worded(flow, job, view).await);
        }
        Err(status) => return status.into_response(),
    }
    let Ok(mut db) = flow.pool.acquire().await else {
        return failed("pool").into_response();
    };
    let owner = match job_homeowner(&mut db, job).await {
        Ok(Some(owner)) => owner,
        Ok(None) => {
            return render(CodeView::line_only(
                view.request,
                view.quote,
                (view.language, view.token),
                CANT_TEXT,
            ));
        }
        Err(_) => return failed("homeowner").into_response(),
    };
    drop(db);
    let now = flow.clock.now();
    let ids = (job, owner.contact);
    let check = check_page_code(&flow.pool, &keys.code_keys(), ids, &view.code, now).await;
    match check.map(check_message) {
        Ok(None) => {}
        Ok(Some(message)) => {
            return render(worded(flow, job, view).await.code_failed(message));
        }
        Err(_) => return failed("check").into_response(),
    }
    let (request, quote, language) = (view.request, view.quote, view.language);
    let asked = Asked {
        browser: browser(&view.csrf),
        email: (view.reach == "email").then(|| SecretString::from(view.email.trim().to_owned())),
    };
    match store(flow, keys, (job, bound, tier.as_ref()), (owner, &asked)).await {
        Ok(Stored::Done) => done(request, quote, view.token),
        Ok(Stored::Taken) => {
            let link = (language, view.token);
            render(CodeView::line_only(request, quote, link, TAKEN))
        }
        Ok(Stored::Again) => again(&view.token, quote),
        Err(status) => status.into_response(),
    }
}

/// What [`store`] did.
enum Stored {
    /// The pick is stored (or the same one kept).
    Done,
    /// Nothing could be picked: rolled back.
    Taken,
    /// The package she chose is no longer on the quote: rolled back, the card again (PICK-053).
    Again,
}

/// One transaction under the homeowner lock (the text pick's, so a CANCEL committing meanwhile is
/// seen: CON-029, D-1602): the pause re-checked, the page pick, then the terms acceptance with
/// channel `quote_page`, the line shown beside the final Pick and the published Terms (PICK-016,
/// TERMS-016, D-1516). [`Stored::Taken`] when nothing could be picked (rolled back: the job moved,
/// was paused or the quote went, the shown number no longer maps to the bound business, or this
/// browser never ticked the share box for the quote: PICK-049, PICK-008, PRIV-005, D-2632); without
/// `tier` the pick is `picks::api::bound_pick`'s; with it `picks::api::page_pick_tier`'s at the
/// list place, then [`still_bound`] re-checked, and a package the quote no
/// longer has is [`Stored::Again`], rolled back (PICK-053, D-2332);
/// a failed acceptance insert rolls the pick back too. The backup and the share tick the browser
/// sent and her contact choice are bound to the pick, new or kept, in the same transaction
/// (D-2661, D-3032, D-1761).
async fn store<V>(
    flow: &PickFlow<V>,
    keys: &PickCodeKeys<V>,
    (job, bound, tier): (Uuid, Bound, Option<&ChosenTier>),
    (owner, asked): (JobHomeowner, &Asked),
) -> Result<Stored, StatusCode> {
    let now = flow.clock.now();
    let mut tx = flow.pool.begin().await.map_err(|_| failed("begin"))?;
    if !share_ticked(&mut tx, (job, bound.business), &asked.browser)
        .await
        .map_err(|_| failed("share"))?
    {
        return Ok(Stored::Taken);
    }
    let paused = paused_under_lock(&mut tx, owner.conversation, job)
        .await
        .map_err(|_| failed("pause"))?;
    let kept = (asked, owner.contact, keys);
    let replaced = replaces_email(&mut tx, kept).await?;
    let picked = store_pick(&mut tx, (job, paused, bound), tier, (owner.contact, now)).await?;
    let (pick, new) = match picked {
        Ok(TierPick::Page(PagePick::Picked(pick))) => (pick, true),
        Ok(TierPick::Page(PagePick::Same(pick))) => (pick, false),
        Ok(TierPick::Choose(_)) => return Ok(Stored::Again),
        Ok(TierPick::Page(PagePick::Taken)) | Err(laftly_picks::api::PicksError::MovedOn) => {
            return Ok(Stored::Taken);
        }
        Err(_) => return Err(failed("pick")),
    };
    bind(&mut tx, pick, (kept, replaced), now).await?;
    if new {
        accept_terms(&mut tx, keys, (job, owner.conversation, pick), now).await?;
        queue_page_pick_done(&mut tx, (job, pick, bound.business), now)
            .await
            .map_err(|_| failed("pick done"))?;
    }
    tx.commit().await.map_err(|_| failed("commit"))?;
    Ok(Stored::Done)
}

/// SEC-037, D-7605: whether the email she shares would replace a different one on file, so
/// [`bind`] must replace her links. If so, her waiting picks and then all her jobs are locked here,
/// before the pick locks its own job: the lock order `jobs`' `quote_token` module states.
async fn replaces_email<V>(
    tx: &mut sqlx::PgConnection,
    (asked, contact, keys): (&Asked, Uuid, &PickCodeKeys<V>),
) -> Result<bool, StatusCode> {
    let Some(email) = &asked.email else {
        return Ok(false);
    };
    let replaced = replaces_shared_email(tx, &keys.vault, contact, email)
        .await
        .map_err(|_| failed("shared email"))?;
    if replaced {
        let jobs = locked_jobs_of(tx, contact)
            .await
            .map_err(|_| failed("her jobs"))?;
        lock_waiting_picks_on(tx, &jobs)
            .await
            .map_err(|_| failed("her picks"))?;
        for job in jobs {
            match lock_for_quote_change(tx, job).await {
                Ok(_) | Err(JobsError::NotFound) => {}
                Err(_) => return Err(failed("job lock")),
            }
        }
    }
    Ok(replaced)
}

/// PICK-045, PICK-053: resolve the final page-pick result before any Done event is queued.
async fn store_pick(
    tx: &mut sqlx::PgConnection,
    (job, paused, bound): (Uuid, bool, Bound),
    tier: Option<&ChosenTier>,
    (contact, now): (Uuid, Timestamp),
) -> Result<Result<TierPick, laftly_picks::api::PicksError>, StatusCode> {
    let actor = Actor::Homeowner(contact);
    let picked = match tier {
        Some(t) => page_pick_tier(&mut *tx, (job, paused), (bound.place, t), actor, now).await,
        None => bound_pick(
            &mut *tx,
            (job, paused),
            (bound.number, bound.business),
            actor,
            now,
        )
        .await
        .map(TierPick::Page),
    };
    Ok(match picked {
        Ok(TierPick::Page(PagePick::Picked(_) | PagePick::Same(_)))
            if tier.is_some() && !still_bound(&mut *tx, job, bound).await? =>
        {
            Ok(TierPick::Page(PagePick::Taken))
        }
        other => other,
    })
}

/// PICK-008, PRIV-005, D-2632: after a package pick at `bound`'s list place, inside its
/// transaction (the job's row lock held), whether shown number `bound.number` still maps to
/// `bound.business` and the waiting pick is that business's; `false` rolls the pick back.
async fn still_bound(
    tx: &mut sqlx::PgConnection,
    job: Uuid,
    bound: Bound,
) -> Result<bool, StatusCode> {
    let quotes = shown_page(tx, job).await.map_err(|_| failed("quotes"))?;
    let business = bound.business.to_string();
    let Some(now) = bound_in(&quotes, bound.number, &business) else {
        return Ok(false);
    };
    let waiting = waiting_quote(tx, job).await.map_err(|_| failed("pick"))?;
    Ok(waiting == Some(now.place))
}

/// The terms acceptance stored with a new page pick of job `job`: channel `quote_page`, the
/// published Terms, and the line shown beside the final Pick in the language the review step
/// read, [`PageLanguage::of`] the request's language (PICK-016, TERMS-016, D-1516, D-7418,
/// L-0496); a failed read rolls the pick back rather than store a line she may not have seen.
async fn accept_terms<V>(
    tx: &mut sqlx::PgConnection,
    keys: &PickCodeKeys<V>,
    (job, conversation, pick): (Uuid, Uuid, Uuid),
    now: jiff::Timestamp,
) -> Result<(), StatusCode> {
    let language = job_language(&mut *tx, job)
        .await
        .map_err(|_| failed("language"))?;
    let (_, lead, link) = PageLanguage::of(language).terms();
    let assent = format!("{lead} {link}");
    let acceptance = TermsAcceptance {
        conversation,
        pick,
        document: "homeowner_terms",
        version: &keys.terms.0,
        published_text: keys.terms.1,
        language,
        channel: TermsChannel::QuotePage,
        assent_line: &assent,
        accepted_at: now,
    };
    record_terms_acceptance(tx, &acceptance)
        .await
        .map_err(|_| failed("terms"))?;
    Ok(())
}

/// What "Finish my pick" asked for besides the pick: the browser (its backup and share tick) and
/// the email she shares, `None` for a masked call (PICK-018). No `Debug`: it carries her email.
struct Asked {
    browser: Browser,
    email: Option<SecretString>,
}

/// PICK-047, PICK-049, PICK-018, PRIV-001, D-2661, D-3032, D-1761: binds the browser's backup and
/// share tick and her contact choice to the pick, new or kept, in the transaction that stores it;
/// a newly stored email choice seals the address into her vault contact `contact`, and nowhere
/// else. A kept pick that already has a choice keeps it, and its vault email too. PICK-046's email
/// and a failed text's copy carry her links to that address, so replacing a different one replaces
/// her live links too (SEC-037, D-7605); her browser is sent on by `moved_link`.
async fn bind<V>(
    tx: &mut sqlx::PgConnection,
    pick: Uuid,
    ((kept, contact, keys), replaced): ((&Asked, Uuid, &PickCodeKeys<V>), bool),
    now: jiff::Timestamp,
) -> Result<(), StatusCode> {
    bind_backup(tx, pick, &kept.browser, now)
        .await
        .map_err(|_| failed("backup"))?;
    bind_share(tx, pick, &kept.browser, now)
        .await
        .map_err(|_| failed("share"))?;
    let choice = match kept.email {
        Some(_) => ContactChoice::Email,
        None => ContactChoice::Call,
    };
    let stored = record_contact_choice(tx, pick, choice, now)
        .await
        .map_err(|_| failed("contact choice"))?;
    if let (true, Some(email)) = (stored, &kept.email) {
        if replaced {
            let secret = IdSecret::new(1, keys.secret.clone()).map_err(|_| failed("secret"))?;
            replace_quote_links(tx, &secret, (contact, &kept.browser), now)
                .await
                .map_err(|_| failed("quote links"))?;
        }
        store_shared_email(tx, &keys.vault, contact, email)
            .await
            .map_err(|_| failed("shared email"))?;
    }
    Ok(())
}

#[cfg(test)]
mod code_tests {
    //! The code step's checks (PICK-014, PICK-018, A11Y-011, A11Y-012). Fake values only.

    use askama::Template;

    use super::{CodeForm, CodeView, code_problem, email_problem, reach_problem};

    /// A Finish with `code` and `email` by email (fake values).
    fn finish(code: &str, email: &str) -> String {
        let form = CodeForm {
            csrf: String::new(),
            quote: 2,
            code: code.to_owned(),
            reach: "email".to_owned(),
            email: email.to_owned(),
            send: "pick".to_owned(),
            _backup: String::new(),
            _share: String::new(),
            business: String::new(),
        };
        let view = CodeView::checked(1042, "t".to_owned(), "c".to_owned(), form);
        view.render().expect("code step renders")
    }

    #[test]
    fn sec_033_a11y_012_typed_code_never_rendered_other_fields_kept() {
        for code in ["97531", "975310"] {
            let html = finish(code, "sample-at-example");
            assert!(html.contains("id=\"email-error\""), "the email failed");
            assert!(!html.contains(code), "no typed code in the body");
            assert!(
                html.contains("name=\"code\" value=\"\" "),
                "code field empty"
            );
            assert!(html.contains("value=\"sample-at-example\""), "email kept");
        }
        assert!(finish("97531", "sample@example.com").contains("id=\"code-error\""));
    }

    #[test]
    fn pick_014_pasted_code_with_spaces_or_dashes_passes() {
        assert_eq!(code_problem("123 456"), None);
        assert_eq!(code_problem("123-456"), None);
        assert!(code_problem("").is_some());
        assert!(code_problem("12345").is_some());
    }

    #[test]
    fn pick_018_only_call_or_email_and_a_shaped_email() {
        assert_eq!(reach_problem("call"), None);
        assert_eq!(reach_problem("email"), None);
        assert!(reach_problem("text").is_some());
        assert_eq!(email_problem("sample@example.com"), None);
        for bad in [
            "",
            "sample",
            "a@b",
            "a b@example.com",
            "a@@example.com",
            "@example.com",
        ] {
            assert!(email_problem(bad).is_some(), "{bad}");
        }
    }
}

#[cfg(test)]
mod share_tests {
    //! The share box as rendered (TD-PICK-34, TD-PICK-19; PICK-049, A11Y-011). Fake values only.

    use askama::Template;

    use super::{PageLanguage, ReviewView};

    fn review(language: PageLanguage, refused: bool) -> String {
        let mut view = ReviewView::review(1042, 2, "t".to_owned(), "c".to_owned())
            .in_language(language)
            .for_business("Sample Plumbing");
        view.share_error = refused;
        view.render().expect("review renders")
    }

    #[test]
    fn td_pick_34_share_box_unticked_before_pick_in_english_and_spanish() {
        let cases = [
            (
                PageLanguage::En,
                "Share my first name and the job address with Sample Plumbing once they accept.",
            ),
            (
                PageLanguage::Es,
                "Compartir mi nombre de pila y la dirección del trabajo con Sample Plumbing cuando acepte.",
            ),
        ];
        for (language, label) in cases {
            for refused in [false, true] {
                let html = review(language, refused);
                let label_at = html.find(label).expect("label");
                assert!(label_at < html.find("id=\"final-pick\"").expect("button"));
                assert!(
                    html.contains("type=\"checkbox\" id=\"share\" name=\"share\" value=\"yes\"")
                );
                assert!(!html.contains(" checked"), "never rendered ticked");
                assert_eq!(html.contains("id=\"share-error\""), refused);
            }
        }
    }
}

#[cfg(test)]
mod real_time_tests {
    //! D-5836: the pick code limits count at `real_now()` under an advanced test-control clock.

    use std::net::IpAddr;
    use std::sync::Arc;

    use jiff::Timestamp;
    use laftly_core::api::Clock;
    use sqlx::PgPool;

    use super::{PickFlow, try_admitted};
    use crate::confirm_pay::real_time_tests::Ahead;
    use crate::limits::{CODE_TRIES_PER_IP, admit_code_try};
    use crate::security::WebSecurity;

    /// SEC-020, SEC-014: a try from an IP whose real-time hour is full is refused, though the
    /// route's `now()` is 40 days ahead in an empty window.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_try_is_counted_at_real_time(pool: PgPool) {
        let ip = IpAddr::from([192, 0, 2, 7]);
        let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("time");
        for _ in 0..CODE_TRIES_PER_IP.max {
            admit_code_try(&pool, (ip, None), at).await.expect("count");
        }
        let clock: Arc<dyn Clock> = Arc::new(Ahead(at));
        let flow = PickFlow::<()> {
            security: WebSecurity::new(pool.clone(), Arc::clone(&clock)),
            pool,
            clock,
            keys: None,
        };
        assert_eq!(try_admitted(&flow, ip).await, Ok(false));
    }
}
