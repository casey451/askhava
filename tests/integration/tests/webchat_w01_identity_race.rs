//! CR-WEBCHAT W01_IDENTITY_RACE; SEC-055, TD-CON-10, TD-INT-43; D-2348, D-4294. Fake data only.
//! Tests-first against main 3cb8aef; no implementation changes.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::Timestamp;
use laftly_intake::api::rules::Settings;
use laftly_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, chat_message, check_code,
    send_code, start_chat,
};
use laftly_messaging::api::Language;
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
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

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

use laftly_intake::api::chat_contact;
use laftly_messaging::api::{SendWindow, send_window};
use laftly_privacy::api::find_by_phone;
use sqlx::Connection;
const B: &str = "928-555-0122";
/// A verified session must never resolve to another contact; STOP must never list B.
async fn invariant(db: &mut PgConnection) {
    let b = find_by_phone(db, &vault(), B).await.expect("lookup");
    let a = find_by_phone(db, &vault(), A).await.expect("lookup");
    let trusted = chat_contact(db, &key(1)).await.expect("contact");
    let mismatch = count(db, "SELECT count(*) FROM intake.web_chat_session s JOIN intake.conversation c ON c.id=s.conversation_id JOIN intake.homeowner h ON h.id=c.homeowner_id WHERE s.contact_id IS DISTINCT FROM h.contact_id").await;
    let stop = ChatIn {
        message_id: Uuid::from_u128(90),
        words: "STOP",
        received_at: at(4),
    };
    let _result = chat_message(db, &secret(), &key(1), &stop, Settings::default()).await;
    let opted = if let Some(b) = b {
        send_window(db, &vault(), b, at(5)).await.expect("window") == SendWindow::OptedOut
    } else {
        false
    };
    assert!(
        mismatch == 0 && (trusted.is_none() || trusted == a) && !opted,
        "cross-contact verification or suppression"
    );
}
/// Same-phone resend retains the binding.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_same_number_resend(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    assert!(send(&mut db, &f, 1, A, 1).await.expect("send"));
    send(&mut db, &f, 1, A, 2).await.expect("resend");
    assert!(matches!(
        check(&mut db, &f, 1, A, RIGHT, 3).await,
        Ok(Checked::Verified(..))
    ));
    invariant(&mut db).await;
}
/// Independent sessions verify independently.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_independent_sessions(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    for (n, phone) in [(1, A), (2, B)] {
        start(&mut db, n, None).await;
        send(&mut db, &f, n, phone, 1).await.expect("send");
        assert!(matches!(
            check(&mut db, &f, n, phone, RIGHT, 2).await,
            Ok(Checked::Verified(..))
        ));
    }
    let a = chat_contact(&mut db, &key(1)).await.expect("a");
    let b = chat_contact(&mut db, &key(2)).await.expect("b");
    assert!(a.is_some() && b.is_some() && a != b);
    invariant(&mut db).await;
}
/// A's check enters Verify, then B's send completes before A returns.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_check_paused_then_other_send(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let mut other = pool.acquire().await.expect("other");
    let f = Verify::default();
    let gate = Gate::default();
    start(&mut db, 1, None).await;
    send(&mut db, &f, 1, A, 1).await.expect("send");
    let checking = check(&mut db, &gate, 1, A, RIGHT, 2);
    tokio::pin!(checking);
    tokio::select! { () = gate.entered.notified() => {}, _ = &mut checking => panic!("check did not reach adapter") }
    let _sent = tokio::time::timeout(Duration::from_secs(10), send(&mut other, &f, 1, B, 3))
        .await
        .expect("send stalled");
    gate.release.notify_one();
    let _checked = checking.await;
    invariant(&mut other).await;
}
/// Observe the sender blocked on the fixture's index table lock, not a sleep.
async fn waiting(db: &mut PgConnection, pid: i32, holder: i32) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar("SELECT $2 = ANY(pg_blocking_pids($1))")
                .bind(pid)
                .bind(holder)
                .fetch_one(&mut *db)
                .await
                .expect("lock");
            if blocked {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("sender did not wait");
}
/// B's send starts before A's check commits, then finishes after the check.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_send_paused_then_check(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let mut sender = pool.acquire().await.expect("sender");
    let mut lock = pool.acquire().await.expect("lock");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    send(&mut db, &f, 1, A, 1).await.expect("send");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *sender)
        .await
        .expect("pid");
    let holder: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *lock)
        .await
        .expect("pid");
    let mut tx = lock.begin().await.expect("tx");
    sqlx::query("LOCK TABLE privacy.contact_index IN SHARE MODE")
        .execute(&mut *tx)
        .await
        .expect("lock");
    let sending = send(&mut sender, &f, 1, B, 2);
    tokio::pin!(sending);
    tokio::select! { () = waiting(&mut db, pid, holder) => {}, _ = &mut sending => panic!("send did not block") }
    let got = tokio::time::timeout(Duration::from_secs(10), check(&mut db, &f, 1, A, RIGHT, 3))
        .await
        .expect("check stalled");
    assert!(matches!(got, Ok(Checked::Verified(..))));
    tx.commit().await.expect("unlock");
    let _sent = sending.await;
    invariant(&mut db).await;
}
/// L-1933 (SEC-055, PRIV-001): first sends of one new number by chats `n` and `m` at once. Both are
/// held at the blind-index write after finding no contact, then let go together.
async fn race_first_sends(pool: &PgPool, f: &Verify, (n, m): (u8, u8)) {
    let mut db = pool.acquire().await.expect("db");
    let mut one = pool.acquire().await.expect("one");
    let mut two = pool.acquire().await.expect("two");
    let mut lock = pool.begin().await.expect("lock connection");
    sqlx::query("LOCK TABLE privacy.contact_index IN SHARE MODE")
        .execute(&mut *lock)
        .await
        .expect("lock");
    let release = async {
        let held = "SELECT count(*) FROM pg_locks WHERE NOT granted \
                    AND relation = 'privacy.contact_index'::regclass";
        while count(&mut db, held).await < 2 {
            tokio::task::yield_now().await;
        }
        lock.commit().await.expect("release");
    };
    let sends = async { tokio::join!(send(&mut one, f, n, A, 1), send(&mut two, f, m, A, 1)) };
    let both = async { tokio::join!(sends, release).0 };
    let (first, second) = tokio::time::timeout(Duration::from_secs(30), both)
        .await
        .expect("both sends wait at the blind-index write, then end");
    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
}
/// L-1933: two tabs give one new number at once: each gets its code, one contact is stored, and the
/// tab that is verified leaves one request with one consent record.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_two_first_sends_of_one_number(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    for n in [1, 2] {
        start(&mut db, n, None).await;
    }
    race_first_sends(&pool, &f, (1, 2)).await;
    assert_eq!(f.sends.load(Ordering::SeqCst), 2, "one code for each tab");
    for table in [
        "SELECT count(*) FROM privacy.contact",
        "SELECT count(*) FROM privacy.contact_index",
    ] {
        assert_eq!(count(&mut db, table).await, 1, "{table}");
    }
    for (n, want) in [(2, 1), (1, 2)] {
        let checked = check(&mut db, &f, n, A, RIGHT, 2).await;
        assert!(matches!(checked, Ok(Checked::Verified(..))), "chat {n}");
        let records = "SELECT count(*) FROM intake.consent_record";
        assert_eq!(count(&mut db, records).await, want, "one for each chat");
    }
    for table in [
        "SELECT count(*) FROM intake.homeowner",
        "SELECT count(*) FROM intake.conversation",
    ] {
        assert_eq!(count(&mut db, table).await, 1, "{table}");
    }
}
/// L-1933: the number form pressed twice in one chat stores one contact and one consent record.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w01_one_chat_sending_twice_at_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    race_first_sends(&pool, &f, (1, 1)).await;
    let checked = check(&mut db, &f, 1, A, RIGHT, 2).await;
    assert!(matches!(checked, Ok(Checked::Verified(..))));
    for table in [
        "SELECT count(*) FROM privacy.contact",
        "SELECT count(*) FROM intake.conversation",
        "SELECT count(*) FROM intake.consent_record",
    ] {
        assert_eq!(count(&mut db, table).await, 1, "{table}");
    }
}
