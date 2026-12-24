//! T1006's cases (AI-029, AI-004, AI-021, AI-028, INT-005, INT-021, INT-038, INT-043, PRIV-008;
//! D-7308): the web chat page's AI hand-off through `intake::api::page_handing_off`,
//! `read_page` and `apply_page`, against PostgreSQL and the Python stand-in AI reached through a
//! recording relay in this file (the AI client is `app/server/src/ai_client.rs`, compiled in with
//! `#[path]`). A verified page request whose first message names no trade is walked to its ZIP
//! answer, the step that reads the request. The stand-in reads "paint" as `handyman`,
//! `drywall patch`; the keyword rules name no trade for it, so the AI-off path asks `trade_ask`
//! (INT-021). All data is fake; the name and phone are fixed sentinels.

mod covering_handyman;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use covering_handyman::covering_handyman;
use jiff::Timestamp;
use laftly_core::api::{Claimed, Environment, Settings};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    AI_TURN_KIND, AiPick, AiReader, ChatError, ChatIn, ChatSettings, Checked, CodeStep, HandOff,
    PageReply, SharedAi, TextIn, apply_page, chat_message, check_code_replay, handing_off,
    lock_chat_page, page_handing_off, read_page, run_ai_turn, run_ai_turn_at, send_code,
    start_chat, web_dispatch,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Row};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The start-up client builder, compiled into this test crate.
#[path = r"../../../app/server/src/ai_client.rs"]
mod ai_client;

const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const RIGHT: &str = "246810";
const NO_TRADE: &str = "hello there";
/// The ZIP answer with the stated-name and phone sentinels and words the stand-in reads.
const ZIP_TURN: &str = "86403 I am Zelda Canary, call 928-555-0142, please paint the wall";
const SENTINELS: [&str; 4] = ["Zelda", "Canary", "928-555-0142", "5550142"];
const PAINT: &str = "please paint the wall";
const OFF: IntakeSettings = IntakeSettings {
    spanish_conversations_on: false,
    safety_call_on: false,
};
/// Her words held under one of this file's page message IDs (`Page::msg`, PRIV-008).
const HELD: &str = "SELECT count(*) FROM quotes.job_description \
                    WHERE job_id::text LIKE '00000000-0000-0000-0000-00001006100%'";
const WAITING: &str = "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'ai_turn.%' \
                       AND choice = 'waiting'";
const TAKEN: &str = "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'ai_turn.%' \
                     AND choice = 'taken'";
const HANDYMAN: &str =
    "SELECT count(*) FROM intake.intake_answer WHERE question_id LIKE 'job.handyman.%'";
/// The live allow list (fake), which never names the test accounts.
const LIVE_LIST: &str =
    "twilio:AClivefake,stripe:acct_livefake,resend:livefake.example.com,bucket:livefake";
const OUTBOX: &str = "SELECT count(*) FROM messaging.outbox";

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

/// What the relay saw: each request body, in order.
struct Relay {
    port: u16,
    upstream: u16,
    bodies: Mutex<Vec<String>>,
}

impl Relay {
    fn calls(&self) -> usize {
        self.bodies.lock().expect("bodies").len()
    }
}

/// Forwards one call to the stand-in over raw HTTP/1.1, keeping its body.
async fn relay(State(r): State<Arc<Relay>>, head: HeaderMap, body: Bytes) -> (StatusCode, String) {
    r.bodies
        .lock()
        .expect("bodies")
        .push(String::from_utf8_lossy(&body).into_owned());
    let mut request = format!(
        "POST /anthropic/v1/messages HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: \
         application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for name in ["x-api-key", "anthropic-version"] {
        let value = head.get(name).and_then(|v| v.to_str().ok());
        request.push_str(&format!("{name}: {}\r\n", value.unwrap_or_default()));
    }
    request.push_str("\r\n");
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", r.upstream))
        .await
        .expect("connect");
    stream.write_all(request.as_bytes()).await.expect("send");
    stream.write_all(&body).await.expect("send body");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.expect("answer");
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("head end");
    let status: u16 = String::from_utf8_lossy(&answer[9..12])
        .parse()
        .expect("status");
    (
        StatusCode::from_u16(status).expect("status"),
        String::from_utf8_lossy(&answer[split + 4..]).into_owned(),
    )
}

async fn start_relay(stand_in: &StandIn) -> Arc<Relay> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind");
    let r = Arc::new(Relay {
        port: listener.local_addr().expect("addr").port(),
        upstream: stand_in.1,
        bodies: Mutex::new(Vec::new()),
    });
    let app = Router::new()
        .route("/anthropic/v1/messages", post(relay))
        .with_state(Arc::clone(&r));
    tokio::spawn(async move { axum::serve(listener, app).await });
    r
}

/// The stand-in-mode client over `relay` (test environment, 1-second reply budget).
async fn client(pool: &PgPool, relay: &Relay) -> SharedAi {
    let list = "twilio:ACtestfake,stripe:acct_testfake,resend:testfake.example.com,bucket:testfake";
    let base = format!("http://127.0.0.1:{}/anthropic", relay.port);
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "test"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@db.example.com/fake"),
        ("LAFTLY_ALLOW_LIST_TEST", list),
        ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
        ("LAFTLY_TWILIO_ACCOUNT_SID", "ACtestfake"),
        ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_testfake"),
        ("LAFTLY_RESEND_DOMAIN", "testfake.example.com"),
        ("LAFTLY_STORAGE_BUCKET", "testfake"),
        ("LAFTLY_ID_SECRET", ID_SECRET),
        ("LAFTLY_AI_BASE_URL", base.as_str()),
        ("LAFTLY_AI_TIMEOUT_SECONDS", "1"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    ai_client::ai_from_settings(&settings, pool, &pairs)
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

/// One verified page request: its ids, the pool, the AI client and the relay.
struct Page {
    pool: PgPool,
    request: Uuid,
    session: Uuid,
    contact: Uuid,
    ai: SharedAi,
    relay: Arc<Relay>,
    _stand_in: StandIn,
}

/// The reviewed catalog, whose names the stand-in answers with, and a handyman who covers its
/// "paint" reading, so the request stays open (AI-005, D-7596).
async fn catalog(db: &mut PgConnection) {
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    covering_handyman(db).await;
}

/// A verified page request on fake number 928-555-0177 whose first message names no trade: the
/// ZIP question is open. Its (request, session, contact).
async fn verified(db: &mut PgConnection) -> (Uuid, Uuid, Uuid) {
    let session = start_chat(db, &key(), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x1006_0001),
        words: NO_TRADE,
        received_at: at(1),
    };
    chat_message(db, &secret(), &key(), &first, OFF)
        .await
        .expect("message");
    let number = SecretString::from("928-555-0177".to_owned());
    send_code(db, (&vault(), &FakeVerify), &key(), &number, at(2))
        .await
        .expect("send");
    let chat = ChatSettings {
        language: Language::En,
        settings: OFF,
        ip: None,
    };
    let said = SecretString::from(NO_TRADE.to_owned());
    let (checked, shown) = check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(),
        (&number, RIGHT, Some(&said)),
        (chat, at(3)),
    )
    .await
    .expect("check");
    assert_eq!(templates(&shown), ["zip_question"]);
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(db)
            .await
            .expect("contact");
    (request, session, contact)
}

/// The catalog and a [`verified`] page request, with the stand-in client (no AI call yet,
/// AI-028).
async fn page(pool: PgPool) -> Page {
    let mut db = pool.acquire().await.expect("db");
    catalog(&mut db).await;
    let (request, session, contact) = verified(&mut db).await;
    drop(db);
    let si = stand_in();
    let relay = start_relay(&si).await;
    let ai = client(&pool, &relay).await;
    Page {
        pool,
        request,
        session,
        contact,
        ai,
        relay,
        _stand_in: si,
    }
}

impl Page {
    fn msg<'a>(&self, words: &'a str, minute: i64) -> TextIn<'a> {
        TextIn {
            inbox_id: Uuid::from_u128(0x1006_1000 + u128::try_from(minute).expect("small")),
            contact: self.contact,
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: at(minute),
        }
    }

    /// Page message `words` at `minute` through `web_dispatch`, inside the page hand-off scope
    /// when `scoped`: its replies and the hand-off.
    async fn send(
        &self,
        words: &str,
        minute: i64,
        scoped: bool,
    ) -> (Vec<PageReply>, Option<HandOff>) {
        let mut db = self.pool.acquire().await.expect("db");
        let msg = self.msg(words, minute);
        let turn = web_dispatch(&mut db, (self.session, self.request), &msg, OFF);
        let (turn, hand) = if scoped {
            page_handing_off(turn).await
        } else {
            (turn.await, None)
        };
        (turn.expect("page turn").replies, hand)
    }

    /// The reading through `pool`, awaited with no connection of this test held.
    async fn read(&self, pool: &PgPool, hand: &HandOff) -> Option<AiPick> {
        let read = read_page(pool, (&*self.ai, Environment::Test), self.session, hand);
        tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .expect("no connection held while the AI answers (AI-029)")
            .expect("read")
    }

    /// T1000's apply order: `lock_chat_page`, then `apply_page` on that transaction.
    async fn apply(&self, hand: &HandOff, pick: Option<AiPick>) -> Option<Vec<PageReply>> {
        let mut tx = self.pool.begin().await.expect("tx");
        let locked = lock_chat_page(&mut tx, &key()).await.expect("lock");
        assert!(locked.is_some(), "the page is open");
        let replies = apply_page(&mut tx, (self.session, &vault()), hand, (pick, OFF))
            .await
            .expect("apply");
        tx.commit().await.expect("commit");
        replies
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.pool)
            .await
            .expect(sql)
    }

    /// The newest queued backstop, run as the worker runs it.
    async fn backstop(&self) {
        let row = sqlx::query(
            "SELECT id, payload FROM core.task WHERE kind = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(AI_TURN_KIND)
        .fetch_one(&self.pool)
        .await
        .expect("a backstop task");
        let task = Claimed {
            id: row.get("id"),
            kind: AI_TURN_KIND.to_owned(),
            payload: row.get("payload"),
            attempts: 1,
        };
        run_ai_turn_at(self.pool.clone(), secret(), task)
            .await
            .expect("backstop");
    }

    /// A 911 text shown on the page and not yet answered SAFE (INT-005).
    async fn hold_911(&self) {
        sqlx::query(
            "INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, text_queued_at, \
             warned_by, created_at) VALUES ($1, gen_random_uuid(), 'gas', now(), 'page', now())",
        )
        .bind(self.request)
        .execute(&self.pool)
        .await
        .expect("911 hold");
    }
}

fn templates(replies: &[PageReply]) -> Vec<&'static str> {
    replies.iter().map(|r| r.template).collect()
}

fn asks(replies: &[PageReply]) -> usize {
    replies.iter().filter(|r| r.template == "trade_ask").count()
}

/// The ZIP answer handed off: nothing shown from that step, the marker waiting, the words held
/// and a backstop queued.
async fn handed(p: &Page) -> HandOff {
    let (replies, hand) = p.send(ZIP_TURN, 5, true).await;
    assert_eq!(
        asks(&replies),
        0,
        "nothing from the handed-off step: {:?}",
        templates(&replies)
    );
    assert_eq!((p.count(WAITING).await, p.count(HELD).await), (1, 1));
    assert_eq!(p.relay.calls(), 0, "no call inside the transaction");
    hand.expect("a page hand-off")
}

/// (1), (2), (3): the hand-off is read through a one-connection pool with no name or phone in the
/// request body, applied once (the reading's job, no bank question), and its words purged; a
/// second apply of the same marker shows nothing; the backstop then sends nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_page_hand_off_is_read_and_applied_once(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*p.pool.connect_options()).clone())
        .await
        .expect("one-connection pool");
    let pick = p.read(&one, &hand).await;
    let read = AiPick {
        trade: "handyman".to_owned(),
        job_type: Some("drywall patch".to_owned()),
        sure: true,
    };
    assert_eq!(pick, Some(read));
    assert_eq!(p.relay.calls(), 1, "one reading");
    for body in p.relay.bodies.lock().expect("bodies").iter() {
        for part in SENTINELS {
            assert!(!body.contains(part), "{part} reached the AI (AI-004)");
        }
        assert!(!body.contains("86403"), "the ZIP reached the AI (INT-049)");
    }
    let replies = p.apply(&hand, pick.clone()).await.expect("applied");
    assert!(!replies.is_empty(), "the next step shows");
    assert_eq!(
        asks(&replies),
        0,
        "no bank question after a current reading"
    );
    assert_eq!(
        (
            p.count(HANDYMAN).await,
            p.count(TAKEN).await,
            p.count(HELD).await
        ),
        (1, 1, 0)
    );
    assert_eq!(p.apply(&hand, pick).await, None, "a marker is applied once");
    assert_eq!(p.count(HANDYMAN).await, 1);
    let before = p.count(OUTBOX).await;
    p.backstop().await;
    assert_eq!(
        p.count(OUTBOX).await,
        before,
        "the page backstop sends nothing"
    );
}

/// AI-021: a hand-off whose session code is not verified makes no call; INT-021: the AI-off
/// apply shows the fixed bank question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unverified_code_makes_no_call_and_the_bank_question_shows(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    sqlx::query("UPDATE intake.web_chat_session SET verified_at = NULL WHERE id = $1")
        .bind(p.session)
        .execute(&p.pool)
        .await
        .expect("unverify");
    assert_eq!(p.read(&p.pool, &hand).await, None);
    assert_eq!(p.relay.calls(), 0, "no call before the code (AI-021)");
    let replies = p.apply(&hand, None).await.expect("applied");
    assert_eq!(asks(&replies), 1, "{:?}", templates(&replies));
    assert_eq!((p.count(HANDYMAN).await, p.count(HELD).await), (0, 0));
}

/// (3), INT-005, (4): a 911 hold set between hand-off and apply: the apply shows nothing new,
/// purges the words and leaves the marker waiting; SAFE then asks the trade question once and a
/// later apply or backstop adds nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_911_hold_before_the_apply_shows_nothing_until_safe(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    p.hold_911().await;
    let pick = p.read(&p.pool, &hand).await;
    assert_eq!(
        p.apply(&hand, pick.clone()).await,
        None,
        "nothing during the hold"
    );
    assert_eq!((p.count(HANDYMAN).await, p.count(HELD).await), (0, 0));
    assert_eq!((p.count(WAITING).await, p.count(TAKEN).await), (1, 0));
    let (safe, _) = p.send("SAFE", 7, false).await;
    assert_eq!(
        asks(&safe),
        1,
        "the trade question once: {:?}",
        templates(&safe)
    );
    assert_eq!(p.count(TAKEN).await, 1, "SAFE claimed the hand-off");
    assert_eq!(p.apply(&hand, pick).await, None, "nothing after SAFE");
    p.backstop().await;
    assert_eq!(p.count(HANDYMAN).await, 0);
}

/// (4), PRIV-008: a hand-off held by a 911 hold and never applied: SAFE's claim purges its held
/// words and asks the trade question once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn safe_purges_the_words_of_a_pending_page_hand_off(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    p.hold_911().await;
    let (safe, _) = p.send("SAFE", 7, false).await;
    assert_eq!(asks(&safe), 1, "{:?}", templates(&safe));
    assert_eq!((p.count(TAKEN).await, p.count(HELD).await), (1, 0));
    assert_eq!(p.apply(&hand, None).await, None);
}

/// (4): an unapplied hand-off's backstop shows and sends nothing, purges the words and leaves the
/// marker waiting; her next page message is handed off again and supersedes it, so the old apply
/// shows nothing and the new AI-off apply asks the trade question once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_backstop_purges_and_the_next_message_supersedes(pool: PgPool) {
    let p = page(pool).await;
    let old = handed(&p).await;
    let before = p.count(OUTBOX).await;
    p.backstop().await;
    assert_eq!(p.count(OUTBOX).await, before, "the backstop sends nothing");
    assert_eq!(
        (
            p.count(WAITING).await,
            p.count(TAKEN).await,
            p.count(HELD).await
        ),
        (1, 0, 0)
    );
    let (replies, new) = p.send(PAINT, 8, true).await;
    assert_eq!(asks(&replies), 0);
    let new = new.expect("handed off again");
    assert_eq!(
        p.apply(&old, None).await,
        None,
        "the old marker is superseded"
    );
    let replies = p.apply(&new, None).await.expect("applied");
    assert_eq!(asks(&replies), 1, "{:?}", templates(&replies));
    assert_eq!(p.count(HELD).await, 0);
}

/// INT-038, CON-009: an age-stopped session, then an opted-out number, gets nothing new from the
/// apply, and the words are purged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_age_stop_or_an_opt_out_gets_nothing_new(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    let (stop, _) = p.send("STOP", 6, false).await;
    assert!(!stop.is_empty(), "the opt-out confirmation shows");
    assert_eq!(p.apply(&hand, None).await, None, "opted out");
    assert_eq!((p.count(TAKEN).await, p.count(HELD).await), (0, 0));
    let mut db = p.pool.acquire().await.expect("db");
    sqlx::query("DELETE FROM messaging.suppression")
        .execute(&mut *db)
        .await
        .expect("unlist");
    sqlx::query("UPDATE intake.web_chat_session SET age_stopped = true WHERE id = $1")
        .bind(p.session)
        .execute(&mut *db)
        .await
        .expect("stop");
    let mut tx = p.pool.begin().await.expect("tx");
    let replies = apply_page(&mut tx, (p.session, &vault()), &hand, (None, OFF))
        .await
        .expect("apply");
    assert_eq!(replies, None, "age-stopped");
    tx.commit().await.expect("commit");
    sqlx::query("UPDATE intake.web_chat_session SET age_stopped = false WHERE id = $1")
        .bind(p.session)
        .execute(&mut *db)
        .await
        .expect("unstop");
    assert!(
        p.apply(&hand, None).await.is_some(),
        "with neither stop the hand-off applies"
    );
}

/// (5): outside the page scope the ZIP answer runs inline as before: the bank question shows, no
/// marker, held words or backstop are written and no call is made.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn outside_the_scope_the_page_step_runs_inline(pool: PgPool) {
    let p = page(pool).await;
    let (replies, hand) = p.send(ZIP_TURN, 5, false).await;
    assert_eq!(hand, None);
    assert_eq!(asks(&replies), 1, "{:?}", templates(&replies));
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(AI_TURN_KIND)
        .fetch_one(&p.pool)
        .await
        .expect("tasks");
    assert_eq!(
        (p.count(WAITING).await, p.count(HELD).await, tasks),
        (0, 0, 0)
    );
    assert_eq!(p.relay.calls(), 0);
}

/// (5), D-7460: inside the text route's scope (`handing_off`) the page ZIP answer still runs
/// inline: the bank question shows and no hand-off, marker, held words or backstop is written.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_text_scope_never_hands_off_a_page_step(pool: PgPool) {
    let p = page(pool).await;
    let mut db = p.pool.acquire().await.expect("db");
    let msg = p.msg(ZIP_TURN, 5);
    let turn = web_dispatch(&mut db, (p.session, p.request), &msg, OFF);
    let (turn, hand) = handing_off(turn).await;
    drop(db);
    let replies = turn.expect("page turn").replies;
    assert_eq!(hand, None, "a page step is no text hand-off");
    assert_eq!(asks(&replies), 1, "{:?}", templates(&replies));
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(AI_TURN_KIND)
        .fetch_one(&p.pool)
        .await
        .expect("tasks");
    assert_eq!(
        (p.count(WAITING).await, p.count(HELD).await, tasks),
        (0, 0, 0)
    );
    assert_eq!(p.relay.calls(), 0);
}

/// D-7460: a page hand-off given to the text turn (`run_ai_turn`) or to another session's
/// `read_page` and `apply_page` makes no call and shows or queues nothing; the apply purges the
/// words and leaves the marker waiting.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_page_hand_off_runs_only_for_its_own_session(pool: PgPool) {
    let p = page(pool).await;
    let hand = handed(&p).await;
    let outbox = p.count(OUTBOX).await;
    let ai: Option<&dyn AiReader> = Some(&*p.ai);
    let texts = run_ai_turn(&p.pool, &secret(), (ai, Environment::Test), hand, OFF)
        .await
        .expect("text turn");
    assert!(texts.is_empty(), "the text turn refuses a page hand-off");
    assert_eq!((p.count(OUTBOX).await, p.relay.calls()), (outbox, 0));
    let other = Uuid::from_u128(0x1006_0be7);
    let read = read_page(&p.pool, (&*p.ai, Environment::Test), other, &hand);
    assert_eq!(read.await.expect("read"), None);
    assert_eq!(p.relay.calls(), 0, "no call for another session");
    let mut tx = p.pool.begin().await.expect("tx");
    let replies = apply_page(&mut tx, (other, &vault()), &hand, (None, OFF))
        .await
        .expect("apply");
    tx.commit().await.expect("commit");
    assert_eq!(replies, None, "nothing for another session");
    assert_eq!((p.count(WAITING).await, p.count(HELD).await), (1, 0));
    assert_eq!(p.count(OUTBOX).await, outbox);
}
