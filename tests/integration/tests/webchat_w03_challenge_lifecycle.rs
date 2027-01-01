//! CR-WEBCHAT W03_CHALLENGE_LIFECYCLE; SEC-055, TD-SEC-60, TD-CON-10; D-2348. Fake data only.
//! Tests-first against main 3cb8aef; no implementation changes.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::Timestamp;
use laftly_intake::api::rules::Settings;
use laftly_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, chat_message, check_code,
    send_code, start_chat,
};
use laftly_messaging::api::{Language, RevokeChannel, suppress};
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

/// A live resend must not reset attempts.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_live_resend_keeps_budget(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    send(&mut db, &f, 1, A, 3).await.expect("resend");
    assert_eq!(tries(&mut db).await, 4);
    assert_eq!(
        check(&mut db, &f, 1, A, "000000", 4).await.expect("wrong"),
        Checked::Wrong
    );
    assert_eq!(
        check(&mut db, &f, 1, A, RIGHT, 5).await.expect("cap"),
        Checked::TooManyTries
    );
    no_effects(&mut db).await;
}
/// An expired challenge cannot reach a deliberately permissive provider.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_expired_check_never_reaches_provider(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    send(&mut db, &f, 1, A, 1).await.expect("send");
    let _got = check(&mut db, &f, 1, A, RIGHT, 31).await;
    no_effects(&mut db).await;
    assert_eq!(f.checks.load(Ordering::SeqCst), 0);
}
/// A definitively failed send is not a valid challenge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_failed_send_never_reaches_provider(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify {
        fail_send: true,
        ..Verify::default()
    };
    start(&mut db, 1, None).await;
    assert_eq!(send(&mut db, &f, 1, A, 1).await, Err(ChatError::CodeStep));
    let _got = check(&mut db, &f, 1, A, RIGHT, 2).await;
    no_effects(&mut db).await;
    assert_eq!(f.checks.load(Ordering::SeqCst), 0);
}
/// Expired exhausted challenge can be replaced, with a new budget.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_new_generation_after_expiry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    assert_eq!(
        check(&mut db, &f, 1, A, "000000", 3).await.expect("wrong"),
        Checked::Wrong
    );
    send(&mut db, &f, 1, A, 31).await.expect("new send");
    let got = check(&mut db, &f, 1, A, RIGHT, 32).await;
    assert!(matches!(got, Ok(Checked::Verified(..))));
    assert_eq!(f.checks.load(Ordering::SeqCst), 6);
}

/// A live resend must not extend the first send's ten-minute lifetime (D-2348).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_live_resend_does_not_extend_lifetime(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    send(&mut db, &f, 1, A, 1).await.expect("send");
    send(&mut db, &f, 1, A, 9).await.expect("resend");
    let _got = check(&mut db, &f, 1, A, RIGHT, 12).await;
    no_effects(&mut db).await;
    assert_eq!(f.checks.load(Ordering::SeqCst), 0);
}

/// T975: Verify fake that answers a fixed fake SID from `send_sid`.
struct WithSid(Verify);
impl CodeStep for WithSid {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Delegates to the inner fake.
    async fn send(&self, number: &SecretString, key: &str) -> Result<(), ChatError> {
        self.0.send(number, key).await
    }
    /// Record a send and answer a fake SID.
    async fn send_sid(
        &self,
        number: &SecretString,
        key: &str,
    ) -> Result<Option<String>, ChatError> {
        self.0
            .send(number, key)
            .await
            .map(|()| Some("VEfake0000000000000000000000000001".into()))
    }
    /// As the inner fake.
    async fn check(&self, number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.0.check(number, code).await
    }
}
/// The session's challenge generation and SID.
async fn challenge(db: &mut PgConnection) -> (i32, Option<String>) {
    sqlx::query_as("SELECT code_generation, code_sid FROM intake.web_chat_session")
        .fetch_one(db)
        .await
        .expect("challenge")
}
/// SEC-055, D-2348: alive one second before ten minutes, refused at exactly ten.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_exact_expiry_boundary(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    start(&mut db, 1, None).await;
    send(&mut db, &f, 1, A, 1).await.expect("send");
    let edge = at(11) - jiff::SignedDuration::from_secs(1);
    let wrong = check_code(
        &mut db,
        (&secret(), &vault(), &f),
        &key(1),
        (&SecretString::from(A), "000000"),
        (settings(), edge),
    )
    .await;
    assert_eq!(wrong.expect("alive"), Checked::Wrong);
    let _late = check(&mut db, &f, 1, A, RIGHT, 11).await;
    assert_eq!(f.checks.load(Ordering::SeqCst), 1);
    assert_eq!(tries(&mut db).await, 1);
    no_effects(&mut db).await;
}
/// A failed live resend keeps the earlier valid challenge and its tries.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_failed_resend_keeps_challenge(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    four(&mut db, &f).await;
    let down = Verify {
        fail_send: true,
        ..Verify::default()
    };
    assert_eq!(
        send(&mut db, &down, 1, A, 3).await,
        Err(ChatError::CodeStep)
    );
    assert_eq!(tries(&mut db).await, 4);
    assert!(matches!(
        check(&mut db, &f, 1, A, RIGHT, 4).await,
        Ok(Checked::Verified(..))
    ));
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM intake.consent_record").await,
        1
    );
}
/// D-6930, D-7178: the SID is kept; a live resend keeps the generation, a new number starts a
/// new one that keeps the live challenge's tries and cannot check the old code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_sid_and_generation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = WithSid(Verify::default());
    start(&mut db, 1, None).await;
    assert!(send(&mut db, &f, 1, A, 1).await.expect("send"));
    let first = challenge(&mut db).await;
    assert!(first.1.is_some());
    assert_eq!(
        check(&mut db, &f, 1, A, "000000", 2).await.expect("wrong"),
        Checked::Wrong
    );
    send(&mut db, &f, 1, A, 3).await.expect("resend");
    assert_eq!(challenge(&mut db).await.0, first.0);
    send(&mut db, &f, 1, "928-555-0122", 4)
        .await
        .expect("other number");
    assert_eq!(challenge(&mut db).await.0, first.0 + 1);
    assert_eq!(tries(&mut db).await, 1);
    let _old = check(&mut db, &f, 1, A, RIGHT, 5).await;
    assert_eq!(f.0.checks.load(Ordering::SeqCst), 1);
    no_effects(&mut db).await;
}

/// T975, D-7096: Verify fake whose check lists the number (an opt-out committed while Verify
/// runs, after the pre-Verify suppression read), then answers the right code.
struct OptOutDuringCheck(PgPool, Verify);
impl CodeStep for OptOutDuringCheck {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// As the inner fake.
    async fn send(&self, number: &SecretString, key: &str) -> Result<(), ChatError> {
        self.1.send(number, key).await
    }
    /// Commits a portal opt-out of the fake number on its own connection, then checks.
    async fn check(&self, number: &SecretString, code: &str) -> Result<bool, ChatError> {
        let mut other = self.0.acquire().await.expect("db");
        let how = (RevokeChannel::Portal, "portal");
        suppress(&mut other, &vault(), A, how, at(2))
            .await
            .expect("suppress");
        self.1.check(number, code).await
    }
}
/// CON-013, D-7096: an opt-out committed after the send, before or during the check, refuses
/// the right code with no request, consent, outbox row or verified session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_opt_out_after_send_refuses_check(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = OptOutDuringCheck(pool.clone(), Verify::default());
    start(&mut db, 1, None).await;
    assert!(send(&mut db, &f, 1, A, 1).await.expect("send"));
    let got = check(&mut db, &f, 1, A, RIGHT, 3).await;
    assert_eq!(got, Err(ChatError::OptedOut));
    assert_eq!(f.1.checks.load(Ordering::SeqCst), 1);
    no_effects(&mut db).await;
    let again = check(&mut db, &f.1, 1, A, RIGHT, 4).await;
    assert_eq!(again, Err(ChatError::OptedOut));
    assert_eq!(f.1.checks.load(Ordering::SeqCst), 1);
    no_effects(&mut db).await;
}

/// Five tries spent, then a failed send to another number at `minute`.
async fn spent_then_other(db: &mut PgConnection, f: &Verify, minute: i64) {
    four(db, f).await;
    assert_eq!(
        check(db, f, 1, A, "000000", 2).await.expect("wrong"),
        Checked::Wrong
    );
    let down = Verify {
        fail_send: true,
        ..Verify::default()
    };
    let other = send(db, &down, 1, "928-555-0122", minute).await;
    assert_eq!(other, Err(ChatError::CodeStep));
}
/// SEC-055, D-7178: switching to another number and back while the first challenge is alive
/// buys no new guess; no sixth check reaches Verify.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_number_switch_keeps_tries(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    spent_then_other(&mut db, &f, 2).await;
    assert!(send(&mut db, &f, 1, A, 3).await.expect("send again"));
    let got = check(&mut db, &f, 1, A, RIGHT, 4).await;
    assert_eq!(got, Ok(Checked::TooManyTries));
    assert_eq!(f.checks.load(Ordering::SeqCst), 5);
    assert_eq!(tries(&mut db).await, 5);
    no_effects(&mut db).await;
}
/// SEC-055, D-7178: once the first challenge's ten minutes are over (exactly), a send opens a
/// new challenge with a new budget even after a failed send to another number.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w03_t975_tries_reset_after_expiry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let f = Verify::default();
    spent_then_other(&mut db, &f, 5).await;
    assert!(send(&mut db, &f, 1, A, 11).await.expect("new send"));
    assert_eq!(tries(&mut db).await, 0);
    let got = check(&mut db, &f, 1, A, RIGHT, 12).await;
    assert!(matches!(got, Ok(Checked::Verified(..))));
    assert_eq!(f.checks.load(Ordering::SeqCst), 6);
}
