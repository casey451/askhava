//! The outbox sender through the worker (TD-QH-05; QH-001, QH-006, QH-008, TXT-011, TXT-014,
//! TXT-021, CON-009, CON-030; D-558, D-2188, D-2628).
//!
//! On fresh databases, the `messaging.send_due` task runs through `core`'s registry as the worker
//! runs it, as `laftly_app`, on a manual clock: a `caller_missed` row queued at 21:30 Arizona time
//! for a 928 number is not sent at 21:31 and is sent at 08:00, and a consent text queued at 14:00
//! goes at once, both through the Twilio stand-in (`python3 -m stand_ins.server`); a suppressed
//! number gets only the HELP reply; a row queued while the line was suspended is expired, not
//! sent, when it reopens; a CON-009 confirmation goes within 5 minutes or never; with a fake
//! carrier that does not dedupe, a worker killed after the carrier accepted leaves one delivery and
//! the row `unknown` after 5 minutes, two workers racing for one row make one carrier call, and a
//! timeout gives `unknown`, the email copy of an important text and one alert; a refused row is
//! retried at 10 minutes; a row whose recipient cannot be read is expired and the next row goes; a
//! direct reply goes at night within 15 minutes of her text only. All data is fake.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{
    AdapterError, IdempotencyKey, SentText, SmsAdapter, TwilioConfig, twilio_clients,
};
use laftly_core::api::{
    Clock, DEFAULT_MAX_ATTEMPTS, Lease, ManualClock, NewTask, Outcome, Registry, Settings,
    WorkerId, claim, enqueue as enqueue_task,
};
use laftly_integration::set_app_role;
use laftly_messaging::api::{
    Audience, Exemption, MailboxKind, NewText, OutboxSender, PostalAddress, Relation,
    RevokeChannel, SEND_DUE_KIND, SEND_OUTCOME_UNKNOWN_ALERT, SendingNumber, enqueue,
    enqueue_exempt, ensure_send_due, record_restore, record_suspension, register_send_due,
    schedule_send_due, suppress, switch_on,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use serde_json::json;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;

/// Her fake 928 number, and the stand-in's one valid sending number.
const TO: &str = "+19285550142";
const FROM: &str = "+15005550006";
const CASEY: Uuid = Uuid::from_u128(0xca5e);

/// An instant given as Arizona wall time on July 15, 2026 (UTC-7, no daylight saving).
fn az(day: i8, hour: i8, minute: i8) -> Timestamp {
    jiff::civil::date(2026, 7, day)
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

/// What a fake carrier does with a send.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Accept,
    DieAfterAccept,
    Timeout,
}

/// A carrier that does not dedupe by key (Twilio does not, D-558): every call is a delivery.
#[derive(Clone)]
struct Fake {
    calls: Arc<Mutex<Vec<String>>>,
    mode: Mode,
    delay: Duration,
}

fn fake(mode: Mode) -> Fake {
    Fake {
        calls: Arc::default(),
        mode,
        delay: Duration::ZERO,
    }
}

impl Fake {
    fn calls(&self) -> usize {
        self.calls.lock().expect("lock").len()
    }
}

impl SmsAdapter for Fake {
    async fn send_text(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        body: &str,
    ) -> Result<SentText, AdapterError> {
        tokio::time::sleep(self.delay).await;
        let n = {
            let mut calls = self.calls.lock().expect("lock");
            calls.push(body.to_owned());
            calls.len()
        };
        assert!(
            self.mode != Mode::DieAfterAccept,
            "worker killed after accept"
        );
        if self.mode == Mode::Timeout {
            return Err(AdapterError::OutcomeUnknown);
        }
        Ok(SentText {
            sid: format!("SM{n:032}"),
            status: "queued".to_owned(),
        })
    }
}

/// The worker's pieces: a `laftly_app` pool, the manual clock and the registry.
struct World {
    app: PgPool,
    clock: Arc<ManualClock>,
    registry: Arc<Registry>,
    her: Uuid,
}

async fn world<C: SmsAdapter + Send + Sync + 'static>(
    pool: &PgPool,
    carrier: C,
    at: Timestamp,
) -> World {
    let app = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(|conn, _| Box::pin(async move { set_app_role(conn).await }))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool");
    let clock = Arc::new(ManualClock::new(at));
    let postal = PostalAddress::new(
        "PO Box 4417, Lake Havasu City, AZ 86405",
        MailboxKind::PoBox,
    );
    let number = SendingNumber::parse(FROM).ok();
    let worker_clock: Arc<dyn Clock> = clock.clone();
    let sender = OutboxSender::new(
        (secret(), vault()),
        carrier,
        (number, postal.ok()),
        worker_clock,
    )
    .expect("sender");
    let mut registry = Registry::new();
    register_send_due(&mut registry, Arc::new(sender));
    registry.register(
        laftly_messaging::api::SUPPRESSION_RECOVERY_KIND,
        laftly_messaging::api::run_suppression_recovery,
    );
    let mut db = app.acquire().await.expect("connection");
    let contact = NewContact {
        name: Some(SecretString::from("Fake Homeowner".to_owned())),
        phone: Some(SecretString::from("928-555-0142".to_owned())),
        email: Some(SecretString::from("fake.homeowner@example.com".to_owned())),
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(&mut db, &vault(), &contact)
        .await
        .expect("contact");
    World {
        app,
        clock,
        registry: Arc::new(registry),
        her,
    }
}

/// Queues `template` for her about `job`, recorded as queued at `at`.
async fn queue(w: &World, template: &str, job: u128, at: Timestamp) -> Uuid {
    queue_as(w, (w.her, None), (template, job), at).await
}

/// Queues `template` about `job` for `recipient`, with the QH-004 `exemption` when given, recorded
/// as queued at `at`.
async fn queue_as(
    w: &World,
    (recipient, exemption): (Uuid, Option<Exemption>),
    (template, job): (&str, u128),
    at: Timestamp,
) -> Uuid {
    let text = NewText {
        template_id: template,
        subject: &[Uuid::from_u128(job)],
        recipient,
        relation: Relation::OpenRequest,
        body: "Laftly: fake body",
    };
    let mut db = w.app.acquire().await.expect("connection");
    let (id, _) = match exemption {
        Some(exemption) => enqueue_exempt(&mut db, &secret(), &text, exemption).await,
        None => enqueue(&mut db, &secret(), &text).await,
    }
    .expect("queued");
    sqlx::query("UPDATE messaging.outbox SET created_at = $2 WHERE id = $1")
        .bind(id)
        .bind(at.to_sqlx())
        .execute(&mut *db)
        .await
        .expect("queued at");
    id
}

/// Runs every task due at the clock's now (queuing a run first), as the worker would.
async fn run_due(w: &World) {
    let mut db = w.app.acquire().await.expect("connection");
    schedule_send_due(&mut db, w.clock.now())
        .await
        .expect("schedule");
    drop(db);
    let owner = WorkerId::new(&w.app).await.expect("worker");
    let tasks = claim(
        &w.app,
        owner,
        w.clock.now(),
        SignedDuration::from_secs(60),
        50,
    )
    .await
    .expect("claim");
    for task in tasks {
        w.registry
            .run(&w.app, w.clock.as_ref(), owner, task, Lease::WORKER)
            .await
            .expect("run");
    }
}

async fn status(w: &World, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status FROM messaging.outbox WHERE id = $1")
        .bind(id)
        .fetch_one(&w.app)
        .await
        .expect("row")
}

async fn count(w: &World, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&w.app)
        .await
        .expect("count")
}

/// TD-QH-05 (QH-001, QH-006): through the Twilio stand-in, a night `caller_missed` row waits for
/// 08:00 and a consent text queued at 14:00 goes at once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_night_row_waits_for_eight_and_a_day_consent_text_goes_at_once(pool: PgPool) {
    let stand_in = stand_in();
    let w = world(&pool, texting(stand_in.1), az(15, 14, 0)).await;
    let consent = queue(&w, "consent", 1, az(15, 14, 0)).await;
    run_due(&w).await;
    assert_eq!(
        status(&w, consent).await,
        "sent",
        "a day consent text goes at once"
    );
    let missed = queue(&w, "caller_missed", 2, az(15, 21, 30)).await;
    w.clock.set(az(15, 21, 31));
    run_due(&w).await;
    assert_eq!(status(&w, missed).await, "queued", "not sent at 21:31");
    let held: Timestamp = sqlx::query_scalar::<_, jiff_sqlx::Timestamp>(
        "SELECT not_before FROM messaging.outbox WHERE id = $1",
    )
    .bind(missed)
    .fetch_one(&w.app)
    .await
    .expect("held")
    .to_jiff();
    assert_eq!(held, az(16, 8, 0), "held to the next window (QH-006)");
    w.clock.set(az(16, 7, 59));
    run_due(&w).await;
    assert_eq!(status(&w, missed).await, "queued");
    w.clock.set(az(16, 8, 0));
    run_due(&w).await;
    assert_eq!(status(&w, missed).await, "sent", "sent at 08:00");
}

/// TD-QH-05 (CON-013, CON-035, D-5280): a suppressed number gets nothing but the confirmation, not
/// even the HELP reply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_suppressed_number_gets_no_help(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    let listed = (RevokeChannel::Portal, "portal");
    suppress(&mut db, &vault(), TO, listed, az(15, 9, 0))
        .await
        .expect("listed");
    drop(db);
    let help = queue(&w, "help_reply", 3, az(15, 9, 59)).await;
    let quote = queue(&w, "first_quote", 4, az(15, 9, 59)).await;
    run_due(&w).await;
    assert_eq!(
        status(&w, help).await,
        "expired",
        "D-5280: no HELP reply to a listed number"
    );
    assert_eq!(
        status(&w, quote).await,
        "expired",
        "never sent to a listed number"
    );
    assert_eq!(carrier.calls(), 0, "nothing reached the carrier");
}

/// TD-QH-05 (TXT-021, D-2188): a row queued while the line was suspended is expired, with one audit
/// row, when the line reopens; a row queued after it reopened goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_row_queued_while_suspended_is_expired_when_the_line_reopens(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 9, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    record_suspension(
        &mut db,
        Audience::Homeowner,
        az(15, 9, 0),
        (CASEY, az(15, 9, 0)),
    )
    .await
    .expect("suspended");
    let stale = queue(&w, "first_quote", 5, az(15, 9, 30)).await;
    w.clock.set(az(15, 9, 31));
    run_due(&w).await;
    assert_eq!(carrier.calls(), 0, "nothing goes while suspended");
    record_restore(&mut db, Audience::Homeowner, (CASEY, az(15, 10, 0)))
        .await
        .expect("restored");
    switch_on(&mut db, Audience::Homeowner, (CASEY, az(15, 10, 1)))
        .await
        .expect("on");
    drop(db);
    let fresh = queue(&w, "first_quote", 6, az(15, 10, 2)).await;
    w.clock.set(az(15, 10, 3));
    run_due(&w).await;
    assert_eq!(status(&w, stale).await, "expired");
    assert_eq!(status(&w, fresh).await, "sent");
    assert_eq!(
        carrier.calls(),
        1,
        "the suspended row never reached the carrier"
    );
    let audits = count(
        &w,
        "SELECT count(*) FROM ops.audit_log WHERE action = 'messaging.text_expired'",
    )
    .await;
    assert_eq!(audits, 1);
}

/// TD-QH-05 (CON-009, CON-030): a confirmation goes within 5 minutes or never.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_confirmation_goes_within_five_minutes_or_never(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 23, 0)).await;
    let late = queue(&w, "opt_out_confirmation", 7, az(15, 22, 54)).await;
    let fresh = queue(&w, "opt_out_confirmation", 8, az(15, 22, 57)).await;
    run_due(&w).await;
    assert_eq!(
        status(&w, fresh).await,
        "sent",
        "within 5 minutes, at any hour"
    );
    assert_eq!(status(&w, late).await, "expired", "never after 5 minutes");
    assert_eq!(carrier.calls(), 1);
}

/// Run only the scheduled sender, without seeding a task as run_due does.
async fn scheduled_sms(w: &World, owner: WorkerId, now: Timestamp) -> Outcome {
    w.clock.set(now);
    let tasks = claim(&w.app, owner, now, Lease::WORKER.length, 50)
        .await
        .expect("claim");
    let mut runs = tasks.into_iter().filter(|t| t.kind == SEND_DUE_KIND);
    let run = runs.next().expect("scheduled SMS run");
    assert!(runs.next().is_none(), "only one SMS run");
    w.registry
        .run(&w.app, w.clock.as_ref(), owner, run, Lease::WORKER)
        .await
        .expect("run")
}

/// L-2228, JOB-006: reject successor inserts alone. Backoff protects the
/// original run until the last attempt and no text has reached the carrier.
async fn exhaust_sms(w: &World, pool: &PgPool, owner: WorkerId) -> Timestamp {
    let mut db = w.app.acquire().await.expect("connection");
    let mut now = w.clock.now();
    ensure_send_due(&mut db, now).await.expect("seed");
    sqlx::query("ALTER TABLE core.task ADD CONSTRAINT refuse_sms CHECK (kind <> 'messaging.send_due' OR attempts > 0) NOT VALID")
        .execute(pool).await.expect("reject successor inserts");
    for _ in 1..DEFAULT_MAX_ATTEMPTS {
        let Outcome::Retry(retry) = scheduled_sms(w, owner, now).await else {
            panic!("expected backoff");
        };
        now = retry;
        ensure_send_due(&mut db, now - SignedDuration::from_secs(1))
            .await
            .expect("pending retry");
    }
    assert_eq!(scheduled_sms(w, owner, now).await, Outcome::Dead);
    assert!(ensure_send_due(&mut db, now).await.is_err());
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_sms")
        .execute(pool)
        .await
        .expect("allow scheduling");
    now + SignedDuration::from_mins(1)
}

/// L-2228, TXT-011: two live workers notice a dead schedule in different
/// minutes. One chain resumes, sends once, and schedules one successor.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn exhausted_sms_schedule_recovers_without_restart(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 9, w.clock.now()).await;
    let owner = WorkerId::new(&w.app).await.expect("worker");
    let now = exhaust_sms(&w, &pool, owner).await;
    assert_eq!(carrier.calls(), 0);
    let later = now + SignedDuration::from_mins(1);
    let mut one = w.app.acquire().await.expect("first connection");
    let mut two = w.app.acquire().await.expect("second connection");
    let (a, b) = tokio::join!(
        ensure_send_due(&mut one, now),
        ensure_send_due(&mut two, later)
    );
    a.expect("first check");
    b.expect("second check");
    drop((one, two));
    assert_eq!(scheduled_sms(&w, owner, later).await, Outcome::Done);
    assert_eq!(status(&w, id).await, "sent");
    assert_eq!(carrier.calls(), 1);
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE dead_at IS NOT NULL), count(*) FILTER (WHERE done_at IS NOT NULL), \
         count(*) FILTER (WHERE done_at IS NULL AND dead_at IS NULL AND run_at = $1) \
         FROM core.task WHERE kind = $2",
    )
    .bind((later + SignedDuration::from_mins(1)).to_sqlx())
    .bind(SEND_DUE_KIND)
    .fetch_one(&w.app)
    .await.expect("schedule");
    assert_eq!(counts, (3, 1, 1, 1), "total, dead, done and next minute");
}

/// TD-QH-05, TD-TXT-04 (TXT-011, D-558): a worker killed after the carrier accepted leaves one
/// delivery and, 5 minutes on, the row `unknown`; never a second call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_killed_worker_delivers_once_and_the_row_is_unknown_after_five_minutes(
    pool: PgPool,
) {
    let carrier = fake(Mode::DieAfterAccept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 9, az(15, 10, 0)).await;
    let (registry, app, clock) = (Arc::clone(&w.registry), w.app.clone(), Arc::clone(&w.clock));
    let mut db = app.acquire().await.expect("connection");
    schedule_send_due(&mut db, clock.now())
        .await
        .expect("schedule");
    drop(db);
    let killed = tokio::spawn(async move {
        let owner = WorkerId::new(&app).await.expect("worker");
        let lease = SignedDuration::from_secs(60);
        for task in claim(&app, owner, clock.now(), lease, 50)
            .await
            .expect("claim")
        {
            let _ = registry
                .run(&app, clock.as_ref(), owner, task, Lease::WORKER)
                .await;
        }
    });
    assert!(killed.await.is_err(), "the worker dies mid-send");
    assert_eq!(status(&w, id).await, "sending");
    w.clock.set(az(15, 10, 4));
    run_due(&w).await;
    assert_eq!(
        status(&w, id).await,
        "sending",
        "not resent and not given up early"
    );
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "unknown");
    assert_eq!(carrier.calls(), 1, "one delivery, never two");
}

/// L-2227, TXT-011: each of 50 settlements rolls back on its portal notice. The
/// unstamped legacy claim belongs in that first batch, ahead of newer claims.
async fn stale_batch(w: &World, pool: &PgPool) -> Uuid {
    let old = az(15, 9, 45);
    let legacy = queue(w, "caller_missed", 1, old).await;
    for n in 2..=50 {
        queue(w, "caller_missed", n, old).await;
    }
    let later = queue(w, "first_quote", 51, az(15, 9, 50)).await;
    sqlx::query(
        "UPDATE messaging.outbox SET status = 'sending', attempts = 1, \
         sending_since = CASE WHEN id <> $1 THEN created_at END",
    )
    .bind(legacy)
    .execute(&w.app)
    .await
    .expect("lost sends");
    sqlx::query(
        "ALTER TABLE messaging.portal_notice ADD CONSTRAINT fail_first_batch \
         CHECK (template_id <> 'caller_missed')",
    )
    .execute(pool)
    .await
    .expect("fail the older notices");
    later
}

/// The next sweep can settle the later text even while the older notices fail.
/// Retrying settlement never calls the carrier or changes the original claim.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_stale_batch_does_not_starve_a_later_text(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let later = stale_batch(&w, &pool).await;
    run_due(&w).await;
    assert_eq!(status(&w, later).await, "sending");
    let held = "SELECT count(*) FROM messaging.outbox WHERE status = 'sending' \
                AND not_before IS NOT NULL AND (sending_since = created_at OR sending_since IS NULL)";
    assert_eq!(count(&w, held).await, 50);
    w.clock.set(az(15, 10, 1));
    run_due(&w).await;
    assert_eq!(status(&w, later).await, "unknown");
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'messaging.send_outcome_unknown'";
    assert_eq!(count(&w, alerts).await, 1);
    sqlx::query("ALTER TABLE messaging.portal_notice DROP CONSTRAINT fail_first_batch")
        .execute(&pool)
        .await
        .expect("restore notices");
    w.clock.set(az(15, 10, 4));
    run_due(&w).await;
    assert_eq!(count(&w, held).await, 50);
    w.clock.set(az(15, 10, 5));
    run_due(&w).await;
    let settled = "SELECT count(*) FROM messaging.outbox WHERE status = 'unknown' \
                   AND body IS NULL AND attempts = 1";
    assert_eq!(count(&w, settled).await, 51);
    assert_eq!(count(&w, alerts).await, 51);
    let copies = "SELECT count(*) FROM messaging.email_outbox WHERE template_id = 'text_failed'";
    assert_eq!(count(&w, copies).await, 51);
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.portal_notice").await,
        51
    );
    assert_eq!(carrier.calls(), 0);
}

/// TD-QH-05 (TXT-011): two workers racing for one row make one carrier call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_two_workers_racing_for_one_row_make_one_carrier_call(pool: PgPool) {
    let carrier = Fake {
        delay: Duration::from_millis(300),
        ..fake(Mode::Accept)
    };
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 10, az(15, 10, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    for _ in 0..2 {
        let task = NewTask::new(SEND_DUE_KIND, json!({}), w.clock.now());
        enqueue_task(&mut db, &task).await.expect("task");
    }
    drop(db);
    let owner = WorkerId::new(&w.app).await.expect("worker");
    let lease = SignedDuration::from_secs(60);
    let tasks = claim(&w.app, owner, w.clock.now(), lease, 50)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 2);
    let runs = tasks.into_iter().map(|task| {
        let (registry, app, clock) = (Arc::clone(&w.registry), w.app.clone(), Arc::clone(&w.clock));
        tokio::spawn(async move {
            registry
                .run(&app, clock.as_ref(), owner, task, Lease::WORKER)
                .await
                .expect("run");
        })
    });
    for run in runs.collect::<Vec<_>>() {
        run.await.expect("worker");
    }
    assert_eq!(carrier.calls(), 1, "one carrier call");
    assert_eq!(status(&w, id).await, "sent");
}

/// TD-QH-05, TD-TXT-04 (TXT-011, TXT-014): a timeout gives `unknown` with no body, the email copy
/// of an important text, its portal line and one alert; nothing is resent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_timeout_gives_unknown_the_email_copy_and_one_alert(pool: PgPool) {
    let carrier = fake(Mode::Timeout);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "caller_missed", 11, az(15, 10, 0)).await;
    run_due(&w).await;
    w.clock.set(az(15, 10, 10));
    run_due(&w).await;
    assert_unknown_fallback(&w, &carrier, id).await;
}

/// TXT-011: a carrier acceptance can outlive the transaction saving its receipt.
/// A failed receipt must never put that text back in the sender queue.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn accepted_text_survives_a_failed_receipt_write(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "caller_missed", 11, w.clock.now()).await;
    sqlx::query("ALTER TABLE messaging.outbox ADD CONSTRAINT refuse_sent CHECK (status <> 'sent')")
        .execute(&pool)
        .await
        .expect("reject receipt");
    run_due(&w).await;
    assert_eq!(carrier.calls(), 1);
    assert_eq!(status(&w, id).await, "sending");
    assert_eq!(attempts(&w, id).await, 1);
    let saved = "SELECT count(*) FROM messaging.outbox WHERE provider_sid IS NOT NULL OR sent_at IS NOT NULL";
    assert_eq!(count(&w, saved).await, 0);
    sqlx::query("ALTER TABLE messaging.outbox DROP CONSTRAINT refuse_sent")
        .execute(&pool)
        .await
        .expect("restore receipt writes");
    w.clock.set(az(15, 10, 4));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "sending");
    assert_eq!(carrier.calls(), 1);
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "unknown");
    w.clock.set(az(15, 10, 12));
    run_due(&w).await;
    assert_eq!(attempts(&w, id).await, 1);
    assert_unknown_fallback(&w, &carrier, id).await;
}

/// A timeout and an accepted text with no durable receipt need the same fallback.
async fn assert_unknown_fallback(w: &World, carrier: &Fake, id: Uuid) {
    assert_eq!(status(w, id).await, "unknown");
    assert_eq!(carrier.calls(), 1, "never resent blind");
    let body = count(
        w,
        "SELECT count(*) FROM messaging.outbox WHERE body IS NOT NULL",
    )
    .await;
    assert_eq!(body, 0, "the unknown row keeps no body");
    let emails = count(
        w,
        "SELECT count(*) FROM messaging.email_outbox WHERE template_id = 'text_failed'",
    )
    .await;
    assert_eq!(emails, 1, "the important text's email copy");
    let portal = count(w, "SELECT count(*) FROM messaging.portal_notice").await;
    assert_eq!(portal, 1);
    let alerts: Vec<(String, String)> =
        sqlx::query_as("SELECT kind, severity FROM ops.alert ORDER BY kind")
            .fetch_all(&w.app)
            .await
            .expect("alerts");
    assert_eq!(
        alerts,
        vec![(SEND_OUTCOME_UNKNOWN_ALERT.to_owned(), "normal".to_owned())]
    );
}

/// TD-QH-05 (TXT-014, QH-008): a definite refusal puts the row back to `queued` with its retry
/// 10 minutes on (`not_before`); nothing goes before then, and at 10 minutes the retry is made
/// (refused again, its next retry 20 minutes from the first failure).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_refused_send_is_retried_later(pool: PgPool) {
    let stand_in = stand_in();
    let w = world(&pool, texting(stand_in.1), az(15, 10, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    let refused = NewText {
        template_id: "first_quote",
        subject: &[Uuid::from_u128(12)],
        recipient: w.her,
        relation: Relation::OpenRequest,
        body: &"x".repeat(1601),
    };
    let (id, _) = enqueue(&mut db, &secret(), &refused).await.expect("queued");
    drop(db);
    run_due(&w).await;
    assert_eq!(
        status(&w, id).await,
        "queued",
        "a 4xx refusal is queued again"
    );
    let retries = count(
        &w,
        "SELECT count(*) FROM messaging.text_retry WHERE next_at IS NOT NULL",
    )
    .await;
    assert_eq!(retries, 1);
    assert_eq!(not_before(&w, id).await, Some(az(15, 10, 10)));
    w.clock.set(az(15, 10, 9));
    run_due(&w).await;
    assert_eq!(attempts(&w, id).await, 1, "no retry before 10 minutes");
    w.clock.set(az(15, 10, 10));
    run_due(&w).await;
    assert_eq!(attempts(&w, id).await, 2, "the retry is made at 10 minutes");
    assert_eq!(status(&w, id).await, "queued");
    assert_eq!(not_before(&w, id).await, Some(az(15, 10, 20)));
}

/// D-3149 (TXT-011): a row whose recipient cannot be read is expired with one audit row, never
/// left at the head of the queue, and the good row behind it is sent in the same run.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_an_unreadable_recipient_is_expired_and_the_next_row_goes(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let nobody = Uuid::from_u128(0xdead);
    let unreadable = queue_as(&w, (nobody, None), ("first_quote", 13), az(15, 9, 0)).await;
    let good = queue(&w, "first_quote", 14, az(15, 9, 30)).await;
    run_due(&w).await;
    assert_eq!(status(&w, unreadable).await, "expired");
    assert_eq!(status(&w, good).await, "sent", "the row behind it goes");
    assert_eq!(carrier.calls(), 1);
    let audits = count(
        &w,
        "SELECT count(*) FROM ops.audit_log WHERE action = 'messaging.text_expired'",
    )
    .await;
    assert_eq!(audits, 1);
}

/// L-2230: fail expiration and the first fallback hold. Sequence increments survive
/// rollback, so the second hold can succeed without a timer or a second worker.
async fn failed_fallback_hold(pool: &PgPool, persistent: bool) -> (Outcome, Option<Timestamp>) {
    let carrier = fake(Mode::Accept);
    let now = az(15, 10, 0);
    let w = world(pool, carrier.clone(), now).await;
    let nobody = Uuid::from_u128(0xdead);
    let unreadable = queue_as(&w, (nobody, None), ("first_quote", 13), az(15, 9, 0)).await;
    let good = queue(&w, "first_quote", 14, az(15, 9, 30)).await;
    for ddl in [
        "CREATE SEQUENCE messaging.hold_attempt",
        "GRANT USAGE ON SEQUENCE messaging.hold_attempt TO laftly_app",
        "ALTER TABLE messaging.outbox ADD CONSTRAINT reject_expiry_and_first_hold CHECK (\
         CASE WHEN status = 'expired' THEN false \
              WHEN status = 'queued' AND not_before IS NOT NULL \
              THEN nextval('messaging.hold_attempt') > 1 ELSE true END) NOT VALID",
    ] {
        sqlx::query(ddl).execute(pool).await.expect("install fault");
    }
    if persistent {
        sqlx::query(
            "ALTER TABLE messaging.outbox ADD CONSTRAINT reject_all_holds \
             CHECK (status <> 'queued' OR not_before IS NULL) NOT VALID",
        )
        .execute(pool)
        .await
        .expect("keep rejecting holds");
    }
    let owner = WorkerId::new(&w.app).await.expect("worker");
    let mut db = w.app.acquire().await.expect("connection");
    schedule_send_due(&mut db, now).await.expect("schedule");
    drop(db);
    let outcome = scheduled_sms(&w, owner, now).await;
    assert_eq!(status(&w, unreadable).await, "queued");
    assert_eq!(status(&w, good).await, "sent", "continue the batch");
    assert_eq!(carrier.calls(), 1);
    (outcome, not_before(&w, unreadable).await)
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_fallback_hold_is_retried_for_thirty_minutes(pool: PgPool) {
    let (outcome, held) = failed_fallback_hold(&pool, false).await;
    assert_eq!(held, Some(az(15, 10, 30)));
    assert_eq!(outcome, Outcome::Done);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn persistent_fallback_hold_failure_retries_the_task_after_the_batch(pool: PgPool) {
    let (outcome, held) = failed_fallback_hold(&pool, true).await;
    assert_eq!(held, None);
    assert!(matches!(outcome, Outcome::Retry(_)));
}

/// TD-QH-05 (QH-004, D-3146): a direct reply queued with `enqueue_exempt` goes at night within 15
/// minutes of her own text, and after 15 minutes it is held to 8 a.m.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_qh_05_a_direct_reply_goes_at_night_within_fifteen_minutes_only(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 22, 5)).await;
    let reply = Some(Exemption::DirectReply {
        inbound_at: az(15, 22, 0),
    });
    let soon = queue_as(&w, (w.her, reply), ("first_quote", 15), az(15, 22, 1)).await;
    run_due(&w).await;
    assert_eq!(
        status(&w, soon).await,
        "sent",
        "within 15 minutes, at night"
    );
    let late = Some(Exemption::DirectReply {
        inbound_at: az(15, 22, 10),
    });
    let held = queue_as(&w, (w.her, late), ("first_quote", 16), az(15, 22, 11)).await;
    w.clock.set(az(15, 22, 26));
    run_due(&w).await;
    assert_eq!(status(&w, held).await, "queued", "not after 15 minutes");
    assert_eq!(not_before(&w, held).await, Some(az(16, 8, 0)));
    assert_eq!(carrier.calls(), 1);
}

async fn not_before(w: &World, id: Uuid) -> Option<Timestamp> {
    sqlx::query_scalar::<_, Option<jiff_sqlx::Timestamp>>(
        "SELECT not_before FROM messaging.outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&w.app)
    .await
    .expect("row")
    .map(|t| t.to_jiff())
}

async fn attempts(w: &World, id: Uuid) -> i32 {
    sqlx::query_scalar("SELECT attempts FROM messaging.outbox WHERE id = $1")
        .bind(id)
        .fetch_one(&w.app)
        .await
        .expect("row")
}

/// The stand-in server on a port it picked itself (its first line names it); killed on drop.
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

/// The real Twilio texting client pointed at the stand-in.
fn texting(port: u16) -> laftly_adapters::api::TwilioSms {
    let base = format!("http://127.0.0.1:{port}/twilio");
    let numbers: Vec<String> = (0..10).map(|i| format!("+1500555{:04}", 100 + i)).collect();
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "ci"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_NUMBERS", &numbers.join(",")),
        ("LAFTLY_TWILIO_BASE_URL", &base),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", &base),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let config = TwilioConfig::from_settings(&settings, pairs).expect("twilio config");
    let (sms, _, _) = twilio_clients(&config).expect("clients");
    sms
}

/// L-2309: only status cleanup fails. Claim, recovery evidence and alarms can still commit.
async fn fail_settlement(pool: &PgPool) {
    sqlx::query(
        "ALTER TABLE messaging.outbox ADD CONSTRAINT test_cleanup
                 CHECK (attempts = 0 OR status NOT IN ('queued','blocked'))",
    )
    .execute(pool)
    .await
    .expect("prevent release or block");
}

async fn restore_settlement(pool: &PgPool) {
    sqlx::query("ALTER TABLE messaging.outbox DROP CONSTRAINT test_cleanup")
        .execute(pool)
        .await
        .expect("restore cleanup");
}

struct Refusal(i64);

impl SmsAdapter for Refusal {
    async fn send_text(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: &str,
        _: &str,
    ) -> Result<SentText, AdapterError> {
        Err(AdapterError::Vendor {
            status: 400,
            code: Some(self.0),
        })
    }
}

/// TXT-011, TXT-014: failed release must not turn a refusal into an unknown
/// delivery or lose the retry deadline. Retrying settlement counts the attempt once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_release_retains_the_refusal_through_stale_sweep(pool: PgPool) {
    let w = world(&pool, Refusal(21211), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 2309, az(15, 9, 59)).await;
    fail_settlement(&pool).await;
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "sending");
    let marker =
        "SELECT count(*) FROM messaging.send_cleanup WHERE disposition='carrier' AND attempt=1";
    let alert = "SELECT count(*) FROM ops.alert WHERE kind='messaging.send_cleanup_failed'";
    assert_eq!(count(&w, marker).await, 1);
    assert_eq!(count(&w, alert).await, 1);
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "sending");
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.portal_notice").await,
        0
    );
    assert_eq!(attempts(&w, id).await, 1);
    let delayed: jiff_sqlx::Timestamp =
        sqlx::query_scalar("SELECT retry_at FROM messaging.send_cleanup")
            .fetch_one(&w.app)
            .await
            .expect("deferred retry");
    assert_eq!(delayed.to_jiff(), az(15, 10, 11));
    restore_settlement(&pool).await;
    w.clock.set(az(15, 10, 11));
    run_due(&w).await;
    assert_eq!(attempts(&w, id).await, 2);
    assert_eq!(status(&w, id).await, "queued");
    assert_eq!(not_before(&w, id).await, Some(az(15, 10, 20)));
    assert_eq!(
        count(
            &w,
            "SELECT count(*) FROM messaging.text_retry WHERE failures=2"
        )
        .await,
        1
    );
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.send_cleanup").await,
        0
    );
}

/// CON-014: a 21610 with a failed block keeps the suppression hold and is never retried.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_block_recovers_without_retrying_the_text(pool: PgPool) {
    let w = world(&pool, Refusal(21610), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 2310, az(15, 9, 59)).await;
    fail_settlement(&pool).await;
    run_due(&w).await;
    assert_eq!(
        count(
            &w,
            "SELECT count(*) FROM messaging.suppression_recovery WHERE ordinal=1"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &w,
            "SELECT count(*) FROM messaging.send_cleanup WHERE disposition='block'"
        )
        .await,
        1
    );
    restore_settlement(&pool).await;
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "blocked");
    assert_eq!(attempts(&w, id).await, 1);
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.text_retry").await,
        0
    );
}

/// CON-013: a suppression committed after the first listing check prevents
/// handoff. Even if the release fails, recovery expires the original claim.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_release_after_suppression_expires_without_delivery(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = queue(&w, "first_quote", 2311, az(15, 9, 59)).await;
    fail_settlement(&pool).await;
    suppress_during_claim(&pool, &w, id).await;
    assert_eq!(
        count(
            &w,
            "SELECT count(*) FROM messaging.send_cleanup WHERE disposition='expire'"
        )
        .await,
        1
    );
    restore_settlement(&pool).await;
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "expired");
    assert_eq!(carrier.calls(), 0);
    assert_eq!(
        count(
            &w,
            "SELECT count(*) FROM ops.audit_log WHERE action='messaging.text_expired'"
        )
        .await,
        1
    );
}

async fn suppress_during_claim(pool: &PgPool, w: &World, id: Uuid) {
    let mut gate = pool.begin().await.expect("gate");
    let pid: i32 =
        sqlx::query_scalar("SELECT pg_backend_pid() FROM messaging.outbox WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *gate)
            .await
            .expect("gate held");
    let opt_out = async {
        loop {
            let sql = "SELECT EXISTS (SELECT FROM pg_locks
                       WHERE NOT granted AND $1 = ANY(pg_blocking_pids(pid)))";
            let waiting: bool = sqlx::query_scalar(sql)
                .bind(pid)
                .fetch_one(&mut *gate)
                .await
                .expect("blocked claim");
            if waiting {
                break;
            }
            tokio::task::yield_now().await;
        }
        suppress(
            &mut gate,
            &vault(),
            TO,
            (RevokeChannel::Portal, "portal"),
            az(15, 10, 0),
        )
        .await
        .expect("list");
        gate.commit().await.expect("release claim");
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(run_due(w), opt_out);
    })
    .await
    .expect("complete race");
}

#[derive(Default)]
struct CopyMail(Mutex<Vec<String>>);

impl laftly_adapters::api::EmailAdapter for CopyMail {
    async fn send_email(
        &self,
        _: &IdempotencyKey,
        email: &laftly_adapters::api::Email<'_>,
    ) -> Result<String, AdapterError> {
        self.0.lock().expect("calls").push(email.to.to_owned());
        Ok("re_copy".to_owned())
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

async fn deliver_recovered_copy(w: &World) {
    use laftly_messaging::api::{DailyLimit, EmailSent, EmailTo, send_email};

    let mut db = w.app.acquire().await.expect("connection");
    let copies: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM messaging.email_outbox WHERE template_id = 'text_failed' AND status = 'queued'",
    )
    .fetch_all(&mut *db)
    .await
    .expect("copies");
    assert_eq!(copies.len(), 1);
    let mail = CopyMail::default();
    let keys = (&secret(), &mail, DailyLimit::new(100, 90).expect("limit"));
    let v = vault();
    for first in [true, false] {
        let sent = send_email(
            &mut db,
            keys,
            copies[0],
            EmailTo::Homeowner(&v),
            w.clock.now(),
        )
        .await
        .expect("send copy");
        assert!(matches!(
            (first, sent),
            (true, EmailSent::Sent(_)) | (false, EmailSent::AlreadySent)
        ));
    }
    assert_eq!(
        *mail.0.lock().expect("calls"),
        ["fake.homeowner@example.com"]
    );
}

/// L-2235, TXT-014: deny the address audit alone so the SMS phone read still succeeds.
async fn unread_copy(pool: PgPool, mode: Mode) {
    let carrier = fake(mode);
    let w = Arc::new(world(&pool, carrier.clone(), az(15, 10, 0)).await);
    let id = queue(&w, "caller_missed", 11, w.clock.now()).await;
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT block_copy_read \
         CHECK (action <> 'vault_read.messaging.send' OR field <> 'email') NOT VALID",
    )
    .execute(&pool)
    .await
    .expect("block email read");
    if mode == Mode::DieAfterAccept {
        let worker = Arc::clone(&w);
        assert!(
            tokio::spawn(async move { run_due(&worker).await })
                .await
                .is_err()
        );
        assert_eq!(status(&w, id).await, "sending");
        w.clock.set(az(15, 10, 6));
    }
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "unknown");
    sqlx::query("ALTER TABLE ops.audit_log DROP CONSTRAINT block_copy_read")
        .execute(&pool)
        .await
        .expect("allow email read");
    w.clock.set(az(15, 10, 10));
    run_due(&w).await;
    assert_eq!(carrier.calls(), 1);
    let cleared = "SELECT count(*) FROM messaging.outbox WHERE status = 'unknown' AND body IS NULL";
    assert_eq!(count(&w, cleared).await, 1);
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.portal_notice").await,
        1
    );
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'messaging.send_outcome_unknown'";
    assert_eq!(count(&w, alerts).await, 1);
    deliver_recovered_copy(&w).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unread_copy_at_timeout_reaches_the_homeowner_once(pool: PgPool) {
    unread_copy(pool, Mode::Timeout).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unread_copy_at_stale_settlement_reaches_the_homeowner_once(pool: PgPool) {
    unread_copy(pool, Mode::DieAfterAccept).await;
}

/// L-2235, PRIV-004: a confirmed absence needs no retry. A business ID is
/// never a homeowner lookup, even if the same UUID names a contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_copy_for_an_absent_address_or_a_business(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let mut db = w.app.acquire().await.expect("connection");
    let phone_only = NewContact {
        name: None,
        phone: Some(SecretString::from("928-555-0143".to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault(), &phone_only)
        .await
        .expect("contact");
    let absent = queue_as(&w, (contact, None), ("caller_missed", 12), w.clock.now()).await;
    let business = queue(&w, "caller_missed", 13, w.clock.now()).await;
    sqlx::query(
        "UPDATE messaging.outbox SET status = 'sending', attempts = 1, sending_since = created_at, \
         recipient_kind = CASE WHEN id = $1 THEN 'business' ELSE 'homeowner' END",
    )
    .bind(business)
    .execute(&pool)
    .await
    .expect("lost sends");
    w.clock.set(az(15, 10, 6));
    run_due(&w).await;
    for id in [absent, business] {
        assert_eq!(status(&w, id).await, "unknown");
    }
    assert_eq!(carrier.calls(), 0);
    assert_eq!(
        count(&w, "SELECT count(*) FROM messaging.email_outbox").await,
        0
    );
    let reads: Vec<Uuid> = sqlx::query_scalar(
        "SELECT subject_id FROM ops.audit_log WHERE action = 'vault_read.messaging.send' AND field = 'email'",
    )
    .fetch_all(&pool)
    .await
    .expect("address reads");
    assert_eq!(reads, [contact]);
}

/// Hold the carrier's successful answer until another worker changes the
/// sending row. The real worker performs the stale settlement.
struct LateReceipt<'a> {
    worker: &'a World,
    carrier: &'a Fake,
    replacement: Option<Uuid>,
}

impl SmsAdapter for LateReceipt<'_> {
    async fn send_text(
        &self,
        key: &IdempotencyKey,
        to: &str,
        from: &str,
        body: &str,
    ) -> Result<SentText, AdapterError> {
        let sent = self.carrier.send_text(key, to, from, body).await?;
        if let Some(id) = self.replacement {
            // Model another attempt that is already sending when the old receipt returns.
            sqlx::query("UPDATE messaging.outbox SET attempts = attempts + 1 WHERE id = $1")
                .bind(id)
                .execute(&self.worker.app)
                .await
                .expect("next claim");
        } else {
            self.worker.clock.advance(SignedDuration::from_mins(6));
            run_due(self.worker).await;
        }
        Ok(sent)
    }
}

async fn late_acceptance(w: &World, carrier: &Fake, replace: bool) -> Uuid {
    use laftly_messaging::api::{OutboxError, To, send_checked};

    let now = w.clock.now();
    let id = queue(w, "first_quote", 2185, now).await;
    let late = LateReceipt {
        worker: w,
        carrier,
        replacement: replace.then_some(id),
    };
    let keys = (&secret(), &late, &vault());
    let to = To::Homeowner {
        vault: keys.2,
        relation: Relation::OpenRequest,
    };
    let mut db = w.app.acquire().await.expect("sender");
    let answer = send_checked(&mut db, keys, id, (to, FROM), now).await;
    assert_eq!(answer, Err(OutboxError::ReceiptConflict));
    id
}

/// TXT-011, L-2185: a stale send's recovery remains authoritative. Its
/// unknown-outcome alert stays available for sent-log reconciliation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn late_receipt_after_unknown_neither_reports_success_nor_resends(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = late_acceptance(&w, &carrier, false).await;
    w.clock.advance(SignedDuration::from_mins(1));
    run_due(&w).await;
    assert_eq!(status(&w, id).await, "unknown");
    let cleared = "SELECT count(*) FROM messaging.outbox WHERE body IS NULL
                   AND provider_sid IS NULL AND sent_at IS NULL AND attempts = 1";
    assert_eq!(count(&w, cleared).await, 1);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'messaging.send_outcome_unknown'";
    assert_eq!(count(&w, alerts).await, 1);
    assert_eq!(carrier.calls(), 1);
}

/// TXT-011, L-2185: status alone cannot identify the attempt that sent the text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn late_receipt_cannot_finish_a_replacement_claim(pool: PgPool) {
    let carrier = fake(Mode::Accept);
    let w = world(&pool, carrier.clone(), az(15, 10, 0)).await;
    let id = late_acceptance(&w, &carrier, true).await;
    assert_eq!(status(&w, id).await, "sending");
    let intact = "SELECT count(*) FROM messaging.outbox WHERE attempts = 2
                  AND provider_sid IS NULL AND sent_at IS NULL AND body IS NOT NULL";
    assert_eq!(count(&w, intact).await, 1);
    assert_eq!(carrier.calls(), 1);
}
