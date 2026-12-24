//! CR-OWNER O07; tests-first, no task ID assigned; OPS-030, OPS-033, SEC-005, PRIV-006; TD-OPS-09; D-5318, D-5319 (policy ruling required). Fake data only.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderValue, Request, header};
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::MIGRATOR;
use laftly_portals::api::{
    CookieJar, OwnerAuth, Realm, SecondFactor, bootstrap_owner, owner_sign_in, start_session,
};
use laftly_server::{RouterParts, build_router};
use secrecy::ExposeSecret;
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::types::Uuid;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use totp_rs::Secret;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const TOKEN: &str = "fake-owner-regression-token-0123456789";
const PASSWORD: &str = "fake owner regression pass phrase";
type Jar = BTreeMap<String, String>;
struct World {
    app: Router,
    pool: PgPool,
    jar: Jar,
}
struct Reply {
    status: u16,
    text: String,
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
    drop(db);
    World {
        app: build_router(
            pool.clone(),
            Router::new(),
            RouterParts::from((None, None, None, None)).with_vault(Some(vault())),
        ),
        pool: pool.clone(),
        jar: own_jar(&jar),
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
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// Read the owner's report without a body.
async fn get(w: &World, path: &str, jar: &Jar) -> Reply {
    answer(w, request("GET", path, jar, String::new())).await
}

use laftly_ops::api::{digest_reminded, digest_sent, latest_digest};
const DIGEST: &str = "/owner/digest";

/// Seed an unopened digest old enough for reminder evaluation.
async fn seeded(pool: &PgPool) -> World {
    let w = world(pool).await;
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    digest_sent(&mut db, Timestamp::now() - SignedDuration::from_hours(96))
        .await
        .expect("digest");
    drop(db);
    w
}

/// Read the persisted acknowledgment, not the page's wording.
async fn opened(w: &World) -> Option<Timestamp> {
    let mut db = w.pool.acquire().await.expect("db");
    latest_digest(&mut db)
        .await
        .expect("digest")
        .expect("row")
        .opened_at
}

/// Existing documented owner same-origin GET policy remains a working positive control.
#[sqlx::test(migrator = "MIGRATOR")]
async fn o07_same_origin_owner_can_read_digest(pool: PgPool) {
    let w = seeded(&pool).await;
    let response = get(&w, DIGEST, &w.jar).await;
    assert_eq!(response.status, 200);
    assert!(response.text.contains("Weekly digest"));
    // Existing D-5319 policy; revise this pin only if an explicit POST is approved.
    let first = opened(&w).await;
    assert!(first.is_some());
    assert_eq!(get(&w, DIGEST, &w.jar).await.status, 200);
    assert_eq!(opened(&w).await, first);
}

/// Non-owner requests cannot acknowledge the digest.
#[sqlx::test(migrator = "MIGRATOR")]
async fn o07_signed_out_and_other_realms_do_not_ack(pool: PgPool) {
    let w = seeded(&pool).await;
    for jar in [
        Jar::new(),
        realm_session(&pool, Realm::Business).await,
        realm_session(&pool, Realm::Homeowner).await,
    ] {
        assert_eq!(get(&w, DIGEST, &jar).await.status, 401);
        assert_eq!(opened(&w).await, None);
    }
}

/// Simulate headers of a top-level cross-site GET carrying the Lax cookie.
/// Proposed minimum policy; D-5319 must be adjudicated before enforcing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn o07_cross_site_navigation_does_not_ack(pool: PgPool) {
    let w = seeded(&pool).await;
    let mut req = request("GET", DIGEST, &w.jar, String::new());
    req.headers_mut().remove(header::ORIGIN);
    req.headers_mut()
        .insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
    req.headers_mut()
        .insert("sec-fetch-mode", HeaderValue::from_static("navigate"));
    req.headers_mut()
        .insert("sec-fetch-dest", HeaderValue::from_static("document"));
    let response = answer(&w, req).await;
    assert!(response.status < 500);
    let mut db = pool.acquire().await.expect("db");
    let row = latest_digest(&mut db).await.expect("digest").expect("row");
    let eligible = digest_reminded(&mut db, row.id, Timestamp::now())
        .await
        .expect("reminder claim");
    assert_eq!(
        (row.opened_at, eligible),
        (None, true),
        "unintended navigation cannot suppress the reminder"
    );
}

// BLOCKED: no explicit acknowledgment POST or injectable template-render failure exists on main.
// Once the owner rules on D-5319, exercise the chosen acknowledgment endpoint with valid/invalid
// CSRF, replay, and a forced render failure; verify opened_at and reminder eligibility.

/// Unknown, same-site and speculative navigation can read but never acknowledge (OPS-033).
#[sqlx::test(migrator = "MIGRATOR")]
async fn o07_nonqualifying_headers_never_ack(pool: PgPool) {
    let w = seeded(&pool).await;
    for site in [
        None,
        Some("none"),
        Some("null"),
        Some("same-site"),
        Some("unknown"),
    ] {
        let mut req = request("GET", DIGEST, &w.jar, String::new());
        req.headers_mut().remove("sec-fetch-site");
        if let Some(site) = site {
            req.headers_mut()
                .insert("sec-fetch-site", HeaderValue::from_static(site));
        }
        assert_eq!(answer(&w, req).await.status, 200);
        assert_eq!(opened(&w).await, None);
    }
    for (name, value) in [
        ("purpose", "prefetch"),
        ("sec-purpose", "prefetch;prerender"),
        ("x-moz", "prefetch"),
        ("x-purpose", "prerender"),
    ] {
        let mut req = request("GET", DIGEST, &w.jar, String::new());
        req.headers_mut()
            .insert(name, HeaderValue::from_static(value));
        assert_eq!(answer(&w, req).await.status, 200);
        assert_eq!(opened(&w).await, None);
    }
    let mut ambiguous = request("GET", DIGEST, &w.jar, String::new());
    ambiguous
        .headers_mut()
        .append("sec-fetch-site", HeaderValue::from_static("cross-site"));
    assert_eq!(answer(&w, ambiguous).await.status, 200);
    assert_eq!(opened(&w).await, None);
    let req = request("HEAD", DIGEST, &w.jar, String::new());
    assert_eq!(answer(&w, req).await.status, 200);
    assert_eq!(opened(&w).await, None);
    assert_eq!(get(&w, DIGEST, &w.jar).await.status, 200);
    assert!(opened(&w).await.is_some());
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
