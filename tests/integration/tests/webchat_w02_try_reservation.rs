//! CR-WEBCHAT W02_TRY_RESERVATION; SEC-055, TD-SEC-60, TD-CON-10; D-2348. Fake data only.
//! Tests-first against main 3cb8aef; no implementation changes.

use askhava_intake::api::rules::Settings;
use askhava_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, chat_message, check_code,
    send_code, start_chat,
};
use askhava_messaging::api::Language;
use askhava_privacy::api::Vault;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::Timestamp;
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
        &SecretString::from("postgres://askhava_app@db.invalid/askhava"),
    )
    .expect("vault")
}
/// Explicit clock, minutes since fixture start.
fn at(n: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(n)
}
/// The serial integration fixture settings.
fn settings() -> ChatSettings {
    ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    }
}
/// Start a pending chat with ordinary job words.
async fn start(db: &mut PgConnection, n: u8, source: Option<&str>) -> Uuid {
    let id = start_chat(db, &key(n), source, at(0)).await.expect("start");
    let msg = ChatIn {
        message_id: Uuid::from_u128(u128::from(n)),
        words: "my sink leaks",
        received_at: at(0),
    };
    assert_eq!(
        chat_message(db, &secret(), &key(n), &msg, Settings::default())
            .await
            .expect("message"),
        ChatAnswer::AskNumber
    );
    id
}
/// Send through the actual intake service.
async fn send<C: CodeStep>(
    db: &mut PgConnection,
    f: &C,
    n: u8,
    phone: &str,
    minute: i64,
) -> Result<bool, ChatError> {
    send_code(
        db,
        (&vault(), f),
        &key(n),
        &SecretString::from(phone),
        at(minute),
    )
    .await
}
/// Check through the actual intake service.
async fn check<C: CodeStep>(
    db: &mut PgConnection,
    f: &C,
    n: u8,
    phone: &str,
    code: &str,
    minute: i64,
) -> Result<Checked, ChatError> {
    check_code(
        db,
        (&secret(), &vault(), f),
        &key(n),
        (&SecretString::from(phone), code),
        (settings(), at(minute)),
    )
    .await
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
/// Read durable attempts.
async fn tries(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT wrong_tries FROM intake.web_chat_session")
        .fetch_one(db)
        .await
        .expect("tries")
}
/// Four serial incorrect attempts on a live challenge.
async fn four(db: &mut PgConnection, f: &Verify) {
    start(db, 1, None).await;
    assert!(send(db, f, 1, A, 1).await.expect("send"));
    for _ in 0..4 {
        assert_eq!(
            check(db, f, 1, A, "000000", 2).await.expect("wrong"),
            Checked::Wrong
        );
    }
    assert_eq!(tries(db).await, 4);
}
use std::time::Duration;
use tokio::sync::Notify;
/// Pause a check after the service reaches the external adapter.
#[derive(Default)]
struct Gate {
    entered: Notify,
    release: Notify,
    checks: AtomicUsize,
}
impl CodeStep for Gate {
    /// No external sends.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Signal the entry and wait for the test's release.
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        self.entered.notify_one();
        self.release.notified().await;
        Ok(code == RIGHT)
    }
}

/// The fifth serial try may succeed, and a replay must not call Verify or duplicate effects.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_correct_final_and_replay(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    assert!(matches!(
        check(&mut db, &f, 1, A, RIGHT, 3).await,
        Ok(Checked::Verified(..))
    ));
    let before = count(&mut db, "SELECT count(*) FROM messaging.outbox").await;
    let _replay = check(&mut db, &f, 1, A, RIGHT, 4).await;
    assert_eq!(f.checks.load(Ordering::SeqCst), 5);
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM intake.consent_record").await,
        1
    );
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM messaging.outbox").await,
        before
    );
}
/// Fifth wrong attempt consumes the last slot serially.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_serial_cap(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    assert_eq!(
        check(&mut db, &f, 1, A, "000000", 3).await.expect("wrong"),
        Checked::Wrong
    );
    assert_eq!(
        check(&mut db, &f, 1, A, RIGHT, 4).await.expect("limited"),
        Checked::TooManyTries
    );
    assert_eq!(f.checks.load(Ordering::SeqCst), 5);
    assert_eq!(tries(&mut db).await, 5);
    no_effects(&mut db).await;
}
/// Competing checks while the fifth is at Verify cannot spend another slot.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_parallel_last_try(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let mut other = pool.acquire().await.expect("other");
    let f = Verify::default();
    four(&mut db, &f).await;
    let gate = Gate::default();
    let first = check(&mut db, &gate, 1, A, "000000", 3);
    tokio::pin!(first);
    tokio::select! { () = gate.entered.notified() => {}, _ = &mut first => panic!("did not reach Verify") }
    let _second = tokio::time::timeout(
        Duration::from_secs(10),
        check(&mut other, &f, 1, A, "000000", 3),
    )
    .await
    .expect("reservation stalled");
    gate.release.notify_one();
    let _first = first.await;
    no_effects(&mut other).await;
    assert_eq!(
        f.checks.load(Ordering::SeqCst) + gate.checks.load(Ordering::SeqCst),
        5
    );
    assert_eq!(tries(&mut other).await, 5);
}
/// Provider error does not refund a reserved check.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_provider_error_consumes_try(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    let err = Verify {
        fail_check: true,
        ..Verify::default()
    };
    assert_eq!(
        check(&mut db, &err, 1, A, RIGHT, 3).await,
        Err(ChatError::CodeStep)
    );
    let after = tries(&mut db).await;
    let _retry = check(&mut db, &f, 1, A, "000000", 4).await;
    no_effects(&mut db).await;
    assert_eq!(after, 5);
    assert_eq!(f.checks.load(Ordering::SeqCst), 4);
}

/// Last-slot race with different answers, checking both arrival orders separately.
async fn mixed_last_slot(pool: PgPool, first_code: &str, second_code: &str) {
    let mut db = pool.acquire().await.expect("db");
    let mut other = pool.acquire().await.expect("other");
    let f = Verify::default();
    four(&mut db, &f).await;
    let gate = Gate::default();
    let first = check(&mut db, &gate, 1, A, first_code, 3);
    tokio::pin!(first);
    tokio::select! {
        () = gate.entered.notified() => {},
        _ = &mut first => panic!("did not reach Verify"),
    }
    let _second = tokio::time::timeout(
        Duration::from_secs(10),
        check(&mut other, &f, 1, A, second_code, 3),
    )
    .await
    .expect("reservation stalled");
    gate.release.notify_one();
    let _first = first.await;
    let expected = if first_code == RIGHT { 1 } else { 0 };
    let conversations = count(&mut other, "SELECT count(*) FROM intake.conversation").await;
    let consents = count(&mut other, "SELECT count(*) FROM intake.consent_record").await;
    assert_eq!(
        f.checks.load(Ordering::SeqCst) + gate.checks.load(Ordering::SeqCst),
        5
    );
    assert_eq!(conversations, expected);
    assert_eq!(consents, expected);
    if expected == 0 {
        no_effects(&mut other).await;
    }
}
/// A right check owns the final slot even when the wrong check returns sooner.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_right_first_wrong_second(pool: PgPool) {
    mixed_last_slot(pool, RIGHT, "000000").await;
}
/// A wrong check owns the final slot; a racing right code must not open anything.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn w02_wrong_first_right_second(pool: PgPool) {
    mixed_last_slot(pool, "000000", RIGHT).await;
}
