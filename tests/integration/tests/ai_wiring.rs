//! TD-AI-24 and T299's TD-AI-25 cases (AI-029, AI-023, AI-028, AI-008, AI-021, AI-004, INT-021,
//! INT-005, SEC-001; T299, D-2065, D-7271, D-7285): the AI client built once from the settings
//! (`app/server/src/ai_client.rs`) and the text path's AI turn, through the real inbound-text route
//! (`app/server/src/inbound_text.rs`, both compiled in with `#[path]`) against PostgreSQL and the
//! Python stand-in AI (`stand_ins.server` on a port it picks), reached by base URL through a
//! recording relay in this file that keeps each request body and `x-api-key` and can hold a call.
//! The request is walked to step 5's trade answer (a first text, then the ZIP), the step that reads
//! the request. The stand-in reads "paint" as `handyman`, `drywall patch`; the keyword rules name no
//! trade for it, so an applied reading opens a `handyman` job and the AI-off path asks `trade_ask`
//! (INT-021). D-7596's cases answer the call with a scripted reading instead ([`Relay::script`]).
//! All data is fake: the sentinels are fixed words (D-7285).

mod covering_handyman;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::routing::post;
use axum::{Extension, Router};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use covering_handyman::covering_handyman;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::SignedDuration;
use laftly_core::api::{Claimed, Environment, ManualClock, Settings};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_intake::api::{AI_TURN_KIND, SharedAi, run_ai_turn_at};
use laftly_messaging::api::{
    SpanishChange, SpanishRecords, spanish_template_versions, turn_spanish_on,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgPool, Row};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

/// The start-up client builder under test, compiled into this test crate.
#[path = r"../../../app/server/src/ai_client.rs"]
mod ai_client;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550144";
const LAFTLY: &str = "+19285550100";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const ZIP: &str = "86403";
/// The ZIP reply with words naming no trade: the step that reads the request reads the words and
/// never the ZIP (INT-049, D-7601).
const ZIP_WORDS: &str = "86403 it is at the back";
const NO_TRADE: &str = "hello there";
const PAINT: &str = "please paint the wall";
/// A Spanish first text naming no trade (fake).
const SPANISH: &str = "Hola, necesito ayuda por favor";
/// The fake key sentinel (D-7285): fixed words, no provider key shape.
const KEY_SENTINEL: &str = "laftly-fake-ai-key-canary-zelda";
/// The stated-name and phone sentinels (D-7285).
const NAME_FIRST: &str = "Zelda";
const NAME_LAST: &str = "Canary";
const PHONE_SPOKEN: &str = "928-555-0142";
const PHONE_DIGITS: &str = "5550142";

/// The stand-in server on a port it picked itself (its first line names it); killed on drop.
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
    /// The relay's own port.
    port: u16,
    /// The stand-in's port.
    upstream: u16,
    bodies: Mutex<Vec<String>>,
    keys: Mutex<Vec<String>>,
    hold: watch::Sender<bool>,
    calls: watch::Sender<usize>,
    /// The reading the relay answers itself in place of the stand-in, once set (D-7596).
    script: Mutex<Option<String>>,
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
    if let Some(reading) = r.script.lock().expect("script").clone() {
        return (StatusCode::OK, reading);
    }
    let version = head.get("anthropic-version").and_then(|v| v.to_str().ok());
    let pass = [
        ("x-api-key", key.unwrap_or_default()),
        ("anthropic-version", version.unwrap_or_default()),
    ];
    let (status, answer) = exchange(r.upstream, "/anthropic/v1/messages", &pass, &body).await;
    let status = StatusCode::from_u16(status).expect("status");
    (status, String::from_utf8_lossy(&answer).into_owned())
}

/// The relay in front of `stand_in`, on a loopback port of its own.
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
        script: Mutex::new(None),
    });
    let app = Router::new()
        .route("/anthropic/v1/messages", post(relay))
        .with_state(Arc::clone(&r));
    tokio::spawn(async move { axum::serve(listener, app).await });
    r
}

fn app_settings(env: &str, extra: &[(&str, &str)]) -> (Settings, Vec<(String, String)>) {
    let list = |tag: &str| {
        format!("twilio:AC{tag},stripe:acct_{tag},resend:{tag}.example.com,bucket:{tag}")
    };
    let (test, live) = (list("testfake"), list("livefake"));
    let tag = if env == "live" {
        "livefake"
    } else {
        "testfake"
    };
    let (sid, acct, domain) = (
        format!("AC{tag}"),
        format!("acct_{tag}"),
        format!("{tag}.example.com"),
    );
    let mut pairs = vec![
        ("LAFTLY_APP_ENV", env),
        ("LAFTLY_DATABASE_URL", "postgres://fake@db.example.com/fake"),
        ("LAFTLY_ALLOW_LIST_TEST", test.as_str()),
        ("LAFTLY_ALLOW_LIST_LIVE", live.as_str()),
        ("LAFTLY_TWILIO_ACCOUNT_SID", sid.as_str()),
        ("LAFTLY_STRIPE_ACCOUNT_ID", acct.as_str()),
        ("LAFTLY_RESEND_DOMAIN", domain.as_str()),
        ("LAFTLY_STORAGE_BUCKET", tag),
        ("LAFTLY_ID_SECRET", ID_SECRET),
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

/// The stand-in-mode client over `relay` with the 1-second reply budget (AI-023).
async fn client(pool: &PgPool, relay: &Relay) -> SharedAi {
    let base = format!("http://127.0.0.1:{}/anthropic", relay.port);
    let extra = [
        ("LAFTLY_AI_BASE_URL", base.as_str()),
        ("LAFTLY_AI_TIMEOUT_SECONDS", "1"),
    ];
    let (settings, pairs) = app_settings("test", &extra);
    ai_client::ai_from_settings(&settings, pool, &pairs)
        .await
        .expect("start-up")
        .expect("a client")
}

/// The route over `pool` in `environment`, its clock and the router with `ai` as its extension.
fn route(
    pool: &PgPool,
    environment: Environment,
    ai: Option<SharedAi>,
) -> (Arc<ManualClock>, Router) {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let clock = Arc::new(ManualClock::new(
        "2026-11-02T17:00:00Z".parse().expect("instant"),
    ));
    let hooks = Arc::new(Webhooks {
        pool: pool.clone(),
        clock: clock.clone(),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from(ID_SECRET),
        vault: Vault::new(&key(0x53), &key(0x63), &url).expect("vault"),
        environment,
        intake: IntakeSettings::default(),
    });
    let router = routes(hooks);
    (
        clock,
        ai.into_iter().fold(router, |r, ai| r.layer(Extension(ai))),
    )
}

/// POSTs inbound text `n` signed by the fake token, a minute after the last; the status.
async fn text(app: &(Arc<ManualClock>, Router), n: u32, words: &str) -> StatusCode {
    app.0.advance(SignedDuration::from_mins(1));
    let sid = format!("SM{n:032}");
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", HOME),
        ("To", LAFTLY),
        ("Body", words),
    ];
    let encode = |v: &str| -> String {
        v.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let signature = STANDARD.encode(mac.finalize().into_bytes());
    let request = Request::post(INBOUND_PATH)
        .header("X-Twilio-Signature", signature)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    app.1
        .clone()
        .oneshot(request)
        .await
        .expect("answer")
        .status()
}

/// The reviewed catalog, whose names the stand-in answers with, and a handyman who covers its
/// "paint" reading, so the request stays open (AI-005, D-7596).
async fn catalog(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    covering_handyman(&mut db).await;
}

async fn scalar(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.expect(sql)
}

async fn trade_asks(pool: &PgPool) -> i64 {
    scalar(
        pool,
        "SELECT count(*) FROM messaging.outbox WHERE template_id = 'trade_ask'",
    )
    .await
}

async fn outbox(pool: &PgPool) -> i64 {
    scalar(pool, "SELECT count(*) FROM messaging.outbox").await
}

async fn handyman_jobs(pool: &PgPool) -> i64 {
    scalar(
        pool,
        "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'job.handyman.%'",
    )
    .await
}

/// The first text (consent and the ZIP question, no AI call: no ZIP yet, AI-028).
async fn first_text(pool: &PgPool, app: &(Arc<ManualClock>, Router), relay: &Relay) {
    catalog(pool).await;
    assert_eq!(text(app, 1, NO_TRADE).await, StatusCode::OK);
    assert_eq!(
        relay.calls(),
        0,
        "no call before the ZIP and area check (AI-028)"
    );
}

/// The first text, then the bare ZIP: nothing is there to read (a ZIP never goes to the AI, INT-049,
/// D-7601), so step 5 makes no call and asks `trade_ask` once.
async fn to_trade_step(pool: &PgPool, app: &(Arc<ManualClock>, Router), relay: &Relay) {
    first_text(pool, app, relay).await;
    assert_eq!(text(app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(relay.calls(), 0, "a bare ZIP is never read");
    assert_eq!(trade_asks(pool).await, 1, "the bank question once");
}

/// Her words still held under an inbox ID (PRIV-008).
const HELD: &str = "SELECT count(*) FROM quotes.job_description WHERE job_id IN \
                    (SELECT id FROM messaging.inbox)";

/// The queued backstop of the newest hand-off, run as the worker runs it.
async fn run_backstop(pool: &PgPool) {
    backstop(
        pool,
        "SELECT id, payload FROM core.task WHERE kind = $1 ORDER BY id DESC LIMIT 1",
    )
    .await;
}

/// The queued backstop of the task `sql` picks, run as the worker runs it.
async fn backstop(pool: &PgPool, sql: &'static str) {
    let row = sqlx::query(sql)
        .bind(AI_TURN_KIND)
        .fetch_one(pool)
        .await
        .expect("a backstop task");
    let task = Claimed {
        id: row.get("id"),
        kind: AI_TURN_KIND.to_owned(),
        payload: row.get("payload"),
        attempts: 1,
    };
    run_ai_turn_at(pool.clone(), SecretString::from(ID_SECRET), task)
        .await
        .expect("backstop");
}

/// TD-AI-24 (AI-029, AI-028, INT-043): a text at the step that reads the request makes one
/// stand-in call per allowed reading and the next step goes out once: the reading opens the
/// `handyman` job, no second `trade_ask` goes, and a repeated MessageSid makes no further call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_one_call_per_reading_and_the_next_step_once(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    to_trade_step(&pool, &app, &relay).await;
    let before = outbox(&pool).await;
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    assert_eq!(relay.calls(), 1, "one call for the reading");
    assert_eq!(
        handyman_jobs(&pool).await,
        1,
        "the reading's trade opened its job"
    );
    assert_eq!(
        trade_asks(&pool).await,
        1,
        "no AI-off question after a current reading"
    );
    assert!(outbox(&pool).await > before, "the next step went out");
    let after = outbox(&pool).await;
    app.0.advance(SignedDuration::from_mins(-1));
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    assert_eq!(relay.calls(), 1, "a repeated MessageSid makes no call");
    assert_eq!(outbox(&pool).await, after, "and sends nothing");
    run_backstop(&pool).await;
    assert_eq!(
        outbox(&pool).await,
        after,
        "the backstop of a taken turn sends nothing"
    );
    assert_eq!(
        scalar(&pool, HELD).await,
        0,
        "held words purged at the turn"
    );
}

/// A Messages API reply holding a schema-true reading at `trade` and `job_type` with the two
/// confidences.
fn reply_with((trade, job_type): (&str, &str), (trade_sure, job_sure): (f64, f64)) -> String {
    let reading = serde_json::json!({
        "trade": trade, "trade_confidence": trade_sure,
        "job_type": job_type, "job_type_confidence": job_sure,
        "emergency": false, "urgent": false, "language": "en", "major": false,
        "missing_info": [],
    });
    let content = serde_json::json!([{"type": "text", "text": reading.to_string()}]);
    serde_json::json!({"id": "msg_fake01", "type": "message", "role": "assistant",
        "content": content, "stop_reason": "end_turn"})
    .to_string()
}

/// Her `words` at the trade step answered by a scripted reading: the trade opened, if any,
/// the job types stored (`trade=code`, sorted) and the trade questions sent in all (the walk to
/// this step sends one).
async fn scripted(
    pool: &PgPool,
    words: &str,
    names: (&str, &str),
    sure: (f64, f64),
) -> (Vec<String>, Vec<String>, i64) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(pool, Environment::Test, Some(client(pool, &relay).await));
    to_trade_step(pool, &app, &relay).await;
    *relay.script.lock().expect("script") = Some(reply_with(names, sure));
    assert_eq!(text(&app, 3, words).await, StatusCode::OK);
    assert_eq!(relay.calls(), 1, "one call for her answer");
    let rows = |sql: &'static str| sqlx::query_scalar::<_, String>(sql).fetch_all(pool);
    let trades = rows(
        "SELECT DISTINCT choice FROM intake.intake_answer WHERE question_id = 'trade_reading'",
    );
    let pairs = rows(
        "SELECT DISTINCT substr(question_id, 10) || '=' || choice FROM intake.intake_answer \
         WHERE starts_with(question_id, 'job_type.') ORDER BY 1",
    );
    let (trades, pairs) = (trades.await.expect("trades"), pairs.await.expect("pairs"));
    (trades, pairs, trade_asks(pool).await)
}

/// Whether the request's job type is marked not certain for the card (INT-040).
const UNSURE: &str =
    "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'fit_unsure.%'";
/// Fake words no keyword rule names a trade for.
const RAIN: &str = "water gets in at the top of the house in storms";

/// INT-040, AI-005, D-7596: a reading sure of both names (0.8 is the setting, and counts) opens
/// its trade's job with exactly its one job type, which is certain. The label "leak repair" is
/// also plumbing's, and stays the roof's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_sure_reading_stores_its_one_pair(pool: PgPool) {
    let names = ("roof_repair", "leak repair");
    let (trades, pairs, asks) = scripted(&pool, RAIN, names, (0.8, 0.8)).await;
    assert_eq!(trades, ["roof_repair"]);
    assert_eq!(pairs, ["roof_repair=leak_repair"]);
    assert_eq!(asks, 1, "no bank question after a sure reading");
    assert_eq!(scalar(&pool, UNSURE).await, 0, "the job type is certain");
}

/// INT-040, D-7596: a reading sure of the trade only opens the job with every job type of the
/// trade, marked not certain, as before the job type was used.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unsure_job_type_keeps_every_job_type(pool: PgPool) {
    let names = ("pool_repair", "pool leak");
    let words = "water level drops an inch every night out back";
    let (trades, pairs, asks) = scripted(&pool, words, names, (0.9, 0.79)).await;
    assert_eq!(trades, ["pool_repair"]);
    let every = [
        "pool_repair=equipment_replacement",
        "pool_repair=filter_repair",
        "pool_repair=pool_leak",
        "pool_repair=pump_repair",
    ];
    assert_eq!(pairs, every);
    assert_eq!(asks, 1);
    assert_eq!(scalar(&pool, UNSURE).await, 1, "marked not certain");
}

/// INT-014, D-7596, D-7597: for a trade whose job types the rules list, a reading not sure of the
/// job type asks "Which fits best?" and stores none until she answers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unsure_job_type_of_a_listed_trade_asks_which_fits(pool: PgPool) {
    let names = ("roof_repair", "leak repair");
    let (trades, pairs, asks) = scripted(&pool, RAIN, names, (0.9, 0.79)).await;
    assert_eq!(trades, ["roof_repair"]);
    assert!(pairs.is_empty(), "{pairs:?}");
    assert_eq!(asks, 1, "the trade is known");
    let fits = "SELECT count(*) FROM messaging.outbox WHERE template_id = 'which_fits'";
    assert_eq!(scalar(&pool, fits).await, 1);
}

/// INT-040, INT-021, D-7596: a reading not sure of the trade is no reading: no job opens and the
/// fixed bank question goes, however sure it was of the job type.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unsure_trade_asks_the_bank_question(pool: PgPool) {
    let names = ("roof_repair", "leak repair");
    let (trades, pairs, asks) = scripted(&pool, RAIN, names, (0.79, 0.99)).await;
    assert!(
        trades.is_empty() && pairs.is_empty(),
        "{trades:?} {pairs:?}"
    );
    assert_eq!(asks, 2, "the bank question on the AI-off path");
}

/// AI-005, INT-021, D-7596: `none` and a job type of another category are each discarded, so the
/// fixed bank question goes, however sure the reading was.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_none_trade_asks_the_bank_question(pool: PgPool) {
    let (trades, _, asks) = scripted(&pool, RAIN, ("none", "leak repair"), (1.0, 1.0)).await;
    assert!(trades.is_empty(), "{trades:?}");
    assert_eq!(asks, 2);
    let discarded = "SELECT count(*) FROM ai.call_stat WHERE outcome = 'no_trade'";
    assert!(scalar(&pool, discarded).await >= 1, "discarded in code");
}

/// D-105, D-7596: a sure reading of an unlicensed trade never removes the licensed job type her
/// words name: both stay candidates.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_reading_never_removes_a_license_boundary_pair(pool: PgPool) {
    let words = "please paint the wall and fix the dead outlet";
    let names = ("handyman", "drywall patch");
    let (trades, pairs, _) = scripted(&pool, words, names, (0.95, 0.95)).await;
    assert_eq!(trades, ["handyman"]);
    assert_eq!(
        pairs,
        ["electrical=outlet_repair", "handyman=drywall_patch"]
    );
}

/// TD-AI-24 (AI-029, AI-023, INT-021): while the stand-in call is held the text's inbox row is
/// already committed (read from another connection) and, with a pool of one connection, another
/// task commits a write; held past the 1-second budget, the fixed bank question goes out at once
/// with one `timed_out` call record.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_a_held_call_holds_no_connection_and_times_out(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("pool of one");
    let app = route(&one, Environment::Test, Some(client(&one, &relay).await));
    first_text(&pool, &app, &relay).await;
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, 2, ZIP_WORDS).await }
    });
    relay.wait_for_call(1).await;
    let inbox = scalar(&pool, "SELECT count(*) FROM messaging.inbox").await;
    assert_eq!(inbox, 2, "the inbox row is committed before the AI answers");
    let mut tx = one.begin().await.expect("the one connection is free");
    sqlx::query("INSERT INTO core.task (kind, payload, run_at) VALUES ('test.noop', '{}', now())")
        .execute(&mut *tx)
        .await
        .expect("write");
    tx.commit().await.expect("commit");
    assert_eq!(sent.await.expect("route"), StatusCode::OK);
    relay.hold.send_replace(false);
    assert_eq!(
        trade_asks(&pool).await,
        1,
        "the bank question after the budget"
    );
    let timed_out = "SELECT count(*) FROM ai.call_stat WHERE outcome = 'timed_out'";
    assert_eq!(scalar(&pool, timed_out).await, 1);
}

/// TD-AI-24 (AI-023, INT-021): the stand-in's 529 on every attempt gives the fixed bank question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_overloaded_on_every_attempt_gives_the_bank_question(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let (status, _) = exchange(si.1, "/_stand_in/faults", &[], br#"{"ai": "529"}"#).await;
    assert_eq!(status, 200);
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    to_trade_step(&pool, &app, &relay).await;
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    assert!(relay.calls() >= 1, "the reading reached the stand-in");
    assert_eq!(handyman_jobs(&pool).await, 0);
    assert_eq!(
        trade_asks(&pool).await,
        2,
        "the bank question on the AI-off path"
    );
}

/// TD-AI-24 (AI-008): with the switch off and the route's environment live, nothing reaches the
/// stand-in and the fixed bank question goes out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_switch_off_in_live_reaches_nothing(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Live, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    assert_eq!(relay.calls(), 0, "nothing reached the stand-in");
    assert_eq!(trade_asks(&pool).await, 2, "the bank question each time");
}

/// TD-AI-24 (AI-028): a text before the ZIP and area check passed (an out-of-area ZIP) makes no
/// call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_no_call_before_the_area_check(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    assert_eq!(text(&app, 2, "85004").await, StatusCode::OK);
    assert_eq!(relay.calls(), 0, "an out-of-area ZIP makes no call");
}

/// Runs the in-area ZIP and trade reply after the first text, with the request's consent record
/// removed first when `withdraw` is set; returns the AI calls made and trade questions queued.
async fn consent_case(pool: &PgPool, withdraw: bool) -> (usize, i64) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(pool, Environment::Test, Some(client(pool, &relay).await));
    first_text(pool, &app, &relay).await;
    if withdraw {
        sqlx::query("DELETE FROM intake.consent_record")
            .execute(pool)
            .await
            .expect("no consent record");
    }
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    (relay.calls(), trade_asks(pool).await)
}

/// TD-AI-24 (AI-028, D-7273): a text before the consent text went (its record gone, so the request
/// may not be texted) makes no call and queues no trade question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_no_call_before_the_consent_text(pool: PgPool) {
    assert_eq!(
        consent_case(&pool, true).await,
        (0, 0),
        "no call, no question"
    );
}

/// TD-AI-24 control (D-7273): the same texts with the consent record in place do reach the AI, so
/// the consent case above can fail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_consent_in_place_makes_calls(pool: PgPool) {
    let (calls, _) = consent_case(&pool, false).await;
    assert!(
        calls > 0,
        "the in-area texts reach the AI with consent in place"
    );
}

/// TD-AI-24 (AI-029, D-2065): an AI turn stopped after the webhook committed (its request dropped
/// while the call is held) still gets its step asked by the queued backstop, on the AI-off path.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_a_stopped_turn_is_asked_by_the_backstop(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, 2, ZIP_WORDS).await }
    });
    relay.wait_for_call(1).await;
    sent.abort();
    assert!(sent.await.is_err(), "the turn was stopped");
    assert_eq!(trade_asks(&pool).await, 0, "nothing asked yet");
    run_backstop(&pool).await;
    assert_eq!(trade_asks(&pool).await, 1, "the backstop asked the step");
    run_backstop(&pool).await;
    assert_eq!(trade_asks(&pool).await, 1, "once");
    relay.hold.send_replace(false);
}

/// TD-AI-24, D-7285 (a) (INT-005): a 911 hold set after the hand-off and before the turn applies
/// (and before the backstop runs) queues no trade question, by the turn or the backstop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_a_911_hold_before_the_turn_queues_nothing(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    let before = outbox(&pool).await;
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, 2, ZIP_WORDS).await }
    });
    relay.wait_for_call(1).await;
    hold_911(&pool).await;
    relay.hold.send_replace(false);
    assert_eq!(sent.await.expect("route"), StatusCode::OK);
    run_backstop(&pool).await;
    assert_eq!(
        trade_asks(&pool).await,
        0,
        "no trade question during the hold"
    );
    assert_eq!(outbox(&pool).await, before, "nothing queued");
    assert_eq!(scalar(&pool, HELD).await, 0, "a held turn keeps no words");
}

/// TD-AI-24, D-7285 (a) (INT-005): a turn stopped after the hand-off, then a 911 hold set before
/// the queued backstop runs: the backstop queues no trade question and keeps no words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_a_911_hold_before_the_backstop_queues_nothing(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    let before = outbox(&pool).await;
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, 2, ZIP_WORDS).await }
    });
    relay.wait_for_call(1).await;
    sent.abort();
    assert!(sent.await.is_err(), "the turn was stopped");
    hold_911(&pool).await;
    run_backstop(&pool).await;
    assert_eq!(
        trade_asks(&pool).await,
        0,
        "no trade question during the hold"
    );
    assert_eq!(outbox(&pool).await, before, "nothing queued");
    assert_eq!(
        scalar(&pool, HELD).await,
        0,
        "a held backstop keeps no words"
    );
    relay.hold.send_replace(false);
}

/// Text `n` at the trade step with its reading held while a 911 hold starts (INT-005): the turn
/// then finds the hold, sends nothing and leaves its hand-off pending.
async fn turn_during_hold(
    pool: &PgPool,
    app: &(Arc<ManualClock>, Router),
    relay: &Relay,
    (n, words, call): (u32, &'static str, usize),
) {
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, n, words).await }
    });
    relay.wait_for_call(call).await;
    hold_911(pool).await;
    relay.hold.send_replace(false);
    assert_eq!(sent.await.expect("route"), StatusCode::OK);
}

/// TD-AI-24, D-7288 (1)-(3), D-7289 (i) (INT-005): a 911 hold starts before the turn applies, the
/// backstop runs during the hold (nothing goes), then SAFE: exactly one `trade_ask`, and a later
/// backstop adds none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_hold_backstop_then_safe_asks_the_trade_once(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    turn_during_hold(&pool, &app, &relay, (2, ZIP_WORDS, 1)).await;
    run_backstop(&pool).await;
    assert_eq!(trade_asks(&pool).await, 0, "nothing during the hold");
    assert_eq!(text(&app, 3, "SAFE").await, StatusCode::OK);
    assert_eq!(trade_asks(&pool).await, 1, "one trade question after SAFE");
    run_backstop(&pool).await;
    assert_eq!(trade_asks(&pool).await, 1, "still one after the backstop");
}

/// TD-AI-24, D-7288 (2)-(3), D-7289 (ii) (INT-005, INT-014): `trade_ask` asked once, her reply
/// handed off and its turn held by a 911 hold, SAFE within the 30 s before the backstop, then the
/// backstop: still one `trade_ask` after SAFE.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_asked_once_hold_safe_then_backstop_asks_once(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    to_trade_step(&pool, &app, &relay).await;
    turn_during_hold(&pool, &app, &relay, (3, NO_TRADE, 1)).await;
    assert_eq!(trade_asks(&pool).await, 1, "nothing during the hold");
    assert_eq!(text(&app, 4, "SAFE").await, StatusCode::OK);
    assert_eq!(trade_asks(&pool).await, 2, "one trade question after SAFE");
    run_backstop(&pool).await;
    assert_eq!(trade_asks(&pool).await, 2, "still one after the backstop");
}

/// INT-005: a 911 text queued and not yet answered SAFE in every request: the hold.
async fn hold_911(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, text_queued_at, \
         warned_by, created_at) SELECT id, gen_random_uuid(), 'gas', now(), 'text', now() \
         FROM intake.conversation",
    )
    .execute(pool)
    .await
    .expect("911 hold");
}

/// TD-AI-24 (AI-029, PRIV-008, D-7274): a hand-off superseded by a newer text in the request is
/// never taken, and its backstop still purges its held words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_a_superseded_hand_off_keeps_no_words(pool: PgPool) {
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    first_text(&pool, &app, &relay).await;
    relay.hold.send_replace(true);
    let sent = tokio::spawn({
        let app = (Arc::clone(&app.0), app.1.clone());
        async move { text(&app, 2, ZIP_WORDS).await }
    });
    relay.wait_for_call(1).await;
    sent.abort();
    assert!(sent.await.is_err(), "the older turn was stopped");
    relay.hold.send_replace(false);
    assert_eq!(text(&app, 3, PAINT).await, StatusCode::OK);
    assert_eq!(scalar(&pool, HELD).await, 1, "the older words still held");
    backstop(
        &pool,
        "SELECT id, payload FROM core.task WHERE kind = $1 ORDER BY id ASC LIMIT 1",
    )
    .await;
    assert_eq!(
        scalar(&pool, HELD).await,
        0,
        "a superseded hand-off keeps no words"
    );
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

impl Capture {
    fn text(&self) -> String {
        self.0.lock().expect("log").clone()
    }
}

/// TD-AI-25 (SEC-001, AI-021): `api` mode in the test environment with the fake key sentinel:
/// start-up builds the client, makes no call and logs no part of the sentinel.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_api_start_up_logs_no_key(pool: PgPool) {
    let log = Capture::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    let extra = [
        ("LAFTLY_ADAPTER_MODE_AI", "api"),
        ("LAFTLY_AI_API_KEY", KEY_SENTINEL),
    ];
    let (settings, pairs) = app_settings("test", &extra);
    let built = ai_client::ai_from_settings(&settings, &pool, &pairs).await;
    assert!(built.expect("start-up").is_some(), "one client built");
    let alerts = scalar(&pool, "SELECT count(*) FROM ops.alert").await;
    assert_eq!(alerts, 0, "no alert with a key");
    for part in KEY_SENTINEL.split('-') {
        assert!(
            !log.text().contains(part),
            "the log holds no part of the key"
        );
    }
    let bad = [
        ("LAFTLY_ADAPTER_MODE_AI", "api"),
        ("LAFTLY_AI_API_KEY", "bad\nkey"),
    ];
    let (settings, pairs) = app_settings("test", &bad);
    let refused = ai_client::ai_from_settings(&settings, &pool, &pairs).await;
    let error = refused.err().expect("a bad key stops start-up").to_string();
    assert!(
        error.contains("LAFTLY_AI_API_KEY") && !error.contains("bad"),
        "{error}"
    );
}

/// TD-AI-25 (D-2065, SEC-001): live with `LAFTLY_AI_API_KEY` unset: start-up succeeds with no
/// client, one High alert and one log line name the missing setting and no value, and every step
/// takes the AI-off path with no request leaving the process.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_no_key_in_live_runs_ai_off(pool: PgPool) {
    let log = Capture::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    let (settings, pairs) = app_settings("live", &[]);
    let built = ai_client::ai_from_settings(&settings, &pool, &pairs).await;
    assert!(built.expect("start-up succeeds").is_none(), "no client");
    let high =
        "SELECT count(*) FROM ops.alert WHERE kind = 'ai.api_key_missing' AND severity = 'high'";
    assert_eq!(scalar(&pool, high).await, 1, "one high alert");
    let lines: Vec<String> = log
        .text()
        .lines()
        .filter(|l| l.contains("LAFTLY_AI_API_KEY"))
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 1, "one log line names the setting: {lines:?}");
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Live, None);
    to_trade_step_off(&pool, &app).await;
    assert_eq!(relay.calls(), 0, "no request left the process");
}

/// TD-AI-25 (D-2065, D-7289, SEC-001): a client chosen (`api` mode, a key set) with no
/// `LAFTLY_ID_SECRET`, or a blank one, builds no client: one High alert and one log line each
/// name the missing setting, and no value is logged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_no_id_secret_runs_ai_off_with_alert(pool: PgPool) {
    let log = Capture::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    let extra = [
        ("LAFTLY_ADAPTER_MODE_AI", "api"),
        ("LAFTLY_AI_API_KEY", KEY_SENTINEL),
    ];
    let (settings, pairs) = app_settings("test", &extra);
    let without = |blank: bool| -> Vec<(String, String)> {
        let mut kept: Vec<_> = pairs
            .iter()
            .filter(|(k, _)| k != "LAFTLY_ID_SECRET")
            .cloned()
            .collect();
        if blank {
            kept.push(("LAFTLY_ID_SECRET".to_owned(), " ".to_owned()));
        }
        kept
    };
    for (blank, lines) in [(false, 1), (true, 2)] {
        let built = ai_client::ai_from_settings(&settings, &pool, &without(blank)).await;
        assert!(built.expect("start-up succeeds").is_none(), "no client");
        let named = log
            .text()
            .lines()
            .filter(|l| l.contains("LAFTLY_ID_SECRET"))
            .count();
        assert_eq!(named, lines, "one log line names the setting each time");
    }
    let high =
        "SELECT count(*) FROM ops.alert WHERE kind = 'ai.api_key_missing' AND severity = 'high'";
    assert_eq!(scalar(&pool, high).await, 1, "one high alert");
    for value in [KEY_SENTINEL, ID_SECRET] {
        assert!(!log.text().contains(value), "the log holds no value");
    }
}

/// [`to_trade_step`] for a route with no client: the bank question each time.
async fn to_trade_step_off(pool: &PgPool, app: &(Arc<ManualClock>, Router)) {
    catalog(pool).await;
    assert_eq!(text(app, 1, NO_TRADE).await, StatusCode::OK);
    assert_eq!(text(app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(text(app, 3, PAINT).await, StatusCode::OK);
    assert_eq!(trade_asks(pool).await, 2);
}

/// TD-AI-25 (AI-004, SEC-001, PRIV-016, D-7285 (c)): in `stand_in` mode a full text turn whose
/// text states a fake name and phone sends neither in any request body the stand-in received, and
/// the captured logs hold no `x-api-key` value, no request body and no part of the name or phone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_25_a_text_turn_sends_and_logs_no_name_phone_or_key(pool: PgPool) {
    let log = Capture::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    let si = stand_in();
    let relay = start_relay(&si).await;
    let app = route(&pool, Environment::Test, Some(client(&pool, &relay).await));
    to_trade_step(&pool, &app, &relay).await;
    let words = format!("I am {NAME_FIRST} {NAME_LAST}, call {PHONE_SPOKEN}, {PAINT}");
    assert_eq!(text(&app, 3, &words).await, StatusCode::OK);
    assert_eq!(relay.calls(), 1, "the reading reached the stand-in");
    let bodies = relay.bodies.lock().expect("bodies").join("\n");
    let keys = relay.keys.lock().expect("keys").clone();
    let logged = log.text();
    for part in [NAME_FIRST, NAME_LAST, PHONE_SPOKEN, PHONE_DIGITS] {
        assert!(!bodies.contains(part), "a request body held {part:?}");
        assert!(!logged.contains(part), "the log held {part:?}");
    }
    assert!(bodies.contains("paint"), "the scrubbed words were sent");
    for key in keys {
        assert!(
            !key.is_empty() && !logged.contains(&key),
            "the log held the x-api-key value"
        );
    }
    assert!(
        !logged.contains("max_tokens") && !logged.contains("output_config"),
        "no body logged"
    );
}

/// The Spanish switch turned on with a fake review of every Spanish template (TXT-039).
async fn spanish_on(pool: &PgPool) {
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-01".parse().expect("date")),
        reviewer: "FAKE-T299-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-01".parse().expect("date")),
        note_reference: "FAKE-T299-CAMPAIGN".to_owned(),
        sample: "FAKE-T299-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let mut db = pool.acquire().await.expect("db");
    let at = "2026-11-02T16:00:00Z".parse().expect("instant");
    let on = turn_spanish_on(&mut db, Uuid::from_u128(0x299), &records, at).await;
    assert_eq!(on, Ok(SpanishChange::Changed), "switch on");
}

/// The languages of the queued `template` texts, sorted.
async fn languages(pool: &PgPool, template: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT language FROM messaging.outbox WHERE template_id = $1 ORDER BY language",
    )
    .bind(template)
    .fetch_all(pool)
    .await
    .expect("languages")
}

/// TXT-003, TXT-039, TXT-043 (T299, D-7276): with the Spanish switch on, a Spanish request's
/// step-5 text taken by the route's AI turn after the commit goes out in Spanish, as the consent
/// text did inside the delivery: the turn reads the stored switch, not the route's defaults.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_24_the_turn_after_the_commit_follows_the_spanish_switch(pool: PgPool) {
    catalog(&pool).await;
    spanish_on(&pool).await;
    let app = route(&pool, Environment::Test, None);
    assert_eq!(text(&app, 1, SPANISH).await, StatusCode::OK);
    assert_eq!(languages(&pool, "consent").await, ["es"], "Spanish consent");
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(
        languages(&pool, "trade_ask").await,
        ["es"],
        "the step-5 text in Spanish"
    );
}

/// TD-AI-25 (D-2065, D-7289), L-3419: invalid AI-only settings do not stop start-up when a
/// missing credential already disables the client; an enabled client still refuses them.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3419_invalid_ai_config_does_not_block_ai_off(pool: PgPool) {
    let bad = ("LAFTLY_AI_TIMEOUT_SECONDS", "9");
    let (settings, pairs) = app_settings("live", &[bad]);
    let built = ai_client::ai_from_settings(&settings, &pool, &pairs).await;
    assert!(
        built.expect("start-up succeeds without a key").is_none(),
        "no client without a key"
    );

    let extra = [
        ("LAFTLY_ADAPTER_MODE_AI", "api"),
        ("LAFTLY_AI_API_KEY", KEY_SENTINEL),
        bad,
    ];
    let (settings, pairs) = app_settings("test", &extra);
    let no_secret: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k != "LAFTLY_ID_SECRET")
        .cloned()
        .collect();
    let built = ai_client::ai_from_settings(&settings, &pool, &no_secret).await;
    assert!(
        built.expect("start-up succeeds without a secret").is_none(),
        "no client without the ID secret"
    );

    let refused = ai_client::ai_from_settings(&settings, &pool, &pairs).await;
    let error = refused
        .err()
        .expect("an enabled client still validates its config")
        .to_string();
    assert!(error.contains(bad.0), "{error}");
}

/// L-3413 (OPS-049, D-2065): with no AI key and the alert table locked, start-up still goes on with AI
/// off within seconds; the write cut off leaves no waiting connection in the pool.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3413_a_stalled_alert_write_does_not_hold_the_start(pool: PgPool) {
    let mut lock = pool.begin().await.expect("begin");
    sqlx::query("LOCK TABLE ops.alert IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .expect("lock");
    let one = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(3))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("pool of one");
    let (settings, pairs) = app_settings("live", &[]);
    let start = ai_client::ai_from_settings(&settings, &one, &pairs);
    let built = tokio::time::timeout(Duration::from_secs(20), start).await;
    let built = built.expect("start-up is not held");
    assert!(built.expect("start-up succeeds").is_none(), "AI off");
    let answered = sqlx::query("SELECT 1").execute(&one).await;
    assert!(answered.is_ok(), "the pool's one place is free again");
    lock.rollback().await.expect("rollback");
}
