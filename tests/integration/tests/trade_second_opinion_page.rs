//! The second opinion and the trade question on the web chat page.
//! Requirements: INT-013, INT-015, INT-021, INT-040, INT-043, INT-049, AI-028, AI-029, TXT-031
//! (TD-INT-22). Decisions: D-7602, D-7609, D-7614, D-7308, D-6091.
//!
//! Drives a verified page request through `intake::api::web_dispatch`, `page_handing_off`,
//! `read_page` and `apply_page` against PostgreSQL, with the real AI client over an in-process
//! transport that answers one scripted reading. The text cases are in `trade_second_opinion.rs`.
//! All data is fake.

mod covering_handyman;

use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use covering_handyman::covering_handyman;
use jiff::{SignedDuration, Timestamp};
use laftly_ai::api::{AiConfig, Endpoint, Fault, Reply, Transport};
use laftly_core::api::Environment;
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, HandOff, PageReply, SharedAi, TextIn,
    TurnClient, apply_page, chat_message, check_code_replay, lock_chat_page, page_handing_off,
    read_page, send_code, start_chat, web_dispatch,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const RIGHT: &str = "246810";
const ZIP: &str = "86403";
/// Reads as plumbing, a leak repair.
const LEAK: &str = "the hall ceiling is leaking again";
/// Reads as handyman, drywall patch, which the covering business does.
const WALL: &str = "the drywall needs a patch badly";
const ASKED: &str = "Laftly: What kind of work is this mostly? Reply with the number or a few words. \
                     1) handyman 2) plumbing";
/// The question when the AI is only fairly sure of handyman (D-7614).
const ASKED_LAST: &str = "Laftly: What kind of work is this mostly? Reply with the number or a few \
                          words. 1) plumbing 2) handyman";
const OFF: IntakeSettings = IntakeSettings {
    spanish_conversations_on: false,
    safety_call_on: false,
};
const LINKS: &str = "SELECT split_part(question_id, '.', 2) FROM intake.intake_answer \
                     WHERE question_id LIKE 'job.%'";
const OPINION: &str = "SELECT choice FROM intake.intake_answer WHERE question_id = 'trade_opinion' \
                       ORDER BY answered_at, choice";
const WAITING: &str = "SELECT w.question_id FROM intake.intake_answer w \
                       WHERE w.question_id LIKE 'ai_turn.%' AND w.choice = 'waiting' \
                       AND NOT EXISTS (SELECT 1 FROM intake.intake_answer t \
                       WHERE t.question_id = w.question_id AND t.choice = 'taken')";

/// The in-process transport: each request body, and the confidence it reads handyman with.
struct Scripted {
    bodies: Mutex<Vec<String>>,
    sure: f64,
}

impl Transport for &'static Scripted {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.bodies.lock().expect("bodies").push(body.to_string());
        let fields = json!({"trade": "handyman", "trade_confidence": self.sure,
            "job_type": "drywall patch", "job_type_confidence": self.sure, "emergency": false,
            "urgent": false, "language": "en", "major": false, "missing_info": []});
        Ok(Reply {
            body: json!({"id": "msg_fake01", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": fields.to_string()}]}),
            request_id: Some("req_fake01".to_owned()),
        })
    }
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

fn secret() -> SecretString {
    SecretString::from(ID_SECRET.to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

fn key() -> SecretString {
    SecretString::from("fake-session-key-ai-page".to_owned())
}

/// One verified page request whose ZIP question is open, and the scripted AI.
struct Page {
    pool: PgPool,
    request: Uuid,
    session: Uuid,
    contact: Uuid,
    ai: &'static Scripted,
}

/// Verifies a page request on fake number 928-555-0178 whose first message is `first`, up to its open
/// ZIP question. Its (request, session, contact).
async fn verified(db: &mut PgConnection, first: &str) -> (Uuid, Uuid, Uuid) {
    let session = start_chat(db, &key(), None, at(0)).await.expect("start");
    let message = ChatIn {
        message_id: Uuid::from_u128(0x7602_0001),
        words: first,
        received_at: at(1),
    };
    chat_message(db, &secret(), &key(), &message, OFF)
        .await
        .expect("message");
    let number = SecretString::from("928-555-0178".to_owned());
    send_code(db, (&vault(), &FakeVerify), &key(), &number, at(2))
        .await
        .expect("send");
    let chat = ChatSettings {
        language: Language::En,
        settings: OFF,
        ip: None,
    };
    let said = SecretString::from(first.to_owned());
    let (checked, shown) = check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(),
        (&number, RIGHT, Some(&said)),
        (chat, at(3)),
    )
    .await
    .expect("check");
    assert_eq!(templates(&shown)[0], "zip_question");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(db)
            .await
            .expect("contact");
    (request, session, contact)
}

/// The catalog, the covering handyman and a [`verified`] page request, with an AI this `sure`.
async fn page(pool: PgPool, first: &str, sure: f64) -> Page {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    covering_handyman(&mut db).await;
    let (request, session, contact) = verified(&mut db, first).await;
    drop(db);
    let ai = Box::leak(Box::new(Scripted {
        bodies: Mutex::new(Vec::new()),
        sure,
    }));
    Page {
        pool,
        request,
        session,
        contact,
        ai,
    }
}

fn templates(replies: &[PageReply]) -> Vec<&'static str> {
    replies.iter().map(|r| r.template).collect()
}

impl Page {
    /// Phase one: page message `words` at `minute` inside the hand-off scope.
    async fn send(&self, words: &str, minute: i64) -> (Vec<PageReply>, Option<HandOff>) {
        self.send_at(words, at(minute)).await
    }

    /// [`Self::send`] at an instant.
    async fn send_at(&self, words: &str, now: Timestamp) -> (Vec<PageReply>, Option<HandOff>) {
        let mut db = self.pool.acquire().await.expect("db");
        let msg = TextIn {
            inbox_id: Uuid::from_u128(u128::try_from(now.as_second()).expect("after 1970")),
            contact: self.contact,
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: now,
        };
        let turn = web_dispatch(&mut db, (self.session, self.request), &msg, OFF);
        let (turn, hand) = page_handing_off(turn).await;
        (turn.expect("page turn").replies, hand)
    }

    /// Phase two of a handed-off message: the reading, then the step on a new transaction.
    async fn finish(&self, hand: &HandOff) -> Vec<PageReply> {
        self.apply(hand).await.expect("the step was taken")
    }

    /// The reading and the apply; `None` when nothing was taken.
    async fn apply(&self, hand: &HandOff) -> Option<Vec<PageReply>> {
        let config = AiConfig::from_pairs([]).expect("config");
        let client = Arc::new(TurnClient::new(self.ai, config)) as SharedAi;
        let ai = (&*client, Environment::Test);
        let pick = read_page(&self.pool, ai, self.session, hand)
            .await
            .expect("read");
        let mut tx = self.pool.begin().await.expect("tx");
        let locked = lock_chat_page(&mut tx, &key()).await.expect("lock");
        assert!(locked.is_some(), "the page is open");
        let by = (self.session, &vault());
        let replies = apply_page(&mut tx, by, hand, (pick, OFF))
            .await
            .expect("apply");
        tx.commit().await.expect("commit");
        replies
    }

    /// Both phases of a message that must hand off, showing nothing before the reading.
    async fn turn(&self, words: &str, minute: i64) -> Vec<PageReply> {
        let (shown, hand) = self.send(words, minute).await;
        assert!(shown.is_empty(), "{:?}", templates(&shown));
        self.finish(&hand.expect("handed off")).await
    }

    async fn strings(&self, sql: &'static str) -> Vec<String> {
        sqlx::query_scalar(sql)
            .fetch_all(&self.pool)
            .await
            .expect(sql)
    }
}

/// B1, B2 (INT-013, D-105, INT-049): on the page a sure other trade shows only the question; "1"
/// moves the job, asks which job type fits, and hands nothing more off; the ZIP is in no request
/// body and no text is queued.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_page_asks_the_trade_and_moves_the_job(pool: PgPool) {
    let p = page(pool, LEAK, 0.9).await;
    let shown = p.turn(ZIP, 4).await;
    assert_eq!(templates(&shown), ["trade_question"]);
    assert_eq!(shown[0].body, ASKED);
    assert_eq!(p.strings(LINKS).await, ["plumbing_repair"]);
    let (shown, hand) = p.send("1", 5).await;
    assert!(hand.is_none(), "an answer is not read by the AI");
    assert_eq!(templates(&shown), ["which_fits"]);
    assert_eq!(p.strings(LINKS).await, ["handyman"]);
    let (shown, hand) = p.send("1", 6).await;
    assert!(hand.is_none());
    assert_eq!(templates(&shown)[0], "coverage_count_one");
    assert_eq!(p.strings(OPINION).await, ["asked", "chosen"]);
    let bodies = p.ai.bodies.lock().expect("bodies").clone();
    assert_eq!(bodies.len(), 1, "one reading");
    assert!(bodies[0].contains(LEAK) && !bodies[0].contains(ZIP));
}

/// B7 (INT-021, INT-040, D-7614): a reading of her own trade under 0.8 asks nothing: the coverage line
/// and "How soon?" show, as with AI off; it counts as agreeing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_an_unsure_page_reading_asks_nothing(pool: PgPool) {
    let p = page(pool, WALL, 0.79).await;
    let shown = p.turn(ZIP, 4).await;
    assert_eq!(templates(&shown), ["coverage_count_one", "how_soon"]);
    assert_eq!(p.strings(OPINION).await, ["agreed"]);
}

/// D-7614 (INT-013): on the page a fairly sure other trade is offered after hers; "2" moves the job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_fairly_sure_page_reading_asks_her_trade_first(pool: PgPool) {
    let p = page(pool, LEAK, 0.6).await;
    let shown = p.turn(ZIP, 4).await;
    assert_eq!(templates(&shown), ["trade_question"]);
    assert_eq!(shown[0].body, ASKED_LAST);
    let (shown, hand) = p.send("2", 5).await;
    assert!(hand.is_none());
    assert_eq!(templates(&shown), ["which_fits"]);
    assert_eq!(p.strings(LINKS).await, ["handyman"]);
}

/// TXT-031, D-6091: LIST while the question is open shows it again, uncounted; the next answer is
/// read as the first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_list_shows_the_open_question_again(pool: PgPool) {
    let p = page(pool, LEAK, 0.9).await;
    p.turn(ZIP, 4).await;
    let (shown, hand) = p.send("LIST", 5).await;
    assert!(hand.is_none());
    assert!(
        shown.iter().any(|r| r.body == ASKED),
        "{:?}",
        templates(&shown)
    );
    assert_eq!(p.strings(OPINION).await, ["asked"]);
}

/// TXT-031, AI-028, AI-029, D-7602: LIST or another message while the reading is out hands nothing off
/// and tells no coverage; the first turn still takes the step.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_page_waits_for_the_reading_that_is_out(pool: PgPool) {
    let p = page(pool, LEAK, 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    let first = first.expect("handed off");
    for (n, words) in [(5, "LIST"), (9, "it drips on the rug")] {
        let now = at(4) + SignedDuration::from_secs(n);
        let (shown, hand) = p.send_at(words, now).await;
        assert!(hand.is_none(), "{words}");
        assert!(shown.iter().all(|r| !r.template.starts_with("coverage")));
        assert_eq!(p.strings(WAITING).await.len(), 1, "still claimable");
    }
    assert_eq!(templates(&p.finish(&first).await), ["trade_question"]);
    assert_eq!(p.ai.bodies.lock().expect("bodies").len(), 1);
}

/// The page went on with the AI off: the coverage line and "How soon?", once, with no call.
async fn went_on(p: &Page, shown: &[PageReply], first: &HandOff) {
    let shown = templates(shown);
    assert!(
        shown.ends_with(&["coverage_count_one", "how_soon"]),
        "{shown:?}"
    );
    assert_eq!(p.strings(OPINION).await, ["none"]);
    assert!(p.strings(WAITING).await.is_empty(), "taken");
    assert!(p.ai.bodies.lock().expect("bodies").is_empty(), "no call");
    let mut tx = p.pool.begin().await.expect("tx");
    let late = apply_page(&mut tx, (p.session, &vault()), first, (None, OFF)).await;
    assert!(
        late.expect("apply").is_none(),
        "the late turn takes nothing"
    );
}

/// INT-021, TXT-031, D-7602: LIST a minute after a turn that never finished takes its step, AI off.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_list_after_a_stopped_turn_goes_on(pool: PgPool) {
    let p = page(pool, WALL, 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    let (shown, hand) = p.send("LIST", 5).await;
    assert!(hand.is_none());
    went_on(&p, &shown, &first.expect("handed off")).await;
}

/// Every answer row but the marker that a page message was handled, which LIST writes itself.
const ROWS: &str = "SELECT question_id || ':' || coalesce(choice, '') FROM intake.intake_answer \
                    WHERE question_id NOT LIKE 'page_turn.%' ORDER BY 1";

/// INT-043, D-7609: a hand-off a newer message took over from stays waiting. Once the request is
/// past the trade step, LIST only shows the open question and stores nothing, here the marker of a
/// photo question whose own marker a fixture takes away.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_list_past_the_trade_step_stores_nothing(pool: PgPool) {
    let p = page(pool, "please come and look at the thing", 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    let first = first.expect("handed off");
    let (_, second) = p.send("it is by the hall window", 5).await;
    let shown = p.finish(&second.expect("handed off")).await;
    assert_eq!(templates(&shown), ["coverage_count_one", "how_soon"]);
    assert!(p.apply(&first).await.is_none(), "taken over");
    assert_eq!(p.strings(WAITING).await.len(), 1, "left waiting");
    let answers = ["2", "drywall patch", "1", "not sure", "it is soft"];
    for (minute, words) in (6..).zip(answers) {
        p.send(words, minute).await;
    }
    let undone =
        "DELETE FROM intake.intake_answer WHERE question_id = 'photo_ask' RETURNING choice";
    assert_eq!(p.strings(undone).await, ["yes"], "fixture");
    let before = p.strings(ROWS).await;
    let (shown, hand) = p.send("LIST", 11).await;
    assert!(hand.is_none());
    assert!(templates(&shown).contains(&"photo_ask"), "{shown:?}");
    assert_eq!(p.strings(ROWS).await, before);
}

/// INT-021, D-7602: so does her next message.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_a_message_after_a_stopped_turn_goes_on(pool: PgPool) {
    let p = page(pool, WALL, 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    let (shown, hand) = p.send("hello?", 5).await;
    assert!(hand.is_none());
    went_on(&p, &shown, &first.expect("handed off")).await;
}

/// INT-005, AI-028: a 911 hold when the page's reading comes back: nothing shows, and SAFE goes on with
/// the reading made.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_the_page_keeps_the_reading_a_hold_stopped(pool: PgPool) {
    let p = page(pool, LEAK, 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    sqlx::query(
        "INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, text_queued_at, \
         warned_by, created_at) VALUES ($1, gen_random_uuid(), 'gas', now(), 'page', now())",
    )
    .bind(p.request)
    .execute(&p.pool)
    .await
    .expect("911 hold");
    let first = first.expect("handed off");
    assert!(p.apply(&first).await.is_none(), "nothing during the hold");
    let (shown, hand) = p.send("SAFE", 5).await;
    assert!(hand.is_none());
    assert!(
        templates(&shown).contains(&"trade_question"),
        "{:?}",
        templates(&shown)
    );
    assert_eq!(p.ai.bodies.lock().expect("bodies").len(), 1);
}

/// INT-032, AI-029, D-7602: ALSO while the reading has not been taken confirms both trades: the step
/// is taken at once, with no question, and goes on as a text's does.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_22_also_before_the_reading_goes_on(pool: PgPool) {
    let words = "the drywall needs a patch and the toilet runs";
    let p = page(pool, words, 0.9).await;
    let (_, first) = p.send(ZIP, 4).await;
    let first = first.expect("handed off");
    let (shown, hand) = p.send("also", 5).await;
    assert!(hand.is_none());
    assert_eq!(templates(&shown)[0], "coverage_count_one");
    assert_eq!(p.strings(OPINION).await, ["none"]);
    assert!(p.strings(WAITING).await.is_empty(), "claimed");
    let mut tx = p.pool.begin().await.expect("tx");
    let late = apply_page(&mut tx, (p.session, &vault()), &first, (None, OFF)).await;
    assert!(
        late.expect("apply").is_none(),
        "the late turn takes nothing"
    );
}
