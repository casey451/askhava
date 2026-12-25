//! CR-OWNER O01; tests-first, no task ID assigned; TD-SEC-48, SEC-043, FEE-046; D-2128, D-4728. Fake data only.

use laftly_portals::api::{
    CookieJar, OwnerAuth, Realm, SecondFactor, bootstrap_owner, owner_sign_in, start_session,
};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder and router parts are called here"
)]
mod server;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderValue, Request, header};
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use secrecy::ExposeSecret;
use server::*;
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::types::Uuid;
use totp_rs::Secret;
use tower::ServiceExt;

#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const HOST: &str = "laftly.test";
const TOKEN: &str = "fake-owner-regression-token-0123456789";
const PASSWORD: &str = "fake owner regression pass phrase";
const VENDOR: &str = "Zelda Test Supplies";
type Jar = BTreeMap<String, String>;
struct World {
    app: Router,
    pool: PgPool,
    jar: Jar,
    recovery: secrecy::SecretString,
}
struct Reply {
    status: u16,
    text: String,
    attachment: bool,
}

/// Sign in using the real owner bootstrap and TOTP path.
async fn world(pool: &PgPool) -> World {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let enrollment = bootstrap_owner(&mut db, (Some(TOKEN), &vault()), PASSWORD, now)
        .await
        .expect("bootstrap");
    let secret = Secret::try_from_base32(enrollment.totp_secret.expose_secret()).expect("secret");
    let code = totp_code(secret.as_bytes(), now);
    let auth = OwnerAuth::new(HOST, "https://laftly.test")
        .expect("auth")
        .with_vault(Some(std::sync::Arc::new(vault())));
    let jar = owner_sign_in(
        &mut db,
        CookieJar::new(),
        (PASSWORD, SecondFactor::Totp(&code)),
        &auth,
        now,
    )
    .await
    .expect("sign in");
    let recovery = enrollment
        .recovery_codes
        .into_iter()
        .next()
        .expect("recovery code");
    drop(db);
    World {
        app: build_router(
            pool.clone(),
            Router::new(),
            RouterParts::from((None, None, None, None)).with_vault(Some(vault())),
        ),
        pool: pool.clone(),
        jar: own_jar(&jar),
        recovery,
    }
}

/// Test fixture or observation.
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// Test fixture or observation.
fn own_jar(jar: &CookieJar) -> Jar {
    jar.iter()
        .map(|c| (c.name().to_owned(), c.value().to_owned()))
        .collect()
}

/// Test fixture or observation.
async fn realm_session(pool: &PgPool, realm: Realm) -> Jar {
    let mut db = pool.acquire().await.expect("db");
    let life = SignedDuration::from_hours(1);
    let who = (realm, Uuid::new_v4());
    let jar = start_session(&mut db, CookieJar::new(), who, life, Timestamp::now()).await;
    own_jar(&jar.expect("session"))
}

/// Test fixture or observation.
fn request(method: &str, path: &str, jar: &Jar, body: String) -> Request<Body> {
    let cookies: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 48)), 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// Dispatch a real HTTP request through the test router.
async fn answer(w: &World, req: Request<Body>) -> Reply {
    let response = w.app.clone().oneshot(req).await.expect("response");
    let (parts, body) = response.into_parts();
    assert!(
        parts
            .headers
            .get(header::CACHE_CONTROL)
            .is_some_and(|v| v.to_str().is_ok_and(|s| s.contains("no-store")))
    );
    let attachment = parts.headers.contains_key(header::CONTENT_DISPOSITION);
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
        attachment,
    }
}

/// Read the owner's report without a body.
async fn get(w: &World, path: &str, jar: &Jar) -> Reply {
    answer(w, request("GET", path, jar, String::new())).await
}

const CSV: &str = "/owner/money/csv";

/// Seed a real expense and prove the fresh export is a download.
async fn seeded(pool: &PgPool) -> World {
    let w = world(pool).await;
    let now = Timestamp::now();
    let date = now.to_zoned(laftly_core::api::arizona()).date();
    let expense =
        laftly_payments::api::NewExpense::new(date, VENDOR, 1250, "Software", "").expect("expense");
    laftly_payments::api::add_expense(pool, &expense, now)
        .await
        .expect("seed expense");
    w
}

/// Fresh TOTP owner can export the seeded month.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o01_fresh_totp_can_export(pool: PgPool) {
    clear_of_the_hour().await;
    let w = seeded(&pool).await;
    let csv = get(&w, CSV, &w.jar).await;
    assert_eq!(csv.status, 200);
    assert!(csv.attachment && csv.text.contains(VENDOR));
}

/// No financial data or attachment may leave the stale-factor door.
async fn refused(w: &World, jar: &Jar) -> Reply {
    let csv = get(w, CSV, jar).await;
    assert!((400..500).contains(&csv.status));
    assert!(!csv.attachment && !csv.text.contains(VENDOR));
    assert!(!csv.text.contains(laftly_payments::api::CSV_HEADER));
    csv
}

/// A six-minute factor remains within idle life but cannot export.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o01_six_minute_factor_requires_step_up(pool: PgPool) {
    let w = seeded(&pool).await;
    sqlx::query("UPDATE portals.owner_session SET factor_at = now() - interval '6 minutes'")
        .execute(&w.pool)
        .await
        .expect("age factor");
    assert_eq!(get(&w, "/owner/money", &w.jar).await.status, 200);
    let denial = refused(&w, &w.jar).await;
    assert!(denial.text.contains("/owner/step-up"));
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM portals.security_event WHERE kind = 'authz_denied' AND route = '/owner/money/csv' AND actor_ref IS NOT NULL")
        .fetch_one(&pool).await.expect("security events");
    assert_eq!(events, 1);
}

/// Recovery-code sign-in after enrolling a second factor starts stale and cannot export.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o01_recovery_sign_in_cannot_export(pool: PgPool) {
    use laftly_portals::api::{
        confirm_owner_totp, new_authenticator_page, owner_principal, start_owner_totp,
    };
    let w = seeded(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let mut headers = HeaderMap::new();
    let cookies: Vec<String> = w.jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&cookies.join("; ")).expect("cookie"),
    );
    let prior = CookieJar::from_headers(&headers);
    let owner = owner_principal(&mut db, &prior, now)
        .await
        .expect("principal")
        .expect("owner");
    let auth = OwnerAuth::new(HOST, "https://laftly.test")
        .expect("auth")
        .with_vault(Some(std::sync::Arc::new(vault())));
    let new = start_owner_totp(&mut db, &owner, (&auth, "/owner/security"), now).await;
    let page = new_authenticator_page("fake-csrf", &new.expect("a key"), false).expect("page");
    let part = |start: &str, end: &str| {
        let rest = page.split_once(start).expect("start").1;
        rest.split_once(end).expect("end").0.replace(' ', "")
    };
    let secret = Secret::try_from_base32(part("<p id=\"new-key\">", "</p>")).expect("base32");
    let challenge = part("name=\"challenge\" value=\"", "\"");
    let code = totp_code(secret.as_bytes(), now);
    let id = challenge.parse().expect("ID");
    confirm_owner_totp(&mut db, &owner, (&auth, id, &code, "/owner/security"), now)
        .await
        .expect("second factor");
    let recovery = owner_sign_in(
        &mut db,
        prior,
        (
            PASSWORD,
            SecondFactor::RecoveryCode(w.recovery.expose_secret()),
        ),
        &auth,
        now,
    )
    .await
    .expect("recovery sign in");
    drop(db);
    let jar = own_jar(&recovery);
    assert_eq!(get(&w, "/owner/money", &jar).await.status, 200);
    let denial = refused(&w, &jar).await;
    assert!(denial.text.contains("/owner/step-up"));
}

/// Anonymous, business, homeowner and expired owner sessions cannot export.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o01_other_realms_and_expired_owner_are_refused(pool: PgPool) {
    let w = seeded(&pool).await;
    for jar in [
        Jar::new(),
        realm_session(&pool, Realm::Business).await,
        realm_session(&pool, Realm::Homeowner).await,
    ] {
        refused(&w, &jar).await;
    }
    sqlx::query("UPDATE portals.session SET created_at = now() - interval '2 days', expires_at = now() - interval '1 day' WHERE realm = 'owner'")
        .execute(&pool).await.expect("expire session");
    refused(&w, &w.jar).await;
}

/// L-0163 (SEC-040): a refused owner sign-in try reads no owner factor. With `owner_factor` locked,
/// the per-address refusal still answers, the same page as a wrong password.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0163_limiter_refusal_does_not_read_owner_factor(pool: PgPool) {
    const SIGN_IN: &str = "/owner/sign-in";
    // D-7661: a stopped clock, so an hour that ends part-way can't start the count again.
    let clock = std::sync::Arc::new(laftly_core::api::ManualClock::new(Timestamp::now()));
    let w = World {
        app: owner_signin::routes_at(pool.clone(), clock, Some(std::sync::Arc::new(vault()))),
        ..world(&pool).await
    };
    let first = request("GET", SIGN_IN, &Jar::new(), String::new());
    let response = w.app.clone().oneshot(first).await.expect("sign-in page");
    let mut jar = Jar::new();
    for value in response.headers().get_all(header::SET_COOKIE) {
        let pair = value.to_str().expect("cookie").split(';').next();
        let (name, value) = pair.expect("pair").split_once('=').expect("name=value");
        jar.insert(name.to_owned(), value.to_owned());
    }
    let line: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(&line.join("; ")).expect("cookie header");
    headers.insert(header::COOKIE, value);
    let csrf = laftly_portals::api::csrf_token(&CookieJar::from_headers(&headers)).expect("csrf");
    let body = format!("csrf={csrf}&password=wrong-password&code=000000");
    let mut wrong = String::new();
    for _ in 0..laftly_portals::api::OWNER_TRIES_PER_IP.max {
        let reply = answer(&w, request("POST", SIGN_IN, &jar, body.clone())).await;
        assert_eq!(reply.status, 401);
        wrong = reply.text;
    }
    let mut held = pool.begin().await.expect("lock holder");
    sqlx::query("LOCK TABLE portals.owner_factor IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("lock owner_factor");
    let refusal = answer(&w, request("POST", SIGN_IN, &jar, body));
    let refusal = tokio::time::timeout(std::time::Duration::from_secs(5), refusal)
        .await
        .expect("the refusal waits for no owner_factor read");
    assert_eq!(refusal.status, 401);
    assert_eq!(refusal.text, wrong);
    held.rollback().await.expect("rollback");
}

/// Fake vault keys; they seal the owner's authenticator secret (L-0393).
fn vault() -> laftly_privacy::api::Vault {
    use base64::Engine as _;
    let key = |b: u8| {
        let text = base64::engine::general_purpose::STANDARD.encode([b; 32]);
        secrecy::SecretString::from(format!("1:{text}"))
    };
    let url = secrecy::SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    laftly_privacy::api::Vault::new(&key(0x39), &key(0x93), &url).expect("vault")
}
