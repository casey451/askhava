//! The 911 message by email while texting is paused, and the alert on a late 911 text, through the
//! served inbound route and the production worker registry (INT-004, TXT-023, TXT-024, PRIV-006).
//!
//! The text comes in through `server::inbound_text` with a fake signature. Its follow-up runs
//! through `server::worker_registry`, built from stand-in settings with the postal line, both vault
//! keys and a fake email key, so the sender is the worker's own. The late text goes out through
//! `messaging`'s outbox sender on a manual clock, with a fake carrier. The layer table lets a test
//! crate depend on modules but not on `laftly-server`, so the composition root is compiled in
//! place, as `task_registry.rs` does. All data is fake.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use laftly_core::api::{
    Clock, Environment, Lease, ManualClock, Registry, Settings, WorkerId, claim,
};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_messaging::api::{
    Audience, CALL_BACK_ALERT, EMAIL_DUE_KIND, OutboxSender, PAUSED_SAFETY_KIND, SAFETY_LATE_ALERT,
    SEND_DUE_KIND, SendingNumber, register_send_due, schedule_email_due, schedule_send_due,
    switch_off,
};
use laftly_picks::api::ConfirmSettings;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the worker registry and the inbound route are called here"
)]
mod server;
use server::inbound_text::{INBOUND_PATH, Webhooks, routes};
use server::*;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HER: &str = "+19285550142";
const LAFTLY: &str = "+19285550100";
const EMAIL: &str = "ada@example.test";
const DB_URL: &str = "postgres://laftly_app@db.invalid/laftly";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const GAS: &str = "I smell gas in the kitchen";
const EMAILED: &str =
    "SELECT recipient_id FROM messaging.email_outbox WHERE template_id = 'paused_safety_email'";

fn key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

/// The vault the registry builds from the same fake keys.
fn vault() -> Vault {
    let (seal, index) = (key(0x53).into(), key(0x63).into());
    Vault::new(&seal, &index, &DB_URL.to_owned().into()).expect("vault")
}

/// The production registry on `clock`, with the postal line, both vault keys and a fake email
/// provider at an address nothing answers.
fn registry(clock: Arc<dyn Clock>) -> Registry {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = format!("paused-safety-{}-{n}", std::process::id());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(dir);
    std::fs::create_dir_all(&dir).expect("storage dir");
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "ci".to_owned()),
        ("LAFTLY_DATABASE_URL", DB_URL.into()),
        (
            "LAFTLY_STORAGE_BASE_URL",
            format!("file://{}", dir.display()),
        ),
        ("LAFTLY_ID_SECRET", ID_SECRET.into()),
        (
            "LAFTLY_POSTAL_ADDRESS",
            "PO Box 1234, Faketown, AZ 00000".into(),
        ),
        ("LAFTLY_RESEND_DOMAIN", "testfake.example.com".into()),
        ("LAFTLY_RESEND_BASE_URL", "http://127.0.0.1:9".into()),
        ("LAFTLY_RESEND_API_KEY", "re_stand_in_fake_key_0001".into()),
        ("VAULT_KEY", key(0x53)),
        ("VAULT_INDEX_KEY", key(0x63)),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .into();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let stream =
        offdb_stream::OffDbStream::from_settings(&settings, pairs.clone(), clock).expect("stream");
    let parts = (None, ConfirmSettings::default());
    worker_registry(&settings, stream, parts, pairs).expect("registry")
}

/// Posts one signed inbound text from her, received at `at`.
async fn text(pool: &PgPool, at: Timestamp, words: &str) {
    let hooks = Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at)),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from(ID_SECRET),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    };
    let sid = format!("SM{}", Uuid::new_v4().simple());
    // In the order the signature reads them.
    let fields = [
        ("Body", words),
        ("From", HER),
        ("MessageSid", sid.as_str()),
        ("To", LAFTLY),
    ];
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let form = fields.map(|(name, value)| {
        let value = value.replace('+', "%2B").replace(' ', "+");
        format!("{name}={value}")
    });
    let request = Request::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(form.join("&")))
        .expect("request");
    let answer = routes(Arc::new(hooks)).oneshot(request).await;
    assert_eq!(answer.expect("answer").status(), StatusCode::OK);
}

/// Her vault contact, with `email` on file.
async fn her(pool: &PgPool, email: Option<&str>) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(HER)),
        email: email.map(SecretString::from),
        ..NewContact::default()
    };
    let mut db = pool.acquire().await.expect("connection");
    store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact")
}

/// Homeowner texting is switched off, then she reports a gas smell by text.
async fn gas_while_paused(pool: &PgPool, at: Timestamp) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = (Uuid::from_u128(0xCA5E), at);
    let off = switch_off(&mut db, Audience::Homeowner, owner).await;
    assert!(off.expect("off"));
    text(pool, at, GAS).await;
}

/// Runs the due tasks of `kind` at the clock's now, as the worker would; how many ran.
async fn run(pool: &PgPool, registry: &Registry, clock: &ManualClock, kind: &str) -> usize {
    let owner = WorkerId::new(pool).await.expect("worker");
    let tasks = claim(pool, owner, clock.now(), Lease::WORKER.length, 50).await;
    let due = tasks.expect("claim").into_iter().filter(|t| t.kind == kind);
    let mut ran = 0;
    for task in due {
        let done = registry.run(pool, clock, owner, task, Lease::WORKER).await;
        done.expect("run");
        ran += 1;
    }
    ran
}

/// The severity and subject of each alert of `kind`.
async fn alerts(pool: &PgPool, kind: &str) -> Vec<(String, String, Uuid)> {
    sqlx::query_as("SELECT severity, subject_kind, subject_id FROM ops.alert WHERE kind = $1")
        .bind(kind)
        .fetch_all(pool)
        .await
        .expect("alerts")
}

fn on_call_list(her: Uuid) -> Vec<(String, String, Uuid)> {
    vec![("high".to_owned(), "privacy.contact".to_owned(), her)]
}

async fn emailed(pool: &PgPool) -> Vec<Uuid> {
    let rows = sqlx::query_scalar(EMAILED).fetch_all(pool).await;
    rows.expect("emails")
}

/// TXT-023, TXT-024, INT-004: the worker emails the 911 message to a homeowner who can't be texted
/// and has an email on file, and does not put them on the call list.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_paused_line_and_an_email_on_file_queue_one_email(pool: PgPool) {
    let now = Timestamp::now();
    let her = her(&pool, Some(EMAIL)).await;
    gas_while_paused(&pool, now).await;
    let clock = Arc::new(ManualClock::new(now));
    let registry = registry(clock.clone());
    assert_eq!(run(&pool, &registry, &clock, PAUSED_SAFETY_KIND).await, 1);
    assert_eq!(emailed(&pool).await, [her]);
    let words: String = sqlx::query_scalar("SELECT plain FROM messaging.email_outbox")
        .fetch_one(&pool)
        .await
        .expect("email");
    assert!(words.contains("call 911 from outside"), "{words}");
    assert!(alerts(&pool, CALL_BACK_ALERT).await.is_empty());
}

/// TXT-023: with no email on file the same worker puts them on the owner's call list.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_paused_line_and_no_email_puts_them_on_the_call_list(pool: PgPool) {
    let now = Timestamp::now();
    let her = her(&pool, None).await;
    gas_while_paused(&pool, now).await;
    let clock = Arc::new(ManualClock::new(now));
    let registry = registry(clock.clone());
    assert_eq!(run(&pool, &registry, &clock, PAUSED_SAFETY_KIND).await, 1);
    assert!(emailed(&pool).await.is_empty());
    assert_eq!(alerts(&pool, CALL_BACK_ALERT).await, on_call_list(her));
}

/// TXT-023: an email that can't be queued leaves no one unanswered: the owner is told to call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_email_that_cannot_be_queued_puts_them_on_the_call_list(pool: PgPool) {
    let now = Timestamp::now();
    let her = her(&pool, Some(EMAIL)).await;
    gas_while_paused(&pool, now).await;
    sqlx::query(
        "ALTER TABLE messaging.email_outbox ADD CHECK (template_id <> 'paused_safety_email')",
    )
    .execute(&pool)
    .await
    .expect("refuse the row");
    let clock = Arc::new(ManualClock::new(now));
    let registry = registry(clock.clone());
    assert_eq!(run(&pool, &registry, &clock, PAUSED_SAFETY_KIND).await, 1);
    assert_eq!(alerts(&pool, CALL_BACK_ALERT).await, on_call_list(her));
}

/// TXT-023: an address deleted before the queued email went leaves the owner a call to make.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_address_gone_before_the_send_puts_them_on_the_call_list(pool: PgPool) {
    let now = Timestamp::now();
    let her = her(&pool, Some(EMAIL)).await;
    gas_while_paused(&pool, now).await;
    let clock = Arc::new(ManualClock::new(now + SignedDuration::from_mins(1)));
    let registry = registry(clock.clone());
    assert_eq!(run(&pool, &registry, &clock, PAUSED_SAFETY_KIND).await, 1);
    sqlx::query("UPDATE privacy.contact SET email = NULL WHERE id = $1")
        .bind(her)
        .execute(&pool)
        .await
        .expect("address gone");
    let mut db = pool.acquire().await.expect("connection");
    let due = schedule_email_due(&mut db, clock.now()).await;
    due.expect("schedule");
    drop(db);
    assert_eq!(run(&pool, &registry, &clock, EMAIL_DUE_KIND).await, 1);
    assert_eq!(alerts(&pool, CALL_BACK_ALERT).await, on_call_list(her));
}

/// A carrier that takes every text.
struct Carrier;

impl SmsAdapter for Carrier {
    async fn send_text(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        Ok(SentText {
            sid: format!("SM{}", Uuid::new_v4().simple()),
            status: "queued".to_owned(),
        })
    }
}

/// She reports `words` by text; the outbox sender runs `later` and again a minute after. The late
/// alerts, and the 911 text's outbox row once it went.
async fn sent_after(
    pool: &PgPool,
    words: &str,
    later: SignedDuration,
) -> (Vec<(String, String, Uuid)>, Uuid) {
    let now = Timestamp::now();
    text(pool, now, words).await;
    let clock = Arc::new(ManualClock::new(now + later));
    let keys = (SecretString::from(ID_SECRET), vault());
    let number = (SendingNumber::parse(LAFTLY).ok(), None);
    let sender = OutboxSender::new(keys, Carrier, number, clock.clone()).expect("sender");
    let mut registry = Registry::new();
    register_send_due(&mut registry, Arc::new(sender));
    let mut db = pool.acquire().await.expect("connection");
    let due = schedule_send_due(&mut db, clock.now()).await;
    due.expect("schedule");
    drop(db);
    assert_eq!(run(pool, &registry, &clock, SEND_DUE_KIND).await, 1);
    clock.advance(SignedDuration::from_mins(1));
    assert_eq!(run(pool, &registry, &clock, SEND_DUE_KIND).await, 1);
    let sent = sqlx::query_scalar(
        "SELECT id FROM messaging.outbox WHERE status = 'sent' \
         AND template_id IN ('emergency_911', 'emergency_hurt')",
    )
    .fetch_one(pool)
    .await;
    (
        alerts(pool, SAFETY_LATE_ALERT).await,
        sent.expect("one 911 text"),
    )
}

/// INT-004, PRIV-006: a 911 text sent more than 5 minutes after the message raises one High alert
/// that names only the text's row; the consent text sent beside it raises none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_911_text_sent_late_alerts_the_owner_once(pool: PgPool) {
    let (raised, sent) = sent_after(&pool, GAS, SignedDuration::from_mins(6)).await;
    let want = ("high".to_owned(), "messaging.outbox".to_owned(), sent);
    assert_eq!(raised, [want]);
}

/// INT-004: the text for a person hurt or trapped has the same limit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_late_text_about_a_person_trapped_alerts_too(pool: PgPool) {
    let words = "my dad is trapped under the deck";
    let (raised, _) = sent_after(&pool, words, SignedDuration::from_mins(6)).await;
    assert_eq!(raised.len(), 1);
}

/// INT-004: a 911 text sent within 5 minutes raises nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_911_text_sent_in_time_alerts_no_one(pool: PgPool) {
    let (raised, _) = sent_after(&pool, GAS, SignedDuration::from_mins(4)).await;
    assert!(raised.is_empty(), "{raised:?}");
}
