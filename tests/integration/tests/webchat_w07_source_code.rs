//! CR-WEBCHAT W07_SOURCE_CODE; INT-047, BIZ-053, PRIV-001, TD-INT-09; D-457. Fake data only.
//! Tests-first against main 3cb8aef; no implementation changes.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::Timestamp;
use laftly_intake::api::rules::Settings;
use laftly_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, check_code, send_code_pooled,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::{PgConnection, PgPool, types::Uuid};
use std::sync::atomic::{AtomicUsize, Ordering};

const RIGHT: &str = "246810";
const A: &str = "928-555-0121";

/// Recording Verify stand-in; no network.
#[derive(Default)]
struct Verify {
    sends: AtomicUsize,
    checks: AtomicUsize,
    fail_send: bool,
    fail_check: bool,
}
impl CodeStep for Verify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Record a send, optionally failing definitively.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        if self.fail_send {
            Err(ChatError::CodeStep)
        } else {
            Ok(())
        }
    }
    /// Record a check, independent of the local challenge lifetime.
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        if self.fail_check {
            Err(ChatError::CodeStep)
        } else {
            Ok(code == RIGHT)
        }
    }
}
/// Fixed fixture secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key")
}
/// Fixed synthetic session key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("{:032x}", 0xabc0 + u32::from(n)))
}
/// The existing vault fixture with fake keys.
fn vault() -> Vault {
    let k = |b| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    Vault::new(
        &k(0x31),
        &k(0x32),
        &SecretString::from("postgres://laftly_app@db.invalid/laftly"),
    )
    .expect("vault")
}

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
};
use laftly_core::api::Environment;
use laftly_intake::api::{RawReply, chat_raw_message};
use laftly_privacy::api::{CommonWords, Known, NameMemory, scrub};
use laftly_site::api::{ChatClientIp, ChatCsrf, ChatKeys, ChatRead, chat_routes};
use secrecy::ExposeSecret;
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

/// Recorder at the actual site's composition seam; all effects are real intake calls.
#[derive(Default)]
struct Calls {
    reads: Mutex<Vec<usize>>,
    code: Verify,
}
struct Keys {
    secret: SecretString,
    vault: Vault,
    calls: Arc<Calls>,
}
impl ChatKeys for Keys {
    /// Fixture secret.
    fn secret(&self) -> &SecretString {
        &self.secret
    }
    /// Delegate to real intake send with recorded Verify.
    async fn send(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (number, _): (&SecretString, Option<std::net::IpAddr>),
        now: Timestamp,
    ) -> Result<bool, ChatError> {
        send_code_pooled(pool, (&self.vault, &self.calls.code), key, number, now).await
    }
    /// Delegate to real intake check.
    async fn check(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        typed: (&SecretString, &str),
        at: (ChatSettings, Timestamp),
    ) -> Result<Checked, ChatError> {
        check_code(
            db,
            (&self.secret, &self.vault, &self.calls.code),
            key,
            typed,
            at,
        )
        .await
    }
    /// Record raw length only; use the real empty-context scrub as on pre-code messages.
    async fn read(
        &self,
        _: &mut PgConnection,
        _: &SecretString,
        raw: &SecretString,
    ) -> Result<ChatRead, ChatError> {
        self.calls
            .reads
            .lock()
            .expect("reads")
            .push(raw.expose_secret().chars().count());
        Ok(ChatRead {
            words: scrubbed(raw.expose_secret()),
            go_on: true,
        })
    }
    /// Drive the actual raw chat service, not a fake answer.
    async fn turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        (msg, raw): (&ChatIn<'_>, &SecretString),
        settings: Settings,
    ) -> Result<ChatAnswer, ChatError> {
        chat_raw_message(
            db,
            (&self.secret, key),
            (
                msg,
                (
                    RawReply {
                        raw,
                        vault: &self.vault,
                    },
                    &[],
                ),
            ),
            settings,
        )
        .await
    }
}
/// Empty-context scrub used by the server before verification.
fn scrubbed(raw: &str) -> String {
    scrub(
        raw,
        &Known {
            common: &CommonWords::default(),
            vault_name: None,
        },
        &mut NameMemory::default(),
    )
    .as_str()
    .to_owned()
}
/// Actual site router; server guard is not linked by this integration crate.
fn router(pool: &PgPool, calls: Arc<Calls>) -> Router {
    chat_routes(
        pool.clone(),
        (Environment::Dev, Settings::default()),
        (
            scrubbed,
            Some(Keys {
                secret: secret(),
                vault: vault(),
                calls,
            }),
        ),
    )
}
/// URL-encode bytes, including Unicode; no unescaped delimiters.
fn encode(raw: &str) -> String {
    raw.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
/// Posted form with synthetic defaults.
struct Form<'a> {
    key: u8,
    message: Uuid,
    words: &'a str,
    step: &'a str,
    number: &'a str,
    code: &'a str,
    g: &'a str,
    said: &'a str,
    token: &'a str,
    client: u8,
}
impl Default for Form<'_> {
    /// One ordinary first message.
    fn default() -> Self {
        Self {
            key: 1,
            message: Uuid::new_v4(),
            words: "my sink leaks",
            step: "message",
            number: "",
            code: "",
            g: "",
            said: "",
            token: "fake-token",
            client: 1,
        }
    }
}
/// POST to the production site handler after the guard extension boundary.
async fn post(app: &Router, f: Form<'_>) -> (u16, String) {
    let k = key(f.key);
    let message = f.message.to_string();
    let fields = [
        ("chat", k.expose_secret()),
        ("message", &message),
        ("words", f.words),
        ("step", f.step),
        ("number", f.number),
        ("code", f.code),
        ("g", f.g),
        ("said", f.said),
        ("csrf", f.token),
    ];
    let body = fields
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let mut req = Request::post("/request")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    req.extensions_mut().insert(ChatCsrf(f.token.to_owned()));
    req.extensions_mut()
        .insert(ChatClientIp(IpAddr::V4(Ipv4Addr::new(
            198, 51, 100, f.client,
        ))));
    let r = app.clone().oneshot(req).await.expect("response");
    let status = r.status().as_u16();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("html"))
}
/// Complete ordinary verification through the real site's forms.
async fn verified(app: &Router, token: &str, g: &str) {
    for step in ["message", "number", "code"] {
        let (status, _) = post(
            app,
            Form {
                step,
                number: A,
                code: RIGHT,
                token,
                g,
                ..Form::default()
            },
        )
        .await;
        assert_eq!(status, 200);
    }
}

use laftly_intake::api::requests_by_source;
/// Submit g only in its own form field, then verify through the actual route.
async fn source_case(pool: PgPool, g: &str) {
    let calls = Arc::new(Calls::default());
    let app = router(&pool, calls);
    verified(&app, "fake-token", g).await;
    let mut db = pool.acquire().await.expect("db");
    let s: String = sqlx::query_scalar("SELECT request_source FROM intake.web_chat_session")
        .fetch_one(&mut *db)
        .await
        .expect("session source");
    let c: String = sqlx::query_scalar("SELECT request_source FROM intake.conversation")
        .fetch_one(&mut *db)
        .await
        .expect("request source");
    let now = Timestamp::now();
    let rows = requests_by_source(
        &mut db,
        (
            now - jiff::SignedDuration::from_hours(1),
            now + jiff::SignedDuration::from_hours(1),
        ),
    )
    .await
    .expect("scorecard");
    assert!(
        s == "web"
            && c == "web"
            && rows.len() == 1
            && rows[0].source == "web"
            && rows[0].requests == 1,
        "unexpected attribution persisted"
    );
}
/// No attribution defaults to web, and text is reserved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_missing_code_control(pool: PgPool) {
    source_case(pool, "").await;
}
/// Invalid reserved token must not become a text origin.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_reserved_text_control(pool: PgPool) {
    source_case(pool, "text").await;
}
/// Contact-shaped g must never be persisted in non-vault attribution.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_contact_shaped_g(pool: PgPool) {
    source_case(pool, "19285550121").await;
}
/// Unknown opaque-looking code is not a configured campaign.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_unknown_opaque_g(pool: PgPool) {
    source_case(pool, "unconfigured-flyer-7").await;
}
// BLOCKED: no public configured campaign registration/lookup seam found in snapshot.
// Add a fixture-created legitimate opaque code, verify via the same form and assert both rows
// and scorecard retain it. Do not substitute a raw syntactically valid string for registration.

// T977 (D-6342): the registered-code case the note above asked for, through the same route and
// the real scorecard, plus revocation, echo and identifying-creation checks.
use laftly_businesses::api::register_source_code;

/// The two stored sources and the scorecard rows after one verified chat.
async fn recorded(pool: &PgPool) -> (String, String, Vec<(String, i64)>) {
    let mut db = pool.acquire().await.expect("db");
    let s: String = sqlx::query_scalar("SELECT request_source FROM intake.web_chat_session")
        .fetch_one(&mut *db)
        .await
        .expect("session source");
    let c: String = sqlx::query_scalar("SELECT request_source FROM intake.conversation")
        .fetch_one(&mut *db)
        .await
        .expect("request source");
    let now = Timestamp::now();
    let hour = jiff::SignedDuration::from_hours(1);
    let rows = requests_by_source(&mut db, (now - hour, now + hour))
        .await
        .expect("scorecard");
    let rows = rows.into_iter().map(|r| (r.source, r.requests)).collect();
    (s, c, rows)
}

/// A generated, registered, active code typed in any case is kept as stored in both rows and
/// counted under it by the real scorecard.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_registered_code_is_recorded_and_counted(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("register");
    drop(db);
    let app = router(&pool, Arc::new(Calls::default()));
    verified(&app, "fake-token", &code.to_ascii_uppercase()).await;
    let (s, c, rows) = recorded(&pool).await;
    assert_eq!((s.as_str(), c.as_str()), (code.as_str(), code.as_str()));
    assert_eq!(rows, vec![(code, 1)]);
}

/// A code retired after the chat started is not carried into the request it opens.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_code_retired_before_the_request_falls_back_to_web(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("register");
    let app = router(&pool, Arc::new(Calls::default()));
    let first = Form {
        g: &code,
        ..Form::default()
    };
    assert_eq!(post(&app, first).await.0, 200);
    sqlx::query("UPDATE businesses.source_code SET active = false WHERE code = $1")
        .bind(&code)
        .execute(&mut *db)
        .await
        .expect("retire");
    drop(db);
    verified(&app, "fake-token", &code).await;
    let (_, c, rows) = recorded(&pool).await;
    assert_eq!(c, "web");
    assert_eq!(rows, vec![("web".to_owned(), 1)]);
}

/// The page never echoes an unregistered value in its hidden `g` field, and does echo a
/// registered one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_page_carries_only_a_registered_code(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("register");
    drop(db);
    let app = router(&pool, Arc::new(Calls::default()));
    for raw in ["19285550121", "unconfigured-flyer-7"] {
        let req = Request::get(format!("/request?g={raw}"))
            .body(Body::empty())
            .expect("get");
        let r = app.clone().oneshot(req).await.expect("response");
        let html = to_bytes(r.into_body(), 1 << 20).await.expect("body");
        let html = String::from_utf8(html.to_vec()).expect("html");
        assert!(
            !html.contains(raw) && html.contains(r#"name="g" value="""#),
            "{raw} echoed"
        );
        let (status, html) = post(
            &app,
            Form {
                g: raw,
                ..Form::default()
            },
        )
        .await;
        assert!(status == 200 && !html.contains(raw), "{raw} echoed on post");
    }
    let (_, html) = post(
        &app,
        Form {
            g: &code,
            ..Form::default()
        },
    )
    .await;
    assert!(html.contains(&format!(r#"name="g" value="{code}""#)));
}

/// Registration generates an opaque code, and the registry refuses an identifying or reserved
/// value however it is inserted.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_registry_refuses_identifying_codes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("register");
    let tail = code.strip_prefix("g-").expect("prefix");
    assert!(
        tail.len() == 12 && tail.chars().all(|c| "bcdfghjkmnpqrstv".contains(c)),
        "{code}"
    );
    let insert = "INSERT INTO businesses.source_code (code, created_at) VALUES ($1, now())";
    for bad in [
        "19285550121",
        "928-555-0121",
        "text",
        "web",
        "Jane Doe",
        "a@example.com",
    ] {
        let refused = sqlx::query(insert).bind(bad).execute(&mut *db).await;
        assert!(refused.is_err(), "{bad} registered");
    }
    let ok = sqlx::query(insert).bind("flyer-8").execute(&mut *db).await;
    assert!(ok.is_ok(), "the control code was refused");
}

/// D-7197, D-7204 (SEC-042, W06): an oversized message with a registered `g` is refused before
/// any registry read (it does not wait on a locked registry) and carries no `g`; the control, a
/// box-legal message, does wait on the lock, so the probe can fail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w07_oversized_post_does_no_registry_lookup(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("register");
    drop(db);
    let app = router(&pool, Arc::new(Calls::default()));
    let mut lock = pool.begin().await.expect("tx");
    sqlx::query("LOCK TABLE businesses.source_code IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .expect("lock");
    let long = "a".repeat(1_001);
    let oversized = Form {
        g: &code,
        words: &long,
        ..Form::default()
    };
    let wait = std::time::Duration::from_secs(2);
    let refused = tokio::time::timeout(wait, post(&app, oversized)).await;
    let (status, html) = refused.expect("oversized post waited on the registry");
    assert!(status == 200 && !html.contains(&code), "g carried");
    assert!(html.contains(r#"name="g" value="""#));
    let control = Form {
        g: &code,
        ..Form::default()
    };
    let waited = tokio::time::timeout(wait, post(&app, control)).await;
    assert!(waited.is_err(), "the control did not read the registry");
    lock.rollback().await.expect("unlock");
}
