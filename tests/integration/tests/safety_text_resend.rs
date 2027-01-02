//! The two 911 texts when a send may not have gone (TXT-011, TXT-024, INT-004).
//!
//! On fresh databases, the `messaging.send_due` task runs through `core`'s registry as the worker
//! runs it, as `laftly_app`, on a manual clock, with a fake carrier that never dedupes: a 911 text
//! whose send times out raises the critical alert at once, on the message it answers, and goes
//! again 5 minutes on, not before; a second unknown outcome ends it with one critical alert in all;
//! a refused one alerts at once and is retried; an ordinary text still has one try after an unknown
//! outcome; a worker that died mid-send gives the 911 text the same second try; a 911 text written
//! while the line is suspended expires, is never sent after switch-on and leaves one critical
//! alert, and an ordinary text written then leaves none. No log line or alert holds her phone.
//! All data is fake.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use laftly_core::api::{Clock, Lease, ManualClock, Registry, WorkerId, claim};
use laftly_integration::{log_capture, set_app_role};
use laftly_messaging::api::{
    Audience, NewText, OutboxSender, PAUSED_EMERGENCY_ALERT, Relation, SEND_OUTCOME_UNKNOWN_ALERT,
    SendingNumber, enqueue, record_restore, record_suspension, register_send_due,
    schedule_send_due, switch_on,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;

/// Her fake number, with and without its country code, and a fake sending number.
const TO: &str = "+19285550142";
const TO_LOCAL: &str = "9285550142";
const FROM: &str = "+15005550006";
const CASEY: Uuid = Uuid::from_u128(0xca5e);
/// The inbox message a 911 text answers: its ID is the text's subject.
const MESSAGE: u128 = 0x911;

/// An instant given as Arizona wall time on July 15, 2026 (UTC-7).
fn az(hour: i8, minute: i8) -> Timestamp {
    jiff::civil::date(2026, 7, 15)
        .at(hour, minute, 0, 0)
        .in_tz("America/Phoenix")
        .expect("zone")
        .timestamp()
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x51), &key(0x61), &url).expect("vault")
}

/// What the fake carrier does with one send.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Accept,
    Timeout,
    Refuse,
    Die,
}

/// A carrier that does not dedupe by key: every call is a delivery. It plays `script` in order,
/// then accepts.
#[derive(Clone, Default)]
struct Fake {
    calls: Arc<Mutex<usize>>,
    script: Arc<Mutex<VecDeque<Step>>>,
}

fn fake(script: &[Step]) -> Fake {
    Fake {
        calls: Arc::default(),
        script: Arc::new(Mutex::new(script.iter().copied().collect())),
    }
}

impl Fake {
    fn calls(&self) -> usize {
        *self.calls.lock().expect("lock")
    }
}

impl SmsAdapter for Fake {
    async fn send_text(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        let n = {
            let mut calls = self.calls.lock().expect("lock");
            *calls += 1;
            *calls
        };
        let step = self.script.lock().expect("lock").pop_front();
        match step.unwrap_or(Step::Accept) {
            Step::Accept => Ok(SentText {
                sid: format!("SM{n:032}"),
                status: "queued".to_owned(),
            }),
            Step::Timeout => Err(AdapterError::OutcomeUnknown),
            Step::Refuse => Err(AdapterError::Vendor {
                status: 400,
                code: Some(30_003),
            }),
            Step::Die => panic!("worker killed after accept"),
        }
    }
}

/// The worker's pieces: a `laftly_app` pool, the manual clock, the registry and her contact.
struct World {
    app: PgPool,
    clock: Arc<ManualClock>,
    registry: Arc<Registry>,
    her: Uuid,
}

async fn world(pool: &PgPool, carrier: Fake, at: Timestamp) -> World {
    let app = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(|conn, _| Box::pin(async move { set_app_role(conn).await }))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool");
    let clock = Arc::new(ManualClock::new(at));
    let worker_clock: Arc<dyn Clock> = clock.clone();
    let number = SendingNumber::parse(FROM).ok();
    let sender = OutboxSender::new((secret(), vault()), carrier, (number, None), worker_clock)
        .expect("sender");
    let mut registry = Registry::new();
    register_send_due(&mut registry, Arc::new(sender));
    let contact = NewContact {
        name: Some(SecretString::from("Fake Homeowner".to_owned())),
        phone: Some(SecretString::from(TO.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let mut db = app.acquire().await.expect("connection");
    let her = store_contact(&mut db, &vault(), &contact)
        .await
        .expect("contact");
    sqlx::query("INSERT INTO messaging.inbox (id, message_sid, received_at) VALUES ($1, $2, $3)")
        .bind(Uuid::from_u128(MESSAGE))
        .bind(format!("SM{:032}", 911))
        .bind(at.to_sqlx())
        .execute(pool)
        .await
        .expect("her message");
    World {
        app,
        clock,
        registry: Arc::new(registry),
        her,
    }
}

/// Queues `template` for her, answering her message, recorded as queued at the clock's now.
async fn queue(w: &World, template: &str) -> Uuid {
    let text = NewText {
        template_id: template,
        subject: &[Uuid::from_u128(MESSAGE)],
        recipient: w.her,
        relation: Relation::OpenRequest,
        body: "Laftly: fake body",
    };
    let mut db = w.app.acquire().await.expect("connection");
    let (id, _) = enqueue(&mut db, &secret(), &text).await.expect("queued");
    sqlx::query("UPDATE messaging.outbox SET created_at = $2 WHERE id = $1")
        .bind(id)
        .bind(w.clock.now().to_sqlx())
        .execute(&mut *db)
        .await
        .expect("queued at");
    id
}

/// Runs every task due at `at` (queuing a run first), as the worker would; `Err` when it panicked.
async fn run_at(w: &World, at: Timestamp) -> Result<(), tokio::task::JoinError> {
    w.clock.set(at);
    let (registry, app, clock) = (Arc::clone(&w.registry), w.app.clone(), Arc::clone(&w.clock));
    tokio::spawn(async move {
        let mut db = app.acquire().await.expect("connection");
        schedule_send_due(&mut db, clock.now())
            .await
            .expect("schedule");
        drop(db);
        let owner = WorkerId::new(&app).await.expect("worker");
        let lease = SignedDuration::from_secs(60);
        for task in claim(&app, owner, clock.now(), lease, 50)
            .await
            .expect("claim")
        {
            registry
                .run(&app, clock.as_ref(), owner, task, Lease::WORKER)
                .await
                .expect("run");
        }
    })
    .await
}

async fn run(w: &World, at: Timestamp) {
    run_at(w, at).await.expect("the run finishes");
}

async fn status(w: &World, id: Uuid) -> (String, bool) {
    sqlx::query_as("SELECT status, body IS NOT NULL FROM messaging.outbox WHERE id = $1")
        .bind(id)
        .fetch_one(&w.app)
        .await
        .expect("row")
}

/// The open alerts of `kind`: their severity and subject.
async fn alerts(pool: &PgPool, kind: &str) -> Vec<(String, String, Uuid)> {
    sqlx::query_as("SELECT severity, subject_kind, subject_id FROM ops.alert WHERE kind = $1")
        .bind(kind)
        .fetch_all(pool)
        .await
        .expect("alerts")
}

/// The one critical alert on her message, as the owner's page offers the call from it.
fn on_her_message() -> Vec<(String, String, Uuid)> {
    vec![(
        "critical".to_owned(),
        "messaging.inbox".to_owned(),
        Uuid::from_u128(MESSAGE),
    )]
}

/// No alert row and no log line holds her phone number.
async fn no_phone_anywhere(pool: &PgPool, logs: &log_capture::Capture) {
    let rows: Vec<String> = sqlx::query_scalar("SELECT row_to_json(a)::text FROM ops.alert a")
        .fetch_all(pool)
        .await
        .expect("alert rows");
    let text = format!("{}\n{}", rows.join("\n"), logs.all());
    assert!(!text.contains(TO_LOCAL), "her phone in an alert or a log");
}

/// TXT-011, INT-004: a 911 text whose send times out alerts at once and goes again after 5
/// minutes, not before, with its body kept until then.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_timed_out_911_text_alerts_at_once_and_goes_again_after_five_minutes(pool: PgPool) {
    let logs = log_capture::start();
    let carrier = fake(&[Step::Timeout]);
    let w = world(&pool, carrier.clone(), az(10, 0)).await;
    let id = queue(&w, "emergency_911").await;
    run(&w, az(10, 0)).await;
    assert_eq!(status(&w, id).await, ("queued".to_owned(), true));
    assert_eq!(
        alerts(&pool, PAUSED_EMERGENCY_ALERT).await,
        on_her_message()
    );
    assert!(alerts(&pool, SEND_OUTCOME_UNKNOWN_ALERT).await.is_empty());
    run(&w, az(10, 4)).await;
    assert_eq!(carrier.calls(), 1, "not sent again before 5 minutes");
    run(&w, az(10, 5)).await;
    assert_eq!(carrier.calls(), 2, "sent once more at 5 minutes");
    assert_eq!(status(&w, id).await, ("sent".to_owned(), false));
    run(&w, az(10, 20)).await;
    assert_eq!(carrier.calls(), 2, "never a third time");
    assert_eq!(alerts(&pool, PAUSED_EMERGENCY_ALERT).await.len(), 1);
    no_phone_anywhere(&pool, &logs).await;
}

/// TXT-011: a second unknown outcome settles the hurt text as today, with one critical alert in all.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_second_unknown_outcome_ends_it_with_one_critical_alert(pool: PgPool) {
    let carrier = fake(&[Step::Timeout, Step::Timeout]);
    let w = world(&pool, carrier.clone(), az(10, 0)).await;
    let id = queue(&w, "emergency_hurt").await;
    run(&w, az(10, 0)).await;
    run(&w, az(10, 5)).await;
    assert_eq!(carrier.calls(), 2);
    assert_eq!(status(&w, id).await, ("unknown".to_owned(), false));
    run(&w, az(10, 30)).await;
    assert_eq!(carrier.calls(), 2, "never a third try");
    assert_eq!(
        alerts(&pool, PAUSED_EMERGENCY_ALERT).await,
        on_her_message()
    );
    let unknown = alerts(&pool, SEND_OUTCOME_UNKNOWN_ALERT).await;
    assert_eq!(unknown.len(), 1, "the row settles as any unknown row");
}

/// TXT-011, TXT-014: a refused 911 text alerts at once and its retries go on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_refused_911_text_alerts_at_once_and_is_retried(pool: PgPool) {
    let carrier = fake(&[Step::Refuse, Step::Refuse]);
    let w = world(&pool, carrier.clone(), az(10, 0)).await;
    let id = queue(&w, "emergency_911").await;
    run(&w, az(10, 0)).await;
    assert_eq!(carrier.calls(), 1);
    assert_eq!(status(&w, id).await, ("queued".to_owned(), true));
    assert_eq!(
        alerts(&pool, PAUSED_EMERGENCY_ALERT).await,
        on_her_message()
    );
    run(&w, az(10, 30)).await;
    assert!(carrier.calls() > 1, "the refusal retries go on");
    assert_eq!(alerts(&pool, PAUSED_EMERGENCY_ALERT).await.len(), 1);
}

/// TXT-011: an ordinary text still has exactly one try after an unknown outcome, and no critical
/// alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_ordinary_text_has_one_try_after_an_unknown_outcome(pool: PgPool) {
    let carrier = fake(&[Step::Timeout]);
    let w = world(&pool, carrier.clone(), az(10, 0)).await;
    let id = queue(&w, "first_quote").await;
    run(&w, az(10, 0)).await;
    assert_eq!(status(&w, id).await, ("unknown".to_owned(), false));
    run(&w, az(10, 6)).await;
    run(&w, az(10, 40)).await;
    assert_eq!(carrier.calls(), 1, "never sent twice");
    assert!(alerts(&pool, PAUSED_EMERGENCY_ALERT).await.is_empty());
    assert_eq!(alerts(&pool, SEND_OUTCOME_UNKNOWN_ALERT).await.len(), 1);
}

/// TXT-011: a worker that died mid-send leaves the 911 text `sending`; the sweep after 5 minutes
/// alerts and queues it once more, and it goes 5 minutes after that.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_worker_that_died_mid_send_gives_the_911_text_one_more_try(pool: PgPool) {
    let carrier = fake(&[Step::Die]);
    let w = world(&pool, carrier.clone(), az(10, 0)).await;
    let id = queue(&w, "emergency_911").await;
    assert!(run_at(&w, az(10, 0)).await.is_err(), "the worker dies");
    assert_eq!(status(&w, id).await.0, "sending");
    assert!(alerts(&pool, PAUSED_EMERGENCY_ALERT).await.is_empty());
    run(&w, az(10, 6)).await;
    assert_eq!(status(&w, id).await, ("queued".to_owned(), true));
    assert_eq!(
        alerts(&pool, PAUSED_EMERGENCY_ALERT).await,
        on_her_message()
    );
    run(&w, az(10, 10)).await;
    assert_eq!(carrier.calls(), 1, "not before 5 minutes after the sweep");
    run(&w, az(10, 11)).await;
    assert_eq!(carrier.calls(), 2);
    assert_eq!(status(&w, id).await.0, "sent");
    assert!(alerts(&pool, SEND_OUTCOME_UNKNOWN_ALERT).await.is_empty());
}

/// Suspends her line at 09:00, queues `template` at 09:30, runs at 09:31, then restores and
/// switches texting back on and runs again at 10:05.
async fn written_while_suspended(pool: &PgPool, template: &str) -> (Fake, String) {
    let carrier = fake(&[]);
    let w = world(pool, carrier.clone(), az(9, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    record_suspension(&mut db, Audience::Homeowner, az(9, 0), (CASEY, az(9, 0)))
        .await
        .expect("suspended");
    w.clock.set(az(9, 30));
    let id = queue(&w, template).await;
    run(&w, az(9, 31)).await;
    assert_eq!(status(&w, id).await.0, "expired", "expired at the next run");
    record_restore(&mut db, Audience::Homeowner, (CASEY, az(10, 0)))
        .await
        .expect("restored");
    switch_on(&mut db, Audience::Homeowner, (CASEY, az(10, 1)))
        .await
        .expect("on");
    drop(db);
    run(&w, az(10, 5)).await;
    (carrier, status(&w, id).await.0)
}

/// TXT-024: a 911 text written while the line is suspended expires, is not sent after switch-on
/// and leaves one critical alert, raised when it expired.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_911_text_written_while_suspended_expires_with_one_critical_alert(pool: PgPool) {
    let logs = log_capture::start();
    let (carrier, status) = written_while_suspended(&pool, "emergency_911").await;
    assert_eq!(status, "expired");
    assert_eq!(carrier.calls(), 0, "never sent, also not after switch-on");
    assert_eq!(
        alerts(&pool, PAUSED_EMERGENCY_ALERT).await,
        on_her_message()
    );
    no_phone_anywhere(&pool, &logs).await;
}

/// TXT-024: an ordinary text written while suspended expires and leaves no critical alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_ordinary_text_written_while_suspended_leaves_no_alert(pool: PgPool) {
    let (carrier, status) = written_while_suspended(&pool, "first_quote").await;
    assert_eq!(status, "expired");
    assert_eq!(carrier.calls(), 0);
    assert!(alerts(&pool, PAUSED_EMERGENCY_ALERT).await.is_empty());
}
