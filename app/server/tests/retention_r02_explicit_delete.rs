//! R02 — PRIV-011, PRIV-031; D-3189, D-4765.
//! Fake data only.

#[path = "../../../tests/integration/tests/support/retention_delete.rs"]
mod records;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_core::api::{Settings, TestControl};
use laftly_portals::api::{CookieJar, Realm, csrf_token, start_session};
use laftly_privacy::api::{DELETE_CONFIRMATION, NewContact, Vault, store_contact};
use laftly_server::homeowner_portal::HomeownerVerify;
use laftly_server::{RouterParts, build_router, webhooks};
use records::{confirmed, counts, fault, rechecks, seed};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;
const HER: (&str, &str) = ("+19285550142", "12 Test St");
const OTHER: (&str, &str) = ("+19285550143", "34 Sample Rd");
const CODE: &str = "123456";

/// Fake Verify with an observed send, rather than timing the spawned route.
#[derive(Clone, Default)]
struct FakeVerify {
    sends: Arc<AtomicUsize>,
}
impl FakeVerify {
    /// Wait for the adapter's send to have been called.
    async fn sent(&self, n: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while self.sends.load(Ordering::SeqCst) < n {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("Verify send");
    }
}
impl VerifyAdapter for FakeVerify {
    /// Send a fake challenge.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok("VEfake".to_owned())
    }
    /// Verify only the synthetic test code.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == CODE)
    }
}

/// Response status, body and redirect location.
struct Reply {
    status: u16,
    text: String,
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn vault_key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn pairs() -> Vec<(String, String)> {
    let fixed = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("LAFTLY_PUBLIC_BASE_URL", "https://laftly.example"),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-0001",
        ),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
        ("LAFTLY_TWILIO_BASE_URL", "http://127.0.0.1:1"),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", "http://127.0.0.1:1"),
    ];
    let mut pairs: Vec<(String, String)> = fixed
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    pairs.push(("VAULT_KEY".to_owned(), vault_key(0x51)));
    pairs.push(("VAULT_INDEX_KEY".to_owned(), vault_key(0x52)));
    pairs
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(vault_key(b));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x51), &key(0x52), &url).expect("vault")
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn app(pool: &PgPool, verify: &FakeVerify) -> Router {
    let pairs = pairs();
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs.clone()).expect("test control");
    let hooks = webhooks(&settings, pool.clone(), pairs).expect("hooks");
    assert!(hooks.is_some(), "the webhooks are configured");
    let parts = RouterParts::from((hooks, None, None, None))
        .with_homeowner_verify(Some(HomeownerVerify::new(verify.clone())));
    build_router(pool.clone(), control.router(), parts)
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
async fn contact(pool: &PgPool, (phone, address): (&str, &str)) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        address: Some(SecretString::from(address.to_owned())),
        ..NewContact::default()
    };
    store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact")
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
async fn session(pool: &PgPool, (realm, actor): (Realm, Uuid), life: SignedDuration) -> CookieJar {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now() - SignedDuration::from_hours(1);
    start_session(&mut db, CookieJar::new(), (realm, actor), life, now)
        .await
        .expect("session")
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn request(path: &str, jar: &CookieJar, form: Option<&str>) -> Request<Body> {
    let cookie: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let builder = Request::builder()
        .uri(path)
        .header(header::HOST, "laftly.example")
        .header(header::COOKIE, cookie.join("; "))
        .header("sec-fetch-site", "same-origin");
    let request = match form {
        None => builder.method("GET").body(Body::empty()),
        Some(form) => {
            let token = csrf_token(jar).unwrap_or_default();
            builder
                .method("POST")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("csrf={token}{form}")))
        }
    };
    request.expect("request")
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
async fn call(app: &Router, path: &str, jar: &CookieJar, how: Option<&str>) -> Reply {
    let sent = request(path, jar, how);
    let response = app.clone().oneshot(sent).await.expect("answer");
    let (parts, body) = response.into_parts();
    let cache = parts
        .headers
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok());
    assert_eq!(cache, Some("no-store"), "{path} is no-store (SEC-034)");
    let location = parts
        .headers
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok());
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        text: format!(
            "{}{}",
            String::from_utf8_lossy(&bytes),
            location.unwrap_or_default()
        ),
    }
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
async fn her_jar(pool: &PgPool, contact: Uuid) -> CookieJar {
    let day = SignedDuration::from_hours(24);
    session(pool, (Realm::Homeowner, contact), day).await
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
fn request_id(page: &str) -> String {
    let (_, rest) = page
        .split_once("name=\"request\" value=\"")
        .expect("a request ID");
    rest.split('"').next().expect("ID").to_owned()
}

/// Fixture or driver adapted from `homeowner_portal_route.rs`.
async fn open(app: &Router, jar: &CookieJar, kind: &str) -> String {
    let form = format!("&kind={kind}");
    let page = call(app, "/h/my-data/request", jar, Some(&form)).await;
    assert_eq!(page.status, 200, "the code step");
    assert!(page.text.contains("action=\"/h/my-data/code\""));
    assert!(page.text.contains("action=\"/h/my-data/resend\""));
    request_id(&page.text)
}

/// A pool whose routes run as the migrated app role.
async fn app_pool(pool: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .after_connect(|db, _| {
            Box::pin(async move {
                sqlx::query!("SET ROLE laftly_app").execute(db).await?;
                Ok(())
            })
        })
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app pool")
}

/// Submit the real Verify-checked deletion route.
async fn confirm(app: &Router, jar: &CookieJar, id: &str, code: &str) -> Reply {
    let form = format!("&kind=delete&request={id}&code={code}");
    call(app, "/h/my-data/code", jar, Some(&form)).await
}

/// Valid deletion removes both old request inventories, not another homeowner's or consent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r02_delete_removes_answers_and_properties(pool: PgPool) {
    let pool = app_pool(&pool).await;
    let verify = FakeVerify::default();
    let app = app(&pool, &verify);
    let her = contact(&pool, HER).await;
    let other = contact(&pool, OTHER).await;
    seed(&pool, her).await;
    // Second closed request needs a distinct opening time only; first is already closed.
    seed(&pool, her).await;
    seed(&pool, other).await;
    let before = counts(&pool, her).await;
    let control = counts(&pool, other).await;
    assert!(before.0 > 0 && before.1 == 2 && before.2 == 2);
    let jar = her_jar(&pool, her).await;
    let id = open(&app, &jar, "delete").await;
    verify.sent(1).await;
    let wrong = confirm(&app, &jar, &id, "654321").await;
    assert_eq!(wrong.status, 400);
    assert_eq!(counts(&pool, her).await, before);
    let done = confirm(&app, &jar, &id, CODE).await;
    assert_eq!(done.status, 200);
    assert!(done.text.contains(DELETE_CONFIRMATION));
    let _repeat = confirm(&app, &jar, &id, CODE).await;
    assert_eq!(confirmed(&pool, her).await, 1);
    assert_eq!(counts(&pool, other).await, control);
    assert_eq!(counts(&pool, her).await, (0, 0, before.2));
}
/// Read the answer count from a fresh authenticated download, without logging its contents.
async fn downloaded_answers(app: &Router, pool: &PgPool, contact: Uuid) -> usize {
    let jar = her_jar(pool, contact).await;
    let reply = call(app, "/h/my-data", &jar, None).await;
    assert_eq!(reply.status, 200);
    let data: serde_json::Value = serde_json::from_str(&reply.text).expect("download JSON");
    data["answers"].as_array().expect("answers").len()
}

/// Old answers should not be reconstructed by a new authorized download after deletion.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r02_download_excludes_deleted_answers(pool: PgPool) {
    let pool = app_pool(&pool).await;
    let verify = FakeVerify::default();
    let app = app(&pool, &verify);
    let her = contact(&pool, HER).await;
    seed(&pool, her).await;
    assert!(downloaded_answers(&app, &pool, her).await > 0);
    let jar = her_jar(&pool, her).await;
    let id = open(&app, &jar, "delete").await;
    verify.sent(1).await;
    assert_eq!(confirm(&app, &jar, &id, CODE).await.status, 200);
    assert_eq!(downloaded_answers(&app, &pool, her).await, 0);
}

/// Failed deletion must roll back its confirmation audit and prior changes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r02_fault_rolls_back_confirmation(pool: PgPool) {
    let workers = app_pool(&pool).await;
    let verify = FakeVerify::default();
    let app = app(&workers, &verify);
    let her = contact(&workers, HER).await;
    seed(&workers, her).await;
    let before = counts(&workers, her).await;
    let jar = her_jar(&workers, her).await;
    let id = open(&app, &jar, "delete").await;
    verify.sent(1).await;
    fault(&pool).await;
    let done = confirm(&app, &jar, &id, CODE).await;
    assert_ne!(done.status, 200);
    assert_eq!(confirmed(&workers, her).await, 0);
    assert_eq!(counts(&workers, her).await, before);
    let home = call(&app, "/h", &jar, None).await;
    assert!(home.text.contains(HER.1));
}

/// Rechecks delete only the held snapshot, even if a new request was opened before release.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn held_intake_rows_are_deleted_after_release_without_touching_new_rows(pool: PgPool) {
    use laftly_privacy::api::{HoldSource, place_hold, release_hold};
    let workers = app_pool(&pool).await;
    let her = contact(&workers, HER).await;
    let (_, job) = seed(&workers, her).await;
    let before = counts(&workers, her).await;
    let mut db = workers.acquire().await.expect("db");
    let hold = Uuid::new_v4();
    let now = Timestamp::now();
    place_hold(&mut db, HoldSource::Complaint, hold, job, now)
        .await
        .expect("hold");
    laftly_portals::api::delete_her_data(&mut db, her)
        .await
        .expect("delete");
    assert_eq!(counts(&workers, her).await, before);
    seed(&workers, her).await;
    release_hold(&mut db, HoldSource::Complaint, hold, job, now)
        .await
        .expect("release");
    let tasks = rechecks(&pool).await;
    assert_eq!(tasks.len(), 2);
    for (id, payload) in tasks {
        let task = laftly_core::api::Claimed {
            id,
            payload,
            kind: laftly_intake::api::REQUEST_PURGE_KIND.to_owned(),
            attempts: 1,
        };
        laftly_intake::api::run_request_purge_at(
            workers.clone(),
            task,
            now + SignedDuration::from_hours(25),
        )
        .await
        .expect("recheck");
    }
    assert_eq!(
        counts(&workers, her).await,
        (before.0, before.1, 2 * before.2)
    );
}
