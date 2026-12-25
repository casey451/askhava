//! CR-WEBCHAT W04_BEARER_BINDING; SEC-042, SEC-048, TD-SEC-72; D-3882, D-4174. Fake data only.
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

use laftly_messaging::api::{SendWindow, send_window};
use laftly_portals::api::{CookieJar, csrf_matches, csrf_token, ensure_pre_session};
/// Two genuinely independent pre-session cookie proofs (guard unit boundary only).
fn tokens() -> (String, String) {
    let a = ensure_pre_session(CookieJar::new()).expect("jar A");
    let b = ensure_pre_session(CookieJar::new()).expect("jar B");
    let ta = csrf_token(&a).expect("token A");
    let tb = csrf_token(&b).expect("token B");
    assert!(csrf_matches(&a, &ta) && csrf_matches(&b, &tb) && !csrf_matches(&b, &ta));
    (ta, tb)
}
/// Observe the synthetic contact's suppression state, not its number.
async fn opted(pool: &PgPool) -> bool {
    let mut db = pool.acquire().await.expect("db");
    let c = laftly_intake::api::chat_contact(&mut db, &key(1))
        .await
        .expect("contact")
        .expect("verified");
    send_window(&mut db, &vault(), c, Timestamp::now())
        .await
        .expect("window")
        == SendWindow::OptedOut
}
/// Same-browser STOP remains effective.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w04_same_browser_control(pool: PgPool) {
    let (a, _) = tokens();
    let app = router(&pool, Arc::new(Calls::default()));
    verified(&app, &a, "").await;
    assert!(!opted(&pool).await);
    let _reply = post(
        &app,
        Form {
            token: &a,
            words: "STOP",
            ..Form::default()
        },
    )
    .await;
    assert!(opted(&pool).await);
}
/// Unknown bearer cannot act on A's existing request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w04_unknown_bearer_control(pool: PgPool) {
    let (a, b) = tokens();
    let app = router(&pool, Arc::new(Calls::default()));
    verified(&app, &a, "").await;
    let _reply = post(
        &app,
        Form {
            key: 9,
            token: &b,
            words: "STOP",
            ..Form::default()
        },
    )
    .await;
    assert!(!opted(&pool).await);
}
/// A different browser's own valid proof must not authorize A's bearer (site-seam diagnostic).
// BLOCKED: full assembled server guard is not a dependency of this integration crate.
// If ownership is enforced in the server guard, move this vector to app/server/tests/web_chat_route.rs.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w04_other_browser_cannot_opt_out(pool: PgPool) {
    let (a, b) = tokens();
    let app = router(&pool, Arc::new(Calls::default()));
    verified(&app, &a, "").await;
    let _reply = post(
        &app,
        Form {
            token: &b,
            words: "STOP",
            ..Form::default()
        },
    )
    .await;
    assert!(
        !opted(&pool).await,
        "other browser changed verified contact state"
    );
}
/// Wrong-cookie CSRF is invalid at the actual public cookie verification seam.
#[test]
fn w04_wrong_cookie_proof_control() {
    let _proofs = tokens();
}
// BLOCKED: no approved browser-session expiry duration or route clock seam; add expired-cookie/bearer test after ruling.
