//! T630 (TXT-024, WEB-007, INT-004, CALL-019, CALL-022, D-6774, D-6784, D-6785): a 911-list web
//! chat message while the homeowner line is paused raises one critical
//! `messaging.paused_emergency` alert, turns the banner on by the system and shows the INT-004
//! words on the page; an open line raises nothing; a replayed turn raises nothing more; and an
//! opted-out number's safety call is refused before dialing. Every ID, number and word is fake.

use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_calls::api::{AutomatedCall, CallGate, automated_call_gate};
use laftly_intake::api::rules::{HURT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings};
use laftly_intake::api::{
    Asked, ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, TextIn, chat_message,
    check_code, screen_for_page, send_code, start_chat,
};
use laftly_messaging::api::{
    Audience, Language, PAUSED_EMERGENCY_ALERT, PAUSED_SAFETY_KIND, RevokeChannel,
    record_suspension, render, suppress,
};
use laftly_ops::api::banner_shown;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

const RIGHT: &str = "246810";
const GAS: &str = "I smell gas in the kitchen";
const ON: Settings = Settings {
    spanish_conversations_on: false,
    safety_call_on: true,
};

/// The fake code step: the right code is [`RIGHT`].
#[derive(Default)]
struct FakeVerify {
    checks: AtomicUsize,
}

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

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Ok(code == RIGHT)
    }
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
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

fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-paused-key-{n:02}"))
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

fn said(id: u128, words: &str, minute: i64) -> ChatIn<'_> {
    ChatIn {
        message_id: Uuid::from_u128(id),
        words,
        received_at: at(minute),
    }
}

async fn count(db: &mut PgConnection, sql: &'static str, kind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(kind.to_owned())
        .fetch_one(db)
        .await
        .expect("count")
}

async fn alerts(db: &mut PgConnection) -> i64 {
    let sql = "SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = 'critical'";
    count(db, sql, PAUSED_EMERGENCY_ALERT).await
}

async fn tasks(db: &mut PgConnection, kind: &str) -> i64 {
    count(db, "SELECT count(*) FROM core.task WHERE kind = $1", kind).await
}

async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(db)
        .await
        .expect("outbox")
}

/// Starts chat `k`, sends one plain message and checks the right code: (request, session, contact).
async fn verified(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let (secret, vault, fake) = (secret(), vault(), FakeVerify::default());
    start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = said(u128::from(k), "my sink leaks", 1);
    chat_message(db, &secret, &key(k), &first, ON)
        .await
        .expect("message");
    let number = SecretString::from(phone(k));
    send_code(db, (&vault, &fake), &key(k), &number, at(2))
        .await
        .expect("send");
    let s = ChatSettings {
        language: Language::En,
        settings: ON,
        ip: None,
    };
    let got = check_code(
        db,
        (&secret, &vault, &fake),
        &key(k),
        (&number, RIGHT),
        (s, at(3)),
    )
    .await
    .expect("check");
    let Checked::Verified(id, _) = got else {
        panic!("not verified")
    };
    let row: (Uuid, Uuid) = sqlx::query_as(
        "SELECT id, contact_id FROM intake.web_chat_session WHERE conversation_id = $1",
    )
    .bind(id)
    .fetch_one(&mut *db)
    .await
    .expect("session");
    (id, row.0, row.1)
}

async fn suspend(db: &mut PgConnection) {
    record_suspension(
        db,
        Audience::Homeowner,
        at(0),
        (Uuid::from_u128(0x5), at(0)),
    )
    .await
    .expect("suspended");
}

/// Sends `GAS` as message `id` at minute 5 and returns the page replies.
async fn gas(db: &mut PgConnection, k: u8, id: u128) -> Vec<(String, String)> {
    let msg = said(id, GAS, 5);
    let answer = chat_message(db, &secret(), &key(k), &msg, ON)
        .await
        .expect("chat");
    let ChatAnswer::Page(replies) = answer else {
        panic!("a page answer")
    };
    replies
        .into_iter()
        .map(|r| (r.template.to_owned(), r.body))
        .collect()
}

fn int_004() -> (String, String) {
    let body = render(SAFETY_TEMPLATE, Language::En, false, &[])
        .expect("render")
        .body;
    (SAFETY_TEMPLATE.to_owned(), body)
}

/// TXT-024, WEB-007, INT-004: suspended line plus a 911-list page message: one critical alert,
/// the banner on by the system for this message, the INT-004 words on the page and the follow-up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_paused_line_raises_one_alert_and_the_banner(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let _ = verified(&mut db, 41).await;
    suspend(&mut db).await;
    let replies = gas(&mut db, 41, 0x4105).await;
    assert!(replies.contains(&int_004()), "{replies:?}");
    assert_eq!(alerts(&mut db).await, 1);
    assert!(banner_shown(&mut db).await.expect("banner"));
    let cause: (String, Option<String>, Option<Uuid>) = sqlx::query_as(
        "SELECT actor_kind, cause_kind, cause_id FROM ops.status_banner ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&mut *db)
    .await
    .expect("banner row");
    let by = (
        "system".to_owned(),
        Some("intake.web_chat_message".to_owned()),
        Some(Uuid::from_u128(0x4105)),
    );
    assert_eq!(cause, by);
    assert_eq!(tasks(&mut db, PAUSED_SAFETY_KIND).await, 1);
    assert_eq!(outbox(&mut db).await, 0);
}

/// TD-INT-67 (INT-004, D-7628): "huele a gas" while the line is paused: the page's words and the
/// follow-up are both Spanish.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_short_spanish_match_on_a_paused_line_is_answered_in_spanish(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let _ = verified(&mut db, 45).await;
    suspend(&mut db).await;
    let msg = said(0x4505, "huele a gas", 5);
    let answer = chat_message(&mut db, &secret(), &key(45), &msg, ON)
        .await
        .expect("chat");
    let body = render(SAFETY_TEMPLATE, Language::Es, false, &[])
        .expect("render")
        .body;
    let ChatAnswer::Page(replies) = answer else {
        panic!("a page answer")
    };
    assert!(replies.iter().any(|r| r.body == body), "{replies:?}");
    let asked: String =
        sqlx::query_scalar("SELECT payload->>'language' FROM core.task WHERE kind = $1")
            .bind(PAUSED_SAFETY_KIND)
            .fetch_one(&mut *db)
            .await
            .expect("task");
    assert_eq!(asked, "es");
}

/// TXT-024, INT-004, CALL-022 (D-7690): a person trapped, on the page while the line is paused, raises
/// the alert and the follow-up with the person-hurt words, and no voice call though the switch is on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_person_hurt_on_a_paused_line_gets_its_own_words_and_no_call(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let _ = verified(&mut db, 46).await;
    suspend(&mut db).await;
    let msg = said(
        0x4605,
        "my son got shocked by the outlet, he isn't moving",
        5,
    );
    let answer = chat_message(&mut db, &secret(), &key(46), &msg, ON).await;
    let ChatAnswer::Page(replies) = answer.expect("chat") else {
        panic!("a page answer")
    };
    assert_eq!(replies[0].template, HURT_TEMPLATE);
    assert_eq!(alerts(&mut db).await, 1);
    let template: String =
        sqlx::query_scalar("SELECT payload->>'template' FROM core.task WHERE kind = $1")
            .bind(PAUSED_SAFETY_KIND)
            .fetch_one(&mut *db)
            .await
            .expect("task");
    assert_eq!(template, HURT_TEMPLATE);
    assert_eq!(tasks(&mut db, "calls.safety_call").await, 0);
}

/// TXT-024: an open line, or a paused line and no 911-list match, changes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_open_line_or_no_match_raises_nothing(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let _ = verified(&mut db, 42).await;
    let replies = gas(&mut db, 42, 0x4205).await;
    assert!(replies.contains(&int_004()), "{replies:?}");
    suspend(&mut db).await;
    let plain = said(0x4206, "the faucet drips all day", 6);
    chat_message(&mut db, &secret(), &key(42), &plain, ON)
        .await
        .expect("chat");
    assert_eq!(alerts(&mut db).await, 0);
    assert!(!banner_shown(&mut db).await.expect("banner"));
    assert_eq!(tasks(&mut db, PAUSED_SAFETY_KIND).await, 0);
    assert_eq!(tasks(&mut db, "calls.safety_call").await, 0);
}

/// TXT-024, D-6784: a replayed page turn (the same message through the chat and the page screen
/// again) raises no second alert and queues no second follow-up or call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_replayed_turn_raises_nothing_more(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (id, session, contact) = verified(&mut db, 43).await;
    suspend(&mut db).await;
    let _ = gas(&mut db, 43, 0x4305).await;
    let _ = gas(&mut db, 43, 0x4305).await;
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x4305),
        contact,
        inbound: Inbound {
            words: GAS,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(5),
    };
    screen_for_page(&mut db, (session, id), (&msg, Asked::Other), ON)
        .await
        .expect("replay");
    assert_eq!(alerts(&mut db).await, 1);
    assert_eq!(tasks(&mut db, PAUSED_SAFETY_KIND).await, 1);
    assert_eq!(tasks(&mut db, "calls.safety_call").await, 1);
}

/// CALL-019, CALL-022, CON-035, D-6785: the suspension's safety call is asked for once, and an
/// opted-out number's call is refused by the gate before dialing, while a listed-free one dials.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_opted_out_number_gets_no_safety_call(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let vault = vault();
    let (_, _, contact) = verified(&mut db, 44).await;
    suspend(&mut db).await;
    let _ = gas(&mut db, 44, 0x4405).await;
    assert_eq!(tasks(&mut db, "calls.safety_call").await, 1);
    let call = (contact, AutomatedCall::Safety);
    let open = automated_call_gate(&mut db, &vault, call, at(6)).await;
    assert_eq!(open.expect("gate"), CallGate::Dial);
    let how = (RevokeChannel::Portal, "portal");
    suppress(&mut db, &vault, &phone(44), how, at(7))
        .await
        .expect("suppress");
    let gate = automated_call_gate(&mut db, &vault, call, at(8)).await;
    assert_eq!(gate.expect("gate"), CallGate::OptedOut);
}
