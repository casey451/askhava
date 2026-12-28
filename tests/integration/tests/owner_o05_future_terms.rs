//! CR-OWNER O05; tests-first, no task ID assigned; TD-AI-32, AI-008, AI-018, SEC-006; D-412, D-492, D-5534. Fake data only.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use laftly_ai::api::{AiMode, ai_mode};
use laftly_core::api::Environment;
use laftly_portals::api::{
    CookieJar, OwnerAuth, SecondFactor, bootstrap_owner, csrf_token, owner_sign_in,
};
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
use jiff::tz::{TimeZone, offset};
use jiff::{SignedDuration, Timestamp};
use secrecy::ExposeSecret;
use server::*;
use sha1::Sha1;
use sqlx::PgPool;
use totp_rs::Secret;
use tower::ServiceExt;

#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const HOST: &str = "laftly.test";
const TOKEN: &str = "fake-t737-bootstrap-token-0123456789";
const PASSWORD: &str = "fake t737 owner pass phrase";
const TERMS: &str = "/owner/ai/terms";
const POLICY: &str = "/owner/ai/policy";
const SWITCH: &str = "/owner/ai/switch";
type Jar = BTreeMap<String, String>;

struct World {
    app: Router,
    pool: PgPool,
    secret: Vec<u8>,
}

/// Test fixture helper.
async fn world(pool: &PgPool) -> World {
    clear_of_the_hour().await;
    let mut db = pool.acquire().await.expect("db");
    let enrolment =
        bootstrap_owner(&mut db, (Some(TOKEN), &vault()), PASSWORD, Timestamp::now()).await;
    let base32 = enrolment.expect("bootstrap").totp_secret;
    let secret = Secret::try_from_base32(base32.expose_secret()).expect("base32");
    let parts = RouterParts::from((None, None, None, None)).with_vault(Some(vault()));
    World {
        app: build_router(pool.clone(), Router::new(), parts),
        pool: pool.clone(),
        secret: secret.as_bytes().to_vec(),
    }
}

/// RFC 6238's 6-digit SHA-1 code for `secret` at `at`.
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// The owner signed in at `at` with a TOTP code: the factor is fresh for 5 minutes from `at`.
async fn owner_at(w: &World, at: Timestamp) -> Jar {
    let mut db = w.pool.acquire().await.expect("db");
    let code = totp_code(&w.secret, at);
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test")
        .expect("party")
        .with_vault(Some(std::sync::Arc::new(vault())));
    let factor = (PASSWORD, SecondFactor::Totp(&code));
    let jar = owner_sign_in(&mut db, CookieJar::new(), factor, &auth, at).await;
    let jar = jar.expect("owner signed in");
    jar.iter()
        .map(|c| (c.name().to_owned(), c.value().to_owned()))
        .collect()
}

/// Test fixture helper.
fn cookies(jar: &Jar) -> String {
    let all: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    all.join("; ")
}

/// Test fixture helper.
fn csrf(jar: &Jar) -> String {
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(&cookies(jar)).expect("cookie");
    headers.insert(header::COOKIE, value);
    csrf_token(&CookieJar::from_headers(&headers)).unwrap_or_default()
}

/// A same-origin request with `jar`'s cookies; its status and body, after asserting `no-store`.
async fn send(w: &World, (method, path): (&str, &str), jar: &Jar, body: String) -> (u16, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, cookies(jar))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9)), 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = w.app.clone().oneshot(request).await.expect("response");
    let cache = response.headers().get(header::CACHE_CONTROL).cloned();
    assert!(
        cache.is_some_and(|v| v.to_str().is_ok_and(|s| s.contains("no-store"))),
        "{path} no-store"
    );
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// Test fixture helper.
async fn post(w: &World, path: &str, jar: &Jar, fields: &str) -> (u16, String) {
    let body = format!("csrf={}&{fields}", csrf(jar));
    send(w, ("POST", path), jar, body).await
}

/// Test fixture helper.
async fn live_mode(w: &World) -> AiMode {
    let mut db = w.pool.acquire().await.expect("db");
    ai_mode(&mut db, Environment::Live).await.expect("mode")
}

/// Today in Arizona (UTC-7, no daylight time), as the gate reads it.
fn today() -> String {
    let arizona = TimeZone::fixed(offset(-7));
    Timestamp::now().to_zoned(arizona).date().to_string()
}

/// Test fixture helper.
fn good_terms() -> String {
    format!(
        "url=https%3A%2F%2Fprovider.example%2Fterms&checked_on={}&training=yes&retention_days=30\
         &flagged_days=730&spend_limit=60&expected_cost=20&zero_retention_on=",
        today()
    )
}

/// Arizona tomorrow, calculated in the same zone as readiness.
fn tomorrow() -> String {
    let zone = TimeZone::fixed(offset(-7));
    (Timestamp::now() + SignedDuration::from_hours(24))
        .to_zoned(zone)
        .date()
        .to_string()
}

/// Valid current terms and policy allow the normal switch.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_today_terms_allow_ai(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    assert_eq!(post(&w, TERMS, &jar, &good_terms()).await.0, 200);
    let policy = format!("version=2026-fake.1&effective_on={}&ai018=yes", today());
    assert_eq!(post(&w, POLICY, &jar, &policy).await.0, 200);
    assert_eq!(post(&w, SWITCH, &jar, "to=on").await.0, 200);
    assert_eq!(live_mode(&w).await, AiMode::Ai);
}

/// A future check cannot be recorded by the owner and cannot qualify the switch.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_future_terms_form_refused(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let policy = format!("version=2026-fake.1&effective_on={}&ai018=yes", today());
    assert_eq!(post(&w, POLICY, &jar, &policy).await.0, 200);
    let terms = good_terms().replace(
        &format!("checked_on={}", today()),
        &format!("checked_on={}", tomorrow()),
    );
    let recorded = post(&w, TERMS, &jar, &terms).await.0;
    let switched = post(&w, SWITCH, &jar, "to=on").await.0;
    let mode = live_mode(&w).await;
    assert_eq!((recorded, switched, mode), (400, 400, AiMode::KeywordOnly));
}

/// Imported/preexisting future evidence must not enable live AI even if already switched on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_readiness_rejects_future_stored_terms(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let policy = format!("version=2026-fake.1&effective_on={}&ai018=yes", today());
    assert_eq!(post(&w, POLICY, &jar, &policy).await.0, 200);
    assert_eq!(post(&w, TERMS, &jar, &good_terms()).await.0, 200);
    assert_eq!(post(&w, SWITCH, &jar, "to=on").await.0, 200);
    sqlx::query("INSERT INTO ai.provider_terms (terms_url, checked_on, inputs_not_used_for_training, retention_days, flagged_retention_days, spend_limit_cents, expected_monthly_cents) VALUES ('https://provider.example.invalid/terms', (now() AT TIME ZONE 'America/Phoenix')::date + 1, true, 30, 730, 6000, 2000)").execute(&pool).await.expect("future legacy row");
    assert_eq!(live_mode(&w).await, AiMode::KeywordOnly);
}

/// Future-only privacy policy remains a refusal case.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_future_policy_is_refused(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let policy = format!("version=2026-fake.1&effective_on={}&ai018=yes", tomorrow());
    assert_eq!(post(&w, POLICY, &jar, &policy).await.0, 200);
    assert_eq!(post(&w, TERMS, &jar, &good_terms()).await.0, 200);
    assert_eq!(post(&w, SWITCH, &jar, "to=on").await.0, 400);
    assert_eq!(live_mode(&w).await, AiMode::KeywordOnly);
}

/// Current policy but no training exclusion remains a refusal case.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_missing_training_is_refused(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let current = format!("version=2026-fake.2&effective_on={}&ai018=yes", today());
    assert_eq!(post(&w, POLICY, &jar, &current).await.0, 200);
    assert_eq!(
        post(
            &w,
            TERMS,
            &jar,
            &good_terms().replace("training=yes", "training=no")
        )
        .await
        .0,
        200
    );
    assert_eq!(post(&w, SWITCH, &jar, "to=on").await.0, 400);
    assert_eq!(live_mode(&w).await, AiMode::KeywordOnly);
}

/// A future write is rejected even when bypassing the served form (AI-008, SEC-006).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_direct_future_terms_leave_no_record_or_audit(pool: PgPool) {
    use laftly_ai::api::{ChecklistError, ProviderTerms, record_provider_terms};
    let _w = world(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let owner: sqlx::types::Uuid = sqlx::query_scalar("SELECT id FROM portals.owner")
        .fetch_one(&mut *db)
        .await
        .expect("owner");
    let terms = ProviderTerms {
        url: "https://provider.example/terms".to_owned(),
        checked_on: tomorrow().parse().expect("tomorrow"),
        training_free: true,
        retention_days: 30,
        flagged_retention_days: 730,
        spend_limit_cents: 6000,
        expected_monthly_cents: 2000,
        zero_retention_signed_on: None,
    };
    let result = record_provider_terms(&mut db, &terms, owner).await;
    assert_eq!(result, Err(ChecklistError::FutureCheckedOn));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ai.provider_terms")
        .fetch_one(&mut *db)
        .await
        .expect("terms");
    assert_eq!(count, 0);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'ai.provider_terms_recorded'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("audit");
    assert_eq!(audit, 0);
}

/// A legacy future check date does not defeat a qualifying signed exception (AI-008).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_signed_exception_remains_independent(pool: PgPool) {
    let w = world(&pool).await;
    sqlx::query("INSERT INTO ai.provider_terms (terms_url, checked_on, inputs_not_used_for_training, retention_days, flagged_retention_days, spend_limit_cents, expected_monthly_cents, zero_retention_signed_on) VALUES ('https://provider.example/terms', (now() AT TIME ZONE 'America/Phoenix')::date + 1, true, 30, 730, 6000, 2000, (now() AT TIME ZONE 'America/Phoenix')::date)")
        .execute(&pool).await.expect("legacy signed row");
    assert_eq!(live_mode(&w).await, AiMode::Ai);
}

/// Served rejection is a checked_on field error with no terms or audit row (AI-008).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o05_future_form_leaves_no_record_or_audit(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let terms = good_terms().replace(
        &format!("checked_on={}", today()),
        &format!("checked_on={}", tomorrow()),
    );
    let (status, body) = post(&w, TERMS, &jar, &terms).await;
    assert_eq!(status, 400);
    assert!(body.contains("href=\"#checked_on\""));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ai.provider_terms")
        .fetch_one(&pool)
        .await
        .expect("terms");
    assert_eq!(count, 0);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'ai.provider_terms_recorded'",
    )
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(audit, 0);
}

/// L-0417: a missing or malformed destination cannot become evidence, even
/// through a direct checklist call. A valid link still records normally.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn terms_require_a_destination_host(pool: PgPool) {
    use laftly_ai::api::{ChecklistError, ProviderTerms, record_provider_terms};
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    for invalid in ["", "%2F", "%2Fterms", "%3Fterms", "provider.example%3Abad"] {
        let form = good_terms().replace("provider.example%2Fterms", invalid);
        let (status, body) = post(&w, TERMS, &jar, &form).await;
        assert_eq!(status, 400);
        assert!(body.contains("href=\"#url\""));
    }
    let owner = sqlx::query_scalar("SELECT id FROM portals.owner")
        .fetch_one(&pool)
        .await
        .expect("owner");
    let terms = ProviderTerms {
        url: "https:///".to_owned(),
        checked_on: today().parse().expect("today"),
        training_free: true,
        retention_days: 30,
        flagged_retention_days: 730,
        spend_limit_cents: 6000,
        expected_monthly_cents: 2000,
        zero_retention_signed_on: None,
    };
    let mut db = pool.acquire().await.expect("db");
    let result = record_provider_terms(&mut db, &terms, owner).await;
    assert_eq!(result, Err(ChecklistError::InvalidUrl));
    let rows: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM ai.provider_terms), \
         (SELECT count(*) FROM ops.audit_log WHERE action = 'ai.provider_terms_recorded')",
    )
    .fetch_one(&mut *db)
    .await
    .expect("records");
    assert_eq!(rows, (0, 0));
    drop(db);
    assert_eq!(post(&w, TERMS, &jar, &good_terms()).await.0, 200);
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

/// AI-008, SEC-006. Lose the response after commit, then replay the form.
/// A separately opened review of the same terms still gets its own audit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn terms_replay_records_each_submission_once(pool: PgPool) {
    let w = world(&pool).await;
    let jar = owner_at(&w, Timestamp::now()).await;
    let form = || send(&w, ("GET", "/owner/ai"), &jar, String::new());
    let submission = |html: &str| {
        html.split_once("name=\"submission\" value=\"")
            .expect("submission field")
            .1
            .split('"')
            .next()
            .expect("value")
            .to_owned()
    };
    let first = submission(&form().await.1);
    let fields = format!("{}&submission={first}", good_terms());
    drop(post(&w, TERMS, &jar, &fields).await);
    assert_eq!(post(&w, TERMS, &jar, &fields).await.0, 200);
    let changed = fields.replace("retention_days=30", "retention_days=35");
    assert_ne!(post(&w, TERMS, &jar, &changed).await.0, 200);
    let next = submission(&form().await.1);
    assert_ne!(first, next);
    let review = format!("{}&submission={next}", good_terms());
    assert_eq!(post(&w, TERMS, &jar, &review).await.0, 200);
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM ai.provider_terms), \
         (SELECT count(*) FROM ops.audit_log WHERE action = 'ai.provider_terms_recorded')",
    )
    .fetch_one(&pool)
    .await
    .expect("counts");
    assert_eq!(counts, (2, 2));
}
