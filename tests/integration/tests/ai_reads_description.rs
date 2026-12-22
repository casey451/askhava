//! The AI reads her description at step 5, never the ZIP.
//! Requirements: INT-049, INT-007, AI-028, AI-029, PRIV-008, LIC-017, INT-019, INT-022 (TD-INT-22).
//! Decisions: D-7601, D-5178, D-5400.
//!
//! Through the real inbound-text route (`app/server/src/inbound_text.rs`, compiled in with
//! `#[path]`) and the real AI client (`TurnClient`, so every gate of `read_message` runs) against
//! PostgreSQL. The transport is in-process: it keeps each request body and answers with the
//! reading a case scripts. The first texts here name no keyword trade. All data is fake.

mod covering_handyman;

use std::sync::{Arc, Mutex};

use askhava_ai::api::{AiConfig, Endpoint, Fault, Reply, Transport};
use askhava_core::api::{Clock, Environment, Lease, ManualClock, Registry, WorkerId, claim};
use askhava_core::api::{IdSecret, Outcome};
use askhava_intake::api::rules::{Inbound, Settings as IntakeSettings};
use askhava_intake::api::{
    JobTextKeys, RawReply, SharedAi, TextIn, TurnClient, handing_off, receive_raw_reply,
    register_request_wait, run_ai_turn,
};
use askhava_privacy::api::Vault;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::{Extension, Router};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use covering_handyman::covering_handyman;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::SignedDuration;
use secrecy::SecretString;
use serde_json::{Value, json};
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550144";
const LAFTLY: &str = "+19285550100";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const ZIP: &str = "86403";
/// A two-word first text: it opens no job (INT-007), so nothing is held.
const SHORT: &str = "hello there";
/// A first text of more than two words no keyword rule names a trade for.
const RAIN: &str = "water gets in at the top of the house in storms";
/// Another; the covering business does this work.
const PAINT: &str = "please paint the wall";
const HANDYMAN: (&str, &str, f64) = ("handyman", "drywall patch", 0.95);
const NONE: (&str, &str, f64) = ("none", "drywall patch", 0.95);

/// The in-process transport: each request body, and the (trade, job type, confidence) it answers.
struct Scripted {
    bodies: Mutex<Vec<String>>,
    reading: (&'static str, &'static str, f64),
}

impl Transport for &'static Scripted {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.bodies.lock().expect("bodies").push(body.to_string());
        let (trade, job_type, sure) = self.reading;
        let fields = json!({"trade": trade, "trade_confidence": sure, "job_type": job_type,
            "job_type_confidence": sure, "emergency": false, "urgent": false, "language": "en",
            "major": false, "missing_info": []});
        Ok(Reply {
            body: json!({"id": "msg_fake01", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": fields.to_string()}]}),
            request_id: Some("req_fake01".to_owned()),
        })
    }
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
}

type App = (Arc<ManualClock>, Router);

/// The route over `pool` with `ai` as its client (`None`: AI off) and its clock, the catalog and
/// one covering handyman loaded.
async fn route(pool: &PgPool, ai: Option<&'static Scripted>) -> App {
    let mut db = pool.acquire().await.expect("db");
    askhava_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    covering_handyman(&mut db).await;
    let clock = Arc::new(ManualClock::new(
        "2026-11-02T17:00:00Z".parse().expect("instant"),
    ));
    let router = routes(Arc::new(Webhooks {
        pool: pool.clone(),
        clock: clock.clone(),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from(ID_SECRET),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    }));
    let Some(transport) = ai else {
        return (clock, router);
    };
    let config = AiConfig::from_pairs([]).expect("config");
    let client = Arc::new(TurnClient::new(transport, config)) as SharedAi;
    (clock, router.layer(Extension(client)))
}

/// A transport answering `reading`, kept for the test's life.
fn scripted(reading: (&'static str, &'static str, f64)) -> &'static Scripted {
    Box::leak(Box::new(Scripted {
        bodies: Mutex::new(Vec::new()),
        reading,
    }))
}

/// Every request body so far; none may hold a ZIP (INT-049).
fn bodies(ai: &Scripted) -> Vec<String> {
    let bodies = ai.bodies.lock().expect("bodies").clone();
    for body in &bodies {
        assert!(!body.contains(ZIP), "the ZIP reached the AI: {body}");
    }
    bodies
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

/// Sends `words` as the texts 1, 2, ... in turn.
async fn walk(app: &App, words: &[&str]) {
    for (n, words) in (1..).zip(words) {
        assert_eq!(text(app, n, words).await, StatusCode::OK, "{words}");
    }
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.expect(sql)
}

/// How many `template` texts are queued.
async fn queued(pool: &PgPool, template: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE template_id = $1")
        .bind(template)
        .fetch_one(pool)
        .await
        .expect("outbox")
}

async fn strings(pool: &PgPool, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(pool).await.expect(sql)
}

/// Every stored text of hers, held or kept.
const WORDS: &str = "SELECT words FROM quotes.job_description ORDER BY recorded_at, id";
/// The texts held under a request's own ID.
const HOLDS: &str = "SELECT d.words FROM quotes.job_description d \
                     JOIN intake.conversation c ON c.id = d.job_id";
/// The texts kept under a request's first job.
const KEPT: &str = "SELECT d.words FROM quotes.job_description d \
                    JOIN intake.conversation c ON c.job_id = d.job_id";
const CLOSED: &str = "SELECT count(*) FROM intake.conversation WHERE closed_at IS NOT NULL";
const JOBS: &str = "SELECT count(*) FROM jobs.job";

/// A1 (INT-049, AI-028): the ZIP's turn makes one call, and it reads her first description, never
/// the ZIP, also when the first text itself gave one; a reading of no trade asks `trade_ask`.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_the_zip_turn_reads_her_description(pool: PgPool) {
    let ai = scripted(NONE);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[&format!("86403 {RAIN}")]).await;
    assert_eq!(strings(&pool, HOLDS).await, [RAIN], "held with no ZIP");
    assert!(bodies(ai).is_empty(), "no call before the area check");
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    let bodies = bodies(ai);
    assert_eq!(bodies.len(), 1, "one reading");
    assert!(bodies[0].contains(RAIN), "{}", bodies[0]);
    assert_eq!(queued(&pool, "trade_ask").await, 1);
    assert_eq!(strings(&pool, WORDS).await, [RAIN], "still held, once");
}

/// A2 (INT-040, PRIV-008, LIC-017): a sure reading of her description opens its trade's job with
/// no trade question; the coverage line goes out and the hold is now the job's kept words.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_sure_reading_of_her_description_opens_the_job(pool: PgPool) {
    let ai = scripted(HANDYMAN);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[PAINT, ZIP]).await;
    assert_eq!(bodies(ai).len(), 1);
    assert_eq!(queued(&pool, "trade_ask").await, 0, "no trade question");
    let links = "SELECT split_part(question_id, '.', 2) FROM intake.intake_answer \
                 WHERE question_id LIKE 'job.%'";
    assert_eq!(strings(&pool, links).await, ["handyman"]);
    assert_eq!(
        queued(&pool, "coverage_count_one").await,
        1,
        "the coverage line"
    );
    assert_eq!(strings(&pool, KEPT).await, [PAINT]);
    assert_eq!(strings(&pool, WORDS).await, [PAINT], "the hold is gone");
}

/// A3 (INT-007, AI-028): a two-word first text holds nothing, so a bare ZIP makes no call and hands
/// nothing off; `trade_ask` goes out at once. A later answer that is only a phone number, cut by the
/// scrubber, is nothing to read either.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_bare_zip_makes_no_call(pool: PgPool) {
    let ai = scripted(HANDYMAN);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[SHORT, ZIP, "928-555-0142"]).await;
    assert!(bodies(ai).is_empty(), "nothing to read");
    assert_eq!(
        queued(&pool, "trade_ask").await,
        2,
        "asked at once each time"
    );
    let handed = "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'ai_turn.%'";
    assert_eq!(count(&pool, handed).await, 0, "nothing handed off");
    assert!(strings(&pool, WORDS).await.is_empty(), "nothing held");
}

/// A4 (INT-049): a trade answer that repeats the ZIP is read without it, after her held
/// description when there is one; the answer is never kept.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_trade_answer_is_read_without_its_zip(pool: PgPool) {
    let ai = scripted(NONE);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[SHORT, ZIP, &format!("86403 {RAIN}")]).await;
    let read = bodies(ai);
    assert_eq!(read.len(), 1, "only the answer had words");
    assert!(read[0].contains(RAIN), "{}", read[0]);
    assert!(strings(&pool, WORDS).await.is_empty(), "no answer kept");
}

/// A4 (AI-028, INT-016): with a held description, her later trade answer is read after it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_trade_answer_is_read_after_her_description(pool: PgPool) {
    let ai = scripted(NONE);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[RAIN, ZIP, "up by the chimney 86403"]).await;
    let read = bodies(ai);
    assert_eq!(read.len(), 2, "one reading a turn");
    let both = format!("{RAIN} up by the chimney");
    assert!(read[1].contains(&both), "{}", read[1]);
    assert_eq!(
        strings(&pool, WORDS).await,
        [RAIN],
        "the answer is not kept"
    );
}

/// `words` as her text `n` given to intake as typed, with no scrub before it (the route scrubs
/// first, so only this entry shows intake's own order), then its AI turn. Returns the text held
/// for the AI in between, if one was handed off.
async fn unscrubbed(pool: &PgPool, ai: &'static Scripted, (n, words): (u8, &str)) -> Vec<String> {
    let (id, vault) = (SecretString::from(ID_SECRET), vault());
    let raw = SecretString::from(words.to_owned());
    let start: jiff::Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x7601_0000 + u128::from(n)),
        contact: Uuid::from_u128(0x7601),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: start + SignedDuration::from_mins(i64::from(n)),
    };
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let settings = IntakeSettings::default();
    let mut tx = pool.begin().await.expect("begin");
    let reply = receive_raw_reply(&mut tx, &id, (&msg, keys), (settings, &[]));
    let (done, hand) = handing_off(reply).await;
    done.expect("reply");
    tx.commit().await.expect("commit");
    let held = "SELECT words FROM quotes.job_description WHERE job_id = $1";
    let held = sqlx::query_scalar(held).bind(msg.inbox_id).fetch_all(pool);
    let held = held.await.expect("held");
    if let Some(hand) = hand {
        let client = TurnClient::new(ai, AiConfig::from_pairs([]).expect("config"));
        let ai = (Some(&client as _), Environment::Test);
        run_ai_turn(pool, &id, ai, hand, settings)
            .await
            .expect("AI turn");
    }
    held
}

/// INT-049, AI-002, AI-028, PRIV-008: a street with a five-digit house number and an oddly spaced
/// phone are scrubbed before the ZIP is cut, in a first text and in a reply: neither the stored
/// text nor the AI's holds any part of them, nor a spaced ZIP.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_street_and_a_phone_go_before_the_zip_cut(pool: PgPool) {
    let _app = route(&pool, None).await;
    let ai = scripted(NONE);
    let first = "water gets in at the top at 12345 Mesquite, or call 928 55501 42";
    let kept = "water gets in at the top at [removed] or call [removed]";
    unscrubbed(&pool, ai, (1, first)).await;
    assert_eq!(strings(&pool, HOLDS).await, [kept]);
    assert_eq!(unscrubbed(&pool, ai, (2, ZIP)).await, [kept]);
    let reply = "up high at 12345 Mesquite, or call 928 55501 42 thanks 86 403";
    let read = format!("{kept} up high at [removed] or call [removed] thanks");
    assert_eq!(unscrubbed(&pool, ai, (3, reply)).await, [read.as_str()]);
    let bodies = bodies(ai);
    assert_eq!(bodies.len(), 2, "one reading a turn");
    assert!(bodies[0].contains(kept), "{}", bodies[0]);
    assert!(bodies[1].contains(&read), "{}", bodies[1]);
    for body in &bodies {
        for part in ["Mesquite", "12345", "55501", "86 403"] {
            assert!(!body.contains(part), "{part} reached the AI: {body}");
        }
    }
    assert_eq!(strings(&pool, WORDS).await, [kept], "only the first text");
}

/// A5 (PRIV-008, INT-022): an out-of-area ZIP closes the request with no job and deletes the hold.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_an_out_of_area_close_deletes_the_hold(pool: PgPool) {
    let ai = scripted(HANDYMAN);
    let app = route(&pool, Some(ai)).await;
    walk(&app, &[RAIN]).await;
    assert_eq!(strings(&pool, HOLDS).await, [RAIN]);
    assert_eq!(text(&app, 2, "85004").await, StatusCode::OK);
    assert_eq!(count(&pool, CLOSED).await, 1);
    assert!(strings(&pool, WORDS).await.is_empty(), "nothing left");
    assert!(bodies(ai).is_empty(), "no call out of area");
}

/// A5 (PRIV-008, INT-019): the 72-hour close of a request with no job deletes the hold: her
/// description's, and D-5400's hold of a two-word trade text.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_the_no_reply_close_deletes_the_hold(pool: PgPool) {
    let app = route(&pool, None).await;
    for (n, first) in [(1, RAIN), (2, "sticky door")] {
        assert_eq!(text(&app, n, first).await, StatusCode::OK);
        assert_eq!(strings(&pool, HOLDS).await, [first]);
        app.0.advance(SignedDuration::from_hours(73));
        run_waits(&pool, &app.0).await;
        assert_eq!(count(&pool, CLOSED).await, i64::from(n), "{first}");
        assert!(strings(&pool, WORDS).await.is_empty(), "{first}");
    }
    assert_eq!(count(&pool, JOBS).await, 0, "no job was opened");
}

/// Runs every due request wait (INT-019) as the worker does.
async fn run_waits(pool: &PgPool, clock: &Arc<ManualClock>) {
    let id = SecretString::from(ID_SECRET);
    let link = IdSecret::new(1, id.clone()).expect("link key");
    let keys = Arc::new(JobTextKeys::new(link, id.clone(), vault()));
    let mut registry = Registry::new();
    let shared: Arc<dyn Clock> = clock.clone();
    register_request_wait(&mut registry, &id, Some(keys), &shared);
    let owner = WorkerId::new(pool).await.expect("worker");
    let due = claim(pool, owner, clock.now(), Lease::WORKER.length, 100).await;
    for task in due.expect("claim") {
        if task.kind == "intake.request_no_reply" {
            let ran = registry.run(pool, clock.as_ref(), owner, task, Lease::WORKER);
            assert_eq!(ran.await.expect("run"), Outcome::Done);
        }
    }
}

/// A6 (LIC-017, D-5178): with AI off, a first text naming a move out of Arizona and no trade is
/// refused at step 5 once "movers" names the trade.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_22_a_held_move_out_of_state_is_refused(pool: PgPool) {
    let app = route(&pool, None).await;
    walk(&app, &["relocating to Las Vegas next month", ZIP]).await;
    assert_eq!(queued(&pool, "trade_ask").await, 1);
    assert_eq!(count(&pool, CLOSED).await, 0);
    assert_eq!(text(&app, 3, "movers").await, StatusCode::OK);
    assert_eq!(queued(&pool, "not_covered").await, 1, "refused");
    assert_eq!(count(&pool, CLOSED).await, 1);
    assert!(strings(&pool, HOLDS).await.is_empty(), "no hold left");
}
