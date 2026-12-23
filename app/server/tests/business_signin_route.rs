//! TD-SEC-40 (SEC-004, SEC-014, SEC-025, SEC-026, SEC-048; T280, D-1844, D-2206, D-3562): the
//! business sign-in pages served by the assembled router against PostgreSQL. No code
//! configuration refuses to start; a link alone never signs in, a right code does; T272's link
//! and try caps hold; the link email goes once (its stored row: `messaging`'s `signin_mail` tests);
//! T089's limits refuse before any email or Verify call; the code goes to the member's own
//! texting line, else the member's own address, never to another member's line or the main
//! phone, and to no one for a removed member. Fake addresses (`example`) and 555-01xx numbers.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, CodeChannel, Email, EmailAdapter, IdempotencyKey, VerifyAdapter,
};
use laftly_businesses::api::{
    Acting, ConsentChannel, Roles, add_member, add_owner, create, link_phone, record_consent,
    remove_member,
};
use laftly_core::api::{IdSecret, MIGRATOR, ManualClock, Settings};
use laftly_intake::api::Admission;
use laftly_messaging::api::{DailyLimit, MailboxKind, SignInLinkSender};
use laftly_portals::api::{DeviceCodes, admit_code_try, admit_sign_in_link};
use laftly_privacy::api::{Vault, mailbox_for};
use laftly_server::business_contacts::ContactDirectory;
use laftly_server::business_signin::{MemberCodeAddress, ServedSignIn, SignInMailer};
use laftly_server::{RouterParts, build_router};
use secrecy::SecretString;
use sqlx::PgPool;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const RIGHT: &str = "123456";
/// The test project's fake vendor allow list.
const ALLOWED: &str = "twilio:ACtestfake01,stripe:acct_testfake,resend:test.example.com,bucket:b";

fn key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

fn vault() -> Vault {
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let (seal, index) = (key(0x53).into(), key(0x63).into());
    Vault::new(&seal, &index, &url).expect("vault")
}

fn ip(n: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, n))
}

/// Verify: records each send and counts checks; only [`RIGHT`] is right.
#[derive(Clone, Default)]
struct FakeVerify(Arc<Mutex<Seen>>);

/// The codes sent (to, channel) and the number of checks.
type Seen = (Vec<(String, CodeChannel)>, usize);

impl FakeVerify {
    fn sends(&self) -> Vec<(String, CodeChannel)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .clone()
    }
    fn checks(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1
    }
}

impl VerifyAdapter for FakeVerify {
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
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1 += 1;
        Ok(code == RIGHT)
    }
}

/// The email provider: keeps each email's recipient and plain text.
#[derive(Clone, Default)]
struct FakeMail(
    Arc<Mutex<Vec<(String, String)>>>,
    Option<Arc<DeliveryPause>>,
);

#[derive(Default)]
struct DeliveryPause {
    started: tokio::sync::Notify,
    resume: tokio::sync::Notify,
}

impl FakeMail {
    fn sent(&self) -> Vec<(String, String)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl EmailAdapter for FakeMail {
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        if let Some(pause) = &self.1 {
            pause.started.notify_one();
            pause.resume.notified().await;
        }
        let mut sent = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        sent.push((e.to.to_owned(), e.text.to_owned()));
        Ok(format!("re_fake_{}", sent.len()))
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// One business with its owner; the assembled router with the sign-in part over fakes.
struct World {
    app: Router,
    pool: PgPool,
    verify: FakeVerify,
    mail: FakeMail,
    owner: Acting,
    now: Timestamp,
}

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
    let parts = RouterParts::from((None, None, None, None)).with_sign_in(part);
    build_router(pool.clone(), Router::new(), parts)
}

async fn world(pool: &PgPool) -> World {
    world_with_mail(pool, FakeMail::default()).await
}

async fn world_with_mail(pool: &PgPool, mail: FakeMail) -> World {
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), "owner@x.example").await;
    let business = create(&mut db, false, now).await.expect("business");
    let owner = add_owner(&mut db, business, mailbox.expect("mailbox"), now).await;
    let owner = Acting {
        business,
        member: owner.expect("owner"),
    };
    let verify = FakeVerify::default();
    let app = served(pool, &verify, &mail, now);
    World {
        app,
        pool: pool.clone(),
        verify,
        mail,
        owner,
        now,
    }
}

/// A member of the world's business at `address`, with both roles.
async fn member(w: &World, address: &str) -> Acting {
    let mut db = w.pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), address).await.expect("box");
    let added = add_member(&mut db, w.owner, mailbox, Roles::BOTH, w.now).await;
    Acting {
        business: w.owner.business,
        member: added.expect("member"),
    }
}

/// Links `number` as `by`'s phone (`main` for the business's main phone), its text box ticked
/// when `text`.
async fn line(w: &World, by: Acting, (number, main, text): (&str, bool, bool)) {
    let mut db = w.pool.acquire().await.expect("db");
    let dir = ContactDirectory::new(vault());
    let n = SecretString::from(number.to_owned());
    let line = link_phone(&mut db, &dir, (by, main), &n, w.now).await;
    let line = Some(line.expect("linked"));
    if text {
        let at = (by.business, by.member, line);
        let ticked = record_consent(&mut db, at, &[ConsentChannel::Text], true, w.now).await;
        ticked.expect("consent");
    }
}

/// One browser: its cookies, kept from each `Set-Cookie`, and its client address.
struct Browser(BTreeMap<String, String>, IpAddr);

impl Browser {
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

    fn signed_in(&self) -> bool {
        self.0.contains_key("__Host-laftly-session")
    }
}

/// Asks for a link for `address` from client `n`; returns the link path emailed, if one was.
async fn ask(w: &World, address: &str, n: u8) -> Option<String> {
    let before = w.mail.sent().len();
    let form = format!("&email={address}");
    let (_, page) = Browser::at(n).press(&w.app, "/b/sign-in", &form).await;
    assert!(page.contains("Check your email"), "the same reply always");
    let sent = settled(|| w.mail.sent(), |s| s.len() > before).await;
    let (to, text) = sent.get(before)?;
    assert_eq!(to, address, "the link goes to the address asked for");
    let token = text.split("/b/sign-in/").nth(1).expect("a link");
    Some(format!("/b/sign-in/{}", &token[..64]))
}

/// Presses the link's button from a new browser at client `n`: the code is sent; returns it.
async fn code_step(w: &World, link: &str, n: u8) -> Browser {
    let mut browser = Browser::at(n);
    let (_, page) = browser.press(&w.app, link, "").await;
    assert!(page.contains("If the code doesn't come"), "the code step");
    assert!(
        !browser.signed_in(),
        "a valid link without the code never signs in"
    );
    browser
}

#[tokio::test]
async fn td_sec_40_no_code_configuration_refuses_to_start() {
    let base = [
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@127.0.0.1:1/none".to_owned(),
        ),
        ("VAULT_KEY", key(1)),
        ("VAULT_INDEX_KEY", key(2)),
    ];
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://fake@127.0.0.1:1/none")
        .expect("lazy pool");
    let cases = [
        vec![
            ("LAFTLY_APP_ENV", "test".to_owned()),
            ("LAFTLY_ID_SECRET", SECRET.to_owned()),
            ("LAFTLY_ALLOW_LIST_TEST", ALLOWED.to_owned()),
        ],
        vec![("LAFTLY_APP_ENV", "dev".to_owned())],
    ];
    for extra in cases {
        let pairs: Vec<(String, String)> = base
            .iter()
            .cloned()
            .chain(extra)
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
        let built = ServedSignIn::from_settings(&settings, pool.clone(), pairs);
        assert!(
            built.is_err(),
            "no Verify settings or no ID secret: no start"
        );
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_40_a_link_signs_in_only_with_the_right_code(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, "owner@x.example", 1).await.expect("emailed");
    let mut opened = Browser::at(2);
    let (_, page) = opened.send(&w.app, "GET", &link, "").await;
    assert!(
        page.contains("Press the button"),
        "a GET only shows the button"
    );
    assert!(!opened.signed_in(), "opening the link signs no one in");
    assert_eq!(w.mail.sent().len(), 1, "the sign-in email goes once");
    let mut browser = code_step(&w, &link, 3).await;
    let (_, page) = browser.press(&w.app, &link, "&code=000000").await;
    assert!(page.contains("If the code doesn't come") && !browser.signed_in());
    let (_, page) = browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert!(
        page.contains("You're signed in") && browser.signed_in(),
        "a right code does"
    );
    let to = ("owner@x.example".to_owned(), CodeChannel::Email);
    assert_eq!(
        w.verify.sends(),
        vec![to],
        "one code, to the member's own address"
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_40_the_link_and_try_caps_hold_through_the_route(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, "owner@x.example", 1).await.expect("emailed");
    let mut browser = code_step(&w, &link, 2).await;
    for _ in 0..5 {
        browser.press(&w.app, &link, "&code=000000").await;
    }
    let (_, page) = browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert!(
        page.contains("stopped working") && !browser.signed_in(),
        "five tries a link"
    );
    assert_eq!(w.verify.checks(), 5, "the sixth try reaches no Verify");
    for n in 0..5 {
        ask_now(&w, "owner@x.example", 10 + n).await;
    }
    assert_eq!(
        owner_emails(&w, 5).await,
        5,
        "five links a member in 15 minutes"
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn d_3220_an_encoded_code_field_name_still_counts_as_a_try(pool: PgPool) {
    let w = world(&pool).await;
    let link = ask(&w, "owner@x.example", 1).await.expect("emailed");
    let mut browser = code_step(&w, &link, 2).await;
    let now = w.now;
    exhaust(|_| admit_code_try(&pool, (ip(2), None), now)).await;
    let (status, _) = browser
        .press(&w.app, &link, &format!("&cod%65={RIGHT}"))
        .await;
    assert_eq!(status, 500, "an encoded name is a code try too");
    assert!(!browser.signed_in());
    assert_eq!(w.verify.checks(), 0, "past the per-IP limit no Verify call");
}

/// Spends `admit` from new clients until it refuses.
async fn exhaust<F, Fut>(admit: F)
where
    F: Fn(u8) -> Fut,
    Fut: Future<Output = Result<Admission, laftly_intake::api::LimitError>>,
{
    for n in 100..=250 {
        if matches!(admit(n).await, Ok(Admission::Refused(_))) {
            return;
        }
    }
    panic!("the limit never refused");
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_40_the_limits_refuse_before_any_email_or_verify(pool: PgPool) {
    let w = world(&pool).await;
    let (business, now) = (w.owner.business, w.now);
    let link = ask(&w, "owner@x.example", 1).await.expect("emailed");
    let mut browser = code_step(&w, &link, 2).await;
    exhaust(|_| admit_sign_in_link(&pool, (ip(3), None), now)).await;
    assert_eq!(
        ask_now(&w, "owner@x.example", 3).await,
        0,
        "past the per-IP limit"
    );
    exhaust(|n| admit_sign_in_link(&pool, (ip(n), Some(business)), now)).await;
    assert_eq!(
        ask_now(&w, "owner@x.example", 4).await,
        0,
        "past the per-business limit"
    );
    assert_eq!(w.mail.sent().len(), 1, "no email past a limit");
    exhaust(|n| admit_code_try(&pool, (ip(n), Some(business)), now)).await;
    let (status, _) = browser
        .press(&w.app, &link, &format!("&code={RIGHT}"))
        .await;
    assert_eq!(status, 500, "a refused try answers as any failure");
    assert!(!browser.signed_in());
    assert_eq!(w.verify.checks(), 0, "a refused try calls no Verify");
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn d_3562_the_code_goes_to_the_members_own_line_else_own_address(pool: PgPool) {
    let w = world(&pool).await;
    let (texts, untexted) = (
        member(&w, "a@x.example").await,
        member(&w, "b@x.example").await,
    );
    line(&w, w.owner, ("928-555-0100", true, true)).await;
    line(&w, texts, ("928-555-0101", false, true)).await;
    line(&w, untexted, ("928-555-0102", false, false)).await;
    let bare = member(&w, "c@x.example").await;
    let mut db = pool.acquire().await.expect("db");
    remove_member(&mut db, w.owner, bare.member, w.now)
        .await
        .expect("removed");
    for (n, address) in ["a@x.example", "b@x.example", "owner@x.example"]
        .into_iter()
        .enumerate()
    {
        let link = ask(&w, address, 1).await.expect("emailed");
        code_step(&w, &link, 10 + u8::try_from(n).expect("small")).await;
    }
    let want = vec![
        ("+19285550101".to_owned(), CodeChannel::Sms),
        ("b@x.example".to_owned(), CodeChannel::Email),
        ("owner@x.example".to_owned(), CodeChannel::Email),
    ];
    assert_eq!(
        w.verify.sends(),
        want,
        "own texting line, else own address; never main"
    );
    assert_eq!(
        ask_now(&w, "c@x.example", 1).await,
        0,
        "a removed member gets no link"
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn d_3562_no_code_for_a_member_removed_after_the_link(pool: PgPool) {
    let w = world(&pool).await;
    let gone = member(&w, "d@x.example").await;
    let link = ask(&w, "d@x.example", 1).await.expect("emailed");
    let mut db = pool.acquire().await.expect("db");
    remove_member(&mut db, w.owner, gone.member, w.now)
        .await
        .expect("removed");
    let mut browser = Browser::at(2);
    browser.press(&w.app, &link, "").await;
    assert!(!browser.signed_in(), "a removed member is never signed in");
    assert!(w.verify.sends().is_empty(), "and gets no code");
}

/// A pool of `pool`'s database that holds one connection and waits 1 s for it, so a request that
/// holds one connection while it takes another fails instead of passing (L-0049).
async fn pool_of_one(pool: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("pool of one")
}

/// TD-SEC-40 (SEC-014, SEC-020, D-2206, D-3041; L-0049): the link request and a code try count
/// their limits on the request's own connection, so both work on a pool of one: the link is
/// emailed and the right code signs in.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_40_sign_in_works_on_a_pool_of_one(pool: PgPool) {
    let w = world(&pool_of_one(&pool).await).await;
    let link = ask(&w, "owner@x.example", 1).await;
    let link = link.expect("the link is emailed on a pool of one");
    let mut browser = code_step(&w, &link, 2).await;
    let right = format!("&code={RIGHT}");
    let (_, page) = browser.press(&w.app, &link, &right).await;
    assert!(
        page.contains("You're signed in") && browser.signed_in(),
        "a code try is admitted on a pool of one"
    );
    assert_eq!(w.verify.checks(), 1, "the try reached Verify");
}

/// L-0200: the only connection can serve another query while the provider waits.
/// Messaging's pooled sender test checks the in-flight placeholder and final outbox row.
#[sqlx::test(migrator = "MIGRATOR")]
async fn sign_in_releases_the_connection_during_delivery(pool: PgPool) {
    let pool = pool_of_one(&pool).await;
    let pause = Arc::new(DeliveryPause::default());
    let mail = FakeMail(Default::default(), Some(pause.clone()));
    let w = world_with_mail(&pool, mail).await;
    let observe = async {
        pause.started.notified().await;
        let mut db = pool
            .acquire()
            .await
            .expect("provider released the checkout");
        sqlx::Connection::ping(&mut *db)
            .await
            .expect("connection usable");
        drop(db);
        pause.resume.notify_one();
    };
    let (link, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(ask(&w, "owner@x.example", 1), observe)
    })
    .await
    .expect("the link request completed");
    assert!(link.is_some());
    assert_eq!(w.mail.sent().len(), 1);
}

/// Asks as [`ask`] does where no email is due, without waiting for one; how many had gone to anyone
/// by the reply.
async fn ask_now(w: &World, address: &str, n: u8) -> usize {
    let before = w.mail.sent().len();
    let form = format!("&email={address}");
    let (_, page) = Browser::at(n).press(&w.app, "/b/sign-in", &form).await;
    assert!(page.contains("Check your email"), "the same reply always");
    w.mail.sent().len() - before
}

/// How many emails have gone, once at least `due` have (D-7608): each to the owner, with a link.
async fn owner_emails(w: &World, due: usize) -> usize {
    let sent = settled(|| w.mail.sent(), |s| s.len() >= due).await;
    for (to, text) in &sent {
        assert_eq!(to, "owner@x.example", "to the address asked for");
        assert!(text.contains("/b/sign-in/"), "it carries the link");
    }
    sent.len()
}

#[path = "support/settled.rs"]
mod settled;
use settled::settled;
