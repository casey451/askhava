//! CR-WEBCHAT W06_FIELD_LIMITS; WEB-006, A11Y-030, TD-AI-10; D-4098, D-3189. Fake data only.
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

/// Count only with a fixed SQL literal.
async fn count(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}
/// Durable failure invariant.
async fn no_effects(db: &mut PgConnection) {
    for sql in [
        "SELECT count(*) FROM intake.conversation",
        "SELECT count(*) FROM intake.consent_record",
        "SELECT count(*) FROM messaging.outbox",
        "SELECT count(*) FROM intake.web_chat_session WHERE verified_at IS NOT NULL",
    ] {
        assert_eq!(count(db, sql).await, 0, "unexpected effect");
    }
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

/// Count scrub invocations without retaining raw words.
fn reads(c: &Calls) -> usize {
    c.reads.lock().expect("reads").len()
}

/// Exact character boundary, with multi-byte Unicode in a separate case.
async fn boundary(pool: PgPool, words: &str) {
    assert_eq!(words.chars().count(), 1000);
    let calls = Arc::new(Calls::default());
    let app = router(&pool, calls.clone());
    assert_eq!(
        post(
            &app,
            Form {
                words,
                ..Form::default()
            }
        )
        .await
        .0,
        200
    );
    assert_eq!(calls.reads.lock().expect("reads").as_slice(), &[1000]);
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM intake.web_chat_session").await,
        1
    );
    no_effects(&mut db).await;
}
/// ASCII limit remains usable.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_ascii_boundary(pool: PgPool) {
    boundary(pool, &"sink ".repeat(200)).await;
}
/// Character count, not UTF-8 or encoded bytes, controls words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_unicode_boundary(pool: PgPool) {
    boundary(pool, &"café ".repeat(200)).await;
}
/// Reject oversized meaningful words before any scrub or persistent session work.
async fn oversized(pool: PgPool, words: &str) {
    assert!(words.chars().count() > 1000 && encode(words).len() < 60 * 1024);
    let calls = Arc::new(Calls::default());
    let app = router(&pool, calls.clone());
    let _reply = post(
        &app,
        Form {
            words,
            ..Form::default()
        },
    )
    .await;
    let mut db = pool.acquire().await.expect("db");
    no_effects(&mut db).await;
    let rows = count(&mut db, "SELECT count(*) FROM intake.web_chat_session").await;
    assert!(
        reads(&calls) == 0 && rows == 0,
        "oversize reached scrub or storage"
    );
}
/// One over the advertised limit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_ascii_one_over(pool: PgPool) {
    oversized(pool, &format!("{}x", "sink ".repeat(200))).await;
}
/// One Unicode character over the limit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_unicode_one_over(pool: PgPool) {
    oversized(pool, &format!("{}é", "café ".repeat(200))).await;
}
/// Larger but still below the independent encoded body cap.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_large_below_body_cap(pool: PgPool) {
    oversized(pool, &"sink ".repeat(1600)).await;
}
/// Transcript carries only its recent lines, not the early marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w06_transcript_output_bounded(pool: PgPool) {
    let calls = Arc::new(Calls::default());
    let app = router(&pool, calls);
    let said = format!("you earlymarker\n{}", "you recent words\n".repeat(100));
    let (status, html) = post(
        &app,
        Form {
            said: &said,
            ..Form::default()
        },
    )
    .await;
    assert!(status < 500);
    assert!(!html.contains("earlymarker"));
    let list = html
        .split("<ol>")
        .nth(1)
        .and_then(|s| s.split("</ol>").next())
        .unwrap_or("");
    assert!(list.matches("recent words").count() <= 20);
}
// BLOCKED: output truncation cannot establish bounded pre-truncation allocation; need a parser seam or allocation instrumentation.
// BLOCKED: independent 64 KiB cap resides in server guard; preserve app/server/tests/web_chat_route.rs controls there.
