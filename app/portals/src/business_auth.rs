//! Business sign-in by a single-use emailed link, and who the signed-in person is.
//!
//! There is no password. Each person signs in as themself, so every action has a name on it.
//! Never break: [`business_principal`] is the only way a business route learns who is signed in,
//! and it checks each time that the person is still on the team. Owner and homeowner sessions are
//! never one. [`SignIn::into_router`] refuses to serve without new-device codes.
//! Requirements: SEC-004, SEC-005, SEC-006, SEC-008, SEC-019, SEC-024, SEC-026, SEC-046, A11Y-030,
//! TXT-038, BIZ-023, BIZ-049, PICK-024.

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
use laftly_core::api::database_failure;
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
pub use crate::notice_query::NoticeQuery;
use crate::pick_flow::VERIFY_DAILY_THRESHOLD;
use crate::security::{
    ClientAddress, CsrfField, CsrfForm, WebSecurity, no_store, refuse_cross_site,
};
use crate::session::{
    PortalsError, Realm, csrf_token, current_session, ensure_pre_session, start_session,
};
use crate::signin_refusal::{Reason, auth_failed};

// --- How a business signs in --------------------------------------------------------------------
// 1. `GET` [`SIGNIN_ROUTE`] asks for an email address. Its `POST` answers
// the same words, after the same time, whether or not the address is on
// file, so the form tells no one who has an account. Each member with
// that address is emailed a link, at most [`LINKS_PER_LIFE`] in 15
// minutes.
//
// 2. Opening the link only shows a "Sign in" button, because mail
// scanners open links. The button's `POST` checks the link and that the
// member is still on the team.
//
// 3. On a browser this member has not used before, one code goes by text
// to their own phone, or by email when no phone of theirs gets texts,
// never by a call. Twilio ignores idempotency keys, so the one send is
// reserved in `portals.code_send` first, and pressing twenty times sends
// one. Each check reserves one of [`CODE_TRIES`] tries in
// `portals.code_try` before Verify is asked. When none is left the link
// is used up.
//
// 4. The link is then used and a [`Realm::Business`] session starts, for
// [`BUSINESS_SESSION_LIFE`]. The browser is remembered for
// [`DEVICE_LIFE`].
//
// A release notice's link ([`signin_page`]) opens the same steps for one
// person and ends on that job's page. Its token is recomputed and
// compared in constant time, and the link alone starts no session.
//
// No transaction or pooled connection is held while a code or an email is
// sent. A refused link, a wrong code and a press with no tries left are
// each an `auth_failed` security event.

/// The sign-in form (SEC-004).
pub const SIGNIN_ROUTE: &str = "/b/sign-in";
/// The emailed link; the token is the one path segment (SEC-026).
pub const SIGNIN_LINK_ROUTE: &str = "/b/sign-in/{token}";
/// The path segment after [`SIGNIN_ROUTE`] whose `POST` takes a notice link's button.
pub const NOTICE_SEGMENT: &str = "notice";
/// The business job page, the next page after a notice link's sign-in: this then the job number.
pub const JOB_PAGE_PREFIX: &str = "/b/jobs/";
/// SEC-004: a sign-in link works for 15 minutes.
pub const LINK_LIFE: SignedDuration = SignedDuration::from_mins(15);
/// SEC-004: a business session lasts 30 days.
pub const BUSINESS_SESSION_LIFE: SignedDuration = SignedDuration::from_hours(30 * 24);
/// At most this many links go to one member in any [`LINK_LIFE`].
pub const LINKS_PER_LIFE: i64 = 5;
/// The cookie that marks a known device: a 256-bit token, stored only as SHA256.
pub const DEVICE_COOKIE: &str = "__Host-laftly-device";
/// How long a device stays known after a correct code.
pub const DEVICE_LIFE: SignedDuration = SignedDuration::from_hours(180 * 24);
/// SEC-025, WORD-001: the site the emailed link points at, `https://` on the brand file's public
/// domain only.
pub(crate) fn site() -> String {
    format!("https://{}", laftly_core::api::brand().domain())
}
/// Code tries one link takes, each reserved in `portals.code_try` before Verify is called; the
/// next check uses the link up.
pub const CODE_TRIES: i64 = 5;
/// A code send left `pending` this long (the adapter's 15-second timeout plus a minute) was cut
/// off by a crash, so a press may retake it.
const SEND_STALE: SignedDuration = SignedDuration::from_secs(75);

// --- Where links and codes go -------------------------------------------------------------------
// This crate may not read an address from the vault. `server` implements
// [`SignInMail`] and [`CodeAddress`] and hands both in. They find the
// address, send to it and drop it, so no address is stored or logged here.
// The link itself is a secret string: it must reach that one address and
// nothing else.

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

/// Where one person's new-device code goes; never another person's phone (SEC-004).
pub enum CodeTo {
    /// That person's own phone that gets texts.
    Phone(SecretString),
    /// That person's own sign-in address, when they have no phone that gets texts.
    Email(SecretString),
}

impl CodeTo {
    /// By text to a phone, by email to an address, never by a call (TXT-038).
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

// --- New-device codes ---------------------------------------------------------------------------
// [`DeviceCodes`] holds the client that sends and checks codes, the person's address and the
// secret that makes each send's key. The private trait hides which client it is, so the handlers
// need no type parameter for it.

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

// --- Who is signed in, and what they may do -----------------------------------------------------
// A [`BusinessPrincipal`] is one person in one business. [`BusinessPrincipal::may`]
// answers for a business and a role together, so another business's page is refused
// the same way as a missing role. [`BusinessPrincipal::session_proof`] is what lets
// a released homeowner's details be read: other crates ask for the proof, not for an
// ID anyone could type.

/// What a business route needs of the signed-in person (BIZ-023).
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

    /// The `portals.session` row ID this person is signed in with (SEC-038): never the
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
    /// business, and only with the role, which the owner always holds (SEC-019, BIZ-023).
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
    /// (BIZ-049).
    #[must_use]
    pub fn is_owner(&self) -> bool {
        self.owner
    }

    /// The `privacy` proof of this verified business session, naming the member and the business
    /// (SEC-046); `picks` still checks the pick's business and the member's role at each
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
/// `businesses.member_removed` handler also rechecks after-hours cover (BIZ-007).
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
    /// [`SignIn::new_link_only_for_tests`].
    #[must_use]
    pub fn with_device_codes(mut self, codes: DeviceCodes) -> Self {
        self.codes = SignInCodes::Set(Arc::new(codes));
        self
    }

    /// Checks the release notice's signed links with `secret`, the `ID_SECRET` the `messaging`
    /// notice sender signs them with (PICK-024); without it every notice link opens plain
    /// sign-in.
    #[must_use]
    pub fn with_notice_links(mut self, secret: IdSecret) -> Self {
        self.notice = Some(Arc::new(secret));
        self
    }

    /// `routes` (the handlers below on [`SIGNIN_ROUTE`] and [`SIGNIN_LINK_ROUTE`]) with this state,
    /// `no-store` (a link page holds its token) and the cross-site refusal (SEC-004, SEC-042). The
    /// two route lines stay in `server`, so that the security tests, which read its route calls, see
    /// them as pages to check.
    pub fn into_router(self, routes: Router<Self>) -> Router {
        let security = self.security.clone();
        routes
            .with_state(self.assert_servable())
            .layer(from_fn(no_store))
            .layer(from_fn_with_state(security, refuse_cross_site))
    }
}

/// `templates/business_signin.html`: one of the six screens. `capability` is the done screen's
/// link to the capability step, for an owner with no saved capability row (BIZ-049).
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

/// The done screen; `unset` adds the line linking to [`CAPABILITY_ROUTE`] (BIZ-049).
fn done_page(jar: CookieJar, unset: bool) -> Response {
    shown(
        jar,
        "done",
        ("", ""),
        (false, unset.then_some(CAPABILITY_ROUTE)),
    )
}

/// The link's page at a code-send limit: `token`'s button under Confirm's "too many codes" line,
/// a 429 (SEC-014).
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

/// A job number from the URL: ASCII digits only, positive, no sign.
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

/// PICK-024, SEC-004: the notice link in `q` when its token is `core`'s Action token over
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

mod signin;
pub(crate) use signin::well_formed;
pub use signin::{
    AddressForm, CodeForm, send_sign_in_link_pooled, signin_open, signin_page, signin_post,
    signin_request,
};
use signin::{LinkTiming, digest, prepare_link, remember_device, send_one};

mod verification;
pub use verification::send_sign_in_link;
use verification::{
    REPLY_WINDOW, TEST_EMAIL_WAIT, admit_staying, code_page, deliver_link, link_candidate, start,
    staying, wait_for_reply,
};

impl BusinessPrincipal {
    /// The signed-in member and business for a domain operation (SEC-019).
    /// The route still checks the role required by that operation.
    #[must_use]
    pub fn acting(&self) -> laftly_businesses::api::Acting {
        laftly_businesses::api::Acting {
            business: self.business,
            member: self.member,
        }
    }
}

#[cfg(test)]
#[path = "tests/signin_reply.rs"]
mod signin_reply;

#[cfg(test)]
mod session_tests {
    //! The principal's session (SEC-038).

    use laftly_businesses::api::{add_owner, create};

    use super::*;

    /// SEC-038: the principal carries the `portals.session` row ID of its cookie.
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

/// How [`SignIn`] checks new devices on sign-in links (SEC-004).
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
    /// tests (SEC-004, SEC-026).
    fn longest_wait(&self) -> std::time::Duration {
        match self {
            Self::LinkOnlyForTests(longest) => *longest,
            Self::Missing | Self::Set(_) => REPLY_WINDOW,
        }
    }
}

impl<M: SignInMail> SignIn<M> {
    /// The link-only sign-in state for the tests (SEC-004): without [`DeviceCodes`] the
    /// link alone signs in on any device. Never use this in production; only this named test
    /// constructor lets [`SignIn::into_router`] accept state without device codes.
    ///
    /// Its reply waits for the email (up to [`TEST_EMAIL_WAIT`]), so a test that reads the link next
    /// finds it on a stalled runner too; [`SignIn::with_reply_window_for_tests`] keeps the served
    /// timing.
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
    /// tests of that timing (SEC-004, SEC-026).
    #[must_use]
    pub fn with_reply_window_for_tests(mut self) -> Self {
        if let SignInCodes::LinkOnlyForTests(longest) = &mut self.codes {
            *longest = REPLY_WINDOW;
        }
        self
    }

    /// Refuses state built without device codes (SEC-004).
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
    //! Sign-in router construction requires device codes (SEC-004).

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
