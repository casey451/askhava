//! Business sign-in: the single-use 15-minute emailed link, the 30-day business session, the
//! signed-in business principal every business route is scoped by, and ending a removed member's
//! sessions (SEC-004, SEC-006, SEC-019, SEC-024, SEC-026, A11Y-030; T084, D-1724 to D-1726).
//!
//! `GET` [`SIGNIN_ROUTE`] asks for the sign-in email; its `POST` hands the address to the
//! composition's [`SignInMail`], which names the team members it is on file for, and emails each
//! a link to [`SIGNIN_LINK_ROUTE`] that works once, for [`LINK_LIFE`]. The reply is the same
//! whether or not the address is on file, so the form tells no one who has an account; at most
//! [`LINKS_PER_LIFE`] links go to one member in any 15 minutes. Opening the link (a `GET`) only
//! shows a "Sign in" button (SEC-026: mail scanners open links); the button's `POST` uses the link,
//! checks the member is still on the team and starts a [`Realm::Business`] session for
//! [`BUSINESS_SESSION_LIFE`]. A used, expired or unknown link signs no one in and is logged as an
//! `auth_failed` security event.
//!
//! The new-device code (T194, SEC-004, TXT-038, D-1773 to D-1775): with [`DeviceCodes`] set
//! ([`SignIn::with_device_codes`]), the button on a browser that is not a known device of that
//! member sends one Twilio Verify code, by text to the member's own phone that gets texts, else by
//! email to the member's own sign-in address, never by a call, and shows the code field; only a
//! correct code uses the link and signs in, and marks the browser a known device for
//! [`DEVICE_LIFE`] ([`DEVICE_COOKIE`]). Twilio ignores idempotency keys, so a link's one code is
//! reserved server-side before it goes (`portals.code_send`, D-1776, D-2349): pressing again,
//! or twenty times at once, sends one; a failed send can be pressed again. A check needs that
//! code sent, then reserves one of [`CODE_TRIES`] numbered tries (`portals.code_try`) before
//! Verify is called; a try never finished still counts, and with none left the link is used up
//! (D-1777, D-1837). Each wrong code or failed check is an `auth_failed` event naming the link.
//! No transaction or pooled connection is held across a Verify call or the link email: the link
//! cap's count and insert commit under the member's advisory lock first (T272, D-1837, D-2349,
//! PT-04). Each person signs in as themself
//! (BIZ-023): the link, the code and the session all name one team member. [`SignIn::into_router`]
//! refuses state without [`DeviceCodes`]; [`SignIn::new_link_only_for_tests`] is the explicit test
//! path for T084's link-only behaviour (D-1777, L-0194).
//!
//! The release notice's signed link (T269, PICK-024, SEC-004, D-1761): `GET` [`SIGNIN_ROUTE`]
//! through [`signin_page`] with `p` (the person's mailbox ID), `j` (job number), `e` (expiry, Unix
//! seconds) and `t`, the `messaging` sender's `core` Action token over `p` salted with `j` and `e`
//! (8 big-endian bytes each). With [`SignIn::with_notice_links`] set, the token is recomputed and
//! compared in constant time; a valid, unexpired link shows the "Sign in" button, whose `POST` to
//! `/b/sign-in/`[`NOTICE_SEGMENT`] checks it again and emails that person the usual one-time link
//! (every business the mailbox is a current member of), carrying `?job=<j>` so that, after the
//! unchanged link and code steps, sign-in ends with a 303 to [`JOB_PAGE_PREFIX`]`<j>`. A tampered,
//! expired or other signed-in person's link shows plain sign-in; the same person already signed in
//! goes straight to the job page, which checks the session itself. The link alone starts no
//! session and this file reads no job.
//!
//! T464 (BIZ-049, D-3676, D-3852): a finished sign-in's done screen keeps its words and, when the
//! signed-in member is the owner of a business with no saved capability row
//! (`businesses::api::capabilities`, read in the sign-in's own transaction), adds one line linking
//! to [`CAPABILITY_ROUTE`], the sign-up's capability step; every other sign-in is unchanged.
//!
//! [`business_principal`] is the only way a business route learns who is signed in: a business
//! session whose member is still a current member of its business; owner and homeowner sessions
//! are never one, so the owner realm (its own 12-hour sign-in, SEC-005, T086) and the homeowner
//! realm (phone and code, SEC-008) stay separate (SEC-006). [`BusinessPrincipal::may`] scopes
//! each route to that business and role (SEC-019, D-492). [`BusinessPrincipal::session_proof`]
//! is the business session extractor's one use of the `privacy` session mint: it makes the
//! [`BusinessSessionProof`] that `picks::api::released_view` takes, for a member still on the team
//! (SEC-046, D-1739); this file names no vault read.

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;

use askama::Template;
use axum::Router;
use axum::extract::{FromRef, Path, RawQuery, State};
use axum::http::StatusCode;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_businesses::api::businesses_of_mailbox;
use laftly_businesses::api::{business_not_left, capabilities, lock_business_not_left, members};
use laftly_core::api::{
    Claimed, Clock, HandlerError, IdSecret, LinkKind, LinkSalt, LinkToken, link_token,
};
use laftly_intake::api::Admission;
use laftly_privacy::api::{BusinessSessionProof, SessionMint};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Postgres, pool::PoolConnection};
use subtle::ConstantTimeEq;

use crate::business_signup::CAPABILITY_ROUTE;
use crate::limits::admit_signin_code_send;
use crate::models;
use crate::pick_flow::VERIFY_DAILY_THRESHOLD;
use crate::security::{
    ClientAddress, CsrfField, CsrfForm, SecurityEvent, SecurityEventKind, WebSecurity, no_store,
    record_security_event, refuse_cross_site,
};
use crate::session::{
    PortalsError, Realm, csrf_token, current_session, ensure_pre_session, start_session,
};

/// The sign-in form (SEC-004).
pub const SIGNIN_ROUTE: &str = "/b/sign-in";
/// The emailed link; the token is the one path segment (SEC-026).
pub const SIGNIN_LINK_ROUTE: &str = "/b/sign-in/{token}";
/// The path segment after [`SIGNIN_ROUTE`] whose `POST` takes a notice link's button (D-1761).
pub const NOTICE_SEGMENT: &str = "notice";
/// The business job page, the next page after a notice link's sign-in: this then the job number.
pub const JOB_PAGE_PREFIX: &str = "/b/jobs/";
/// SEC-004: a sign-in link works for 15 minutes.
pub const LINK_LIFE: SignedDuration = SignedDuration::from_mins(15);
/// SEC-004, D-014: a business session lasts 30 days.
pub const BUSINESS_SESSION_LIFE: SignedDuration = SignedDuration::from_hours(30 * 24);
/// At most this many links go to one member in any [`LINK_LIFE`] (D-1725).
pub const LINKS_PER_LIFE: i64 = 5;
/// The cookie that marks a known device: a 256-bit token, stored only as SHA256 (D-1773).
pub const DEVICE_COOKIE: &str = "__Host-laftly-device";
/// How long a device stays known after a correct code (D-1773).
pub const DEVICE_LIFE: SignedDuration = SignedDuration::from_hours(180 * 24);
/// SEC-025, WORD-001: the site the emailed link points at, `https://` on the brand file's public
/// domain only (D-1932, T294).
pub(crate) fn site() -> String {
    format!("https://{}", laftly_core::api::brand().domain())
}
/// Code tries one link takes, each reserved in `portals.code_try` before Verify is called; the
/// next check uses the link up (D-1777, D-1837).
pub const CODE_TRIES: i64 = 5;
/// A code send left `pending` this long (the adapter's 15-second timeout plus a minute) was cut
/// off by a crash, so a press may retake it (D-2349).
const SEND_STALE: SignedDuration = SignedDuration::from_secs(75);

/// One team member's sign-in address on file: the business and the address's opaque mailbox ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignInAddress {
    /// The business account.
    pub business: Uuid,
    /// The opaque ID of the member's sign-in email (PRIV-001).
    pub mailbox: Uuid,
}

/// The composition's mail side of sign-in: which members an address is on file for, and the
/// email that carries the link (SEC-004, SEC-025). `portals` never stores or logs an address.
pub trait SignInMail: Send + Sync + 'static {
    /// The sign-in addresses `address` is on file as; none when it is on file for no one.
    fn addresses(
        &self,
        db: &mut PgConnection,
        address: &str,
    ) -> impl Future<Output = Result<Vec<SignInAddress>, PortalsError>> + Send;
    /// Emails `link` to `to`; the link is a credential, so it is never logged.
    fn send_link(
        &self,
        db: &mut PgConnection,
        to: SignInAddress,
        link: &SecretString,
    ) -> impl Future<Output = Result<(), PortalsError>> + Send;

    /// A route owns its checkout. Provider-backed mailers return it before delivery
    /// and use the pool again only to record the result. In-process mailers can
    /// keep their existing connection-based implementation. Membership and
    /// the per-member limit have already been checked by `send_one`.
    fn send_link_pooled(
        &self,
        _pool: &PgPool,
        mut db: PoolConnection<Postgres>,
        to: SignInAddress,
        link: &SecretString,
    ) -> impl Future<Output = Result<(), PortalsError>> + Send {
        async move { self.send_link(&mut db, to, link).await }
    }
}

/// A boxed future, so the code traits can sit behind `dyn` in [`SignIn`]'s state.
pub type CodeFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Where one person's new-device code goes; never another person's phone (SEC-004, D-366).
pub enum CodeTo {
    /// That person's own phone that gets texts.
    Phone(SecretString),
    /// That person's own sign-in address, when they have no phone that gets texts.
    Email(SecretString),
}

impl CodeTo {
    /// By text to a phone, by email to an address, never by a call (TXT-038, D-366).
    #[must_use]
    pub fn channel(&self) -> CodeChannel {
        match self {
            Self::Phone(_) => CodeChannel::Sms,
            Self::Email(_) => CodeChannel::Email,
        }
    }

    fn address(&self) -> &str {
        match self {
            Self::Phone(to) | Self::Email(to) => to.expose_secret(),
        }
    }
}

/// The composition's lookup of where `member`'s code goes: the member's own phone that gets
/// texts, else the member's own sign-in address (SEC-004). `portals` never stores or logs it.
pub trait CodeAddress: Send + Sync + 'static {
    /// Where `member`'s new-device code goes.
    fn code_to<'a>(
        &'a self,
        db: &'a mut PgConnection,
        member: Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>>;
}

/// Twilio Verify behind `dyn`: send (`false` when it failed) and check (`None` when it failed).
trait Codes: Send + Sync {
    fn send<'a>(&'a self, key: &'a IdempotencyKey, to: &'a CodeTo) -> CodeFuture<'a, bool>;
    fn check<'a>(&'a self, to: &'a CodeTo, code: &'a str) -> CodeFuture<'a, Option<bool>>;
}

/// The new-device code's parts: Verify, the composition's [`CodeAddress`] and the idempotency
/// key secret (SEC-004, SEC-018, TXT-038: only through Verify, never the outbox).
pub struct DeviceCodes {
    verify: Box<dyn Codes>,
    to: Box<dyn CodeAddress>,
    key: SecretString,
}

impl DeviceCodes {
    /// Codes sent and checked by `verify`, to the place `to` names, keyed with `key`.
    pub fn new<V>(verify: V, to: impl CodeAddress, key: SecretString) -> Self
    where
        V: VerifyAdapter + Send + Sync + 'static,
    {
        Self {
            verify: Box::new(verify),
            to: Box::new(to),
            key,
        }
    }
}

/// What a business route needs of the signed-in person (BIZ-023, D-492).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Any current member of the business.
    Member,
    /// The "Cards and quotes" role (or the owner).
    CardsAndQuotes,
    /// The "Confirm and billing" role (or the owner).
    ConfirmAndBilling,
}

/// The signed-in business person: a current member of one business (SEC-004, SEC-019). Made only
/// by [`business_principal`].
#[derive(Debug)]
pub struct BusinessPrincipal {
    pub(crate) member: Uuid,
    pub(crate) business: Uuid,
    pub(crate) owner: bool,
    pub(crate) roles: (bool, bool),
    pub(crate) session: Uuid,
}

impl BusinessPrincipal {
    /// The team member signed in.
    #[must_use]
    pub fn member(&self) -> Uuid {
        self.member
    }

    /// The `portals.session` row ID this person is signed in with (SEC-038, D-5314): never the
    /// cookie or its hash; a business session keeps its row ID while it lives.
    #[must_use]
    pub fn session(&self) -> Uuid {
        self.session
    }

    /// The business signed in to.
    #[must_use]
    pub fn business(&self) -> Uuid {
        self.business
    }

    /// Whether this person may act for `business` where a route needs `need`: only their own
    /// business, and only with the role, which the owner always holds (SEC-019, BIZ-023, D-492).
    #[must_use]
    pub fn may(&self, business: Uuid, need: Need) -> bool {
        let role = match need {
            Need::Member => true,
            Need::CardsAndQuotes => self.roles.0,
            Need::ConfirmAndBilling => self.roles.1,
        };
        self.business == business && (self.owner || role)
    }

    /// Whether the person is the business's owner (BIZ-023): the capability step is the owner's
    /// (BIZ-049, D-3676).
    #[must_use]
    pub fn is_owner(&self) -> bool {
        self.owner
    }

    /// The `privacy` proof of this verified business session, naming the member and the business
    /// (SEC-046, D-1739); `picks` still checks the pick's business and the member's role at each
    /// use.
    #[must_use]
    pub fn session_proof(&self, mint: &SessionMint) -> BusinessSessionProof {
        mint.business(self.member, self.business)
    }
}

/// The signed-in business person of the request's session cookie, or `None` for no session, a
/// homeowner or owner session, a member off the team or a business that left (SEC-004, BIZ-051).
///
/// # Errors
///
/// [`PortalsError::Database`].
pub async fn business_principal(
    db: &mut PgConnection,
    jar: &CookieJar,
    now: Timestamp,
) -> Result<Option<BusinessPrincipal>, PortalsError> {
    let Some(session) = current_session(db, jar, now).await? else {
        return Ok(None);
    };
    if session.realm() != Realm::Business {
        return Ok(None);
    }
    let Some((member, business)) = models::session_member(db, session.id()).await? else {
        return Ok(None);
    };
    if !staying(db, business).await? {
        return Ok(None);
    }
    let team = members(db, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(team
        .into_iter()
        .find(|m| m.id == member)
        .map(|m| BusinessPrincipal {
            member,
            business,
            owner: m.owner,
            roles: (m.roles.cards_and_quotes(), m.roles.confirm_and_billing()),
            session: session.id(),
        }))
}

/// Ends every session of a removed member and uses up its unused links (SEC-004, SEC-024): the
/// `businesses.member_removed` handler also rechecks after-hours cover (BIZ-007, D-2008).
///
/// # Errors
/// A missing member or business ID, or a database failure. Safe to retry.
pub async fn run_member_removed(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    let id = |field: &str| task.payload[field].as_str()?.parse::<Uuid>().ok();
    let member = id("member").ok_or(HandlerError("portals.member_removed: no member"))?;
    let failed = HandlerError("portals.member_removed: database");
    let mut db = pool.acquire().await.map_err(|_| failed)?;
    let now = Timestamp::now();
    models::end_member(&mut db, member, now)
        .await
        .map_err(|_| failed)?;
    let business = id("business").ok_or(HandlerError("portals.member_removed: no business"))?;
    laftly_businesses::api::recheck_after_hours(&mut db, business, now)
        .await
        .map(|_| ())
        .map_err(|_| failed)
}

/// The sign-in pages' state: the pool, clock, mail and web security every handler reads.
pub struct SignIn<M> {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    mail: Arc<M>,
    security: WebSecurity,
    codes: SignInCodes,
    notice: Option<Arc<IdSecret>>,
}

impl<M> Clone for SignIn<M> {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            clock: Arc::clone(&self.clock),
            mail: Arc::clone(&self.mail),
            security: self.security.clone(),
            codes: self.codes.clone(),
            notice: self.notice.clone(),
        }
    }
}

impl<M> FromRef<SignIn<M>> for WebSecurity {
    fn from_ref(state: &SignIn<M>) -> Self {
        state.security.clone()
    }
}

impl<M: SignInMail> SignIn<M> {
    /// The sign-in pages' state over `pool`, timed by `clock`, emailing through `mail` (SEC-004).
    pub fn new(pool: PgPool, clock: Arc<dyn Clock>, mail: Arc<M>) -> Self {
        let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
        Self {
            pool,
            clock,
            mail,
            security,
            codes: SignInCodes::Missing,
            notice: None,
        }
    }

    /// Asks for the new-device code before a link signs a new device in (SEC-004, TXT-038).
    /// [`SignIn::into_router`] refuses state without it; link-only tests use
    /// [`SignIn::new_link_only_for_tests`] (D-1777).
    #[must_use]
    pub fn with_device_codes(mut self, codes: DeviceCodes) -> Self {
        self.codes = SignInCodes::Set(Arc::new(codes));
        self
    }

    /// Checks the release notice's signed links with `secret`, the `ID_SECRET` the `messaging`
    /// notice sender signs them with (PICK-024, D-1761); without it every notice link opens plain
    /// sign-in.
    #[must_use]
    pub fn with_notice_links(mut self, secret: IdSecret) -> Self {
        self.notice = Some(Arc::new(secret));
        self
    }

    /// `routes` (the handlers below on [`SIGNIN_ROUTE`] and [`SIGNIN_LINK_ROUTE`]) with this state,
    /// `no-store` (a link page holds its token) and the cross-site refusal (SEC-004, SEC-042). The
    /// composition writes the two `.route` lines and calls this once its [`SignInMail`] exists;
    /// until then no page is served, so the Ally route table lists none (D-1724, D-1728).
    pub fn into_router(self, routes: Router<Self>) -> Router {
        let security = self.security.clone();
        routes
            .with_state(self.assert_servable())
            .layer(from_fn(no_store))
            .layer(from_fn_with_state(security, refuse_cross_site))
    }
}

/// `templates/business_signin.html`: one of the six screens. `capability` is the done screen's
/// link to the capability step, for an owner with no saved capability row (BIZ-049, D-3676).
#[derive(Template)]
#[template(path = "business_signin.html")]
struct View<'a> {
    screen: &'a str,
    failed: bool,
    email: &'a str,
    token: &'a str,
    csrf: String,
    capability: Option<&'static str>,
}

fn page(jar: CookieJar, screen: &str, (email, token): (&str, &str), failed: bool) -> Response {
    shown(jar, screen, (email, token), (failed, None))
}

/// The done screen; `unset` adds the line linking to [`CAPABILITY_ROUTE`] (BIZ-049, D-3676).
fn done_page(jar: CookieJar, unset: bool) -> Response {
    shown(
        jar,
        "done",
        ("", ""),
        (false, unset.then_some(CAPABILITY_ROUTE)),
    )
}

/// The link's page at a code-send limit: `token`'s button under Confirm's "too many codes" line,
/// a 429 (SEC-014, D-7640).
fn limited_page(jar: CookieJar, token: &str) -> Response {
    let mut answer = page(jar, "limited", ("", token), false);
    if answer.status().is_success() {
        *answer.status_mut() = StatusCode::TOO_MANY_REQUESTS;
    }
    answer
}

fn shown(
    jar: CookieJar,
    screen: &str,
    (email, token): (&str, &str),
    (failed, capability): (bool, Option<&'static str>),
) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failure("pre-session cookie");
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let view = View {
        screen,
        failed,
        email,
        token,
        csrf,
        capability,
    };
    match view.render() {
        Ok(html) => (jar, Html(html)).into_response(),
        Err(_) => failure("business sign-in template failed"),
    }
}

fn failure(what: &'static str) -> Response {
    tracing::warn!(what, "business sign-in failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// `GET` [`SIGNIN_ROUTE`]: the email form.
pub async fn signin_form(jar: CookieJar) -> Response {
    page(jar, "form", ("", ""), false)
}

/// The sign-in routes' query: a notice link's `p`, `j`, `e` and `t`, or the next `job` an emailed
/// link carries (D-1761). Read leniently from the raw query ([`NoticeQuery::from_raw`]): an
/// unknown field is ignored and a repeated or bad value counts as absent, so a bad value is plain
/// sign-in, never a 400 (D-3028).
#[derive(Default)]
pub struct NoticeQuery {
    p: Option<String>,
    j: Option<String>,
    e: Option<String>,
    t: Option<String>,
    job: Option<String>,
}

impl NoticeQuery {
    /// The fields of a raw query string (no percent-decoding: every value the routes accept is
    /// digits, hex or a UUID, so an encoded one is a bad value). A field given twice is absent.
    #[must_use]
    pub fn from_raw(raw: Option<&str>) -> Self {
        let mut q = Self::default();
        let mut seen: Vec<&str> = Vec::new();
        for (key, value) in raw
            .unwrap_or("")
            .split('&')
            .filter_map(|kv| kv.split_once('='))
        {
            let slot = match key {
                "p" => &mut q.p,
                "j" => &mut q.j,
                "e" => &mut q.e,
                "t" => &mut q.t,
                "job" => &mut q.job,
                _ => continue,
            };
            *slot = if seen.contains(&key) {
                None
            } else {
                Some(value.to_owned())
            };
            seen.push(key);
        }
        q
    }
}

/// A job number from the URL: ASCII digits only, positive, no sign (D-3026, D-3028).
fn job_number(raw: &str) -> Option<i64> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|&n: &i64| n > 0)
}

/// A notice link whose token checked out and has not expired (R1: parsed once, here).
struct Notice {
    person: Uuid,
    job: i64,
    expires: i64,
    token: LinkToken,
}

/// PICK-024, SEC-004, D-1761: the notice link in `q` when its token is `core`'s Action token over
/// `p`, salted with `j` and `e` as 8 big-endian bytes each (compared in constant time), and `now`
/// is before `e`; else `None`.
fn signed_notice(secret: &IdSecret, q: &NoticeQuery, now: Timestamp) -> Option<Notice> {
    let person = Uuid::parse_str(q.p.as_deref()?).ok()?;
    let job = job_number(q.j.as_deref()?)?;
    let expires: i64 = q.e.as_deref()?.parse().ok()?;
    let token = LinkToken::parse(q.t.as_deref()?).ok()?;
    let salt = LinkSalt::from_bytes(&[job.to_be_bytes(), expires.to_be_bytes()].concat()).ok()?;
    let want = link_token(secret, LinkKind::Action, person, &salt);
    let same: bool = want
        .as_str()
        .as_bytes()
        .ct_eq(token.as_str().as_bytes())
        .into();
    (same && now.as_second() < expires).then_some(Notice {
        person,
        job,
        expires,
        token,
    })
}

/// What a notice link opens.
enum Opened {
    /// Plain sign-in: no, a bad or an expired link, or another person signed in.
    Plain,
    /// Sign-in for the link's person.
    Notice(Notice),
    /// The link's person is already signed in: the job page.
    SignedIn(i64),
}

/// Checks `q` as a notice link at the clock's now, then who is signed in on this browser.
async fn open_notice<M>(
    state: &SignIn<M>,
    jar: &CookieJar,
    q: &NoticeQuery,
) -> Result<Opened, &'static str> {
    let now = state.clock.now();
    let Some(n) = (state.notice.as_deref()).and_then(|s| signed_notice(s, q, now)) else {
        return Ok(Opened::Plain);
    };
    let mut db = state.pool.acquire().await.map_err(|_| "database")?;
    let who = business_principal(&mut db, jar, now).await;
    let Some(who) = who.map_err(|_| "session read")? else {
        return Ok(Opened::Notice(n));
    };
    let team = members(&mut db, who.business()).await;
    let team = team.map_err(|_| "team read")?;
    let same = team
        .iter()
        .any(|m| m.id == who.member() && m.mailbox == n.person);
    Ok(if same {
        Opened::SignedIn(n.job)
    } else {
        Opened::Plain
    })
}

fn job_page(job: i64) -> Response {
    Redirect::to(&format!("{JOB_PAGE_PREFIX}{job}")).into_response()
}

/// `GET` [`SIGNIN_ROUTE`] for the composition: a valid notice link's "Sign in" button (posting
/// the link to [`NOTICE_SEGMENT`]), the job page when its person is already signed in, else the
/// email form. Changes nothing (SEC-026, PICK-024, D-1761).
pub async fn signin_page<M: SignInMail>(
    State(state): State<SignIn<M>>,
    RawQuery(raw): RawQuery,
    jar: CookieJar,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    match open_notice(&state, &jar, &q).await {
        Ok(Opened::Notice(n)) => {
            let (p, j, e, t) = (n.person, n.job, n.expires, n.token.as_str());
            let action = format!("{NOTICE_SEGMENT}?p={p}&j={j}&e={e}&t={t}");
            page(jar, "open", ("", &action), false)
        }
        Ok(Opened::SignedIn(job)) => job_page(job),
        Ok(Opened::Plain) => signin_form(jar).await,
        Err(what) => failure(what),
    }
}

/// The notice button's `POST`: checks the link again and emails its person the one-time link
/// with the job next, at most [`LINKS_PER_LIFE`] as always; the "check your email" screen either
/// way. Signs no one in (SEC-004, PICK-024, D-1761).
async fn notice_post<M: SignInMail>(
    state: &SignIn<M>,
    jar: CookieJar,
    q: &NoticeQuery,
) -> Response {
    let n = match open_notice(state, &jar, q).await {
        Ok(Opened::Notice(n)) => n,
        Ok(Opened::SignedIn(job)) => return job_page(job),
        Ok(Opened::Plain) => return page(jar, "form", ("", ""), false),
        Err(what) => return failure(what),
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failure("database");
    };
    let Ok(found) = businesses_of_mailbox(&mut db, n.person).await else {
        return failure("member lookup");
    };
    drop(db);
    let now = state.clock.now();
    for business in found {
        let to = SignInAddress {
            business,
            mailbox: n.person,
        };
        if send_one(&state.pool, state.mail.as_ref(), to, (now, Some(n.job)))
            .await
            .is_err()
        {
            tracing::warn!("sign-in link was not sent");
        }
    }
    page(jar, "sent", ("", ""), false)
}

/// The job number an emailed link carries as `?job=`, when it is one (D-1761, D-3028).
fn next_job(q: &NoticeQuery) -> Option<i64> {
    q.job.as_deref().and_then(job_number)
}

/// `token` with `?job=<n>` when there is a next job, for the link's and code's form actions.
fn with_next(token: &str, next: Option<i64>) -> String {
    next.map_or_else(|| token.to_owned(), |job| format!("{token}?job={job}"))
}

/// The sign-in form's fields; any other field name is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    email: String,
}

impl CsrfField for AddressForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// An address worth looking up: one `@` with text on both sides and no spaces.
fn plausible(email: &str) -> bool {
    email.split_once('@').is_some_and(|(user, host)| {
        !user.is_empty() && host.contains('.') && !host.contains('@') && !email.contains(' ')
    })
}

/// `POST` [`SIGNIN_ROUTE`]: emails a link to every member the address is on file for, then shows
/// the same "check your email" screen either way (SEC-004).
pub async fn signin_request<M: SignInMail>(
    State(state): State<SignIn<M>>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<AddressForm>,
) -> Response {
    let started = tokio::time::Instant::now();
    let email = form.email.trim();
    if !plausible(email) {
        return page(jar, "form", (email, ""), true);
    }
    let Ok(mut db) = state.pool.acquire().await else {
        return failure("database");
    };
    let (now, mut deliveries) = (state.clock.now(), Vec::new());
    let Ok(found) = state.mail.addresses(&mut db, email).await else {
        return failure("address lookup");
    };
    drop(db);
    for to in found {
        let (pool, mail) = (state.pool.clone(), Arc::clone(&state.mail));
        deliveries.push(tokio::spawn(deliver_link(pool, mail, to, (now, None))));
    }
    wait_for_reply(started, deliveries, state.codes.longest_wait()).await;
    // The floor hides whether any address was on file and how slow the lookup and mail are.
    // Sends that outlast the floor finish in the background and log a failure.
    // The reply is the same page either way (SEC-004, SEC-026).
    page(jar, "sent", ("", ""), false)
}

/// Send the current member a link with an optional `?job=` (D-1761). Commit the count
/// and insert under the member lock before email so concurrent requests respect
/// [`LINKS_PER_LIFE`] without holding a transaction during delivery (SEC-014, D-1725, D-1837).
async fn send_one<M: SignInMail>(
    pool: &PgPool,
    mail: &M,
    to: SignInAddress,
    timing: (Timestamp, Option<i64>),
) -> Result<(), PortalsError> {
    let mut db = pool.acquire().await.map_err(|_| PortalsError::Database)?;
    if let Some(link) = prepare_link(&mut db, to, timing).await? {
        mail.send_link_pooled(pool, db, to, &link).await?;
    }
    Ok(())
}

/// BIZ-040: the activation path shares the sign-in form's pooled delivery.
///
/// # Errors
/// As [`send_sign_in_link`].
pub async fn send_sign_in_link_pooled<M: SignInMail>(
    pool: &PgPool,
    mail: &M,
    to: SignInAddress,
    now: Timestamp,
) -> Result<(), PortalsError> {
    send_one(pool, mail, to, (now, None)).await
}

/// The body of [`send_one`] and [`send_sign_in_link`]: the member check, the capped insert under
/// the business's share lock (none for a business that left) and the member's lock, then
/// return the link with no lock held (SEC-004, SEC-014, BIZ-051, D-1725, D-1837, C06).
async fn prepare_link(
    db: &mut PgConnection,
    to: SignInAddress,
    (now, next): (Timestamp, Option<i64>),
) -> Result<Option<SecretString>, PortalsError> {
    let team = members(db, to.business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(member) = team.into_iter().find(|m| m.mailbox == to.mailbox) else {
        return Ok(None);
    };
    let since = now
        .checked_sub(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let expires = now
        .checked_add(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let token = models::new_link_token()?;
    let ids = (member.id, to.business);
    if !admit_staying(db, &token, ids, (now, expires, since)).await? {
        return Ok(None);
    }
    let path = with_next(&token, next);
    let link = SecretString::from(format!("{}/b/sign-in/{path}", site()));
    Ok(Some(link))
}

/// A link token's shape, 64 lower-case hex (SEC-025, D-4425): sign-in and action links ask it.
pub(crate) fn well_formed(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `GET` [`SIGNIN_LINK_ROUTE`]: the "Sign in" button for a usable link, or the "ended" screen.
/// Uses nothing up (SEC-026); a `?job=` rides on to the button's form (D-1761).
pub async fn signin_open<M: SignInMail>(
    State(state): State<SignIn<M>>,
    Path(token): Path<String>,
    RawQuery(raw): RawQuery,
    jar: CookieJar,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    if !well_formed(&token) {
        return page(jar, "ended", ("", ""), false);
    }
    let Ok(mut db) = state.pool.acquire().await else {
        return failure("database");
    };
    match models::link_open(&mut db, &token, state.clock.now()).await {
        Ok(true) => page(jar, "open", ("", &with_next(&token, next_job(&q))), false),
        Ok(false) => page(jar, "ended", ("", ""), false),
        Err(_) => failure("link read"),
    }
}

/// The link button's fields: the code, empty until the new-device code step (SEC-004); any
/// other field name is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    code: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// What the link's button does next (SEC-004).
enum Step {
    /// A used, expired or unknown link.
    Refused,
    /// The code field; `phone` when the code went by text, `failed` after a wrong code.
    Code { phone: bool, failed: bool },
    /// Past a code-send limit: no code went (SEC-014, D-7640).
    Limited,
    /// Sign in; `remember` marks the browser a known device.
    SignIn { remember: bool },
}

/// `POST` [`SIGNIN_LINK_ROUTE`]: uses the link and signs its member in for 30 days, after the
/// new-device code on a browser that is not a known device of that member when [`DeviceCodes`] is
/// set; a bad link or a wrong code is an `auth_failed` event (SEC-004, SEC-048, TXT-038). With a
/// `?job=` a finished sign-in is a 303 to that job page; [`NOTICE_SEGMENT`] is a notice link's
/// button, which only emails a link (D-1761). Otherwise the done screen, with the link to the
/// capability step for an owner whose business has no saved capability row (BIZ-049, D-3676).
pub async fn signin_post<M: SignInMail>(
    State(state): State<SignIn<M>>,
    Path(token): Path<String>,
    RawQuery(raw): RawQuery,
    ClientAddress(ip): ClientAddress,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<CodeForm>,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    if token == NOTICE_SEGMENT {
        return notice_post(&state, jar, &q).await;
    }
    let next = next_job(&q);
    let now = state.clock.now();
    let pool = &state.pool;
    let step = match (state.codes.device_codes(), well_formed(&token)) {
        (_, false) => Ok(Step::Refused),
        (None, true) => Ok(Step::SignIn { remember: false }),
        (Some(codes), true) => {
            device_step(codes, pool, (&jar, &token), &form.code, (ip, now)).await
        }
    };
    let signed = match step {
        Ok(Step::SignIn { remember }) => start(pool, jar.clone(), &token, now, remember).await,
        Ok(Step::Refused) => Ok(None),
        Ok(Step::Code { phone, failed }) => {
            return code_page(jar, &with_next(&token, next), phone, failed);
        }
        Ok(Step::Limited) => return limited_page(jar, &with_next(&token, next)),
        Err(what) => return failure(what),
    };
    match signed {
        Ok(Some((jar, unset))) => match next {
            Some(job) => (jar, job_page(job)).into_response(),
            None => done_page(jar, unset),
        },
        Ok(None) if auth_failed(pool, None, now).await => page(jar, "ended", ("", ""), false),
        Ok(None) => failure("security event"),
        Err(_) => failure("sign-in"),
    }
}

/// Records one `auth_failed` event on the link route, naming the link's row ID when known (an
/// opaque record ID, never the token); `false` when that failed (SEC-048, D-1777).
async fn auth_failed(pool: &PgPool, link: Option<Uuid>, now: Timestamp) -> bool {
    let Ok(mut db) = pool.acquire().await else {
        return false;
    };
    let event = SecurityEvent {
        kind: SecurityEventKind::AuthFailed,
        route: SIGNIN_LINK_ROUTE,
        request_id: None,
        actor_ref: link,
    };
    record_security_event(&mut db, &event, now).await.is_ok()
}

/// The new-device step for an open link: a known device signs in; otherwise an empty `code`
/// sends the link's one Verify code ([`send_once`]) and a correct one signs in and is remembered;
/// past [`CODE_TRIES`] the link is refused (SEC-004, TXT-038, D-1773, D-1774, D-1776, D-1777).
/// Each database step takes a pooled connection and gives it back before Verify is called, so
/// a slow or hanging Verify holds no connection (PT-04, D-2349). The error names what failed.
async fn device_step(
    codes: &DeviceCodes,
    pool: &PgPool,
    (jar, token): (&CookieJar, &str),
    code: &str,
    (ip, now): (IpAddr, Timestamp),
) -> Result<Step, &'static str> {
    let (link, member, to) = {
        let mut db = pool.acquire().await.map_err(|_| "database")?;
        let Some((link, member)) = open_link(&mut db, token, now)
            .await
            .map_err(|_| "link read")?
        else {
            return Ok(Step::Refused);
        };
        if known_device(&mut db, jar, member, now)
            .await
            .map_err(|_| "device read")?
        {
            return Ok(Step::SignIn { remember: false });
        }
        let to = codes.to.code_to(&mut db, member).await;
        (link, member, to.map_err(|_| "code address")?)
    };
    let phone = to.channel() == CodeChannel::Sms;
    let code = code.trim();
    if code.is_empty() {
        let went = send_once(codes, pool, (link, member, ip), &to, now).await?;
        return Ok(if went {
            Step::Code {
                phone,
                failed: false,
            }
        } else {
            Step::Limited
        });
    }
    Ok(
        match check_once(codes, pool, (link, &to), code, now).await? {
            None => Step::Refused,
            Some(true) => Step::SignIn { remember: true },
            Some(false) => Step::Code {
                phone,
                failed: true,
            },
        },
    )
}

/// Sends `link`'s one code. Twilio ignores the idempotency key (`app/adapters/CLAUDE.md`), so the
/// send is reserved first in `portals.code_send`, in one committed statement: a second or racing
/// press finds it reserved or sent and sends nothing. Verify is then called with no transaction
/// and no connection held, and the outcome recorded: a failed send can be pressed again, and a
/// reservation a crash left `pending` is retaken after [`SEND_STALE`] (SEC-004, SEC-018, D-1776,
/// D-2349). A reserved send is then counted by [`admit_signin_code_send`] for the address and the
/// member (SEC-014, D-7640), so a press that finds the code sent counts nothing; past a limit nothing
/// is sent and the answer is `false`; a count that failed ends as a failed send does.
async fn send_once(
    codes: &DeviceCodes,
    pool: &PgPool,
    (link, member, ip): (Uuid, Uuid, IpAddr),
    to: &CodeTo,
    now: Timestamp,
) -> Result<bool, &'static str> {
    let stale = now.checked_sub(SEND_STALE).map_err(|_| "time")?;
    if !models::reserve_code_send(pool, link, (now, stale))
        .await
        .map_err(|_| "code record")?
    {
        return Ok(true);
    }
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let admitted = admit_signin_code_send(pool, (ip, member), (now, threshold)).await;
    let due = matches!(admitted, Ok(Admission::Admitted));
    let key = IdempotencyKey::derive(&codes.key, "verify.signin_code", &[&link.to_string()]);
    let sent = due && codes.verify.send(&key, to).await;
    models::finish_code_send(pool, (link, now), sent)
        .await
        .map_err(|_| "code record")?;
    match (sent, admitted) {
        (true, _) => Ok(true),
        (false, Ok(Admission::Admitted)) => Err("code not sent"),
        (false, Ok(Admission::Refused(_))) => Ok(false),
        (false, Err(_)) => Err("code send limit"),
    }
}

/// Checks `code` for `link`. A link whose code was not sent reaches no Verify and uses no try: it
/// is an `auth_failed` event and `Some(false)` (PT-03, D-2349). Otherwise the next of
/// [`CODE_TRIES`] numbered tries is reserved first (none left: the link is used up and `None`),
/// Verify is called with nothing held, and the try's outcome recorded; a wrong code or a failed
/// check is an `auth_failed` event naming the link, then `Some(false)` or the error. A try whose
/// outcome was never recorded still counts (SEC-004, SEC-020, SEC-048, D-1777, D-1837).
async fn check_once(
    codes: &DeviceCodes,
    pool: &PgPool,
    (link, to): (Uuid, &CodeTo),
    code: &str,
    now: Timestamp,
) -> Result<Option<bool>, &'static str> {
    if !models::code_sent(pool, link)
        .await
        .map_err(|_| "send read")?
    {
        return if auth_failed(pool, Some(link), now).await {
            Ok(Some(false))
        } else {
            Err("security event")
        };
    }
    let reserved = models::reserve_try(pool, link, now, CODE_TRIES).await;
    let Some(try_no) = reserved.map_err(|_| "try record")? else {
        models::use_up_link(pool, link, now)
            .await
            .map_err(|_| "link use")?;
        return Ok(None);
    };
    let six = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let checked = if six {
        codes.verify.check(to, code).await
    } else {
        Some(false)
    };
    let outcome = match checked {
        Some(true) => "right",
        Some(false) => "wrong",
        None => "abandoned",
    };
    models::finish_try(pool, (link, try_no), outcome)
        .await
        .map_err(|_| "try record")?;
    if checked != Some(true) && !auth_failed(pool, Some(link), now).await {
        return Err("security event");
    }
    checked.map(Some).ok_or("code check")
}

fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// The `(link, member)` of an unused, unexpired link of a business that has not left, so no
/// code goes to a business that left (BIZ-051, C06); reads only (SEC-026).
async fn open_link(
    db: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid)>, PortalsError> {
    let Some((link, member, business)) = link_candidate(db, token, now).await? else {
        return Ok(None);
    };
    Ok(staying(db, business).await?.then_some((link, member)))
}

/// Whether the browser's [`DEVICE_COOKIE`] names a live known device of `member` (D-1773): a
/// `login_link` row born used whose life is [`DEVICE_LIFE`], never a 15-minute link.
async fn known_device(
    db: &mut PgConnection,
    jar: &CookieJar,
    member: Uuid,
    now: Timestamp,
) -> Result<bool, sqlx::Error> {
    let Some(cookie) = jar.get(DEVICE_COOKIE) else {
        return Ok(false);
    };
    let known = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM portals.login_link WHERE token_sha256 = $1 \
         AND member_id = $2 AND used_at = created_at AND expires_at > $3 \
         AND expires_at - created_at > interval '1 day')",
        digest(cookie.value()),
        member,
        now.to_sqlx(),
    )
    .fetch_one(db)
    .await?;
    Ok(known.unwrap_or(false))
}

/// Stores a new known device of `member` and sets its `__Host-` cookie (SEC-009, D-1773).
async fn remember_device(
    db: &mut PgConnection,
    jar: CookieJar,
    (member, business): (Uuid, Uuid),
    now: Timestamp,
) -> Result<CookieJar, PortalsError> {
    let token = models::new_link_token()?;
    let expires = now
        .checked_add(DEVICE_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    sqlx::query!(
        "INSERT INTO portals.login_link \
         (token_sha256, member_id, business_id, created_at, expires_at, used_at) \
         VALUES ($1, $2, $3, $4, $5, $4)",
        digest(&token),
        member,
        business,
        now.to_sqlx(),
        expires.to_sqlx(),
    )
    .execute(db)
    .await
    .map_err(|_| PortalsError::Database)?;
    let age = DEVICE_LIFE.as_secs();
    let line =
        format!("{DEVICE_COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={age}");
    // The hex token and fixed attributes always parse; the one computed part is the device
    // life's Max-Age, so a refusal is reported as a bad lifetime (D-1777).
    let cookie = Cookie::parse(line).map_err(|_| PortalsError::BadLifetime)?;
    Ok(jar.add(cookie))
}

/// The code step (A11Y-013: one paste-friendly one-time-code field; A11Y-030, A11Y-031).
#[derive(Template)]
#[template(
    ext = "html",
    source = r##"{% extends "base.html" %}
{% block title %}{% if failed %}Error: {% endif %}Enter your sign-in code{% endblock %}
{% block main %}<h1>Enter your sign-in code</h1>
{% if failed %}<div id="error-summary" role="alert" tabindex="-1" autofocus>
<h2>Check the code</h2>
<p><a href="#code">That code didn't work. Enter the 6-digit code we just sent you.</a></p>
</div>
{% endif %}<p>We haven't seen this phone or computer before, so we need a code to check it's you.</p>
<form method="post" action="/b/sign-in/{{ token }}" novalidate>
<input type="hidden" name="csrf" value="{{ csrf }}">
<p><label for="code">Sign-in code</label></p>
<p id="code-hint">{% if phone %}We texted a 6-digit code to your phone.{% else %}We emailed a 6-digit code to the same inbox your sign-in link went to.{% endif %}</p>
{% if failed %}<p id="code-error">Error: That code didn't work. Enter the 6-digit code we just sent you.</p>
{% endif %}<p><input type="text" id="code" name="code" autocomplete="one-time-code" inputmode="numeric" spellcheck="false" aria-describedby="code-hint{% if failed %} code-error{% endif %}"{% if failed %} aria-invalid="true"{% endif %}></p>
<p><button type="submit" id="code-button">Sign in</button></p>
</form>
<p>If the code doesn't come, <a href="/b/sign-in">get a new sign-in link</a>.</p>
{% endblock %}"##
)]
struct CodeView<'a> {
    token: &'a str,
    phone: bool,
    failed: bool,
    csrf: String,
}

fn code_page(jar: CookieJar, token: &str, phone: bool, failed: bool) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failure("pre-session");
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let view = CodeView {
        token,
        phone,
        failed,
        csrf,
    };
    match view.render() {
        Ok(html) => (jar, Html(html)).into_response(),
        Err(_) => failure("code template failed"),
    }
}

/// In one transaction: uses `token` under its business's lock ([`use_link_of_staying`]), checks
/// its member is on the team, starts the 30-day session, names its business and, if `remember`,
/// stores the known device. `None` (nothing changed) when a check fails; else the cookies and
/// whether the member owns a business with no saved capability row (BIZ-049, D-3676, C06).
async fn start(
    pool: &PgPool,
    jar: CookieJar,
    token: &str,
    now: Timestamp,
    remember: bool,
) -> Result<Option<(CookieJar, bool)>, PortalsError> {
    let mut tx = pool.begin().await.map_err(|_| PortalsError::Database)?;
    let Some((member, business)) = use_link_of_staying(&mut tx, token, now).await? else {
        return Ok(None);
    };
    let team = members(&mut tx, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(signed) = team.iter().find(|m| m.id == member) else {
        return Ok(None);
    };
    let unset = signed.owner
        && !capabilities(&mut tx, &[business])
            .await
            .map_err(|_| PortalsError::Database)?
            .contains_key(&business);
    let login = (Realm::Business, member);
    let jar = start_session(&mut tx, jar, login, BUSINESS_SESSION_LIFE, now).await?;
    let session = current_session(&mut tx, &jar, now)
        .await?
        .ok_or(PortalsError::Database)?;
    models::insert_business_session(&mut tx, session.id(), business).await?;
    let jar = if remember {
        remember_device(&mut tx, jar, (member, business), now).await?
    } else {
        jar
    };
    tx.commit().await.map_err(|_| PortalsError::Database)?;
    Ok(Some((jar, unset)))
}

/// The `(link, member, business)` of an unused, unexpired link; reads only, locks nothing.
async fn link_candidate(
    db: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid, Uuid)>, PortalsError> {
    let row = sqlx::query!(
        "SELECT id, member_id, business_id FROM portals.login_link \
         WHERE token_sha256 = $1 AND used_at IS NULL AND expires_at > $2",
        digest(token),
        now.to_sqlx(),
    )
    .fetch_optional(db)
    .await
    .map_err(|_| PortalsError::Database)?;
    Ok(row.map(|r| (r.id, r.member_id, r.business_id)))
}

/// BIZ-051, SEC-004 (T931, C06): the final admission of [`start`]: share-locks the business of
/// `token`'s unused link before the link row (leaving's order), then uses the link; `None` when
/// there is no such link, its business left (a leave racing this waits or is waited on), or the
/// used row names another business.
async fn use_link_of_staying(
    tx: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid)>, PortalsError> {
    let Some((_, _, business)) = link_candidate(tx, token, now).await? else {
        return Ok(None);
    };
    let staying = lock_business_not_left(tx, business).await;
    if !staying.map_err(|_| PortalsError::Database)? {
        return Ok(None);
    }
    let used = models::use_link(tx, token, now).await?;
    Ok(used.filter(|&(_, of)| of == business))
}

/// BIZ-051, SEC-004 (T931, C06): whether `business` has not left; a plain read.
async fn staying(db: &mut PgConnection, business: Uuid) -> Result<bool, PortalsError> {
    business_not_left(db, business)
        .await
        .map_err(|_| PortalsError::Database)
}

/// BIZ-051, SEC-004, SEC-014, D-1837 (T931, C06): in one transaction, share-locks the business
/// (refused once it left; a leave racing this waits or is waited on) before `models::admit_link`'s
/// capped insert under the member's lock, so no new link row outlives a leave's commit.
async fn admit_staying(
    db: &mut PgConnection,
    token: &str,
    ids: (Uuid, Uuid),
    window: (Timestamp, Timestamp, Timestamp),
) -> Result<bool, PortalsError> {
    let mut tx = sqlx::Connection::begin(&mut *db)
        .await
        .map_err(|_| PortalsError::Database)?;
    let open = lock_business_not_left(&mut tx, ids.1).await;
    if !open.map_err(|_| PortalsError::Database)?
        || !models::admit_link(&mut tx, token, ids, window, LINKS_PER_LIFE).await?
    {
        return Ok(false);
    }
    tx.commit().await.map_err(|_| PortalsError::Database)?;
    Ok(true)
}

/// SEC-004, SEC-025, SEC-026, BIZ-040 (T468, D-3743): stores and emails `to`'s normal sign-in
/// link on a caller-owned connection. Routes use [`send_sign_in_link_pooled`] to release the
/// checkout during delivery. As for [`SIGNIN_ROUTE`], nothing is sent when `to.mailbox` is
/// not a current member of `to.business`, and nothing past [`LINKS_PER_LIFE`] links in
/// [`LINK_LIFE`], counted under the member's lock (D-1725, D-1837). `M` must deliver the link
/// only to `to.mailbox`'s own address, never to another (SEC-004).
///
/// # Errors
///
/// [`PortalsError::Database`] or [`PortalsError::BadLifetime`], or `M`'s send error.
pub async fn send_sign_in_link<M: SignInMail>(
    db: &mut PgConnection,
    mail: &M,
    to: SignInAddress,
    now: Timestamp,
) -> Result<(), PortalsError> {
    if let Some(link) = prepare_link(db, to, (now, None)).await? {
        mail.send_link(db, to, &link).await?;
    }
    Ok(())
}

impl<V: VerifyAdapter + Send + Sync + 'static> Codes for V {
    fn send<'a>(&'a self, key: &'a IdempotencyKey, to: &'a CodeTo) -> CodeFuture<'a, bool> {
        Box::pin(async move {
            self.send_code(key, to.address(), to.channel())
                .await
                .is_ok()
        })
    }

    fn check<'a>(&'a self, to: &'a CodeTo, code: &'a str) -> CodeFuture<'a, Option<bool>> {
        Box::pin(async move { self.check_code(to.address(), code).await.ok() })
    }
}

/// How long [`signin_request`] takes to reply whether or not the address is on file (SEC-004,
/// SEC-026, L-0201): all sends start at once, and the reply waits at most this long for them.
const REPLY_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

/// The longest a link-only test's reply waits for its emails (D-7606); no served state uses it.
const TEST_EMAIL_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Sends one link off the request (L-0201); a failed or slow send never changes the reply.
async fn deliver_link<M: SignInMail>(
    pool: PgPool,
    mail: Arc<M>,
    to: SignInAddress,
    timing: (Timestamp, Option<i64>),
) {
    if send_one(&pool, mail.as_ref(), to, timing).await.is_err() {
        tracing::warn!("sign-in link was not sent");
    }
}

/// Waits for the deliveries until the reply window, counted from `started`, ends; any still running
/// keep going in the background, and the reply is never sent before the window ends (SEC-004,
/// SEC-026, L-0201). `longest` is [`REPLY_WINDOW`] itself except in link-only tests (D-7606).
async fn wait_for_reply(
    started: tokio::time::Instant,
    deliveries: Vec<tokio::task::JoinHandle<()>>,
    longest: std::time::Duration,
) {
    let drain = async {
        for delivery in deliveries {
            let _ = delivery.await;
        }
    };
    let _ = tokio::time::timeout_at(started + longest, drain).await;
    tokio::time::sleep_until(started + REPLY_WINDOW).await;
}

#[cfg(test)]
#[path = "tests/signin_reply.rs"]
mod signin_reply;

#[cfg(test)]
mod session_tests {
    //! The principal's session (SEC-038, D-5314).

    use laftly_businesses::api::{add_owner, create};

    use super::*;

    /// SEC-038, D-5314: the principal carries the `portals.session` row ID of its cookie.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn sec_038_the_principal_session_is_the_cookie_row(pool: PgPool) {
        let mut db = pool.acquire().await.expect("conn");
        let now = Timestamp::from_second(1_790_000_000).expect("time");
        let business = create(&mut db, false, now).await.expect("business");
        let member = add_owner(&mut db, business, Uuid::from_u128(0xd1), now).await;
        let member = member.expect("owner");
        let life = SignedDuration::from_hours(1);
        let login = (Realm::Business, member);
        let jar = start_session(&mut db, CookieJar::new(), login, life, now).await;
        let jar = jar.expect("session");
        let row = current_session(&mut db, &jar, now).await.expect("read");
        let row = row.expect("live").id();
        models::insert_business_session(&mut db, row, business)
            .await
            .expect("business session");
        let who = business_principal(&mut db, &jar, now).await.expect("read");
        let who = who.expect("principal");
        assert_eq!((who.member(), who.business()), (member, business));
        assert_eq!(who.session(), row);
    }
}

/// How [`SignIn`] checks new devices on sign-in links (SEC-004, L-0194).
#[derive(Clone)]
enum SignInCodes {
    /// No device codes; [`SignIn::into_router`] refuses this state.
    Missing,
    /// Link-only sign-in, allowed only through [`SignIn::new_link_only_for_tests`], with the longest
    /// a reply waits for its email.
    LinkOnlyForTests(std::time::Duration),
    /// New-device codes are required on sign-in links.
    Set(Arc<DeviceCodes>),
}

impl SignInCodes {
    fn is_servable(&self) -> bool {
        matches!(self, Self::Set(_) | Self::LinkOnlyForTests(_))
    }

    fn device_codes(&self) -> Option<&Arc<DeviceCodes>> {
        match self {
            Self::Set(codes) => Some(codes),
            _ => None,
        }
    }

    /// The longest a sign-in reply waits for its emails: always [`REPLY_WINDOW`] outside link-only
    /// tests (SEC-004, SEC-026, D-7606).
    fn longest_wait(&self) -> std::time::Duration {
        match self {
            Self::LinkOnlyForTests(longest) => *longest,
            Self::Missing | Self::Set(_) => REPLY_WINDOW,
        }
    }
}

impl<M: SignInMail> SignIn<M> {
    /// The link-only sign-in state for T084's tests (SEC-004, D-1777): without [`DeviceCodes`] the
    /// link alone signs in on any device. Never use this in production; only this named test
    /// constructor lets [`SignIn::into_router`] accept state without device codes.
    ///
    /// Its reply waits for the email (up to [`TEST_EMAIL_WAIT`]), so a test that reads the link next
    /// finds it on a stalled runner too; [`SignIn::with_reply_window_for_tests`] keeps the served
    /// timing (D-7606).
    #[must_use]
    pub fn new_link_only_for_tests(pool: PgPool, clock: Arc<dyn Clock>, mail: Arc<M>) -> Self {
        let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
        Self {
            pool,
            clock,
            mail,
            security,
            codes: SignInCodes::LinkOnlyForTests(TEST_EMAIL_WAIT),
            notice: None,
        }
    }

    /// Link-only test state whose reply waits for its emails exactly as the served one does, for the
    /// tests of that timing (SEC-004, SEC-026, L-0201, D-7606).
    #[must_use]
    pub fn with_reply_window_for_tests(mut self) -> Self {
        if let SignInCodes::LinkOnlyForTests(longest) = &mut self.codes {
            *longest = REPLY_WINDOW;
        }
        self
    }

    /// Refuses state built without device codes (SEC-004, L-0194).
    fn assert_servable(self) -> Self {
        assert!(
            self.codes.is_servable(),
            "SignIn::into_router requires device codes"
        );
        self
    }
}

#[cfg(test)]
mod signin_guard_tests {
    //! Sign-in router construction requires device codes (L-0194, SEC-004).

    use jiff::Timestamp;
    use laftly_core::api::ManualClock;
    use secrecy::SecretString;
    use sqlx::PgConnection;

    use super::*;

    struct NoMail;

    impl SignInMail for NoMail {
        async fn addresses(
            &self,
            _: &mut PgConnection,
            _: &str,
        ) -> Result<Vec<SignInAddress>, PortalsError> {
            Ok(Vec::new())
        }

        async fn send_link(
            &self,
            _: &mut PgConnection,
            _: SignInAddress,
            _: &SecretString,
        ) -> Result<(), PortalsError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn l0194_into_router_refuses_missing_device_codes() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://laftly@localhost/laftly")
            .expect("lazy pool");
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::now()));
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = SignIn::new(pool, clock, Arc::new(NoMail)).into_router(Router::new());
        }));
        assert!(
            built.is_err(),
            "into_router refuses state without device codes"
        );
    }
}
