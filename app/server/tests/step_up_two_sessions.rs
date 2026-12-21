//! CR-PORTALS P05 — SEC-038, D-5314, D-5665, D-5699, D-6246; fake data only.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_businesses::api::{add_owner, create};
use askhava_core::api::{MIGRATOR, SystemClock};
use askhava_portals::api::{
    BusinessPrincipal, BusinessStepUpScreen, CodeAddress, CodeFuture, CodeTo, CookieJar,
    PortalsError, SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SensitiveChange, SignIn, SignInAddress,
    SignInMail, StepUpCodes, business_principal, check_step_up_code, csrf_token,
    ensure_pre_session, require_step_up, send_step_up_code, signin_post, signin_request,
};
use askhava_privacy::api::{Vault, mailbox_for};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "askhava.test";
const RIGHT: &str = "246810";

/// Test harness helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x51), &key(0x61), &url).expect("vault")
}

/// A fake Verify counting its sends and checks; only [`RIGHT`] is right.
#[derive(Clone, Default)]
struct FakeVerify {
    sends: Arc<AtomicUsize>,
    checks: Arc<AtomicUsize>,
}

impl VerifyAdapter for FakeVerify {
    /// Test stand-in implementation.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok("VE0000".to_owned())
    }

    /// Test stand-in implementation.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Ok(code == RIGHT)
    }
}

/// Every member's code goes to one fake phone.
struct FakeAddress;

impl CodeAddress for FakeAddress {
    /// Test stand-in implementation.
    fn code_to<'a>(
        &'a self,
        _: &'a mut PgConnection,
        _: sqlx::types::Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>> {
        Box::pin(async { Ok(CodeTo::Phone(SecretString::from("+19285550123".to_owned()))) })
    }
}

/// Test harness helper.
fn request(path: &str, jar: &CookieJar, body: &str, ip: u8) -> Request<Body> {
    let csrf = csrf_token(jar).unwrap_or_default();
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .body(Body::from(format!("csrf={csrf}{body}")))
        .expect("request");
    let peer = SocketAddr::from(([203, 0, 113, ip], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// The status, the cookies set and the body text.
async fn answer(app: &Router, request: Request<Body>) -> (u16, Vec<String>, String) {
    let response = app.clone().oneshot(request).await.expect("answer");
    let (parts, body) = response.into_parts();
    let cookies = (parts.headers.get_all(header::SET_COOKIE).iter())
        .filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_owned))
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    (
        parts.status.as_u16(),
        cookies,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// The one sign-in address of one person; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Test stand-in implementation.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Test stand-in implementation.
    async fn send_link(
        &self,
        _: &mut PgConnection,
        _: SignInAddress,
        link: &SecretString,
    ) -> Result<(), PortalsError> {
        let token = link.expose_secret().rsplit('/').next().map(str::to_owned);
        *self.sent.lock().unwrap_or_else(PoisonError::into_inner) = token;
        Ok(())
    }
}

/// Sign in another independent browser for the same member.
async fn signed_in(pool: &PgPool, to: SignInAddress) -> CookieJar {
    let mail = Arc::new(OneMail {
        to,
        sent: Mutex::default(),
    });
    let routes = Router::new()
        .route(SIGNIN_ROUTE, post(signin_request::<OneMail>))
        .route(SIGNIN_LINK_ROUTE, post(signin_post::<OneMail>));
    let signin =
        SignIn::new_link_only_for_tests(pool.clone(), Arc::new(SystemClock), Arc::clone(&mail))
            .into_router(routes);
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    answer(
        &signin,
        request(SIGNIN_ROUTE, &jar, "&email=zelda%40example.invalid", 1),
    )
    .await;
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    let (_, cookies, _) = answer(&signin, request(&path, &jar, "", 1)).await;
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, cookies.join("; ").parse().expect("cookies"));
    CookieJar::from_headers(&headers)
}

/// Two browser sessions for the same member, created using the emailed-link harness.
async fn two(pool: &PgPool) -> (CookieJar, CookieJar) {
    let mut db = pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), "zelda@example.invalid")
        .await
        .expect("mailbox");
    let business = create(&mut db, false, Timestamp::now())
        .await
        .expect("business");
    add_owner(&mut db, business, mailbox, Timestamp::now())
        .await
        .expect("owner");
    drop(db);
    let a = signed_in(pool, SignInAddress { business, mailbox }).await;
    let b = signed_in(pool, SignInAddress { business, mailbox }).await;
    (a, b)
}

/// Read principal for each independent cookie.
async fn principal(pool: &PgPool, jar: &CookieJar, at: Timestamp) -> BusinessPrincipal {
    let mut db = pool.acquire().await.expect("db");
    business_principal(&mut db, jar, at)
        .await
        .expect("read")
        .expect("session")
}

/// The two sessions' principals at `at`, swapped when `reverse`.
async fn principals(
    pool: &PgPool,
    at: Timestamp,
    reverse: bool,
) -> (BusinessPrincipal, BusinessPrincipal) {
    let (a, b) = two(pool).await;
    let (a, b) = if reverse { (b, a) } else { (a, b) };
    let (a, b) = (principal(pool, &a, at).await, principal(pool, &b, at).await);
    assert_eq!(a.member(), b.member());
    assert_ne!(a.session(), b.session());
    (a, b)
}

/// The sensitive-change gate is session-specific (SEC-038).
async fn fresh(pool: &PgPool, who: &BusinessPrincipal, at: Timestamp) -> bool {
    let mut db = pool.acquire().await.expect("db");
    require_step_up(&mut db, who, (SensitiveChange::TeamRole, "/b/team"), at)
        .await
        .is_ok()
}

/// Pick the middle of a future bucket, not the wall-clock edge.
fn bucket_middle() -> Timestamp {
    let seconds = Timestamp::now().as_second();
    Timestamp::from_second((seconds.div_euclid(300) + 1) * 300 + 60).expect("time")
}

/// The step-up code parts over `verify`.
fn codes(verify: &FakeVerify) -> StepUpCodes {
    let secret = SecretString::from("fake-id-secret-0123456789abcdef");
    StepUpCodes::new(verify.clone(), FakeAddress, secret)
}

/// Verify's sends and checks so far.
fn calls(verify: &FakeVerify) -> (usize, usize) {
    let sends = verify.sends.load(Ordering::SeqCst);
    (sends, verify.checks.load(Ordering::SeqCst))
}

/// The send screen for `who` at `at`.
async fn sent(
    pool: &PgPool,
    codes: &StepUpCodes,
    who: &BusinessPrincipal,
    at: Timestamp,
) -> BusinessStepUpScreen {
    send_step_up_code(pool, Some(codes), who, at)
        .await
        .expect("send")
}

/// The check screen for `who`'s `code` at `at`.
async fn checked(
    pool: &PgPool,
    codes: &StepUpCodes,
    (who, code): (&BusinessPrincipal, &str),
    at: Timestamp,
) -> BusinessStepUpScreen {
    check_step_up_code(pool, Some(codes), who, code, at)
        .await
        .expect("check")
}

/// `who` asks for a code, gets one and passes it at `at`.
async fn pass(pool: &PgPool, codes: &StepUpCodes, who: &BusinessPrincipal, at: Timestamp) {
    assert_eq!(sent(pool, codes, who, at).await, BusinessStepUpScreen::Sent);
    assert_eq!(
        checked(pool, codes, (who, RIGHT), at).await,
        BusinessStepUpScreen::Done
    );
    assert!(fresh(pool, who, at).await);
}

/// D-5314/D-5665/D-6246: the same member's second session is not fresh after the first succeeds,
/// is never shown Fresh, gets its own code (same or later bucket) and its pass displaces the first.
async fn exercise(pool: PgPool, reverse: bool, later: bool) {
    let verify = FakeVerify::default();
    let at = bucket_middle();
    let (a, b) = principals(&pool, at, reverse).await;
    let codes = codes(&verify);
    pass(&pool, &codes, &a, at).await;
    assert!(!fresh(&pool, &b, at).await);
    assert_eq!(
        sent(&pool, &codes, &a, at).await,
        BusinessStepUpScreen::Fresh
    );
    let next = if later {
        at + SignedDuration::from_mins(5)
    } else {
        at
    };
    let second = sent(&pool, &codes, &b, next).await;
    assert!(!fresh(&pool, &b, next).await);
    assert!(
        !matches!(second, BusinessStepUpScreen::Fresh),
        "not this session's factor"
    );
    assert_eq!(second, BusinessStepUpScreen::Sent, "B gets its own code");
    assert_eq!(
        checked(&pool, &codes, (&b, RIGHT), next).await,
        BusinessStepUpScreen::Done
    );
    assert!(fresh(&pool, &b, next).await);
    assert!(
        !fresh(&pool, &a, next).await,
        "one fresh session per member"
    );
    let displaced = sent(&pool, &codes, &a, next).await;
    assert!(
        !matches!(displaced, BusinessStepUpScreen::Fresh),
        "{displaced:?}"
    );
    if !later {
        assert_eq!(
            displaced,
            BusinessStepUpScreen::Wait,
            "same bucket: wait, never an error"
        );
    }
}

/// SEC-038: A first, B denied but must not be shown fresh.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_a_then_b(pool: PgPool) {
    exercise(pool, false, false).await;
}

/// SEC-038: B first, A denied but must not be shown fresh.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_b_then_a(pool: PgPool) {
    exercise(pool, true, false).await;
}

/// SEC-038: in a new bucket B can pass its own challenge.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_later_bucket(pool: PgPool) {
    exercise(pool, false, true).await;
}

/// SEC-038, D-6246: A's sent, unused record made before B's pass in the bucket waits on send and
/// check (never Sent, Wrong or Fresh, no Verify call); in the next bucket A gets a new code.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_stale_record_waits_until_next_bucket(pool: PgPool) {
    let verify = FakeVerify::default();
    let at = bucket_middle();
    let (a, b) = principals(&pool, at, false).await;
    let codes = codes(&verify);
    assert_eq!(
        sent(&pool, &codes, &a, at).await,
        BusinessStepUpScreen::Sent
    );
    let later = at + SignedDuration::from_secs(30);
    pass(&pool, &codes, &b, later).await;
    let before = calls(&verify);
    assert_eq!(
        sent(&pool, &codes, &a, later).await,
        BusinessStepUpScreen::Wait
    );
    for code in [RIGHT, "000000"] {
        let wait = checked(&pool, &codes, (&a, code), later).await;
        assert_eq!(wait, BusinessStepUpScreen::Wait, "{code}");
    }
    assert_eq!(
        calls(&verify),
        before,
        "a waiting session reaches no Verify"
    );
    assert!(!fresh(&pool, &a, later).await && fresh(&pool, &b, later).await);
    let next = at + SignedDuration::from_mins(5);
    pass(&pool, &codes, &a, next).await;
    assert_eq!(calls(&verify).0, before.0 + 1, "a new code went");
    assert!(!fresh(&pool, &b, next).await);
}

/// SEC-038, D-6255 (Hermes L-0557): a record made before the member's last pass stays stale when
/// that pass is this session's own, so once its freshness ends the session never reuses the old
/// record (Sent with no code, or tries on a code Verify already approved); it gets a new code.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_own_later_pass_keeps_an_older_record_stale(pool: PgPool) {
    let verify = FakeVerify::default();
    let start = bucket_middle() - SignedDuration::from_secs(60);
    let (y, x) = principals(&pool, start, false).await;
    let codes = codes(&verify);
    let late = start + SignedDuration::from_secs(280);
    assert_eq!(
        sent(&pool, &codes, &y, late).await,
        BusinessStepUpScreen::Sent
    );
    pass(&pool, &codes, &x, start + SignedDuration::from_secs(290)).await;
    let own_pass = start + SignedDuration::from_secs(310);
    pass(&pool, &codes, &y, own_pass).await;
    let after = own_pass + SignedDuration::from_secs(301);
    assert!(!fresh(&pool, &y, after).await);
    let before = calls(&verify);
    assert_eq!(
        sent(&pool, &codes, &y, after).await,
        BusinessStepUpScreen::Sent
    );
    assert_eq!(
        calls(&verify).0,
        before.0 + 1,
        "a new code went, not the old record"
    );
}

/// SEC-038, D-5665 (Hermes L-0558): a pass is ordered after every record of the member it can
/// see, so a record another session made while this check's Verify call ran (its request clock
/// later than the pass's) is stale: the session waits and reaches no Verify.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p05_send_racing_another_sessions_pass_is_stale(pool: PgPool) {
    let verify = FakeVerify::default();
    let at = bucket_middle();
    let (a, b) = principals(&pool, at, false).await;
    let codes = codes(&verify);
    assert_eq!(
        sent(&pool, &codes, &b, at).await,
        BusinessStepUpScreen::Sent
    );
    let racing = at + SignedDuration::from_secs(1);
    assert_eq!(
        sent(&pool, &codes, &a, racing).await,
        BusinessStepUpScreen::Sent
    );
    assert_eq!(
        checked(&pool, &codes, (&b, RIGHT), at).await,
        BusinessStepUpScreen::Done,
        "B's check began before A's send"
    );
    let next = at + SignedDuration::from_secs(2);
    let before = calls(&verify);
    assert_eq!(
        sent(&pool, &codes, &a, next).await,
        BusinessStepUpScreen::Wait
    );
    let wait = checked(&pool, &codes, (&a, RIGHT), next).await;
    assert_eq!(wait, BusinessStepUpScreen::Wait);
    assert_eq!(calls(&verify), before, "a stale record reaches no Verify");
    assert!(fresh(&pool, &b, next).await, "B's pass stands");
}
