//! CR-PORTALS P06 — SEC-010, SEC-038; fake data only.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_businesses::api::{add_owner, create};
use askhava_core::api::{MIGRATOR, SystemClock};
use askhava_portals::api::{
    BUSINESS_STEP_UP_CHECK_ROUTE, BUSINESS_STEP_UP_SEND_ROUTE, CodeAddress, CodeFuture, CodeTo,
    CookieJar, PortalsError, SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SensitiveChange, SignIn,
    SignInAddress, SignInMail, StepUpCodes, business_principal, csrf_token, ensure_pre_session,
    require_step_up, signin_post, signin_request,
};
use askhava_privacy::api::{Vault, mailbox_for};
use askhava_server::{Hooks, RouterParts, build_router};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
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
fn app(pool: &PgPool, verify: &FakeVerify) -> Router {
    let hooks: Hooks = (None, None, None, None);
    let secret = SecretString::from("fake-id-secret-0123456789abcdef".to_owned());
    let codes = StepUpCodes::new(verify.clone(), FakeAddress, secret);
    let parts = RouterParts::from(hooks).with_step_up(Some(codes));
    build_router(pool.clone(), Router::new(), parts)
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

/// A new active business's owner at `address`, signed in through the emailed link.
async fn owner(pool: &PgPool, address: &str) -> CookieJar {
    let (mut db, now) = (pool.acquire().await.expect("db"), Timestamp::now());
    let mailbox = mailbox_for(&mut db, &vault(), address)
        .await
        .expect("mailbox");
    let business = create(&mut db, false, now).await.expect("business");
    add_owner(&mut db, business, mailbox, now)
        .await
        .expect("owner");
    drop(db);
    let mail = Arc::new(OneMail {
        to: SignInAddress { business, mailbox },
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

/// Test harness helper.
async fn send(app: &Router, jar: &CookieJar, ip: u8) -> (u16, String) {
    let (status, _, text) = answer(
        app,
        request(BUSINESS_STEP_UP_SEND_ROUTE, jar, "&return=%2Fb%2Fteam", ip),
    )
    .await;
    (status, text)
}

/// Test harness helper.
async fn check(app: &Router, jar: &CookieJar, code: &str) -> (u16, String) {
    let body = format!("&return=%2Fb%2Fteam&code={code}");
    let (status, _, text) = answer(app, request(BUSINESS_STEP_UP_CHECK_ROUTE, jar, &body, 9)).await;
    (status, text)
}

/// Snapshot the counters and challenge/try/session state before a malformed request.
async fn snapshot(pool: &PgPool) -> (i64, i64, i64, i64) {
    let hits = count(
        pool,
        "SELECT COALESCE(sum(hits), 0)::bigint AS v FROM core.rate_limit",
    );
    let links = count(pool, "SELECT count(*) AS v FROM portals.login_link");
    let tries = count(pool, "SELECT count(*) AS v FROM portals.code_try");
    let sessions = count(pool, "SELECT count(*) AS v FROM portals.session");
    (hits.await, links.await, tries.await, sessions.await)
}

/// The single number `sql` reads, through `query_to_xml` as `help_forms_route.rs`'s
/// `refusals` reads (the same compiled query).
async fn count(pool: &PgPool, sql: &str) -> i64 {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await;
    v.expect("value").parse().expect("number")
}

/// The posted form: `field` twice (bad first unless `reverse`), then every other field once.
fn form_for(csrf: &str, checking: bool, field: &str, reverse: bool) -> String {
    let pairs = match field {
        "csrf" => (format!("csrf={csrf}"), "csrf=bad".to_owned()),
        "return" => (
            "return=%2Fb%2Fteam".to_owned(),
            "return=%2F%2Finvalid.example".to_owned(),
        ),
        "code" => (format!("code={RIGHT}"), "code=000000".to_owned()),
        "unknown" => ("unknown=x".to_owned(), "unknown=y".to_owned()),
        _ => panic!("fixture field"),
    };
    let (first, last) = if reverse {
        (&pairs.0, &pairs.1)
    } else {
        (&pairs.1, &pairs.0)
    };
    let mut form = format!("{first}&{last}");
    if field != "csrf" {
        form.push_str(&format!("&csrf={csrf}"));
    }
    if field != "return" {
        form.push_str("&return=%2Fb%2Fteam");
    }
    if checking && field != "code" {
        form.push_str(&format!("&code={RIGHT}"));
    }
    form
}

/// SEC-010: reject every duplicate before route admission, Verify, or freshness mutation.
async fn malformed(pool: PgPool, checking: bool, field: &str, reverse: bool) {
    let verify = FakeVerify::default();
    let app = app(&pool, &verify);
    let jar = owner(&pool, "zelda@example.invalid").await;
    if checking {
        assert_eq!(send(&app, &jar, 2).await.0, 200);
    }
    let csrf = csrf_token(&jar).expect("csrf");
    let form = form_for(&csrf, checking, field, reverse);
    let path = if checking {
        BUSINESS_STEP_UP_CHECK_ROUTE
    } else {
        BUSINESS_STEP_UP_SEND_ROUTE
    };
    let mut req = request(path, &jar, "", 3);
    *req.body_mut() = Body::from(form);
    let before = snapshot(&pool).await;
    let calls = (
        verify.sends.load(Ordering::SeqCst),
        verify.checks.load(Ordering::SeqCst),
    );
    let (status, _, _) = answer(&app, req).await;
    assert_eq!(status, 422, "duplicate/unknown form must fail parsing");
    assert_eq!(snapshot(&pool).await, before);
    assert_eq!(
        (
            verify.sends.load(Ordering::SeqCst),
            verify.checks.load(Ordering::SeqCst)
        ),
        calls
    );
    let mut db = pool.acquire().await.expect("db");
    let who = business_principal(&mut db, &jar, Timestamp::now())
        .await
        .expect("read")
        .expect("member");
    assert!(
        require_step_up(
            &mut db,
            &who,
            (SensitiveChange::TeamRole, "/b/team"),
            Timestamp::now()
        )
        .await
        .is_err()
    );
}

/// SEC-010: refuse ambiguous csrf on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_csrf_bad_first(pool: PgPool) {
    malformed(pool, false, "csrf", false).await;
}

/// SEC-010: refuse ambiguous csrf on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_csrf_good_first(pool: PgPool) {
    malformed(pool, false, "csrf", true).await;
}

/// SEC-010: refuse ambiguous return on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_return_bad_first(pool: PgPool) {
    malformed(pool, false, "return", false).await;
}

/// SEC-010: refuse ambiguous return on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_return_good_first(pool: PgPool) {
    malformed(pool, false, "return", true).await;
}

/// SEC-010: refuse ambiguous code on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_code_bad_first(pool: PgPool) {
    malformed(pool, false, "code", false).await;
}

/// SEC-010: refuse ambiguous code on send.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_code_good_first(pool: PgPool) {
    malformed(pool, false, "code", true).await;
}

/// SEC-010: unknown input remains refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_send_unknown(pool: PgPool) {
    malformed(pool, false, "unknown", false).await;
}

/// SEC-010: refuse ambiguous csrf on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_csrf_bad_first(pool: PgPool) {
    malformed(pool, true, "csrf", false).await;
}

/// SEC-010: refuse ambiguous csrf on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_csrf_good_first(pool: PgPool) {
    malformed(pool, true, "csrf", true).await;
}

/// SEC-010: refuse ambiguous return on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_return_bad_first(pool: PgPool) {
    malformed(pool, true, "return", false).await;
}

/// SEC-010: refuse ambiguous return on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_return_good_first(pool: PgPool) {
    malformed(pool, true, "return", true).await;
}

/// SEC-010: refuse ambiguous code on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_code_bad_first(pool: PgPool) {
    malformed(pool, true, "code", false).await;
}

/// SEC-010: refuse ambiguous code on check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_code_good_first(pool: PgPool) {
    malformed(pool, true, "code", true).await;
}

/// SEC-010: unknown input remains refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_check_unknown(pool: PgPool) {
    malformed(pool, true, "unknown", false).await;
}

/// SEC-038: a normal send and correct check still work.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p06_normal_form(pool: PgPool) {
    let verify = FakeVerify::default();
    let app = app(&pool, &verify);
    let jar = owner(&pool, "zelda@example.invalid").await;
    assert_eq!(send(&app, &jar, 2).await.0, 200);
    let (status, page) = check(&app, &jar, RIGHT).await;
    assert!(status == 200 && page.contains("step-up-done"));
    assert_eq!(
        (
            verify.sends.load(Ordering::SeqCst),
            verify.checks.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
}
