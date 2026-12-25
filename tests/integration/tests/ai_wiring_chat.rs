//! TD-AI-25's web-chat cases (T1000, D-7271, D-7308; AI-021, AI-004, AI-023, AI-028, AI-029,
//! AI-008, INT-005, INT-021, INT-038, SEC-001): the served `/request` chat, assembled by the
//! composition (`app/server/src/lib.rs`, compiled in with `#[path]`) with the chat's keys
//! (`chat_codes::chat_keys`) and the process's AI client (`ai_client::ai_from_settings`, given by
//! `RouterParts::with_chat_ai`), against PostgreSQL and the Python stand-in AI reached through a
//! recording relay that keeps each request body and `x-api-key` and can hold a call. The code is
//! passed through T103's intake calls with a fake Verify. A verified request whose first message
//! names no trade is at its ZIP question; the ZIP answer is the step that reads the request. The
//! stand-in reads "paint" as `handyman`; no keyword rule names a trade for it, so the AI-off path
//! shows the fixed bank question (`trade_ask`, INT-021). All data is fake; the stated name and
//! phone are fixed sentinels.

use std::io::{BufRead, BufReader};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laftly_core::api::{Environment, Settings};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_intake::api::{
    ChatError, ChatSettings, Checked, CodeStep, SharedAi, check_code_replay, send_code,
};
use laftly_messaging::api::{Language, render};
use laftly_privacy::api::Vault;
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder, router parts, chat keys and AI client are called here"
)]
mod server;
#[path = "support/site_warnings.rs"]
mod site_warnings;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::routing::post;
use axum::{Extension, Router};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use server::*;
use server::{RouterParts, build_router};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const PATH: &str = "/request";
const PRE: &str = "__Host-laftly-pre";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const RIGHT: &str = "246810";
const NUMBER: &str = "928-555-0177";
const NO_TRADE: &str = "hello there";
/// The stated-name and phone sentinels (D-7285).
const SENTINELS: [&str; 4] = ["Zelda", "Canary", "928-555-0142", "5550142"];
/// The ZIP answer with the sentinels and the words the stand-in reads.
const ZIP_TURN: &str = "86403 I am Zelda Canary, call 928-555-0142, please paint the wall";
const OFF: IntakeSettings = IntakeSettings {
    spanish_conversations_on: false,
    safety_call_on: false,
};
const TAKEN: &str = "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'ai_turn.%' \
                     AND choice = 'taken'";
const WAITING: &str = "SELECT count(*) FROM intake.intake_answer \
                       WHERE question_id LIKE 'ai_turn.%' AND choice = 'waiting'";
const HANDYMAN: &str =
    "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'job.handyman.%'";

/// The stand-in server on a port it picked itself; killed on drop.
struct StandIn(Child, u16);

impl Drop for StandIn {
    fn drop(&mut self) {
        let _killed = self.0.kill();
        let _reaped = self.0.wait();
    }
}

fn stand_in() -> StandIn {
    let mut child = Command::new("python3")
        .args(["-m", "stand_ins.server", "--port", "0"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3 stand-in");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("listening line");
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    let port = line
        .trim_end()
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok());
    StandIn(
        child,
        port.unwrap_or_else(|| panic!("stand-in said {line:?}")),
    )
}

/// One raw HTTP/1.1 exchange with the stand-in: the status and the body.
async fn exchange(port: u16, path: &str, head: &[(&str, &str)], body: &[u8]) -> (u16, Vec<u8>) {
    let mut request = format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    for (name, value) in head {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    stream.write_all(request.as_bytes()).await.expect("send");
    stream.write_all(body).await.expect("send body");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.expect("answer");
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("head end");
    let status = String::from_utf8_lossy(&answer[9..12])
        .parse()
        .expect("status");
    (status, answer[split + 4..].to_vec())
}

/// What the relay saw and whether it holds calls.
struct Relay {
    port: u16,
    upstream: u16,
    bodies: Mutex<Vec<String>>,
    keys: Mutex<Vec<String>>,
    hold: watch::Sender<bool>,
    calls: watch::Sender<usize>,
}

impl Relay {
    fn calls(&self) -> usize {
        *self.calls.borrow()
    }

    async fn wait_for_call(&self, n: usize) {
        let mut seen = self.calls.subscribe();
        tokio::time::timeout(Duration::from_secs(10), seen.wait_for(|c| *c >= n))
            .await
            .expect("a call reached the stand-in")
            .expect("relay");
    }

    fn bodies(&self) -> String {
        self.bodies.lock().expect("bodies").join("\n")
    }
}

async fn relay(State(r): State<Arc<Relay>>, head: HeaderMap, body: Bytes) -> (StatusCode, String) {
    r.bodies
        .lock()
        .expect("bodies")
        .push(String::from_utf8_lossy(&body).into_owned());
    let key = head.get("x-api-key").and_then(|v| v.to_str().ok());
    r.keys
        .lock()
        .expect("keys")
        .push(key.unwrap_or_default().to_owned());
    r.calls.send_modify(|c| *c += 1);
    let mut hold = r.hold.subscribe();
    let released = hold.wait_for(|held| !*held).await.is_ok();
    assert!(released, "the hold ends");
    let version = head.get("anthropic-version").and_then(|v| v.to_str().ok());
    let pass = [
        ("x-api-key", key.unwrap_or_default()),
        ("anthropic-version", version.unwrap_or_default()),
    ];
    let (status, answer) = exchange(r.upstream, "/anthropic/v1/messages", &pass, &body).await;
    let status = StatusCode::from_u16(status).expect("status");
    (status, unsure_job_type(&String::from_utf8_lossy(&answer)))
}

/// The stand-in's `answer` with its job type below the setting (INT-040, D-7596): a model sure of
/// the trade only, so the page's next step is the one line "Which fits best?" and no business is
/// needed. The sure job type is `ai_page_handoff.rs`'s case.
fn unsure_job_type(answer: &str) -> String {
    let sure = r#"job_type_confidence\": 0.8"#;
    answer.replace(sure, r#"job_type_confidence\": 0.5"#)
}

async fn start_relay(stand_in: &StandIn) -> Arc<Relay> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind");
    let r = Arc::new(Relay {
        port: listener.local_addr().expect("addr").port(),
        upstream: stand_in.1,
        bodies: Mutex::new(Vec::new()),
        keys: Mutex::new(Vec::new()),
        hold: watch::channel(false).0,
        calls: watch::channel(0).0,
    });
    let app = Router::new()
        .route("/anthropic/v1/messages", post(relay))
        .with_state(Arc::clone(&r));
    tokio::spawn(async move { axum::serve(listener, app).await });
    r
}

fn pairs(extra: &[(&str, &str)]) -> (Settings, Vec<(String, String)>) {
    let list = "twilio:ACtestfake,stripe:acct_testfake,resend:testfake.example.com,bucket:testfake";
    let live = "twilio:AClivefake,stripe:acct_livefake,resend:livefake.example.com,bucket:livefake";
    let (vault, index) = (vault_key(0x41), vault_key(0x42));
    let mut pairs = vec![
        ("LAFTLY_APP_ENV", "test"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@db.example.com/fake"),
        ("LAFTLY_ALLOW_LIST_TEST", list),
        ("LAFTLY_ALLOW_LIST_LIVE", live),
        ("LAFTLY_TWILIO_ACCOUNT_SID", "ACtestfake"),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", "http://127.0.0.1:9/verify"),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
        ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_testfake"),
        ("LAFTLY_RESEND_DOMAIN", "testfake.example.com"),
        ("LAFTLY_STORAGE_BUCKET", "testfake"),
        ("LAFTLY_ID_SECRET", ID_SECRET),
        ("VAULT_KEY", vault.as_str()),
        ("VAULT_INDEX_KEY", index.as_str()),
    ];
    pairs.extend_from_slice(extra);
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    (
        Settings::from_pairs(pairs.clone()).expect("settings"),
        pairs,
    )
}

fn vault_key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

/// The vault the chat's keys hold (the same fake keys).
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(vault_key(b));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x41), &key(0x42), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from(ID_SECRET.to_owned())
}

/// The stand-in-mode client over `relay` with a reply budget of `budget` seconds (AI-023).
async fn client(pool: &PgPool, relay: &Relay, budget: &str) -> SharedAi {
    let base = format!("http://127.0.0.1:{}/anthropic", relay.port);
    let extra = [
        ("LAFTLY_AI_BASE_URL", base.as_str()),
        ("LAFTLY_AI_TIMEOUT_SECONDS", budget),
    ];
    let (settings, pairs) = pairs(&extra);
    server::ai_client::ai_from_settings(&settings, pool, &pairs)
        .await
        .expect("start-up")
        .expect("a client")
}

/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Send.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Check.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// One served chat: the router, the pool it runs on, the relay and the browser's cookie, token
/// and chat key.
#[derive(Clone)]
struct Kit {
    app: Router,
    pool: PgPool,
    relay: Arc<Relay>,
    stand_in: Arc<StandIn>,
    cookie: String,
    token: String,
    key: String,
}

/// The reviewed catalog, whose names the stand-in answers with (AI-005, D-7596).
async fn catalog(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
}

/// The served chat over `pool` in `env` with the client's `budget`, its page opened.
async fn kit(pool: PgPool, env: Environment, budget: &str) -> Kit {
    catalog(&pool).await;
    let si = stand_in();
    let relay = start_relay(&si).await;
    let ai = client(&pool, &relay, budget).await;
    let (settings, pairs) = pairs(&[]);
    let keys = server::chat_codes::chat_keys(&settings, pairs).expect("chat keys");
    assert!(keys.is_some(), "the chat's code keys are configured");
    let parts = RouterParts::from((None, None, None, None))
        .with_chat_codes(keys)
        .with_chat_ai(Some(Arc::clone(&ai)))
        .with_environment(env);
    let app = build_router(pool.clone(), Router::new(), parts).layer(Extension(ai));
    let (_, page) = send(&app, "GET", "", String::new()).await;
    let (cookie, page) = page.split_once('\n').expect("a cookie line");
    let token = page.split("name=\"csrf\" value=\"").nth(1);
    let token = token.and_then(|r| r.split('"').next()).expect("token");
    Kit {
        app,
        pool,
        relay,
        stand_in: Arc::new(si),
        cookie: cookie.to_owned(),
        token: token.to_owned(),
        key: format!("{:032x}", 0x1000_0000_u64),
    }
}

/// Drives the assembled route with the browser cookie; a `GET` answers the cookie line first.
async fn send(app: &Router, method: &str, cookie: &str, form: String) -> (u16, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(PATH)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(form))
        .expect("request");
    let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10)), 40_000);
    request.extensions_mut().insert(ConnectInfo(at));
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status().as_u16();
    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")))
        .unwrap_or_default();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let text = String::from_utf8_lossy(&body).into_owned();
    match method {
        "GET" => (status, cookie + "\n" + &text),
        _ => (status, text),
    }
}

fn encode(words: &str) -> String {
    words
        .bytes()
        .map(|b| match b {
            b' ' => "+".to_owned(),
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

impl Kit {
    /// Posts `words` as chat message `id`; the page shown.
    async fn say_as(&self, id: Uuid, words: &str) -> String {
        let form = format!(
            "csrf={}&chat={}&message={id}&g=&said=&step=message&words={}",
            self.token,
            self.key,
            encode(words)
        );
        let (status, page) = send(&self.app, "POST", &self.cookie, form).await;
        assert_eq!(status, 200, "chat status");
        page
    }

    async fn say(&self, words: &str) -> String {
        self.say_as(Uuid::new_v4(), words).await
    }

    /// Passes the code through T103's calls after the pre-code message: the ZIP question is open.
    async fn verify(&self) {
        let mut db = self.pool.acquire().await.expect("db");
        let key = SecretString::from(self.key.clone());
        let number = SecretString::from(NUMBER.to_owned());
        let now = Timestamp::now();
        let sent = send_code(&mut db, (&vault(), &FakeVerify), &key, &number, now).await;
        assert_eq!(sent, Ok(true), "code sent");
        let chat = ChatSettings {
            language: Language::En,
            settings: OFF,
            ip: None,
        };
        let said = SecretString::from(NO_TRADE.to_owned());
        let (checked, shown) = check_code_replay(
            &mut db,
            (&secret(), &vault(), &FakeVerify),
            &key,
            (&number, RIGHT, Some(&said)),
            (chat, now),
        )
        .await
        .expect("check");
        let shown: Vec<_> = shown.iter().map(|r| r.template).collect();
        assert_eq!(shown, ["zip_question"]);
        assert!(matches!(checked, Checked::Verified(..)), "verified");
    }

    /// The pre-code message, then the code: no turn reached the stand-in (AI-021).
    async fn verified(&self) {
        self.say(NO_TRADE).await;
        self.verify().await;
        assert_eq!(self.relay.calls(), 0, "no call before the code (AI-021)");
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.pool)
            .await
            .expect(sql)
    }

    fn hold(&self, held: bool) {
        self.relay.hold.send_replace(held);
    }

    /// The ZIP answer posted as `id` in its own task while the relay holds the call; returns once
    /// the call reached the relay.
    async fn held_turn(&self, id: Uuid) -> tokio::task::JoinHandle<String> {
        self.hold(true);
        let kit = self.clone();
        let turn = tokio::spawn(async move { kit.say_as(id, ZIP_TURN).await });
        self.relay.wait_for_call(1).await;
        turn
    }

    async fn sql(&self, sql: &'static str) {
        sqlx::query(sql).execute(&self.pool).await.expect(sql);
    }
}

/// The page's lines that are ours, without the brand prefix and unescaped.
fn ours(page: &str) -> Vec<String> {
    let brand = format!("{}: ", laftly_core::api::brand().display_name());
    page.split("<li class=\"said-ours\">")
        .skip(1)
        .filter_map(|li| li.split("</li>").next())
        .map(|li| {
            li.strip_prefix(brand.as_str())
                .unwrap_or(li)
                .replace("&#39;", "'")
                .replace("&#x27;", "'")
                .replace("&quot;", "\"")
                .replace("&amp;", "&")
        })
        .collect()
}

/// Whether the page shows the fixed bank question (`trade_ask`, INT-021).
fn asks_trade(page: &str) -> bool {
    let ask = render("trade_ask", Language::En, false, &[]).expect("trade_ask");
    let (_, line) = ask.body.split_once(": ").expect("brand prefix");
    ours(page).iter().any(|l| l.contains(line.trim()))
}

/// TD-AI-25 (AI-021): no turn reaches the stand-in before the session's phone code is verified,
/// even words that read as a ZIP answer and a trade.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_no_turn_reaches_the_stand_in_before_the_code(pool: PgPool) {
    let k = kit(pool, Environment::Test, "1").await;
    k.say(NO_TRADE).await;
    k.say(ZIP_TURN).await;
    assert_eq!(k.relay.calls(), 0, "no call before the code (AI-021)");
    assert_eq!(k.count(WAITING).await, 0, "nothing handed off");
}

/// AI-028: after the code, a message before the ZIP and area check passed makes no call (an
/// out-of-area ZIP, then no ZIP at all).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_no_call_before_the_area_check_passed(pool: PgPool) {
    let k = kit(pool, Environment::Test, "1").await;
    k.verified().await;
    k.say("10001 please paint the wall").await;
    k.say("please paint the wall").await;
    assert_eq!(k.relay.calls(), 0, "no call before the area check (AI-028)");
    assert_eq!(k.count(WAITING).await, 0);
}

/// TD-AI-25 (AI-021, AI-004, D-7308): after the code a turn at the reading step makes one call
/// and shows the next question, not the bank question; no request body holds the stated name or
/// phone; a retried `POST` with the same message ID makes no second call or apply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_verified_turn_reads_once_and_shows_the_next_question(pool: PgPool) {
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    let id = Uuid::new_v4();
    let page = k.say_as(id, ZIP_TURN).await;
    assert_eq!(k.relay.calls(), 1, "one reading");
    assert!(
        !asks_trade(&page),
        "the reading's step, not the bank question"
    );
    assert_eq!(ours(&page).len(), 1, "the next question: {:?}", ours(&page));
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (1, 1));
    let bodies = k.relay.bodies();
    assert!(bodies.contains("paint"), "the scrubbed words were sent");
    for part in SENTINELS {
        assert!(!bodies.contains(part), "{part} reached the AI (AI-004)");
    }
    assert!(
        !bodies.contains("86403"),
        "the ZIP reached the AI (INT-049)"
    );
    k.say_as(id, ZIP_TURN).await;
    assert_eq!(k.relay.calls(), 1, "no second call for the same message ID");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (1, 1));
}

/// TD-AI-25 (AI-023, AI-029, INT-021): over a one-connection pool, a call held past the 1-second
/// reply budget shows the fixed bank question within the budget plus 1 second, so no connection
/// was held while the AI was awaited.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_held_call_on_one_connection_shows_the_bank_question(pool: PgPool) {
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("one-connection pool");
    let k = kit(one, Environment::Test, "1").await;
    k.verified().await;
    k.hold(true);
    let start = Instant::now();
    let page = k.say(ZIP_TURN).await;
    let took = start.elapsed();
    k.hold(false);
    assert!(took < Duration::from_secs(2), "took {took:?}");
    assert!(asks_trade(&page), "the bank question: {:?}", ours(&page));
    assert_eq!(k.relay.calls(), 1);
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (0, 1));
}

/// D-7308: a retried `POST` between the two phases (its hand-off waiting) makes no second call or
/// apply and re-renders the committed page; the first `POST` then applies once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_retry_between_phases_makes_no_second_call(pool: PgPool) {
    let k = kit(pool, Environment::Test, "5").await;
    k.verified().await;
    let id = Uuid::new_v4();
    let first = k.held_turn(id).await;
    let retry = k.say_as(id, ZIP_TURN).await;
    assert_eq!(
        ours(&retry),
        Vec::<String>::new(),
        "the retry shows nothing new"
    );
    assert_eq!((k.count(WAITING).await, k.count(TAKEN).await), (1, 0));
    k.hold(false);
    let page = first.await.expect("first turn");
    assert_eq!(ours(&page).len(), 1, "the next question: {:?}", ours(&page));
    assert!(!asks_trade(&page));
    assert_eq!(k.relay.calls(), 1, "one call for one message ID");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (1, 1));
}

/// D-7308, T1006 (4): a request dropped between the phases leaves the hand-off waiting; her next
/// message is read as the trade answer and applied once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_dropped_request_leaves_her_next_message_the_trade_answer(pool: PgPool) {
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    let first = k.held_turn(Uuid::new_v4()).await;
    first.abort();
    assert!(first.await.is_err(), "dropped");
    k.hold(false);
    assert_eq!((k.count(WAITING).await, k.count(TAKEN).await), (1, 0));
    let page = k.say("please paint the wall").await;
    assert!(!asks_trade(&page));
    assert_eq!(k.relay.calls(), 2, "the next message is read");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (1, 1));
}

/// AI-023, INT-021 (D-7308): the stand-in's sticky 529 on every attempt shows the bank question
/// for words no keyword rule reads.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_sticky_529_shows_the_bank_question(pool: PgPool) {
    let k = kit(pool, Environment::Test, "1").await;
    let (status, _) = exchange(k.stand_in.1, "/_stand_in/faults", &[], br#"{"ai": "529"}"#).await;
    assert_eq!(status, 200);
    k.verified().await;
    let page = k.say(ZIP_TURN).await;
    assert!(k.relay.calls() >= 1, "the reading reached the stand-in");
    assert!(asks_trade(&page), "the bank question: {:?}", ours(&page));
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (0, 1));
}

/// AI-008: with the switch off and the router's environment live, nothing reaches the stand-in
/// and the page shows the bank question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_the_switch_off_in_live_reaches_nothing(pool: PgPool) {
    let k = kit(pool, Environment::Live, "1").await;
    k.verified().await;
    let page = k.say(ZIP_TURN).await;
    assert_eq!(k.relay.calls(), 0, "no call with the switch off (AI-008)");
    assert!(asks_trade(&page), "the bank question: {:?}", ours(&page));
}

/// INT-038 (D-7308): an age stop set while the call is held: the second phase's
/// `lock_chat_page` refuses, so nothing is applied.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_an_age_stop_between_phases_applies_nothing(pool: PgPool) {
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    let first = k.held_turn(Uuid::new_v4()).await;
    k.sql("UPDATE intake.web_chat_session SET age_stopped = true")
        .await;
    k.hold(false);
    let page = first.await.expect("turn");
    assert_eq!(ours(&page), Vec::<String>::new(), "nothing new shows");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (0, 0));
}

/// INT-005 (D-7308): a 911 hold set while the call is held: `apply_page` shows nothing new and
/// leaves the hand-off waiting for SAFE.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_911_hold_between_phases_applies_nothing(pool: PgPool) {
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    let first = k.held_turn(Uuid::new_v4()).await;
    k.sql(
        "INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, text_queued_at, \
         warned_by, created_at) SELECT conversation_id, gen_random_uuid(), 'gas', now(), 'page', \
         now() FROM intake.web_chat_session",
    )
    .await;
    k.hold(false);
    let page = first.await.expect("turn");
    assert_eq!(ours(&page), Vec::<String>::new(), "nothing new shows");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (0, 0));
    assert_eq!(k.count(WAITING).await, 1, "left for SAFE");
}

/// CON-009, D-4292 (D-7308): an opt-out posted while the call is held: the second phase applies
/// nothing, and the opt-out message itself made no call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_an_opt_out_between_phases_applies_nothing(pool: PgPool) {
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    let first = k.held_turn(Uuid::new_v4()).await;
    k.say("STOP").await;
    k.hold(false);
    first.await.expect("turn");
    assert_eq!(k.relay.calls(), 1, "no call for the opt-out");
    assert_eq!((k.count(HANDYMAN).await, k.count(TAKEN).await), (0, 0));
}

/// A tracing subscriber keeping every event's fields as text (the JSON log's content).
#[derive(Default, Clone)]
struct Capture(Arc<Mutex<String>>);

struct Fields<'a>(&'a mut String);

impl tracing::field::Visit for Fields<'_> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={value:?} ", field.name()));
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut out = self.0.lock().expect("log");
        span.record(&mut Fields(&mut out));
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        values.record(&mut Fields(&mut self.0.lock().expect("log")));
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut out = self.0.lock().expect("log");
        event.record(&mut Fields(&mut out));
        out.push('\n');
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// TD-AI-25 (SEC-001, PRIV-016): in `stand_in` mode the captured web log over a full chat turn
/// holds no `x-api-key` value, no request body and no part of the stated name or phone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_chat_turn_logs_no_key_body_name_or_phone(pool: PgPool) {
    let log = Capture::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    k.say(ZIP_TURN).await;
    assert_eq!(k.relay.calls(), 1, "the reading reached the stand-in");
    let logged = log.0.lock().expect("log").clone();
    for part in SENTINELS {
        assert!(!logged.contains(part), "the log held {part:?}");
    }
    for key in k.relay.keys.lock().expect("keys").iter() {
        assert!(
            !key.is_empty() && !logged.contains(key.as_str()),
            "the log held the key"
        );
    }
    assert!(
        !logged.contains("max_tokens") && !logged.contains("output_config"),
        "no body logged"
    );
}

/// INT-021, AI-029, D-7602: the same `POST` again (a page reload) once the hand-off it left is overdue,
/// its process having stopped between the phases, takes the step with the AI off: the bank question
/// shows, with no second call, and a further reload takes nothing more.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_reload_after_a_stopped_turn_shows_the_next_step(pool: PgPool) {
    let k = kit(pool.clone(), Environment::Test, "3").await;
    k.verified().await;
    let id = Uuid::new_v4();
    let first = k.held_turn(id).await;
    first.abort();
    assert!(first.await.is_err(), "dropped");
    k.hold(false);
    sqlx::query(
        "UPDATE intake.intake_answer SET answered_at = answered_at - interval '1 minute' \
         WHERE question_id LIKE 'ai_turn.%'",
    )
    .execute(&pool)
    .await
    .expect("a minute passes");
    let page = k.say_as(id, ZIP_TURN).await;
    assert!(asks_trade(&page), "the bank question: {:?}", ours(&page));
    assert_eq!((k.count(TAKEN).await, k.relay.calls()), (1, 1));
    k.say_as(id, ZIP_TURN).await;
    assert_eq!((k.count(TAKEN).await, k.relay.calls()), (1, 1));
}

/// L-3364, INT-041, A11Y-030, PRIV-016: a verified turn that fails shows the failed page with her
/// words back in the box and logs one warning that holds none of them.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failed_verified_turn_is_logged_once(pool: PgPool) {
    let (warnings, _guard) = site_warnings::capture();
    let k = kit(pool, Environment::Test, "3").await;
    k.verified().await;
    k.sql("ALTER TABLE intake.intake_answer RENAME TO intake_answer_gone")
        .await;
    warnings.take();
    let page = k.say("fakemarker under the cabinet").await;
    assert!(page.contains("Something went wrong on our side."));
    assert!(page.contains(">\nfakemarker under the cabinet</textarea>"));
    let lines = warnings.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("verified turn") && !lines[0].contains("fakemarker"));
}
