//! T931 — TD-BIZ-32; C06, BIZ-051, SEC-004; D-6225, D-6104, D-3045. Fake data only.
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use laftly_adapters::api::{
    AdapterError, CodeChannel, Email, EmailAdapter, IdempotencyKey, VerifyAdapter,
};
use laftly_businesses::api::{
    Acting, add_owner, businesses_of_mailbox, create, record_session_step_up,
};
use laftly_core::api::{IdSecret, MIGRATOR, ManualClock, Settings};
use laftly_messaging::api::{DailyLimit, MailboxKind, SignInLinkSender, sign_in_link};
use laftly_portals::api::{
    BUSINESS_SESSION_LIFE, CardDetach, CookieJar, DeviceCodes, Realm, business_principal, leave,
    start_session,
};
use laftly_privacy::api::{Vault, mailbox_for};
/// Real sign-in route, including mailbox discovery and production rate-limit layer.
#[path = r"../../../app/server/src/business_signin.rs"]
#[allow(dead_code, reason = "only the fake-adapter constructor is driven")]
mod business_signin;
/// Actual composition mail provider (only needed to compile the unused settings constructor).
#[path = r"../../../app/server/src/email_provider.rs"]
#[allow(
    dead_code,
    reason = "the test constructs the provider with a fake adapter"
)]
mod email_provider;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderValue, Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use business_signin::{MemberCodeAddress, ServedSignIn, SignInMailer};
use jiff::SignedDuration;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::Environment;
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use sqlx::{PgConnection, types::Uuid};
use tokio::sync::Barrier;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const RIGHT: &str = "123456";
const ADDRESS: &str = "zelda.owner@example.invalid";

/// Fake vault key.
fn key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

/// Test vault.
fn vault() -> Vault {
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let (seal, index) = (key(0x53).into(), key(0x63).into());
    Vault::new(&seal, &index, &url).expect("vault")
}

/// Documentation-range client address.
fn ip(n: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, n))
}

/// Verify: records each send and counts checks; only [`RIGHT`] is right.
#[derive(Clone, Default)]
struct FakeVerify(Arc<Mutex<Seen>>, Option<Arc<(Barrier, Barrier)>>);

/// The codes sent (to, channel) and the number of checks.
type Seen = (Vec<(String, CodeChannel)>, usize);

impl VerifyAdapter for FakeVerify {
    /// Records a fake Verify send.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.0.push((to.to_owned(), channel));
        Ok("VE_fake".to_owned())
    }
    /// Optionally pauses at a barrier before returning a verified code.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1 += 1;
        if let Some(gate) = &self.1 {
            gate.0.wait().await;
            gate.1.wait().await;
        }
        Ok(code == RIGHT)
    }
}

/// The email provider: keeps each email's recipient and plain text.
#[derive(Clone, Default)]
struct FakeMail(Arc<Mutex<Vec<(String, String)>>>);

impl FakeMail {
    /// Recorded email calls.
    fn sent(&self) -> Vec<(String, String)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl EmailAdapter for FakeMail {
    /// Records the fake email.
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        let mut sent = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        sent.push((e.to.to_owned(), e.text.to_owned()));
        Ok(format!("re_fake_{}", sent.len()))
    }
    /// No external suppression service.
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// One business with its owner; the assembled router with the sign-in part over fakes.
struct World {
    app: Router,
    pool: PgPool,
    mail: FakeMail,
    owner: Acting,
    now: Timestamp,
}

/// Production sign-in router over recording adapters.
fn served(pool: &PgPool, verify: &FakeVerify, mail: &FakeMail, now: Timestamp) -> Router {
    let secret = || SecretString::from(SECRET.to_owned());
    let clock: Arc<dyn laftly_core::api::Clock> = Arc::new(ManualClock::new(now));
    let vault = Some(Arc::new(vault()));
    let postal = ("PO Box 1234, Faketown, AZ 00000", MailboxKind::PoBox);
    let limit = DailyLimit::new(100, 90).expect("limit");
    let sender = SignInLinkSender::new(secret(), mail.clone(), postal, limit).expect("sender");
    let mailer = SignInMailer::new(clock.clone(), vault.clone(), Some(sender));
    let to = MemberCodeAddress::new(clock, vault);
    let codes = DeviceCodes::new(verify.clone(), to, secret());
    let notice = IdSecret::new(1, secret()).expect("id secret");
    let part = ServedSignIn::new(pool.clone(), mailer, codes, notice);
    part.into_router()
}

/// Default sign-in fixture.
async fn world(pool: &PgPool) -> World {
    world_with(pool, FakeVerify::default()).await
}

/// Builds the route with an optionally gated verification adapter.
async fn world_with(pool: &PgPool, verify: FakeVerify) -> World {
    let now = "2026-11-10T19:00:00Z".parse().expect("clock");
    let mut db = pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), ADDRESS).await;
    let business = create(&mut db, false, now).await.expect("business");
    sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
        .bind(business)
        .execute(&mut *db)
        .await
        .expect("active fixture");
    let owner = add_owner(&mut db, business, mailbox.expect("mailbox"), now).await;
    let owner = Acting {
        business,
        member: owner.expect("owner"),
    };
    let mail = FakeMail::default();
    let app = served(pool, &verify, &mail, now);
    World {
        app,
        pool: pool.clone(),
        mail,
        owner,
        now,
    }
}

/// One browser: its cookies, kept from each `Set-Cookie`, and its client address.
struct Browser(BTreeMap<String, String>, IpAddr);

impl Browser {
    /// New browser with its own client address.
    fn at(n: u8) -> Self {
        Self(BTreeMap::new(), ip(n))
    }

    /// Sends one request; returns the status, the body and whether a session cookie was set.
    async fn send(&mut self, app: &Router, method: &str, uri: &str, form: &str) -> (u16, String) {
        let line: Vec<String> = self.0.iter().map(|(n, v)| format!("{n}={v}")).collect();
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, HOST)
            .header(header::ORIGIN, format!("https://{HOST}"))
            .header("sec-fetch-site", "same-origin")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::COOKIE, line.join("; "))
            .body(Body::from(form.to_owned()))
            .expect("request");
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(self.1, 40_000)));
        let response = app.clone().oneshot(request).await.expect("response");
        let status = response.status().as_u16();
        for cookie in response.headers().get_all(header::SET_COOKIE) {
            let pair = cookie.to_str().expect("ascii").split(';').next();
            let (name, value) = pair.and_then(|p| p.split_once('=')).expect("pair");
            if value.is_empty() {
                self.0.remove(name);
            } else {
                self.0.insert(name.to_owned(), value.to_owned());
            }
        }
        let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    /// Opens `uri` and posts its form to the same path with the page's CSRF token and `fields`.
    async fn press(&mut self, app: &Router, uri: &str, fields: &str) -> (u16, String) {
        let (_, page) = self.send(app, "GET", uri, "").await;
        let csrf = page.split("name=\"csrf\" value=\"").nth(1);
        let csrf = csrf
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_default();
        let form = format!("csrf={csrf}{fields}");
        self.send(app, "POST", uri, &form).await
    }

    /// Whether a session cookie was issued.
    fn signed_in(&self) -> bool {
        self.0.contains_key("__Host-laftly-session")
    }
}

/// Asks for a link for `address` from client `n`; returns the link path emailed, if one was.
async fn ask(w: &World, address: &str, n: u8) -> Option<String> {
    let before = w.mail.sent().len();
    let form = format!("&email={address}");
    let (status, page) = Browser::at(n).press(&w.app, "/b/sign-in", &form).await;
    assert_eq!(status, 200);
    assert!(page.contains("Check your email"), "the same reply always");
    let sent = settled(|| w.mail.sent(), |s| s.len() > before).await;
    let (to, text) = sent.get(before)?;
    assert!(to == address, "the link goes to the address asked for");
    let token = text.split("/b/sign-in/").nth(1).expect("a link");
    Some(format!("/b/sign-in/{}", &token[..64]))
}

/// Presses the link's button from a new browser at client `n`: the code is sent; returns it.
async fn code_step(w: &World, link: &str, n: u8) -> Browser {
    let mut browser = Browser::at(n);
    let (status, page) = browser.press(&w.app, link, "").await;
    assert_eq!(status, 200);
    assert!(page.contains("If the code doesn't come"), "the code step");
    assert!(
        !browser.signed_in(),
        "a valid link without the code never signs in"
    );
    browser
}

const VAULT_KEY: &str = "VAULT_KEY";
const VAULT_INDEX_KEY: &str = "VAULT_INDEX_KEY";
/// Unused settings-constructor dependency copied from server/lib.rs.
#[allow(
    dead_code,
    reason = "only the settings constructor of the copied route needs it"
)]
pub(crate) fn vault_from<I>(settings: &Settings, pairs: I) -> std::io::Result<Option<Vault>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (seal, index) = match vault_keys(pairs) {
        (Some(seal), Some(index)) => (seal, index),
        (None, None) => {
            return match settings.environment() {
                Environment::Dev | Environment::Ci => Ok(None),
                Environment::Test | Environment::Live => Err(std::io::Error::other(
                    "missing VAULT_KEY and VAULT_INDEX_KEY",
                )),
            };
        }
        (Some(_), None) => {
            return Err(std::io::Error::other(
                "VAULT_KEY set without VAULT_INDEX_KEY",
            ));
        }
        (None, Some(_)) => {
            return Err(std::io::Error::other(
                "VAULT_INDEX_KEY set without VAULT_KEY",
            ));
        }
    };
    Vault::new(&seal, &index, settings.database_url())
        .map(Some)
        .map_err(std::io::Error::other)
}

/// Parses settings keys for the unused constructor.
fn vault_keys<I>(pairs: I) -> (Option<SecretString>, Option<SecretString>)
where
    I: IntoIterator<Item = (String, String)>,
{
    let (mut seal, mut index) = (None, None);
    for (key, value) in pairs.into_iter().filter(|(_, v)| !v.trim().is_empty()) {
        match key.as_str() {
            VAULT_KEY => seal = Some(SecretString::from(value)),
            VAULT_INDEX_KEY => index = Some(SecretString::from(value)),
            _ => {}
        }
    }
    (seal, index)
}

/// Fake Stripe detach: no network and no real cards.
struct FakeDetach;
impl CardDetach for FakeDetach {
    /// Accepts the fake detach request.
    fn detach(&self, _: &str) -> impl Future<Output = Result<(), AdapterError>> + Send {
        std::future::ready(Ok(()))
    }
}

/// Constructs a session row exactly as business_leaving.rs; does not assert principal validity.
async fn session(db: &mut PgConnection, who: Acting, now: Timestamp) -> CookieJar {
    let jar = start_session(
        db,
        CookieJar::new(),
        (Realm::Business, who.member),
        BUSINESS_SESSION_LIFE,
        now,
    )
    .await
    .expect("session");
    sqlx::query("INSERT INTO portals.business_session (session_id, business_id) SELECT id, $2 FROM portals.session WHERE actor_id = $1 AND id NOT IN (SELECT session_id FROM portals.business_session)")
        .bind(who.member).bind(who.business).execute(&mut *db).await.expect("business session");
    jar
}

/// Calls the real leave helper, including step-up and session/link cleanup.
async fn depart(w: &World) -> CookieJar {
    let mut db = w.pool.acquire().await.expect("db");
    depart_on(&mut db, w).await
}

/// The real leave helper on `db`, which may be an open transaction the test commits later.
async fn depart_on(db: &mut PgConnection, w: &World) -> CookieJar {
    let jar = session(&mut *db, w.owner, w.now).await;
    let principal = business_principal(&mut *db, &jar, w.now)
        .await
        .expect("read")
        .expect("owner principal");
    record_session_step_up(&mut *db, w.owner, principal.session(), w.now)
        .await
        .expect("step up");
    leave(&mut *db, &principal, (None, &FakeDetach), w.now)
        .await
        .expect("leave");
    jar
}

/// Counts live sessions for a business, independent of browser cookie issuance.
async fn sessions(pool: &PgPool, business: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM portals.business_session WHERE business_id = $1")
        .bind(business)
        .fetch_one(pool)
        .await
        .expect("sessions")
}

/// A second business with exactly the same real mailbox, but which does not leave.
async fn stays(w: &World) -> Uuid {
    let mut db = w.pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), ADDRESS)
        .await
        .expect("mailbox");
    let business = create(&mut db, false, w.now).await.expect("business");
    sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
        .bind(business)
        .execute(&mut *db)
        .await
        .expect("active fixture");
    add_owner(&mut db, business, mailbox, w.now)
        .await
        .expect("owner");
    business
}

/// C06: independent mailbox discovery must exclude the removed business before any purge.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_mailbox_discovery_excludes_left_business(pool: PgPool) {
    let w = world(&pool).await;
    let stay = stays(&w).await;
    let _ended = depart(&w).await;
    let mut db = pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), ADDRESS)
        .await
        .expect("mailbox");
    let found = businesses_of_mailbox(&mut db, mailbox)
        .await
        .expect("discover");
    assert_eq!(found, vec![stay]);
}

/// C06: real sign-in request must not email or create a new link after leave.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_left_only_mailbox_gets_no_link(pool: PgPool) {
    let w = world(&pool).await;
    let _ended = depart(&w).await;
    assert_eq!(ask_now(&w, ADDRESS, 1).await, 0);
    assert_eq!(w.mail.sent().len(), 0);
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM portals.login_link WHERE business_id = $1")
            .bind(w.owner.business)
            .fetch_one(&pool)
            .await
            .expect("links");
    assert_eq!(n, 0);
}

/// C06: the shared mailbox still receives exactly one link and signs in to its staying business.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_shared_mailbox_signs_into_staying_business_only(pool: PgPool) {
    let w = world(&pool).await;
    let stay = stays(&w).await;
    let _ended = depart(&w).await;
    let link = ask(&w, ADDRESS, 1).await.expect("staying link");
    assert_eq!(w.mail.sent().len(), 1);
    let mut browser = code_step(&w, &link, 2).await;
    browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert!(browser.signed_in());
    assert_eq!(sessions(&pool, stay).await, 1);
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// C06 cleanup pin: a real pre-leave link is unusable after leave.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_link_issued_before_leave_cannot_exchange(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    let _ended = depart(&w).await;
    browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert!(!browser.signed_in());
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// Plants a valid unused link row after cleanup, modelling a stale discovery/insertion race.
async fn stale_link(w: &World) -> String {
    let token = "ab".repeat(32);
    sqlx::query("INSERT INTO portals.login_link (token_sha256, member_id, business_id, created_at, expires_at) VALUES ($1, $2, $3, $4, $5)")
        .bind(Sha256::digest(token.as_bytes()).to_vec()).bind(w.owner.member).bind(w.owner.business)
        .bind(w.now.to_sqlx()).bind((w.now + SignedDuration::from_mins(15)).to_sqlx())
        .execute(&w.pool).await.expect("stale link fixture");
    format!("/b/sign-in/{token}")
}

/// C06 independent exchange gate: a valid leftover row must not start a session for a left business.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_stale_unused_link_after_cleanup_cannot_exchange(pool: PgPool) {
    let w = world(&pool).await;
    let _ended = depart(&w).await;
    let link = stale_link(&w).await;
    let mut browser = Browser::at(1);
    let (status, _) = browser.press(&w.app, &link, "").await;
    assert_eq!(status, 200, "valid request or normal refusal");
    let (status, _) = browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert_eq!(status, 200, "normal refusal, not a route error");
    assert!(!browser.signed_in());
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// C06 cleanup pin: a real old session cookie loses its principal on leave.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_old_session_after_real_leave_has_no_principal(pool: PgPool) {
    let w = world(&pool).await;
    let old = depart(&w).await;
    let mut db = pool.acquire().await.expect("db");
    assert!(
        business_principal(&mut db, &old, w.now)
            .await
            .expect("read")
            .is_none()
    );
}

/// C06 independent principal gate: a surviving/newly inserted session must not grant access.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_stale_session_has_no_principal_even_if_row_exists(pool: PgPool) {
    let w = world(&pool).await;
    let _ended = depart(&w).await;
    let mut db = pool.acquire().await.expect("db");
    let stale = session(&mut db, w.owner, w.now).await;
    assert_eq!(sessions(&pool, w.owner.business).await, 1);
    assert!(
        business_principal(&mut db, &stale, w.now)
            .await
            .expect("read")
            .is_none()
    );
}

/// C06 leave-first race: Verify has reserved its try; leave commits before exchange resumes.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_leave_wins_while_verification_in_flight(pool: PgPool) {
    let gate = Arc::new((Barrier::new(2), Barrier::new(2)));
    let verify = FakeVerify(Arc::default(), Some(gate.clone()));
    let w = world_with(&pool, verify).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    let app = w.app.clone();
    let task = tokio::spawn(async move {
        browser.press(&app, &link, &format!("&code={RIGHT}")).await;
        browser.signed_in()
    });
    tokio::time::timeout(std::time::Duration::from_secs(15), gate.0.wait())
        .await
        .expect("Verify barrier");
    let _ended = depart(&w).await;
    gate.1.wait().await;
    assert!(!task.await.expect("exchange"));
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// C06 exchange-first order: a successful exchange commits, then leave removes its session.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_exchange_wins_then_leave_ends_session(pool: PgPool) {
    let gate = Arc::new((Barrier::new(2), Barrier::new(2)));
    let verify = FakeVerify(Arc::default(), Some(gate.clone()));
    let w = world_with(&pool, verify).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    let app = w.app.clone();
    let task = tokio::spawn(async move {
        browser.press(&app, &link, &format!("&code={RIGHT}")).await;
        browser.signed_in()
    });
    tokio::time::timeout(std::time::Duration::from_secs(15), gate.0.wait())
        .await
        .expect("Verify barrier");
    gate.1.wait().await;
    assert!(task.await.expect("exchange"));
    assert_eq!(sessions(&pool, w.owner.business).await, 1);
    let _ended = depart(&w).await;
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// Waits, bounded and without sleeping, until another connection of this test's database is
/// observed waiting on a lock (`pg_stat_activity`), so the order of the race is real.
async fn lock_waited(pool: &PgPool) {
    let seen = async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(pool)
            .await
            .expect("lock read");
            if waiting > 0 {
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(15), seen)
        .await
        .expect("the exchange waits on the leave's row lock");
}

/// The session rows of `member`, whatever business they name.
async fn member_sessions(pool: &PgPool, member: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM portals.session WHERE actor_id = $1")
        .bind(member)
        .fetch_one(pool)
        .await
        .expect("member sessions")
}

/// The browser's cookies as the request jar a later request would carry.
fn jar_of(browser: &Browser) -> CookieJar {
    let line: Vec<String> = browser.0.iter().map(|(n, v)| format!("{n}={v}")).collect();
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(&line.join("; ")).expect("cookie header");
    headers.insert(header::COOKIE, value);
    CookieJar::from_headers(&headers)
}

/// C06, N06 (D-6343): leave holds the business row in its open transaction; the exchange (code
/// right) reaches final admission and is seen waiting; leave commits; the exchange resumes and
/// issues no cookie, no session row and no business session.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_exchange_at_final_admission_waits_for_leave_and_gets_no_session(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    let mut leaving = pool.begin().await.expect("leave transaction");
    let _ended = depart_on(&mut leaving, &w).await;
    let app = w.app.clone();
    let task = tokio::spawn(async move {
        browser.press(&app, &link, &format!("&code={RIGHT}")).await;
        browser.signed_in()
    });
    lock_waited(&pool).await;
    assert!(!task.is_finished(), "the exchange is held by the leave");
    leaving.commit().await.expect("leave commits");
    assert!(!task.await.expect("exchange"), "no session cookie");
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
    assert_eq!(member_sessions(&pool, w.owner.member).await, 0);
}

/// C06, N06 (D-6343): the exchange commits first; while leave is open the session still builds a
/// principal on another connection; once leave commits the same cookie builds none.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_admitted_session_builds_no_principal_after_leave_commits(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert!(browser.signed_in());
    let jar = jar_of(&browser);
    let mut leaving = pool.begin().await.expect("leave transaction");
    let _ended = depart_on(&mut leaving, &w).await;
    let mut other = pool.acquire().await.expect("db");
    let before = business_principal(&mut other, &jar, w.now).await;
    assert!(before.expect("read").is_some(), "leave not yet committed");
    leaving.commit().await.expect("leave commits");
    let after = business_principal(&mut other, &jar, w.now).await;
    assert!(after.expect("read").is_none());
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// Opens the signed notice link of [`ADDRESS`]'s mailbox and presses its button (the POST to
/// `/b/sign-in/notice`); returns the reply page.
async fn notice_press(w: &World) -> String {
    let mut db = w.pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), ADDRESS)
        .await
        .expect("mailbox");
    let secret = IdSecret::new(1, SecretString::from(SECRET.to_owned())).expect("id secret");
    let expires = w.now + SignedDuration::from_hours(24);
    let url = sign_in_link(&secret, mailbox, 7, expires).expect("notice link");
    let path = format!("/b/{}", url.split_once("/b/").expect("path").1);
    let mut browser = Browser::at(3);
    let (_, page) = browser.send(&w.app, "GET", &path, "").await;
    assert!(page.contains("/b/sign-in/notice?p="), "the notice button");
    let csrf = page.split("name=\"csrf\" value=\"").nth(1);
    let csrf = csrf.and_then(|r| r.split('"').next()).unwrap_or_default();
    let action = path.replace("/b/sign-in?", "/b/sign-in/notice?");
    let (status, page) = browser
        .send(&w.app, "POST", &action, &format!("csrf={csrf}"))
        .await;
    assert_eq!(status, 200);
    assert!(page.contains("Check your email"), "the same reply always");
    page
}

/// The sign-in links stored for `business`.
async fn links(pool: &PgPool, business: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM portals.login_link WHERE business_id = $1")
        .bind(business)
        .fetch_one(pool)
        .await
        .expect("links")
}

/// C06, N06: a signed notice link's button after leave emails nothing and stores no link.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_notice_post_after_leave_sends_no_link(pool: PgPool) {
    let w = world(&pool).await;
    let _ended = depart(&w).await;
    let before = links(&pool, w.owner.business).await;
    notice_press(&w).await;
    assert_eq!(w.mail.sent().len(), 0);
    assert_eq!(links(&pool, w.owner.business).await, before);
}

/// C06, N06: the notice button of a mailbox shared with a staying business emails one link, for
/// the staying business only.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_notice_post_shared_mailbox_links_staying_business_only(pool: PgPool) {
    let w = world(&pool).await;
    let stay = stays(&w).await;
    let _ended = depart(&w).await;
    let before = links(&pool, w.owner.business).await;
    notice_press(&w).await;
    assert_eq!(emails(&w, 1).await, 1);
    assert_eq!(links(&pool, stay).await, 1);
    assert_eq!(links(&pool, w.owner.business).await, before);
}

/// C06 nearest wrong input: the status change alone (no link used up, as a stale link after
/// cleanup) held open on another connection still holds the exchange at final admission, which
/// then refuses once it commits; a lock that does not conflict with the status change (`KEY
/// SHARE`, or none) would read the old status and sign in.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c06_final_admission_waits_on_the_status_change_alone(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, ADDRESS, 1).await.expect("link");
    let mut browser = code_step(&w, &link, 2).await;
    let mut leaving = pool.begin().await.expect("status transaction");
    sqlx::query("UPDATE businesses.business SET status = 'removed' WHERE id = $1")
        .bind(w.owner.business)
        .execute(&mut *leaving)
        .await
        .expect("removed");
    let app = w.app.clone();
    let task = tokio::spawn(async move {
        browser.press(&app, &link, &format!("&code={RIGHT}")).await;
        browser.signed_in()
    });
    lock_waited(&pool).await;
    assert!(
        !task.is_finished(),
        "the exchange is held by the status change"
    );
    leaving.commit().await.expect("status commits");
    assert!(!task.await.expect("exchange"), "no session cookie");
    assert_eq!(member_sessions(&pool, w.owner.member).await, 0);
    assert_eq!(sessions(&pool, w.owner.business).await, 0);
}

/// Asks as [`ask`] does where no email is due, without waiting for one; how many had gone to anyone
/// by the reply.
async fn ask_now(w: &World, address: &str, n: u8) -> usize {
    let before = w.mail.sent().len();
    let form = format!("&email={address}");
    let (status, page) = Browser::at(n).press(&w.app, "/b/sign-in", &form).await;
    assert_eq!(status, 200);
    assert!(page.contains("Check your email"), "the same reply always");
    w.mail.sent().len() - before
}

/// How many emails have gone, once at least `due` have (D-7608).
async fn emails(w: &World, due: usize) -> usize {
    settled(|| w.mail.sent().len(), |n| *n >= due).await
}

#[path = "../../../app/server/tests/support/settled.rs"]
mod settled;
use settled::settled;
