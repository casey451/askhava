//! T870; TD-PRIV-15, PRIV-031, SEC-046; D-5972, D-5399, D-6145. Fake data only.
//! Real signed-in download and verified copy through the composition root, PostgreSQL and vault.
//! T862 provides the sealed conversation address and the audited own-record read.
use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_core::api::{Settings, TestControl};
use askhava_intake::api::rules::{Inbound, Settings as IntakeSettings};
use askhava_intake::api::{JobStart, Opened, TextIn, begin_job, close_from_page, receive_text};
use askhava_portals::api::{CookieJar, HeldItem, Realm, Section, csrf_token, start_session};
use askhava_privacy::api::{
    InboundWords, NewContact, UpdateAddress, Vault, read_inbound_for, store_contact,
    store_shared_email, store_update_address,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

/// Compile the composition root in place, matching data_request_opted_out.rs.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the router is used here")]
mod server;
use server::homeowner_portal::HomeownerVerify;
use server::*;

const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const OWN: &str = "zelda@example.com";
const OTHER: &str = "sam@example.com";
const WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &["stop"],
    help: &["help"],
    start: &["start"],
};

/// Local Verify stand-in; no vendor or asynchronous timing assumptions.
#[derive(Clone)]
struct FakeVerify;
impl VerifyAdapter for FakeVerify {
    /// Return a successful fake send.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        Ok("VEfake".to_owned())
    }
    /// Accept only the fixture's code.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == "123456")
    }
}

/// Fake key encoding.
fn vault_key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

/// The vault the router's webhooks build from [`pairs`].
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(vault_key(b));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x51), &key(0x52), &url).expect("vault")
}

/// Fake ID key.
fn secret() -> SecretString {
    SecretString::from(SECRET.to_owned())
}

/// Dev settings with the Twilio webhooks configured from fake values.
fn pairs() -> Vec<(String, String)> {
    let fixed = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("ASKHAVA_PUBLIC_BASE_URL", "https://askhava.example"),
        ("ASKHAVA_ID_SECRET", SECRET),
        (
            "ASKHAVA_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_MASKED_POOL_SIZE", "1"),
        ("ASKHAVA_MASKED_NUMBERS", "+15005550100"),
        ("ASKHAVA_TWILIO_BASE_URL", "http://127.0.0.1:1"),
        ("ASKHAVA_TWILIO_VERIFY_BASE_URL", "http://127.0.0.1:1"),
        ("VAULT_KEY", &vault_key(0x51)),
        ("VAULT_INDEX_KEY", &vault_key(0x52)),
    ];
    fixed
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// The assembled router with the webhooks and `verify` as its homeowner Verify part.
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

/// Store a contact through the vault and open a genuine text request.
async fn homeowner(db: &mut PgConnection, phone: &str) -> (Uuid, Uuid) {
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    (contact, open(db, contact).await)
}

/// Open a text request using the established intake API.
async fn open(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words: "my kitchen sink is leaking under the cabinet",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: Timestamp::now(),
    };
    receive_text(db, &secret(), &text, IntakeSettings::default())
        .await
        .expect("text")
        .conversation
        .expect("request")
}

/// Finish one request through the quote-page close service before opening another.
async fn second_request(db: &mut PgConnection, contact: Uuid, request: Uuid) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: "my kitchen sink is leaking",
        emergency: false,
        trade: "plumbing",
        at: Timestamp::now(),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("new job")
    };
    assert!(
        close_from_page(db, job, Timestamp::now())
            .await
            .expect("close")
    );
    let second = open(db, contact).await;
    assert_ne!(second, request);
    second
}

/// Capture through the same public inbound reader as the text and chat entry points.
async fn says(db: &mut PgConnection, contact: Uuid, address: &str) {
    let raw = format!("my email is {address}");
    read_inbound_for(db, &vault(), contact, &raw, &WORDS)
        .await
        .expect("capture");
}

/// Real session cookie with the selected realm.
async fn jar(pool: &PgPool, realm: Realm, contact: Uuid) -> CookieJar {
    let mut db = pool.acquire().await.expect("db");
    start_session(
        &mut db,
        CookieJar::new(),
        (realm, contact),
        SignedDuration::from_hours(24),
        Timestamp::now(),
    )
    .await
    .expect("session")
}

/// Issue a real route request; POST includes the existing session CSRF token.
async fn call(app: &Router, jar: &CookieJar, path: &str, form: Option<&str>) -> (u16, String) {
    let cookie: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let builder = Request::builder()
        .uri(path)
        .header(header::HOST, "askhava.example")
        .header(header::COOKIE, cookie.join("; "))
        .header("sec-fetch-site", "same-origin");
    let sent = match form {
        Some(form) => builder
            .method("POST")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!(
                "csrf={}&{form}",
                csrf_token(jar).expect("csrf")
            ))),
        None => builder.body(Body::empty()),
    }
    .expect("request");
    let answer = app.clone().oneshot(sent).await.expect("answer");
    let status = answer.status().as_u16();
    let bytes = to_bytes(answer.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("utf8"))
}

/// Parse the real file and pin the seven-section contract without printing contents.
fn file(answer: (u16, String)) -> Value {
    assert_eq!(answer.0, 200);
    let json: Value = serde_json::from_str(&answer.1).expect("JSON download");
    let object = json.as_object().expect("object");
    assert_eq!(object.len(), 7);
    for section in [
        "requests", "quotes", "messages", "consent", "answers", "feedback", "jobs",
    ] {
        assert!(
            object.get(section).is_some_and(Value::is_array),
            "section missing"
        );
    }
    json
}

/// Check the exact plaintext occurrence only in Requests, without logging it.
fn own_once(json: &Value, own: &str, other: &str) {
    let request = json["requests"].as_array().expect("requests");
    let matches = request
        .iter()
        .filter(|item| item["words"].as_str().is_some_and(|w| w.contains(own)))
        .count();
    assert_eq!(matches, 1, "one item");
    let serialized = json.to_string();
    assert_eq!(serialized.matches(own).count(), 1, "one occurrence overall");
    assert!(!serialized.contains(other), "other address absent");
}

/// TD-PRIV-15: two request histories, two homeowners, reciprocal isolation.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn own_conversation_address_once_in_requests(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, first) = homeowner(&mut db, "+19285550111").await;
    second_request(&mut db, her, first).await;
    let (other, _) = homeowner(&mut db, "+19285550122").await;
    says(&mut db, her, OWN).await;
    says(&mut db, other, OTHER).await;
    drop(db);
    let her_jar = jar(&pool, Realm::Homeowner, her).await;
    let other_jar = jar(&pool, Realm::Homeowner, other).await;
    let mine = file(call(&app, &her_jar, "/h/my-data", None).await);
    assert_eq!(mine["requests"].as_array().expect("requests").len(), 3);
    own_once(&mine, OWN, OTHER);
    let audited = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM ops.audit_log a JOIN privacy.conversation_email e ON e.id = a.subject_id
         WHERE e.contact_id = $1 AND a.actor_id = $1 AND a.subject_kind = 'privacy.conversation_email'
         AND a.action = 'vault_read.portals_homeowner.own_record' AND a.field = 'email'"#,
        her
    )
    .fetch_one(&pool)
    .await
    .expect("own read audit");
    assert_eq!(audited, 1, "one proof-bound read for both requests");
    let theirs = file(call(&app, &other_jar, "/h/my-data", None).await);
    own_once(&theirs, OTHER, OWN);
}

/// TD-PRIV-15: absence means no item; quote and pick sources cannot fill it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn no_conversation_address_or_fallback_item(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, _) = homeowner(&mut db, "+19285550133").await;
    let session = jar(&pool, Realm::Homeowner, her).await;
    let before = file(call(&app, &session, "/h/my-data", None).await);
    assert_eq!(before["requests"].as_array().expect("requests").len(), 1);
    let update = UpdateAddress::parse("update@example.com").expect("update");
    store_update_address(&mut db, &vault(), her, &update, Timestamp::now())
        .await
        .expect("update store");
    let shared = SecretString::from("shared@example.com".to_owned());
    store_shared_email(&mut db, &vault(), her, &shared)
        .await
        .expect("shared store");
    let absent = file(call(&app, &session, "/h/my-data", None).await);
    assert!(absent["requests"] == before["requests"], "no fallback item");
    assert!(!absent.to_string().contains("update@example.com"));
    assert!(!absent.to_string().contains("shared@example.com"));
    says(&mut db, her, OWN).await;
    let present = file(call(&app, &session, "/h/my-data", None).await);
    own_once(&present, OWN, OTHER);
    assert!(!present.to_string().contains("update@example.com"));
    assert!(!present.to_string().contains("shared@example.com"));
}

/// TD-PRIV-15: wrong and used code reveal no address; correct copy returns the same own file.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn copy_code_uses_same_own_address(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, _) = homeowner(&mut db, "+19285550144").await;
    says(&mut db, her, OWN).await;
    drop(db);
    let session = jar(&pool, Realm::Homeowner, her).await;
    let (status, page) = call(&app, &session, "/h/my-data/request", Some("kind=copy")).await;
    assert_eq!(status, 200);
    let (_, rest) = page
        .split_once("name=\"request\" value=\"")
        .expect("request ID");
    let id = rest.split('"').next().expect("ID");
    let wrong = format!("kind=copy&request={id}&code=654321");
    let (status, body) = call(&app, &session, "/h/my-data/code", Some(&wrong)).await;
    assert_eq!(status, 400);
    assert!(!body.contains(OWN), "wrong code reveals nothing");
    let right = format!("kind=copy&request={id}&code=123456");
    let json = file(call(&app, &session, "/h/my-data/code", Some(&right)).await);
    own_once(&json, OWN, OTHER);
    let (status, body) = call(&app, &session, "/h/my-data/code", Some(&right)).await;
    assert_eq!(status, 400);
    assert!(!body.contains(OWN), "used code reveals nothing");
}

/// SEC-046: unauthenticated or wrong-realm sessions never get the file.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn signed_out_and_business_realm_reveal_nothing(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, _) = homeowner(&mut db, "+19285550155").await;
    says(&mut db, her, OWN).await;
    drop(db);
    let business = jar(&pool, Realm::Business, her).await;
    for session in [CookieJar::new(), business] {
        let (_, body) = call(&app, &session, "/h/my-data", None).await;
        assert!(!body.contains(OWN), "address refused");
        assert!(serde_json::from_str::<Value>(&body).is_err(), "no file");
    }
}

/// Replacement exposes only the latest conversation address; HeldItem Debug stays redacted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn replacement_and_debug_safe(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, _) = homeowner(&mut db, "+19285550166").await;
    says(&mut db, her, OTHER).await;
    says(&mut db, her, OWN).await;
    drop(db);
    let session = jar(&pool, Realm::Homeowner, her).await;
    own_once(
        &file(call(&app, &session, "/h/my-data", None).await),
        OWN,
        OTHER,
    );
    let item = HeldItem {
        contact: her,
        section: Section::Requests,
        at: Timestamp::now(),
        words: OWN.to_owned(),
    };
    assert!(!format!("{item:?}").contains(OWN), "redacted debug");
}

/// A corrupt conversation ciphertext must fail the export, not silently omit the record.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn own_read_error_is_not_partial_export(pool: PgPool) {
    let app = app(&pool, &FakeVerify);
    let mut db = pool.acquire().await.expect("db");
    let (her, _) = homeowner(&mut db, "+19285550177").await;
    says(&mut db, her, OWN).await;
    let updated = sqlx::query!(
        "UPDATE privacy.conversation_email SET email = $2 WHERE contact_id = $1",
        her,
        &[0_u8; 64][..]
    )
    .execute(&mut *db)
    .await
    .expect("fault");
    assert_eq!(updated.rows_affected(), 1);
    drop(db);
    let session = jar(&pool, Realm::Homeowner, her).await;
    let (status, body) = call(&app, &session, "/h/my-data", None).await;
    assert_eq!(status, 500);
    assert!(!body.contains(OWN));
    assert!(
        serde_json::from_str::<Value>(&body).is_err(),
        "no partial JSON"
    );
}
