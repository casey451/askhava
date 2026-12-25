//! CR-PORTALS P04 (TD-SEC-19) — SEC-040, SEC-043; fake data only: owner sign-in and step-up stay
//! a normal refusal or success on a pool of one (D-6248).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderValue, Request, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{MIGRATOR, brand};
use laftly_portals::api::{
    CookieJar, OwnerAuth, SecondFactor, bootstrap_owner, csrf_token, finish_passkey_registration,
    owner_principal, owner_sign_in, passkey_registration_options,
};
use laftly_server::{RouterParts, build_router};
use rustls::SignatureScheme;
use rustls::crypto::aws_lc_rs::sign::any_ecdsa_type;
use rustls::pki_types::{PrivateKeyDer, PrivateSec1KeyDer};
use secrecy::ExposeSecret;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use totp_rs::Secret;
use tower::ServiceExt;

#[path = "support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const TOKEN: &str = "fake-t651-bootstrap-token-0123456789";
const PASSWORD: &str = "fake t651 owner pass phrase";
const SIGN_IN: &str = "/owner/sign-in";
const STEP_UP: &str = "/owner/step-up";
const PASSKEY: &str = "/owner/sign-in/passkey";
const CRED_ID: [u8; 16] = [0x51; 16];
/// P-256's generator, the public key of the private scalar 1.
const GX: &str = "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296";
const GY: &str = "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";

type Jar = std::collections::BTreeMap<String, String>;

struct World {
    app: Router,
    pool: PgPool,
    secret: Vec<u8>,
    logs: Logs,
    _guard: tracing::subscriber::DefaultGuard,
}

struct Reply {
    status: u16,
    text: String,
    set: Jar,
}

/// The messages and `kind` fields of the log events this test saw.
#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<(String, String)>>>);

#[derive(Default)]
struct Fields(Vec<(String, String)>);

impl tracing::field::Visit for Fields {
    /// Test stand-in implementation.
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0.push((field.name().to_owned(), value.to_owned()));
    }

    /// Test stand-in implementation.
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push((field.name().to_owned(), format!("{value:?}")));
    }
}

impl tracing::Subscriber for Logs {
    /// Test stand-in implementation.
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    /// Test stand-in implementation.
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    /// Test stand-in implementation.
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    /// Test stand-in implementation.
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    /// Test stand-in implementation.
    fn event(&self, event: &tracing::Event<'_>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let get = |name: &str| {
            let found = fields.0.iter().find(|(n, _)| n == name);
            found.map(|(_, v)| v.clone()).unwrap_or_default()
        };
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push((get("message"), get("kind")));
    }

    /// Test stand-in implementation.
    fn enter(&self, _: &tracing::span::Id) {}

    /// Test stand-in implementation.
    fn exit(&self, _: &tracing::span::Id) {}
}

/// How many argon2 password checks ran so far.
fn password_checks(w: &World) -> usize {
    let all = w.logs.0.lock().unwrap_or_else(PoisonError::into_inner);
    all.iter()
        .filter(|(m, _)| m == "owner password checked")
        .count()
}

/// How many `auth_failed` security events were logged so far.
fn auth_failures(w: &World) -> usize {
    let all = w.logs.0.lock().unwrap_or_else(PoisonError::into_inner);
    let failed = |(m, k): &&(String, String)| m == "security event" && k == "auth_failed";
    all.iter().filter(failed).count()
}

/// Test harness helper.
async fn world(pool: &PgPool) -> World {
    let mut db = pool.acquire().await.expect("db");
    let enrolment =
        bootstrap_owner(&mut db, (Some(TOKEN), &vault()), PASSWORD, Timestamp::now()).await;
    let base32 = enrolment.expect("bootstrap").totp_secret;
    let secret = Secret::try_from_base32(base32.expose_secret()).expect("base32");
    let parts = RouterParts::from((None, None, None, None)).with_vault(Some(vault()));
    let logs = Logs::default();
    World {
        app: build_router(pool.clone(), Router::new(), parts),
        pool: pool.clone(),
        secret: secret.as_bytes().to_vec(),
        _guard: tracing::subscriber::set_default(logs.clone()),
        logs,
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

fn portals_jar(jar: &Jar) -> CookieJar {
    let cookies: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(&cookies.join("; ")).expect("cookie");
    headers.insert(header::COOKIE, value);
    CookieJar::from_headers(&headers)
}

/// Test harness helper.
fn v4(n: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, n))
}

/// A same-origin request from `ip` with `jar`'s cookies and their CSRF token before `fields`.
async fn send(
    w: &World,
    (method, path): (&str, &str),
    jar: &Jar,
    fields: &str,
    ip: IpAddr,
) -> Reply {
    let cookies: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let csrf = csrf_token(&portals_jar(jar)).unwrap_or_default();
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "laftly.test")
        .header(header::ORIGIN, "https://laftly.test")
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!("csrf={csrf}{fields}")))
        .expect("request");
    let peer = SocketAddr::new(ip, 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = w.app.clone().oneshot(request).await.expect("response");
    let (parts, body) = response.into_parts();
    let set = parts.headers.get_all(header::SET_COOKIE).iter();
    let set = set.filter_map(|v| v.to_str().ok()?.split(';').next()?.split_once('='));
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
        set: set.map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
    }
}

/// The anonymous browser: the sign-in page's pre-session cookie.
async fn visitor(w: &World) -> Jar {
    send(w, ("GET", SIGN_IN), &Jar::new(), "", v4(1)).await.set
}

/// Test harness helper.
fn relying_party() -> OwnerAuth {
    let domain = brand().domain();
    OwnerAuth::new(domain, &format!("https://{domain}"))
        .expect("relying party")
        .with_vault(Some(std::sync::Arc::new(vault())))
}

/// An owner session started through `portals` at `at` (a TOTP step before any the routes use).
async fn owner_at(w: &World, at: Timestamp) -> Jar {
    let mut db = w.pool.acquire().await.expect("db");
    let code = totp_code(&w.secret, at);
    let factor = (PASSWORD, SecondFactor::Totp(&code));
    let jar = owner_sign_in(&mut db, CookieJar::new(), factor, &relying_party(), at).await;
    let jar = jar.expect("owner signed in");
    jar.iter()
        .map(|c| (c.name().to_owned(), c.value().to_owned()))
        .collect()
}

/// Test harness helper.
fn unhex(text: &str) -> Vec<u8> {
    let byte = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).expect("hex");
    (0..text.len()).step_by(2).map(byte).collect()
}

/// Test harness helper.
fn cbor_head(out: &mut Vec<u8>, major: u8, len: usize) {
    match u8::try_from(len) {
        Ok(n) if n < 24 => out.push(major | n),
        Ok(n) => out.extend([major | 24, n]),
        Err(_) => panic!("short items only"),
    }
}

/// Test harness helper.
fn cbor_text(out: &mut Vec<u8>, text: &str) {
    cbor_head(out, 0x60, text.len());
    out.extend(text.as_bytes());
}

/// Test harness helper.
fn client_data(kind: &str, options: &str) -> Vec<u8> {
    let options: serde_json::Value = serde_json::from_str(options).expect("options");
    let challenge = options["publicKey"]["challenge"]
        .as_str()
        .expect("challenge");
    let origin = format!("https://{}", brand().domain());
    let data = serde_json::json!({"type": kind, "challenge": challenge, "origin": origin});
    data.to_string().into_bytes()
}

/// Test harness helper.
fn rp_hash() -> Vec<u8> {
    Sha256::digest(brand().domain().as_bytes()).to_vec()
}

/// The software authenticator's "none" attestation answer to registration `options`.
fn attestation(options: &str) -> String {
    let mut data = rp_hash();
    data.extend([0x45, 0, 0, 0, 0]);
    data.extend([0; 16]);
    data.extend([0, 16]);
    data.extend(CRED_ID);
    data.extend([0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20]);
    data.extend(unhex(GX));
    data.extend([0x22, 0x58, 0x20]);
    data.extend(unhex(GY));
    let mut object = vec![0xa3];
    cbor_text(&mut object, "fmt");
    cbor_text(&mut object, "none");
    cbor_text(&mut object, "attStmt");
    object.push(0xa0);
    cbor_text(&mut object, "authData");
    cbor_head(&mut object, 0x40, data.len());
    object.extend(data);
    let response = serde_json::json!({
        "attestationObject": B64.encode(object),
        "clientDataJSON": B64.encode(client_data("webauthn.create", options)),
    });
    let id = B64.encode(CRED_ID);
    let answer =
        serde_json::json!({"id": id, "rawId": id, "response": response, "type": "public-key"});
    answer.to_string()
}

/// The software authenticator's assertion for sign-in `options`, its signature spoilt when `bad`.
fn assertion(options: &str, bad: bool) -> String {
    let mut data = rp_hash();
    data.extend([0x05, 0, 0, 0, 1]);
    let client = client_data("webauthn.get", options);
    let mut signed = data.clone();
    signed.extend(Sha256::digest(&client));
    let mut sec1 = vec![0x30, 0x31, 0x02, 0x01, 0x01, 0x04, 0x20];
    sec1.extend([0; 31]);
    sec1.push(1);
    sec1.extend([
        0xa0, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07,
    ]);
    let key = any_ecdsa_type(&PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(sec1))).expect("key");
    if bad {
        signed.push(0);
    }
    let signer = key.choose_scheme(&[SignatureScheme::ECDSA_NISTP256_SHA256]);
    let signature = signer.expect("P-256").sign(&signed).expect("signed");
    let response = serde_json::json!({
        "authenticatorData": B64.encode(data),
        "clientDataJSON": B64.encode(client),
        "signature": B64.encode(signature),
    });
    let id = B64.encode(CRED_ID);
    let answer =
        serde_json::json!({"id": id, "rawId": id, "response": response, "type": "public-key"});
    answer.to_string()
}

/// Registers the software passkey through `portals` on a session started two minutes ago.
async fn register_passkey(w: &World) {
    let at = Timestamp::now() - SignedDuration::from_mins(2);
    let jar = portals_jar(&owner_at(w, at).await);
    let mut db = w.pool.acquire().await.expect("db");
    let owner = owner_principal(&mut db, &jar, at)
        .await
        .expect("read")
        .expect("owner");
    let auth = relying_party();
    let started = passkey_registration_options(&mut db, &owner, (&auth, STEP_UP), at);
    let (challenge, options) = started.await.expect("registration options");
    let answer = attestation(&options);
    let finish = (&auth, challenge, answer.as_str(), STEP_UP);
    let done = finish_passkey_registration(&mut db, &owner, finish, at).await;
    assert_eq!(done, Ok(()), "the software passkey is registered");
}

/// Test harness helper.
fn form_escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A passkey sign-in from `ip`: a challenge from the route, then the right password and the
/// software passkey's answer (spoilt when `bad`).
async fn passkey_sign_in(w: &World, jar: &Jar, ip: IpAddr, bad: bool) -> Reply {
    let issued = send(w, ("POST", PASSKEY), jar, "", ip).await;
    assert_eq!(issued.status, 200, "challenge issuance");
    let issued: serde_json::Value = serde_json::from_str(&issued.text).expect("json");
    let challenge = issued["challenge"].as_str().expect("id");
    let answer = assertion(issued["options"].as_str().expect("options"), bad);
    let fields = format!(
        "&password={}&challenge={challenge}&passkey={}",
        form_escape(PASSWORD),
        form_escape(&answer)
    );
    send(w, ("POST", SIGN_IN), jar, &fields, ip).await
}

/// Reconnect to the SQLx-created database with an intentionally bounded pool (SEC-040/043).
async fn small(pool: &PgPool, max: u32) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(max)
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("small pool")
}
/// SEC-040: malformed signed assertion is a normal audited refusal, not an internal failure.
async fn bad_assertion(pool: PgPool, max: u32) {
    let bounded = small(&pool, max).await;
    let w = world(&bounded).await;
    register_passkey(&w).await;
    let jar = visitor(&w).await;
    let before = auth_failures(&w);
    let checked = password_checks(&w);
    let reply = passkey_sign_in(&w, &jar, v4(50), true).await;
    assert_eq!(reply.status, 401);
    assert!(!reply.set.contains_key("__Host-laftly-session"));
    assert_eq!(auth_failures(&w), before + 1);
    assert_eq!(password_checks(&w), checked);
}
/// SEC-043: valid TOTP step-up succeeds and does not end the session.
async fn good_step(pool: PgPool, max: u32) {
    let bounded = small(&pool, max).await;
    let w = world(&bounded).await;
    let jar = owner_at(&w, Timestamp::now() - SignedDuration::from_mins(2)).await;
    let right = format!("&code={}", totp_code(&w.secret, Timestamp::now()));
    let before = auth_failures(&w);
    let reply = send(&w, ("POST", STEP_UP), &jar, &right, v4(20)).await;
    assert_eq!(reply.status, 200);
    assert!(reply.text.contains("For the next 5 minutes"));
    assert!(
        !reply
            .set
            .get("__Host-laftly-session")
            .is_some_and(String::is_empty)
    );
    assert_eq!(auth_failures(&w), before);
    let after = send(&w, ("GET", STEP_UP), &jar, "", v4(20)).await;
    assert_eq!(after.status, 200);
}
/// SEC-040: max-one invalid passkey.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p04_one_invalid_passkey(pool: PgPool) {
    bad_assertion(pool, 1).await;
}
/// SEC-043: max-one valid step-up.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p04_one_totp_step_up(pool: PgPool) {
    good_step(pool, 1).await;
}
/// SEC-040: uncongested baseline.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p04_four_invalid_passkey(pool: PgPool) {
    bad_assertion(pool, 4).await;
}
/// SEC-043: uncongested baseline.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p04_four_totp_step_up(pool: PgPool) {
    good_step(pool, 4).await;
}
// BLOCKED: a deterministic two-request saturation barrier at the first internal acquisition
// is not exposed by owner_passkey_sign_in or owner step_up. Do not use a sleep race.

/// L-0163: an IP or account limiter refusal answers from the cached passkey flag and
/// matches the wrong-password page byte for byte. `owner_o01_csv_export.rs` holds the lock case.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l0163_limiter_refusal_matches_the_wrong_password_page(pool: PgPool) {
    clear_of_the_hour().await;
    let bounded = small(&pool, 2).await;
    let w = world(&bounded).await;
    register_passkey(&w).await;
    let jar = visitor(&w).await;
    let wrong = "&password=wrong-password&code=000000";
    let control = send(&w, ("POST", SIGN_IN), &jar, wrong, v4(1)).await;
    assert_eq!(control.status, 401);
    assert!(
        control.text.contains("Use a passkey"),
        "the control shows the registered passkey"
    );
    let limited = v4(2);
    for _ in 0..5 {
        let reply = send(&w, ("POST", SIGN_IN), &jar, wrong, limited).await;
        assert_eq!(reply.status, 401);
    }
    for n in 0..14u8 {
        let reply = send(&w, ("POST", SIGN_IN), &jar, wrong, v4(3 + n / 4)).await;
        assert_eq!(reply.status, 401);
    }
    let ip_refusal = send(&w, ("POST", SIGN_IN), &jar, wrong, limited).await;
    assert_eq!(ip_refusal.status, 401);
    assert_eq!(ip_refusal.text, control.text);
    let account_refusal = send(&w, ("POST", SIGN_IN), &jar, wrong, v4(9)).await;
    assert_eq!(account_refusal.status, 401);
    assert_eq!(account_refusal.text, control.text);
}

/// L-0155 (OPS-003): an owner press gives its connection back before the page shown after it takes
/// one, so on a pool of one a refused change is still its 400 and a saved one its 200.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l0155_a_press_and_its_page_share_one_connection(pool: PgPool) {
    let bounded = small(&pool, 1).await;
    let w = world(&bounded).await;
    let owner = owner_at(&w, Timestamp::now()).await;
    let press = uuid_like(7);
    let presses = [
        (
            "/owner/call-homeowner",
            format!("&alert={}&press={press}", uuid_like(1)),
            400,
        ),
        (
            "/owner/stripe-answer",
            "&answered_on=never&reference=fake-ref-1&allows=no".to_owned(),
            400,
        ),
        (
            "/owner/stripe-answer",
            "&answered_on=2026-11-02&reference=fake-ref-1&allows=no".to_owned(),
            200,
        ),
        ("/owner/safety-call", "&to=on".to_owned(), 400),
        ("/owner/spanish-conversations", "&to=on".to_owned(), 400),
        ("/owner/business-texting", "&to=on".to_owned(), 400),
    ];
    for (path, fields, status) in presses {
        let reply = send(&w, ("POST", path), &owner, &fields, v4(60)).await;
        assert_eq!(reply.status, status, "{path}{fields}");
    }
}

/// A made-up record ID ending in `n`.
fn uuid_like(n: u8) -> String {
    format!("00000000-0000-4000-8000-0000000000{n:02x}")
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
