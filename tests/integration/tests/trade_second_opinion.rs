//! The second opinion on a keyword trade, and the numbered trade question.
//! Requirements: INT-013, INT-015, INT-012, INT-040, INT-021, INT-032, INT-005, INT-049, INT-007, INT-010,
//! AI-011, AI-028, AI-029, TXT-003 (TD-INT-22). Decisions: D-7602, D-7609, D-7614, D-103, D-104, D-105.
//!
//! Through the real inbound-text route (`app/server/src/inbound_text.rs`, compiled in with
//! `#[path]`) and the real AI client (`TurnClient`) against PostgreSQL, over an in-process
//! transport that keeps each request body and answers as a case scripts. The page cases are in
//! `trade_second_opinion_page.rs`. No business gets a card, count line or release for a trade
//! before she answers. All data is fake.

mod covering_handyman;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::{Extension, Router};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use covering_handyman::covering_handyman;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::SignedDuration;
use laftly_ai::api::{AiConfig, Endpoint, Fault, Reply, Transport};
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_core::api::{Claimed, Clock, Environment, ManualClock};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    AI_TURN_KIND, RawReply, SharedAi, TextIn, TurnClient, keyword_reading, receive_raw_reply,
    run_ai_turn_at,
};
use laftly_licensing::api::{ROC_HEADER, import_roc_list};
use laftly_messaging::api::{
    SpanishChange, SpanishRecords, spanish_template_versions, turn_spanish_on,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use serde_json::{Value, json};
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Row};
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550145";
const LAFTLY: &str = "+19285550100";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const ZIP: &str = "86403";
/// Reads as plumbing, a leak repair (license-boundary, D-105).
const LEAK: &str = "the hall ceiling is leaking again";
/// Two words that read as plumbing: it opens no job (INT-007).
const SHORT: &str = "sink leaks";
/// Reads as plumbing, then electrical.
const TWO: &str = "the toilet runs and the outlet is dead";
/// Reads as plumbing, then handyman; the covering business patches drywall.
const TOILET_WALL: &str = "the toilet runs and the drywall needs a patch";
/// Reads as handyman, drywall patch.
const WALL_ONLY: &str = "the drywall needs a patch badly";
/// Reads as handyman, then plumbing.
const WALL_TOILET: &str = "the drywall needs a patch and the toilet runs";
/// Reads as plumbing and is on the 911 list.
const GAS: &str = "I smell gas and the pipe is leaking";
const HANDYMAN: Script = Script::Reads("handyman", 0.9, "drywall patch", 0.9);
/// Fairly sure of the trade: enough to ask, not to act (D-7614).
const FAIRLY: Script = Script::Reads("handyman", 0.6, "drywall patch", 0.9);
const PLUMBING: Script = Script::Reads("plumbing_repair", 0.9, "leak repair", 0.9);
const STEM: &str =
    "Laftly: What kind of work is this mostly? Reply with the number or a few words.";

/// How the transport answers.
#[derive(Clone, Copy)]
enum Script {
    /// A reading: trade, its confidence, job type, its confidence.
    Reads(&'static str, f64, &'static str, f64),
    /// The connection fails.
    Fails,
    /// No answer within the reply budget (AI-023).
    Silent,
    /// A sure `handyman`, `drywall patch` reading after two seconds.
    Slow,
}

/// The in-process transport: each request body, the script, and a pool on which a 911 hold starts
/// while the first call is out (INT-005).
struct Scripted {
    bodies: Mutex<Vec<String>>,
    script: Script,
    hold: Mutex<Option<PgPool>>,
}

impl Transport for &'static Scripted {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.bodies.lock().expect("bodies").push(body.to_string());
        let hold = self.hold.lock().expect("hold").take();
        if let Some(pool) = hold {
            hold_911(&pool).await;
        }
        let (trade, sure, job_type, job_sure) = match self.script {
            Script::Reads(trade, sure, job_type, job_sure) => (trade, sure, job_type, job_sure),
            Script::Slow => {
                tokio::time::sleep(Duration::from_secs(2)).await;
                ("handyman", 0.9, "drywall patch", 0.9)
            }
            Script::Fails => return Err(Fault::Connection),
            Script::Silent => {
                tokio::time::sleep(Duration::from_secs(30)).await;
                return Err(Fault::Connection);
            }
        };
        let fields = json!({"trade": trade, "trade_confidence": sure, "job_type": job_type,
            "job_type_confidence": job_sure, "emergency": false, "urgent": false,
            "language": "en", "major": false, "missing_info": []});
        Ok(Reply {
            body: json!({"id": "msg_fake01", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": fields.to_string()}]}),
            request_id: Some("req_fake01".to_owned()),
        })
    }
}

/// A 911 text queued and not yet answered SAFE (INT-005).
async fn hold_911(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, text_queued_at, \
         warned_by, created_at) SELECT id, gen_random_uuid(), 'gas', now(), 'text', now() FROM intake.conversation",
    )
    .execute(pool)
    .await
    .expect("911 hold");
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
}

type App = (Arc<ManualClock>, Router);

/// The route over `pool` with `ai` as its client (`None`: AI off) and its clock, the catalog and
/// one covering handyman loaded.
async fn route(pool: &PgPool, ai: Option<&'static Scripted>) -> App {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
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

/// One active, welcomed R-37 plumber serving the town and ticking toilet repair.
async fn covering_plumber(db: &mut PgConnection) {
    let at = "2026-11-01T18:00:00Z".parse().expect("instant");
    let roc = format!("{ROC_HEADER}\nROC900137,R-37,Active,2012-05-01\n");
    let listed = "2026-11-01".parse().expect("date");
    import_roc_list(db, listed, &roc).await.expect("roc list");
    let b = create(db, false, at).await.expect("business");
    sqlx::query(
        "INSERT INTO licensing.license_check (business_id, source, license_number, list_date, \
         status, checked_at) VALUES ($1, 'roc', 'ROC900137', '2026-11-01', 'active', now())",
    )
    .bind(b)
    .execute(&mut *db)
    .await
    .expect("license");
    add_owner(db, b, Uuid::new_v4(), at).await.expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, at).await;
    checked.expect("active");
    request_welcome(db, b, at).await.expect("welcome");
    welcome_sent(db, b, at).await.expect("sent");
    let name = ("Sample Pipe LLC", None);
    save_business_name(db, b, name, None).await.expect("name");
    let actor = Actor::Business(b);
    let towns = set_towns(db, b, &["lake_havasu_city"], actor).await;
    towns.expect("towns");
    let choice = JobTypeChoice::new("plumbing_repair", "toilet repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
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
async fn text(app: &App, n: u32, words: &str) -> StatusCode {
    post(app, n, words, &[]).await
}

/// [`text`] with the extra form fields `media`.
async fn post(app: &App, n: u32, words: &str, media: &[(&'static str, &str)]) -> StatusCode {
    app.0.advance(SignedDuration::from_mins(1));
    post_now(app, n, words, media).await
}

/// [`post`] with the clock left where it is.
async fn post_now(app: &App, n: u32, words: &str, media: &[(&'static str, &str)]) -> StatusCode {
    let sid = format!("SM{n:032}");
    let mut fields = vec![
        ("MessageSid", sid.as_str()),
        ("From", HOME),
        ("To", LAFTLY),
        ("Body", words),
    ];
    fields.extend_from_slice(media);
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

async fn strings(pool: &PgPool, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(pool).await.expect(sql)
}

/// The bodies sent, turn by turn (one turn's share a time, so by words), of the texts after the ZIP question and consent;
/// an expired one has none (D-7649).
async fn sent(pool: &PgPool) -> Vec<String> {
    strings(
        pool,
        "SELECT body FROM messaging.outbox WHERE template_id NOT IN ('consent', 'zip_question', \
         'two_jobs') AND status <> 'expired' ORDER BY created_at, body",
    )
    .await
}

/// A transport answering as `script` says, kept for the test's life.
fn scripted(script: Script) -> &'static Scripted {
    Box::leak(Box::new(Scripted {
        bodies: Mutex::new(Vec::new()),
        script,
        hold: Mutex::new(None),
    }))
}

/// A route over `pool` with the AI answering as `script`, walked through `words`.
async fn walked(pool: &PgPool, script: Script, words: &[&str]) -> (App, &'static Scripted) {
    let ai = scripted(script);
    let app = route(pool, Some(ai)).await;
    walk(&app, words).await;
    (app, ai)
}

const JOBS: &str = "SELECT count(*) FROM jobs.job";
const LINKS: &str = "SELECT split_part(question_id, '.', 2) FROM intake.intake_answer \
                     WHERE question_id LIKE 'job.%' ORDER BY answered_at, id";
const TRADES: &str = "SELECT choice FROM intake.intake_answer WHERE question_id = 'trade_reading' \
                      ORDER BY answered_at, id";
const PAIRS: &str = "SELECT substr(question_id, 10) || ':' || choice FROM intake.intake_answer \
                     WHERE question_id LIKE 'job_type.%' ORDER BY 1";
const OPINION: &str = "SELECT choice FROM intake.intake_answer WHERE question_id = 'trade_opinion' \
                       ORDER BY answered_at, choice";
const HAND_OFFS: &str = "SELECT count(DISTINCT question_id) FROM intake.intake_answer \
                         WHERE question_id LIKE 'ai_turn.%'";
/// Everything that reaches a business, or says that something will.
const OUT: &str = "SELECT (SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE \
                   'trade_check%' OR question_id LIKE 'card.%' OR question_id LIKE 'coverage_done%') \
                   + (SELECT count(*) FROM core.task WHERE kind = 'intake.emergency_released') \
                   + (SELECT count(*) FROM messaging.outbox WHERE template_id LIKE 'coverage%' \
                   OR template_id = 'not_covered')";

/// The trade question with `options` after its stem.
fn question(options: &str) -> String {
    format!("{STEM} {options}")
}

/// Every keyword text here still reads as the trades its case intends (D-7597).
#[test]
fn td_int_22_the_texts_read_as_intended() {
    for (words, trades) in [
        (LEAK, &["plumbing_repair"][..]),
        (SHORT, &["plumbing_repair"]),
        (GAS, &["plumbing_repair"]),
        (TWO, &["plumbing_repair", "electrical"]),
        (TOILET_WALL, &["plumbing_repair", "handyman"]),
        (WALL_TOILET, &["handyman", "plumbing_repair"]),
        ("tengo una tubería rota en el baño", &["plumbing_repair"]),
    ] {
        assert_eq!(keyword_reading(words).trades, trades, "{words}");
    }
}

/// B1, B2 (INT-013, D-105, INT-009): a sure other trade gets the question alone, with nothing for a
/// business; "1" moves the same job to that trade, the plumbing leak still a candidate, so "Which
/// fits best?" follows, then the coverage line. No later reply is handed off (B13).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_other_trade_is_asked_then_moves_the_job(pool: PgPool) {
    let (app, ai) = walked(&pool, HANDYMAN, &[LEAK]).await;
    let job = strings(&pool, "SELECT id::text FROM jobs.job").await;
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert_eq!(count(&pool, OUT).await, 0, "nothing for a business yet");
    assert_eq!(strings(&pool, LINKS).await, ["plumbing_repair"]);
    assert_eq!(text(&app, 3, "1").await, StatusCode::OK);
    assert_eq!(strings(&pool, "SELECT id::text FROM jobs.job").await, job);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
    assert_eq!(strings(&pool, TRADES).await, ["handyman"]);
    assert_eq!(
        strings(&pool, PAIRS).await,
        ["handyman:drywall_patch", "plumbing_repair:leak_repair"]
    );
    let was = "SELECT choice FROM intake.intake_answer WHERE question_id = 'trade_was'";
    assert_eq!(strings(&pool, was).await, ["plumbing_repair"]);
    let texts = sent(&pool).await;
    assert_eq!(
        texts[1..],
        [
            "Laftly: Which fits best? Text the number or a few words. 1) drywall patch 2) leak repair"
        ]
    );
    assert_eq!(text(&app, 4, "1").await, StatusCode::OK);
    let texts = sent(&pool).await;
    assert_eq!(
        texts[2],
        "Laftly: Got it. We'll send this to the 1 handyman business on Laftly."
    );
    assert_eq!(text(&app, 5, "2").await, StatusCode::OK);
    assert_eq!(bodies(ai).len(), 1, "one reading");
    assert!(bodies(ai)[0].contains(LEAK));
    assert_eq!(count(&pool, HAND_OFFS).await, 1, "no later hand-off");
    assert_eq!(strings(&pool, OPINION).await, ["asked", "chosen"]);
    assert_eq!(count(&pool, JOBS).await, 1);
}

/// B3 (INT-012): "the plumbing one" keeps the keyword trade and re-trades nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_her_words_choose_the_keyword_trade(pool: PgPool) {
    let words = [LEAK, ZIP, "the plumbing one"];
    let (_, ai) = walked(&pool, HANDYMAN, &words).await;
    assert_eq!(strings(&pool, OPINION).await, ["asked", "chosen"]);
    assert_eq!(strings(&pool, TRADES).await, ["plumbing_repair"]);
    assert_eq!(strings(&pool, PAIRS).await, ["plumbing_repair:leak_repair"]);
    let texts = sent(&pool).await;
    assert_eq!(texts.len(), 2);
    assert!(texts[1].contains("plumbing"), "{}", texts[1]);
    assert_eq!(bodies(ai).len(), 1);
}

/// B4 (INT-015, D-103): "both" gets the same question once more, "neither" the fallback, the one
/// keyword trade; never a third asking.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_two_unusable_answers_keep_the_keyword_trade(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[LEAK, ZIP, "both"]).await;
    let asked = question("1) handyman 2) plumbing");
    assert_eq!(sent(&pool).await, [asked.clone(), asked]);
    assert_eq!(count(&pool, OUT).await, 0, "still nothing for a business");
    assert_eq!(text(&app, 4, "neither").await, StatusCode::OK);
    assert_eq!(
        strings(&pool, OPINION).await,
        ["asked", "asked", "fallback"]
    );
    assert_eq!(strings(&pool, TRADES).await, ["plumbing_repair"]);
    let texts = sent(&pool).await;
    assert_eq!(texts.len(), 3, "no third question");
    assert!(!texts[2].contains(STEM));
}

/// B5 (INT-015): "not sure", or "no sé", applies the fallback at once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_not_sure_applies_the_fallback_at_once(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[LEAK, ZIP, "not sure"]).await);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "fallback"]);
    assert_eq!(strings(&pool, TRADES).await, ["plumbing_repair"]);
}

/// B5 (INT-015): the Spanish "no sé".
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_no_se_applies_the_fallback_at_once(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[LEAK, ZIP, "no sé"]).await);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "fallback"]);
}

/// B6 (INT-040, D-7596): the AI reads the same trade and a job type her words did not name: no
/// question of either kind, one stored pair.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_agreeing_reading_adds_its_job_type(pool: PgPool) {
    let words = ["need a handyman out here soon", ZIP];
    let (_, ai) = walked(&pool, HANDYMAN, &words).await;
    assert_eq!(strings(&pool, OPINION).await, ["agreed"]);
    assert_eq!(strings(&pool, PAIRS).await, ["handyman:drywall_patch"]);
    let texts = sent(&pool).await;
    assert!(texts[0].contains("1 handyman business"), "{texts:?}");
    assert_eq!(bodies(ai).len(), 1);
}

/// The texts another homeowner gets for `words` with no AI turn at all (the step runs inline), the
/// walk main had before D-7602.
async fn inline(pool: &PgPool, clock: &ManualClock, words: &[&str]) -> Vec<String> {
    let contact = Uuid::from_u128(0x7602);
    let mut db = pool.acquire().await.expect("db");
    for (n, words) in (1_u128..).zip(words) {
        clock.advance(SignedDuration::from_mins(1));
        let msg = TextIn {
            inbox_id: Uuid::from_u128(0x7602_0000 + n),
            contact,
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: clock.now(),
        };
        let raw = SecretString::from((*words).to_owned());
        let vault = vault();
        let keys = RawReply {
            raw: &raw,
            vault: &vault,
        };
        let secret = SecretString::from(ID_SECRET);
        receive_raw_reply(
            &mut db,
            &secret,
            (&msg, keys),
            (IntakeSettings::default(), &[]),
        )
        .await
        .expect("reply");
    }
    theirs(
        pool,
        "recipient_id = '00000000-0000-0000-0000-000000007602'",
    )
    .await
}

/// The bodies queued to the one homeowner `who` names, turn by turn (one turn's share a time).
async fn theirs(pool: &PgPool, who: &str) -> Vec<String> {
    let sql = format!("SELECT body FROM messaging.outbox WHERE {who} ORDER BY created_at, body");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await
        .expect("bodies")
}

/// The whole walk is the same, text for text, as with no AI turn, and no question is asked.
async fn same_as_inline(pool: PgPool, script: Option<Script>) {
    let words = ["the drywall needs a patch badly", ZIP, "2"];
    let ai = script.map(scripted);
    let app = route(&pool, ai).await;
    walk(&app, &words).await;
    let hers = theirs(&pool, "true").await;
    let plain = inline(&pool, &app.0, &words).await;
    assert_eq!(hers, plain);
    assert!(
        hers.len() >= 4,
        "consent, ZIP, coverage, how soon: {hers:?}"
    );
    assert_eq!(strings(&pool, OPINION).await, ["none", "none"]);
}

/// B7 (INT-021, INT-040): the AI reads no trade.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_no_trade_read_changes_nothing(pool: PgPool) {
    same_as_inline(pool, Some(Script::Reads("none", 0.9, "leak repair", 0.9))).await;
}

/// B7 (INT-040, D-7614): another trade read below 0.5.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_unsure_reading_changes_nothing(pool: PgPool) {
    let unsure = Script::Reads("plumbing_repair", 0.49, "leak repair", 0.9);
    same_as_inline(pool, Some(unsure)).await;
}

/// B7 (INT-040, D-7614): just under 0.8 the other trade is asked about, after hers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_reading_just_under_sure_asks(pool: PgPool) {
    let nearly = Script::Reads("plumbing_repair", 0.79, "leak repair", 0.9);
    drop(walked(&pool, nearly, &[WALL_ONLY, ZIP]).await);
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert_eq!(strings(&pool, OPINION).await, ["asked"]);
}

/// B7 (INT-021): the call fails.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_failed_call_changes_nothing(pool: PgPool) {
    same_as_inline(pool, Some(Script::Fails)).await;
}

/// B7 (INT-021, AI-023): no answer in the reply budget.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_silent_ai_changes_nothing(pool: PgPool) {
    same_as_inline(pool, Some(Script::Silent)).await;
}

/// B7 (INT-021, AI-008): no client, so AI is off.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_ai_off_changes_nothing(pool: PgPool) {
    same_as_inline(pool, None).await;
}

/// B8 (D-104, INT-032): a third trade is offered before both keyword trades; choosing it replaces
/// the first and keeps the second and its pair, and ALSO still opens the second.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_third_trade_replaces_the_first_of_two(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[TWO, ZIP]).await;
    let asked = question("1) handyman 2) plumbing 3) electrical");
    assert_eq!(sent(&pool).await, [asked]);
    assert_eq!(text(&app, 3, "1").await, StatusCode::OK);
    assert_eq!(strings(&pool, TRADES).await, ["handyman", "electrical"]);
    let pairs = strings(&pool, PAIRS).await;
    for kept in [
        "handyman:drywall_patch",
        "electrical:outlet_repair",
        "plumbing_repair:toilet_repair",
    ] {
        assert!(pairs.iter().any(|p| p == kept), "{kept} in {pairs:?}");
    }
    assert_eq!(text(&app, 4, "also").await, StatusCode::OK);
    assert_eq!(strings(&pool, LINKS).await, ["handyman", "electrical"]);
}

/// The candidates "Which fits best?" lists when a handyman job still holds a toilet repair.
const BOTH_FIT: &str =
    "Laftly: Which fits best? Text the number or a few words. 1) drywall patch 2) toilet repair";

/// The handyman took the job of [`TOILET_WALL`]: the toilet, licensed work, is still a candidate, so
/// "Which fits best?" is asked before anything reaches a business (D-105).
async fn still_asks_about_the_toilet(pool: &PgPool) {
    assert_eq!(strings(pool, TRADES).await, ["handyman"]);
    assert_eq!(strings(pool, LINKS).await, ["handyman"]);
    let pairs = ["handyman:drywall_patch", "plumbing_repair:toilet_repair"];
    assert_eq!(strings(pool, PAIRS).await, pairs);
    let texts = sent(pool).await;
    assert_eq!(texts.last().map(String::as_str), Some(BOTH_FIT));
    assert_eq!(count(pool, OUT).await, 0, "nothing for a business yet");
}

/// B8 (D-105, INT-014): "1" for the second keyword trade keeps the first one's licensed job type a
/// candidate. ALSO then names no waiting trade (the handyman `two_jobs` offered is this job): it opens
/// nothing, and the question comes once more.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_choosing_the_second_trade_keeps_the_licensed_job_type(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[TOILET_WALL, ZIP]).await;
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert_eq!(text(&app, 3, "1").await, StatusCode::OK);
    still_asks_about_the_toilet(&pool).await;
    assert_eq!(text(&app, 4, "also").await, StatusCode::OK);
    still_asks_about_the_toilet(&pool).await;
    assert_eq!(count(&pool, JOBS).await, 1);
}

/// B8 (INT-015, D-105): the fallback to the AI's trade keeps it too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_fallback_keeps_the_licensed_job_type(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[TOILET_WALL, ZIP, "both", "both"]).await);
    assert_eq!(
        strings(&pool, OPINION).await,
        ["asked", "asked", "fallback"]
    );
    still_asks_about_the_toilet(&pool).await;
}

/// B8 (INT-032): with no licensed job type to keep, the two trades change places.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_unlicensed_first_trade_changes_places(pool: PgPool) {
    drop(walked(&pool, PLUMBING, &[WALL_TOILET, ZIP, "1"]).await);
    assert_eq!(
        strings(&pool, TRADES).await,
        ["plumbing_repair", "handyman"]
    );
    let pairs = ["handyman:drywall_patch", "plumbing_repair:toilet_repair"];
    assert_eq!(strings(&pool, PAIRS).await, pairs);
}

/// B8 (INT-015): with two keyword trades, the fallback is the AI's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_two_keyword_trades_fall_back_to_the_ai(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[TWO, ZIP, "both", "both"]).await);
    assert_eq!(
        strings(&pool, OPINION).await,
        ["asked", "asked", "fallback"]
    );
    assert_eq!(strings(&pool, TRADES).await, ["handyman", "electrical"]);
}

/// B8 (INT-032): an ALSO before the ZIP confirmed both trades: no call and no question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_also_before_the_zip_takes_no_opinion(pool: PgPool) {
    let (_, ai) = walked(&pool, HANDYMAN, &[TWO, "also", ZIP]).await;
    assert!(bodies(ai).is_empty());
    assert_eq!(strings(&pool, OPINION).await, ["none"]);
    assert!(sent(&pool).await.iter().all(|t| !t.contains(STEM)));
}

/// B8 (INT-032): an ALSO while the question is open opens the second job and asks again, uncounted;
/// choosing that same trade then changes nothing, since both trades are confirmed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_also_during_the_question_confirms_both(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[TOILET_WALL, ZIP, "also"]).await;
    let asked = question("1) handyman 2) plumbing");
    assert_eq!(sent(&pool).await, [asked.clone(), asked]);
    assert_eq!(strings(&pool, OPINION).await, ["asked"], "not counted");
    assert_eq!(strings(&pool, LINKS).await, ["plumbing_repair", "handyman"]);
    assert_eq!(text(&app, 4, "1").await, StatusCode::OK);
    assert_eq!(
        strings(&pool, TRADES).await,
        ["plumbing_repair", "handyman"]
    );
    assert_eq!(count(&pool, JOBS).await, 2);
}

/// B9 (INT-005, INT-029): a 911 first text, SAFE and the ZIP, then the question; the job stays an
/// emergency after "1", and nothing reached a business before it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_emergency_waits_for_the_trade(pool: PgPool) {
    let (app, ai) = walked(&pool, HANDYMAN, &[GAS, ZIP]).await;
    assert!(bodies(ai).is_empty(), "nothing while SAFE is awaited");
    assert_eq!(text(&app, 3, "SAFE").await, StatusCode::OK);
    assert_eq!(text(&app, 4, ZIP).await, StatusCode::OK);
    let asked = question("1) handyman 2) plumbing");
    assert_eq!(sent(&pool).await.last(), Some(&asked));
    assert_eq!(count(&pool, OUT).await, 0);
    assert_eq!(text(&app, 5, "1").await, StatusCode::OK);
    let flags = "SELECT count(*) FROM jobs.job WHERE emergency";
    assert_eq!(count(&pool, flags).await, 1);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
}

/// B10 (INT-005, D-7288): a 911 hold that starts while the reading is out: nothing goes during it;
/// after SAFE the question goes once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_hold_during_the_reading_asks_once_after_safe(pool: PgPool) {
    let (app, ai) = walked(&pool, HANDYMAN, &[LEAK]).await;
    *ai.hold.lock().expect("hold") = Some(pool.clone());
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert!(sent(&pool).await.is_empty(), "nothing during the hold");
    assert_eq!(text(&app, 3, "SAFE").await, StatusCode::OK);
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert_eq!(strings(&pool, OPINION).await, ["asked"]);
    assert_eq!(count(&pool, OUT).await, 0);
    assert_eq!(bodies(ai).len(), 1, "SAFE uses the reading made (AI-028)");
    assert_eq!(text(&app, 4, "1").await, StatusCode::OK);
    let pairs = ["handyman:drywall_patch", "plumbing_repair:leak_repair"];
    assert_eq!(strings(&pool, PAIRS).await, pairs, "its job type was kept");
}

/// B10 (INT-005, INT-021, D-7288): the same hold with an AI that agrees: after SAFE step 5 runs once and
/// asks "How soon?" as it would have.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_hold_during_an_agreeing_reading_goes_on_after_safe(pool: PgPool) {
    let (app, ai) = walked(&pool, HANDYMAN, &["the drywall needs a patch badly"]).await;
    *ai.hold.lock().expect("hold") = Some(pool.clone());
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert!(sent(&pool).await.is_empty(), "nothing during the hold");
    assert_eq!(text(&app, 3, "SAFE").await, StatusCode::OK);
    let texts = sent(&pool).await;
    assert_eq!(texts.len(), 2, "the coverage line and How soon: {texts:?}");
    assert!(texts[0].contains("1 handyman business"), "{texts:?}");
    assert_eq!(bodies(ai).len(), 1, "SAFE uses the reading made (AI-028)");
}

/// B11 (CON-009): HELP while the question is open adds no asking, and her next answer is still read as
/// the first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_answer_after_help_is_the_first(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[LEAK, ZIP, "HELP"]).await;
    assert_eq!(strings(&pool, OPINION).await, ["asked"]);
    assert_eq!(text(&app, 4, "both").await, StatusCode::OK);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "asked"]);
    assert_eq!(text(&app, 5, "1").await, StatusCode::OK);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
}

/// B11 (CON-009, JOB-019): STOP, CLOSE and a lone "cancel" while the question is open are no answer:
/// no asking is added, no trade changes and nothing reaches a business.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_stop_is_no_answer_to_the_question(pool: PgPool) {
    no_answer(&pool, "STOP").await;
}

/// B11 (JOB-019): see [`td_int_22_stop_is_no_answer_to_the_question`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_close_is_no_answer_to_the_question(pool: PgPool) {
    no_answer(&pool, "CLOSE").await;
}

/// B11 (JOB-019): see [`td_int_22_stop_is_no_answer_to_the_question`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_cancel_is_no_answer_to_the_question(pool: PgPool) {
    no_answer(&pool, "cancel").await;
}

/// `command` while the question is open is not read as its answer.
async fn no_answer(pool: &PgPool, command: &str) {
    drop(walked(pool, HANDYMAN, &[LEAK, ZIP, command]).await);
    assert_eq!(strings(pool, OPINION).await, ["asked"], "{command}");
    assert_eq!(strings(pool, TRADES).await, ["plumbing_repair"]);
    assert_eq!(count(pool, OUT).await, 0, "{command}");
}

/// D-1020, INT-015: SPLIT with no SPLIT offer opens nothing and is an unusable answer: the question once
/// more.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_split_during_the_question_opens_nothing(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[TOILET_WALL, ZIP, "SPLIT"]).await);
    let asked = question("1) handyman 2) plumbing");
    assert_eq!(sent(&pool).await, [asked.clone(), asked]);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "asked"]);
    assert_eq!(count(&pool, JOBS).await, 1);
}

/// INT-012, D-7602: an option she refuses is not chosen, nor is the other guessed: asked again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_refused_option_asks_again(pool: PgPool) {
    drop(walked(&pool, HANDYMAN, &[LEAK, ZIP, "not plumbing"]).await);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "asked"]);
    assert_eq!(strings(&pool, TRADES).await, ["plumbing_repair"]);
    assert_eq!(count(&pool, OUT).await, 0);
}

/// The trades her two unusable replies `words` end on, after the handyman-or-plumbing question.
async fn ends_on(pool: &PgPool, words: [&str; 2]) -> Vec<String> {
    drop(walked(pool, HANDYMAN, &[LEAK, ZIP, words[0], words[1]]).await);
    let marks = ["asked", "asked", "fallback"];
    assert_eq!(strings(pool, OPINION).await, marks);
    strings(pool, TRADES).await
}

/// INT-015, INT-012, D-7609: refused twice, the keyword trade is not applied: the AI's is.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_trade_refused_twice_is_not_applied(pool: PgPool) {
    let trades = ends_on(&pool, ["not plumbing", "not plumbing"]).await;
    assert_eq!(trades, ["handyman"]);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
}

/// INT-015, INT-012, D-7609: a refusal in the first reply still counts at the second.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_first_refusal_is_remembered(pool: PgPool) {
    let trades = ends_on(&pool, ["not plumbing", "neither"]).await;
    assert_eq!(trades, ["handyman"]);
    let refused = "SELECT choice FROM intake.intake_answer WHERE question_id = 'trade_refused'";
    assert_eq!(strings(&pool, refused).await, ["plumbing_repair"]);
}

/// INT-015, D-7609: with every option refused, the stored fallback applies as INT-015 reads.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_every_trade_refused_keeps_the_fallback(pool: PgPool) {
    let trades = ends_on(&pool, ["not the handyman", "not plumbing"]).await;
    assert_eq!(trades, ["plumbing_repair"]);
}

/// INT-015, INT-012, D-7609: "not sure" after a refusal, or with one, honors it, in both languages.
async fn not_sure_honors(pool: PgPool, replies: &[&str]) {
    let mut words = vec![LEAK, ZIP];
    words.extend(replies);
    drop(walked(&pool, HANDYMAN, &words).await);
    let marks = strings(&pool, OPINION).await;
    assert_eq!(marks.last().map(String::as_str), Some("fallback"));
    assert_eq!(strings(&pool, TRADES).await, ["handyman"], "{replies:?}");
}

/// D-7609: see [`not_sure_honors`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_not_sure_after_a_refusal_honors_it(pool: PgPool) {
    not_sure_honors(pool, &["I don't want a plumber", "not sure"]).await;
}

/// D-7609: see [`not_sure_honors`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_not_sure_with_a_refusal_honors_it(pool: PgPool) {
    not_sure_honors(pool, &["not sure, but not plumbing"]).await;
}

/// D-7609: see [`not_sure_honors`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_no_se_after_a_spanish_refusal_honors_it(pool: PgPool) {
    not_sure_honors(pool, &["no es plomería", "no sé"]).await;
}

/// Walks `words`, whose first job ends up a drywall patch, to its sent card; then sends `late` three
/// hours on. The trades of her jobs, oldest first.
async fn three_hours_on(pool: &PgPool, script: Script, words: &[&str], late: &str) -> Vec<String> {
    let mut all = words.to_vec();
    all.extend(TO_CARD);
    let (app, _) = walked(pool, script, &all).await;
    assert_eq!(strings(pool, CARDS_SENT).await.len(), 1);
    app.0.advance(SignedDuration::from_hours(3));
    assert_eq!(text(&app, 40, late).await, StatusCode::OK);
    let read = "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'follow_up.%'";
    assert_eq!(count(pool, read).await, 1, "read as a follow-up");
    strings(pool, LINKS).await
}

/// The card markers of the cards sent.
const CARDS_SENT: &str = "SELECT question_id FROM intake.intake_answer \
                          WHERE question_id LIKE 'card.%' AND choice LIKE 'sent.%'";

/// From "How soon?" of a drywall patch to its approved card.
const TO_CARD: [&str; 8] = [
    "2",
    "drywall patch",
    "1",
    "not sure",
    "it is soft at the edge",
    "no",
    "Zelda 12 Test St",
    "SEND",
];

/// INT-010, D-7609: she named two problems and chose the second, the AI's: the first, licensed one is
/// dropped from the job, so a late text about it opens a job of its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_late_text_about_a_dropped_problem_opens_its_own_job(pool: PgPool) {
    let words = [TOILET_WALL, ZIP, "1", "1"];
    let jobs = three_hours_on(&pool, HANDYMAN, &words, "the toilet still runs").await;
    assert_eq!(jobs, ["handyman", "plumbing_repair"]);
}

/// INT-010, D-7609: the same when the two change places: the drywall behind the plumbing she chose is
/// no part of the plumber's job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_late_text_about_a_swapped_problem_opens_its_own_job(pool: PgPool) {
    let ai = scripted(PLUMBING);
    let app = route(&pool, Some(ai)).await;
    covering_plumber(&mut pool.acquire().await.expect("db")).await;
    let words = [
        WALL_TOILET,
        ZIP,
        "1",
        "2",
        "2",
        "not sure",
        "not sure",
        "not sure",
        "it runs all night",
        "no",
        "Zelda 12 Test St",
        "SEND",
    ];
    walk(&app, &words).await;
    assert_eq!(strings(&pool, CARDS_SENT).await.len(), 1);
    app.0.advance(SignedDuration::from_hours(3));
    let late = "the drywall still needs a patch";
    assert_eq!(text(&app, 40, late).await, StatusCode::OK);
    assert_eq!(strings(&pool, LINKS).await, ["plumbing_repair", "handyman"]);
}

/// INT-010, D-7609: she named two problems and chose a third trade only the AI read: which of hers it
/// replaced is not known, so a late text about the first opens a job of its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_late_text_after_a_third_trade_opens_its_own_job(pool: PgPool) {
    let words = [TWO, ZIP, "1", "1"];
    let jobs = three_hours_on(&pool, HANDYMAN, &words, "the toilet still runs").await;
    assert_eq!(jobs, ["handyman", "plumbing_repair"]);
}

/// INT-010, D-7609: after a re-trade her later words still read as the first trade; three hours on
/// they stay with the same job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_late_follow_up_joins_a_moved_job(pool: PgPool) {
    let late = "the hall ceiling leak is worse";
    assert_eq!(keyword_reading(late).trades, ["plumbing_repair"]);
    let jobs = three_hours_on(&pool, HANDYMAN, &[LEAK, ZIP, "1", "1"], late).await;
    assert_eq!(jobs, ["handyman"]);
    assert_eq!(count(&pool, JOBS).await, 1);
}

/// D-7614 (INT-013, INT-014): a fairly sure other trade is offered after hers; "2" moves the job to it
/// with no AI job type stored, so "Which fits best?" lists every job type.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_fairly_sure_reading_asks_her_trade_first(pool: PgPool) {
    let (app, ai) = walked(&pool, FAIRLY, &[LEAK, ZIP]).await;
    assert_eq!(sent(&pool).await, [question("1) plumbing 2) handyman")]);
    assert_eq!(count(&pool, OUT).await, 0, "nothing for a business yet");
    assert_eq!(text(&app, 3, "2").await, StatusCode::OK);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
    assert_eq!(strings(&pool, PAIRS).await, ["plumbing_repair:leak_repair"]);
    let texts = sent(&pool).await;
    assert!(texts[1].contains("Which fits best?"), "{texts:?}");
    assert!(texts[1].contains("door repair"), "{texts:?}");
    assert_eq!(bodies(ai).len(), 1);
}

/// D-7614 (INT-015): two unusable replies, a refusal of hers included, never apply the trade only the
/// AI read and was not sure of.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_fairly_sure_trade_is_not_the_fallback(pool: PgPool) {
    drop(walked(&pool, FAIRLY, &[LEAK, ZIP, "both", "not plumbing"]).await);
    let marks = ["asked", "asked", "fallback"];
    assert_eq!(strings(&pool, OPINION).await, marks);
    assert_eq!(strings(&pool, TRADES).await, ["plumbing_repair"]);
}

/// D-7614 (INT-032): fairly sure of her second keyword trade: both of hers are asked, the first one
/// first. Refusing it lands on the second, which her own words named.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_fairly_sure_second_trade_asks_two_options(pool: PgPool) {
    let (app, _) = walked(&pool, FAIRLY, &[TOILET_WALL, ZIP]).await;
    assert_eq!(sent(&pool).await, [question("1) plumbing 2) handyman")]);
    for n in [3, 4] {
        assert_eq!(text(&app, n, "not plumbing").await, StatusCode::OK);
    }
    assert_eq!(strings(&pool, TRADES).await, ["handyman"]);
}

/// D-7614 (INT-016, INT-040): with no trade in her words, a fairly sure reading is not used: she is
/// asked what kind of work it is.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_fairly_sure_reading_never_acts_alone(pool: PgPool) {
    let words = ["please come and look at the thing", ZIP];
    let (_, ai) = walked(&pool, FAIRLY, &words).await;
    assert_eq!(bodies(ai).len(), 1);
    assert!(strings(&pool, TRADES).await.is_empty());
    assert_eq!(count(&pool, JOBS).await, 0, "no job without a trade");
    let asked = "SELECT template_id FROM messaging.outbox WHERE template_id LIKE 'trade%'";
    assert_eq!(strings(&pool, asked).await, ["trade_ask"]);
}

/// D-7614 (INT-005, D-7288): a 911 hold keeps how sure the reading was: after SAFE the AI's trade still
/// comes last.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_hold_keeps_a_fairly_sure_reading_so(pool: PgPool) {
    let (app, ai) = walked(&pool, FAIRLY, &[LEAK]).await;
    *ai.hold.lock().expect("hold") = Some(pool.clone());
    assert_eq!(text(&app, 2, ZIP).await, StatusCode::OK);
    assert_eq!(text(&app, 3, "SAFE").await, StatusCode::OK);
    assert_eq!(sent(&pool).await, [question("1) plumbing 2) handyman")]);
    assert_eq!(bodies(ai).len(), 1, "one reading");
}

/// Takes the place of a process that stopped: `ZIP` is handed off and its turn never runs.
async fn stopped_turn(pool: &PgPool, script: Script, first: &str) -> (App, &'static Scripted) {
    let (app, ai) = walked(pool, script, &[first]).await;
    let turn = tokio::time::timeout(Duration::from_millis(1500), text(&app, 2, ZIP));
    assert!(turn.await.is_err(), "the reading is still out");
    assert_eq!(bodies(ai).len(), 1);
    assert!(sent(pool).await.is_empty(), "nothing yet");
    (app, ai)
}

/// INT-021, AI-029: a turn that never finished is taken by its backstop with no question and no
/// second call: the coverage line and "How soon?".
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_backstop_goes_on_without_the_ai(pool: PgPool) {
    let (_, ai) = stopped_turn(&pool, Script::Silent, WALL_ONLY).await;
    let row = sqlx::query("SELECT id, payload FROM core.task WHERE kind = $1")
        .bind(AI_TURN_KIND)
        .fetch_one(&pool)
        .await
        .expect("one backstop");
    let task = Claimed {
        id: row.get("id"),
        kind: AI_TURN_KIND.to_owned(),
        payload: row.get("payload"),
        attempts: 1,
    };
    run_ai_turn_at(pool.clone(), SecretString::from(ID_SECRET), task)
        .await
        .expect("backstop");
    let texts = sent(&pool).await;
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].contains("1 handyman business"), "{texts:?}");
    assert_eq!(strings(&pool, OPINION).await, ["none"]);
    assert_eq!(bodies(ai).len(), 1);
}

/// AI-028, AI-029: a second text while the reading is out makes no second call and hands nothing off;
/// the first turn still takes the step, once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_second_text_during_the_reading_makes_no_call(pool: PgPool) {
    let (app, ai) = walked(&pool, Script::Slow, &[LEAK]).await;
    app.0.advance(SignedDuration::from_mins(1));
    let second = async {
        tokio::time::sleep(Duration::from_millis(700)).await;
        app.0.advance(SignedDuration::from_secs(1));
        post_now(&app, 3, "it drips on the rug", &[]).await
    };
    let (first, second) = tokio::join!(post_now(&app, 2, ZIP, &[]), second);
    assert_eq!((first, second), (StatusCode::OK, StatusCode::OK));
    assert_eq!(bodies(ai).len(), 1, "one call");
    assert_eq!(count(&pool, HAND_OFFS).await, 1);
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert_eq!(strings(&pool, OPINION).await, ["asked"]);
}

/// AI-028, INT-021: her next text after a stopped turn, once its hand-off is overdue, goes on with no
/// question and no second call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_text_after_a_stopped_turn_goes_on(pool: PgPool) {
    let (app, ai) = stopped_turn(&pool, Script::Silent, WALL_ONLY).await;
    assert_eq!(text(&app, 3, "hello?").await, StatusCode::OK);
    let texts = sent(&pool).await;
    assert!(texts[0].contains("1 handyman business"), "{texts:?}");
    assert_eq!(strings(&pool, OPINION).await, ["none"]);
    assert_eq!(bodies(ai).len(), 1);
}

/// B12 (INT-007, D-5400): a two-word first text has no job until she answers; then one job, under
/// the chosen trade, with her held words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_short_text_opens_its_job_after_the_answer(pool: PgPool) {
    let (app, ai) = walked(&pool, HANDYMAN, &[SHORT, ZIP]).await;
    assert_eq!(sent(&pool).await, [question("1) handyman 2) plumbing")]);
    assert!(bodies(ai)[0].contains(SHORT));
    assert_eq!(count(&pool, JOBS).await, 0, "no job yet");
    assert_eq!(text(&app, 3, "1").await, StatusCode::OK);
    assert_eq!(count(&pool, JOBS).await, 1);
    assert_eq!(strings(&pool, LINKS).await, ["handyman"]);
    let kept = "SELECT d.words FROM quotes.job_description d \
                JOIN intake.conversation c ON c.job_id = d.job_id";
    assert_eq!(strings(&pool, kept).await, [SHORT]);
}

/// B14 (TXT-003, TXT-039): with the Spanish switch on, the draft Spanish stem and the same options.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_spanish_request_gets_the_spanish_question(pool: PgPool) {
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-01".parse().expect("date")),
        reviewer: "FAKE-D7602-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-01".parse().expect("date")),
        note_reference: "FAKE-D7602-CAMPAIGN".to_owned(),
        sample: "FAKE-D7602-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let at = "2026-11-02T16:00:00Z".parse().expect("instant");
    let mut db = pool.acquire().await.expect("db");
    let on = turn_spanish_on(&mut db, Uuid::from_u128(0x7602), &records, at).await;
    assert_eq!(on, Ok(SpanishChange::Changed));
    drop(db);
    drop(walked(&pool, HANDYMAN, &["tengo una tubería rota en el baño", ZIP]).await);
    let asked = "Laftly: ¿Qué tipo de trabajo es, más que nada? Responda con el número o unas palabras. \
                 1) handyman 2) plumbing";
    assert_eq!(sent(&pool).await.last().map(String::as_str), Some(asked));
}

/// B6 (INT-040): the AI and her words agree on plumbing and its job type: no question, and the pair
/// she named stands alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_same_reading_asks_nothing(pool: PgPool) {
    drop(walked(&pool, PLUMBING, &[LEAK, ZIP]).await);
    assert_eq!(strings(&pool, OPINION).await, ["agreed"]);
    assert_eq!(strings(&pool, PAIRS).await, ["plumbing_repair:leak_repair"]);
    assert!(sent(&pool).await.iter().all(|t| !t.contains(STEM)));
}

/// D-7602 (INT-044, INT-015): a picture whose caption names no option, sent while the question is
/// open, is no answer: nothing is asked again or counted, and "1" is still read as the first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_picture_is_no_answer_to_the_question(pool: PgPool) {
    let (app, _) = walked(&pool, HANDYMAN, &[LEAK, ZIP]).await;
    for (n, caption) in [(3, ""), (4, "here it is")] {
        let sid = format!("SM{n:032}");
        let media = format!("ME{n:032}");
        let account = "0".repeat(32);
        let url = format!(
            "https://api.twilio.com/2010-04-01/Accounts/AC{account}/Messages/{sid}/Media/{media}"
        );
        let fields = [("NumMedia", "1"), ("MediaUrl0", url.as_str())];
        assert_eq!(post(&app, n, caption, &fields).await, StatusCode::OK);
        let marked =
            "SELECT count(*) FROM intake.intake_answer WHERE question_id = 'photo_pending'";
        assert_eq!(count(&pool, marked).await, i64::from(n) - 2, "a picture");
        assert_eq!(strings(&pool, OPINION).await, ["asked"], "not counted");
    }
    assert_eq!(text(&app, 5, "1").await, StatusCode::OK);
    assert_eq!(strings(&pool, OPINION).await, ["asked", "chosen"]);
}
