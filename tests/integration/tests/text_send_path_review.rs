//! T923 — TD-QH-01, TD-TXT-04; D-6192; fake data only.
//! Real inbound route, outbox worker and intake job-text handler with fake carrier and clocks.
//! TR-12 injects a time-zone fault through `OutboxSender::with_window` (D-6192).

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use askhava_core::api::{Claimed, Clock, Environment, ManualClock};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_messaging::api::{
    AreaCodes, Decision, EmailError, OutboxSender, Outgoing, QuietHoursError, SendingNumber,
    run_send_due,
};
use askhava_privacy::api::Vault;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::Timestamp;
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

use askhava_businesses::api::{ConsentChannel, add_owner, create, may_text, record_consent};
use askhava_core::api::IdSecret;
use askhava_intake::api::{
    JobStart, JobTextKeys, JobTextStep, NO_REPLY_KIND, NoReply, Opened, REMINDER_TEMPLATE, Wait,
    begin_job, job_text_step, no_reply_step, parse_job_text,
};
use askhava_jobs::api::{JobStatus, TEXT_KIND, first_quote, job_number, move_to};
use askhava_messaging::api::{
    CONFIRMATION_TEMPLATE, Exemption, HELP_TEMPLATE, Language, LinePhones, NewText, PhoneUnread,
    Relation, RevokeChannel, SendChecks, To, enqueue, enqueue_exempt, render, send, sender_add,
    suppress, turn_spanish_off,
};
use askhava_messaging::api::{
    SpanishRecords, spanish_switch, spanish_template_versions, turn_spanish_on,
};
use askhava_ops::api::Actor;
use askhava_privacy::api::{
    BusinessPurpose, IndexPurpose, NewContact, normalize_phone, read_staff_phone, store_contact,
    store_staff_phone,
};
use jiff_sqlx::ToSqlx;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The actual server route, as in inbound_first_contact.rs.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

/// Parses a fixed UTC instant.
fn at(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

/// The same fake idempotency secret for inbound and outbound paths.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// The same fake vault keys for inbound and outbound paths.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
}

/// A fake worker invocation, as in the direct handler fixtures.
fn task() -> Claimed {
    Claimed {
        id: 1,
        kind: "messaging.send_due".to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    }
}

/// POSTs a signed fake inbound SMS without OptOutType.
async fn post(pool: &PgPool, now: Timestamp, n: u32, phone: &str, words: &str) {
    assert_eq!(
        text(hooks(pool, now), n, phone, words).await,
        StatusCode::OK
    );
}

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const ASK_HAVA: &str = "+19285550100";

/// Builds the signed inbound route with the fixed test clock.
fn hooks(pool: &PgPool, at: Timestamp) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at)),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: secret(),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

/// Constructs a fake provider message ID.
fn sid(n: u32) -> String {
    format!("SM{n:032}")
}

/// POSTs one inbound text signed by the fake token over `BASE` + the path; the status.
async fn text(h: Arc<Webhooks>, n: u32, from: &str, words: &str) -> StatusCode {
    let sid = sid(n);
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", ASK_HAVA),
        ("Body", words),
    ];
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
    routes(h).oneshot(request).await.expect("answer").status()
}

const DAY: &str = "2026-11-30T17:00:00Z";
const BUSINESS_LINE: &str = "+19285550199";
const MORNING: &str = "2026-12-01T15:00:00Z";

/// Turns Spanish conversations on, unless already on, with a fake review of every template.
async fn spanish_on(db: &mut PgConnection) {
    if spanish_switch(db).await.expect("switch").is_on() {
        return;
    }
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-01".parse().expect("date")),
        reviewer: "FAKE-T590-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-01".parse().expect("date")),
        note_reference: "FAKE-T590-CAMPAIGN".to_owned(),
        sample: "FAKE-T590-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let on = turn_spanish_on(
        db,
        Uuid::from_u128(0x590),
        &records,
        at("2026-11-29T17:00:00Z"),
    )
    .await;
    assert!(on.is_ok(), "switch on");
}

/// Fake carrier stores only recipient, sender and key, never a message body.
#[derive(Clone, Default)]
struct Carrier(Arc<Mutex<Vec<(String, String, String)>>>);

impl SmsAdapter for Carrier {
    /// Records each attempted send with no carrier deduplication.
    async fn send_text(
        &self,
        key: &IdempotencyKey,
        to: &str,
        from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        let mut calls = self.0.lock().expect("lock");
        calls.push((to.to_owned(), from.to_owned(), key.as_str().to_owned()));
        Ok(SentText {
            sid: format!("SM{:032}", calls.len()),
            status: "queued".to_owned(),
        })
    }
}

/// The composition's business consent and vault phone readers (outbox_business_rows.rs).
struct Side;

impl SendChecks for Side {
    /// Uses the real linked-line business consent gate.
    async fn may_text(
        &self,
        db: &mut PgConnection,
        business: Uuid,
        phone: Uuid,
    ) -> Result<bool, askhava_messaging::api::EmailError> {
        may_text(db, business, phone)
            .await
            .map_err(|_| askhava_messaging::api::EmailError::Database)
    }

    /// No job-card acceptance deadline is involved in keyword replies.
    async fn accept_by(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: Timestamp,
    ) -> Result<Option<Timestamp>, EmailError> {
        Ok(None)
    }
}

impl LinePhones for Side {
    /// Reads the actual sealed staff number under the real purpose grant.
    async fn phone(&self, db: &mut PgConnection, line: Uuid) -> Result<SecretString, PhoneUnread> {
        read_staff_phone(db, &vault(), BusinessPurpose::BusinessText, line)
            .await
            .map_err(|_| PhoneUnread::Never)
    }
}

/// The first worker clock reading is the batch snapshot; every later reading is past expiry.
struct BoundaryClock(AtomicUsize);

impl Clock for BoundaryClock {
    /// Deliberately crosses the 15-minute boundary without sleeping.
    fn now(&self) -> Timestamp {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            at("2026-12-01T04:14:59Z")
        } else {
            at("2026-12-01T04:15:01Z")
        }
    }
}

/// Runs the real sender with the business composition and number when requested.
async fn run(pool: &PgPool, carrier: &Carrier, clock: Arc<dyn Clock>, business: bool) {
    let sender = OutboxSender::new(
        (secret(), vault()),
        carrier.clone(),
        (SendingNumber::parse(ASK_HAVA).ok(), None),
        clock,
    )
    .expect("sender");
    if business {
        let sender = sender.with_business((Side, Side), SendingNumber::parse(BUSINESS_LINE).ok());
        run_send_due(pool.clone(), Arc::new(sender), task())
            .await
            .expect("business send due");
    } else {
        run_send_due(pool.clone(), Arc::new(sender), task())
            .await
            .expect("homeowner send due");
    }
}

/// A real business, linked staff number, sealed vault record, consent and open line.
async fn linked(db: &mut PgConnection, phone: &str) -> (Uuid, Uuid) {
    let now = at(DAY);
    let business = create(db, false, now).await.expect("business");
    let owner = add_owner(db, business, Uuid::new_v4(), now)
        .await
        .expect("owner");
    let line: Uuid = sqlx::query_scalar("INSERT INTO businesses.staff_phone (business_id, linked_by, linked_at) VALUES ($1, $2, now()) RETURNING id")
        .bind(business).bind(owner).fetch_one(&mut *db).await.expect("staff line");
    sender_add(db, &vault(), (business, line), phone)
        .await
        .expect("directory");
    store_staff_phone(db, &vault(), line, phone)
        .await
        .expect("sealed staff number");
    record_consent(
        db,
        (business, owner, Some(line)),
        &[ConsentChannel::Text],
        true,
        now,
    )
    .await
    .expect("consent");
    sqlx::query("INSERT INTO messaging.mode_state (audience, texting_on, line_state, launch_channel, actor_id, changed_at) VALUES ('business', true, 'working', 'sms', $1, now())")
        .bind(Uuid::from_u128(0x0a)).execute(db).await.expect("switch");
    assert_ne!(business, line);
    (business, line)
}

/// Checks this exact fake phone's suppression digest(s).
async fn listed(pool: &PgPool, phone: &str, expected: bool) {
    let phone = normalize_phone(phone).expect("fake phone");
    for (_, digest) in vault().blind_index(IndexPurpose::HomeownerPhone, &phone) {
        let n: i64 =
            sqlx::query_scalar("SELECT count(*) FROM messaging.suppression WHERE digest = $1")
                .bind(digest.as_slice())
                .fetch_one(pool)
                .await
                .expect("listing");
        assert_eq!(n, i64::from(expected));
    }
}

/// Returns one queued keyword row's key and normalizes its test fixture creation time.
async fn keyword_key(pool: &PgPool, template: &str) -> String {
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, idempotency_key FROM messaging.outbox WHERE template_id = $1")
            .bind(template)
            .fetch_all(pool)
            .await
            .expect("keyword rows");
    assert_eq!(rows.len(), 1, "one keyword reply");
    sqlx::query("UPDATE messaging.outbox SET created_at = $2 WHERE id = $1")
        .bind(rows[0].0)
        .bind(at(DAY).to_sqlx())
        .execute(pool)
        .await
        .expect("fixture time");
    rows[0].1.clone()
}

/// Delivers a keyword twice with the same MessageSid and runs the real sender twice.
async fn keyword_case(pool: &PgPool, phone: &str, words: &str, template: &str, suppressed: bool) {
    let mut db = pool.acquire().await.expect("connection");
    let _ids = linked(&mut db, phone).await;
    drop(db);
    for _ in 0..2 {
        post(pool, at(DAY), 1, phone, words).await;
    }
    listed(pool, phone, suppressed).await;
    let key = keyword_key(pool, template).await;
    let carrier = Carrier::default();
    for _ in 0..2 {
        run(pool, &carrier, Arc::new(ManualClock::new(at(DAY))), true).await;
    }
    assert_eq!(
        carrier.0.lock().expect("lock").as_slice(),
        &[(phone.to_owned(), BUSINESS_LINE.to_owned(), key)]
    );
}

/// Stores a fake homeowner number, as in outbox.rs.
async fn homeowner(db: &mut PgConnection, phone: &str) -> Uuid {
    let contact = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    store_contact(db, &vault(), &contact)
        .await
        .expect("contact")
}

/// Queues a real outbox row with optional direct reply exemption.
async fn queue(db: &mut PgConnection, contact: Uuid, exemption: Option<Exemption>) -> Uuid {
    let new = NewText {
        template_id: "first_quote",
        subject: &[Uuid::new_v4()],
        recipient: contact,
        relation: Relation::OpenRequest,
        body: "Fake test body",
    };
    match exemption {
        Some(e) => enqueue_exempt(db, &secret(), &new, e).await,
        None => enqueue(db, &secret(), &new).await,
    }
    .expect("queue")
    .0
}

/// Reads the actual outbox status and hold timestamp.
async fn status(pool: &PgPool, id: Uuid) -> (String, Option<Timestamp>) {
    let row: (String, Option<i64>) = sqlx::query_as(
        "SELECT status, extract(epoch FROM not_before)::int8 FROM messaging.outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .expect("outbox status");
    (
        row.0,
        row.1.map(|t| Timestamp::from_second(t).expect("instant")),
    )
}

/// TR-05: app-generated business STOP confirmation goes once to the originating staff line.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_05_business_stop_confirmation(pool: PgPool) {
    keyword_case(&pool, "+19285550101", "STOP.", CONFIRMATION_TEMPLATE, true).await;
}

/// TR-10: a stale direct reply exemption must not survive the batch-to-row clock change.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_10_exemption_expires_during_batch(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let contact = homeowner(&mut db, "+19285550105").await;
    let id = queue(
        &mut db,
        contact,
        Some(Exemption::DirectReply {
            inbound_at: at("2026-12-01T04:00:00Z"),
        }),
    )
    .await;
    drop(db);
    let carrier = Carrier::default();
    run(
        &pool,
        &carrier,
        Arc::new(BoundaryClock(AtomicUsize::new(0))),
        false,
    )
    .await;
    assert!(carrier.0.lock().expect("lock").is_empty());
    assert_eq!(
        status(&pool, id).await,
        ("queued".to_owned(), Some(at(MORNING)))
    );
    run(
        &pool,
        &carrier,
        Arc::new(ManualClock::new(at(MORNING))),
        false,
    )
    .await;
    assert_eq!(carrier.0.lock().expect("lock").len(), 1);
}

/// Queues one business row to staff line `line`, as `business_notices` addresses them (D-2042).
async fn queue_business(db: &mut PgConnection, line: Uuid) -> Uuid {
    let new = NewText {
        template_id: "business_auto_reply",
        subject: &[Uuid::new_v4()],
        recipient: line,
        relation: Relation::Business,
        body: "Fake test body",
    };
    enqueue(db, &secret(), &new).await.expect("business row").0
}

/// TR-11 (D-6240): the claim refuses a row before its `not_before` on every path, the public
/// `send` included (a row past it is the control that does go); the suppression recheck is on the
/// production paths, so a listed staff line's business row is never sent by the outbox sender.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_11_direct_send_cannot_bypass_gates(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let contact = homeowner(&mut db, "+19285550106").await;
    let (held, due) = (
        queue(&mut db, contact, None).await,
        queue(&mut db, contact, None).await,
    );
    for (id, shift) in [(held, "1 day"), (due, "-1 minute")] {
        sqlx::query("UPDATE messaging.outbox SET not_before = now() + $2::interval WHERE id = $1")
            .bind(id)
            .bind(shift)
            .execute(&mut *db)
            .await
            .expect("hold");
    }
    let carrier = Carrier::default();
    let vault = vault();
    let to = || To::Homeowner {
        vault: &vault,
        relation: Relation::OpenRequest,
    };
    let early = send(&mut db, (&secret(), &carrier), held, (to(), ASK_HAVA)).await;
    assert_eq!(early, Ok(None), "a held row is not claimed");
    assert_eq!(status(&pool, held).await.0, "queued");
    let late = send(&mut db, (&secret(), &carrier), due, (to(), ASK_HAVA)).await;
    assert!(matches!(late, Ok(Some(_))), "a row past its hold goes");
    assert_eq!(carrier.0.lock().expect("lock").len(), 1);
    let staff = "+19285550109";
    let (_, line) = linked(&mut db, staff).await;
    let sent = queue_business(&mut db, line).await;
    let business = Carrier::default();
    run(&pool, &business, Arc::new(ManualClock::new(at(DAY))), true).await;
    assert_eq!(
        business.0.lock().expect("lock").len(),
        1,
        "unlisted line control"
    );
    assert_eq!(status(&pool, sent).await.0, "sent");
    suppress(
        &mut db,
        &vault,
        staff,
        (RevokeChannel::Portal, "portal"),
        at(DAY),
    )
    .await
    .expect("suppression");
    let listed = queue_business(&mut db, line).await;
    run(&pool, &business, Arc::new(ManualClock::new(at(DAY))), true).await;
    assert_eq!(
        business.0.lock().expect("lock").len(),
        1,
        "listed line gets nothing"
    );
    assert_ne!(status(&pool, listed).await.0, "sent");
}

/// A quiet-hours rule whose time-zone lookup always fails (D-6192 TR-12's injected fault).
fn zone_fault(_: &AreaCodes, _: &Outgoing<'_>, _: Timestamp) -> Result<Decision, QuietHoursError> {
    Err(QuietHoursError::Zone)
}

/// Runs the real homeowner sender at `now` with the faulty zone lookup.
async fn run_faulty(pool: &PgPool, carrier: &Carrier, now: &str) {
    let clock = Arc::new(ManualClock::new(at(now)));
    let numbers = (SendingNumber::parse(ASK_HAVA).ok(), None);
    let sender = OutboxSender::new((secret(), vault()), carrier.clone(), numbers, clock)
        .expect("sender")
        .with_window(zone_fault);
    run_send_due(pool.clone(), Arc::new(sender), task())
        .await
        .expect("send due");
}

/// TR-12: a transient zone lookup failure holds the row for a retry, in daytime too, and it goes
/// on the retry; an exempt row needs no zone and goes; an unknown area code is still refused.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_12_transient_zone_error_holds(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let contact = homeowner(&mut db, "+19285550107").await;
    let id = queue(&mut db, contact, None).await;
    let unknown = homeowner(&mut db, "+19995550110").await;
    let refused = queue(&mut db, unknown, None).await;
    drop(db);
    let carrier = Carrier::default();
    run_faulty(&pool, &carrier, DAY).await;
    assert!(
        carrier.0.lock().expect("lock").is_empty(),
        "no send on a fault"
    );
    let retry = at(DAY) + jiff::SignedDuration::from_mins(30);
    assert_eq!(status(&pool, id).await, ("queued".to_owned(), Some(retry)));
    run(&pool, &carrier, Arc::new(ManualClock::new(retry)), false).await;
    assert_eq!(
        carrier.0.lock().expect("lock").len(),
        1,
        "sent on the retry"
    );
    assert_eq!(
        status(&pool, refused).await.0,
        "expired",
        "unknown area code"
    );
    let mut db = pool.acquire().await.expect("connection");
    let inbound_at = at(DAY);
    let exempt = queue(
        &mut db,
        contact,
        Some(Exemption::DirectReply { inbound_at }),
    )
    .await;
    drop(db);
    run_faulty(&pool, &carrier, DAY).await;
    assert_eq!(
        status(&pool, exempt).await.0,
        "sent",
        "an exempt row needs no zone"
    );
}

/// Creates a real first-quote event from a Spanish SMS request and a job's first quote move.
async fn spanish_event(pool: &PgPool) -> serde_json::Value {
    let mut db = pool.acquire().await.expect("connection");
    spanish_on(&mut db).await;
    drop(db);
    post(
        pool,
        at(DAY),
        1,
        "+19285550116",
        "Necesito ayuda con una fuga de agua",
    )
    .await;
    let (conversation, language): (Uuid, String) =
        sqlx::query_as("SELECT id, language FROM intake.conversation")
            .fetch_one(pool)
            .await
            .expect("request");
    assert_eq!(language, "es", "fixture request is Spanish");
    let mut db = pool.acquire().await.expect("connection");
    let start = JobStart {
        conversation,
        words: "Necesito ayuda con una fuga de agua",
        emergency: false,
        trade: "plumbing",
        at: at(DAY),
    };
    let job = match begin_job(&mut db, &start).await.expect("job") {
        Opened::Created(job) | Opened::Existing(job) => job,
        _ => panic!("fixture requires a live job"),
    };
    let moved = move_to(
        &mut db,
        job,
        (JobStatus::Intake, JobStatus::Open),
        at(DAY),
        Actor::System,
    )
    .await
    .expect("open");
    assert!(moved.applied().is_some());
    assert!(
        first_quote(&mut db, job, at(DAY))
            .await
            .expect("first quote")
            .applied()
            .is_some()
    );
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 AND payload->>'template' = 'first_quote'")
        .bind(TEXT_KIND).bind(job.to_string()).fetch_one(&mut *db).await.expect("event")
}

/// TR-15: stored Spanish request, then switch off, then first quote uses English.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_15_switch_off_changes_first_quote_language(pool: PgPool) {
    let payload = spanish_event(&pool).await;
    let mut db = pool.acquire().await.expect("connection");
    let now = at("2026-11-30T18:00:00Z");
    turn_spanish_off(&mut db, Uuid::from_u128(0x590), now)
        .await
        .expect("off");
    assert!(!spanish_switch(&mut db).await.expect("switch").is_on());
    let event = parse_job_text(&payload).expect("event");
    let keys = JobTextKeys::new(IdSecret::new(1, secret()).expect("id"), secret(), vault());
    let result = job_text_step(&mut db, &keys, &event, now)
        .await
        .expect("job text");
    assert!(
        matches!(result, JobTextStep::Queued(_)),
        "first quote queued"
    );
    let language: Option<String> = sqlx::query_scalar(
        "SELECT language FROM messaging.outbox WHERE template_id = 'first_quote'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("first quote row");
    assert_eq!(language.as_deref(), Some("en"));
}

/// A Spanish SMS request's job left in Intake, and its queued 24-hour reminder step.
async fn spanish_wait(pool: &PgPool) -> Wait {
    let mut db = pool.acquire().await.expect("connection");
    spanish_on(&mut db).await;
    drop(db);
    post(
        pool,
        at(DAY),
        1,
        "+19285550117",
        "Necesito ayuda con una fuga de agua",
    )
    .await;
    let conversation: Uuid = sqlx::query_scalar("SELECT id FROM intake.conversation")
        .fetch_one(pool)
        .await
        .expect("request");
    let mut db = pool.acquire().await.expect("connection");
    let start = JobStart {
        conversation,
        words: "Necesito ayuda con una fuga de agua",
        emergency: false,
        trade: "plumbing",
        at: at(DAY),
    };
    let job = match begin_job(&mut db, &start).await.expect("job") {
        Opened::Created(job) | Opened::Existing(job) => job,
        _ => panic!("fixture requires a live job"),
    };
    let from: i64 = sqlx::query_scalar(
        "SELECT (payload->>'from')::bigint FROM core.task WHERE kind = $1 AND payload->>'step' = 'remind' AND payload->>'job' = $2",
    )
    .bind(NO_REPLY_KIND)
    .bind(job.to_string())
    .fetch_one(&mut *db)
    .await
    .expect("remind step");
    let from = Timestamp::from_microsecond(from).expect("from");
    Wait {
        job,
        conversation,
        step: NoReply::Remind,
        from,
    }
}

/// TR-15 (TXT-002, TXT-039): `handlers::tell`'s 24-hour reminder to a request stored as Spanish
/// goes out in English once the switch is off (`intake_reminder` is not `spanish_stays_on`).
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_15_switch_off_changes_no_reply_reminder_language(pool: PgPool) {
    let wait = spanish_wait(&pool).await;
    let mut db = pool.acquire().await.expect("connection");
    let now = wait.from + jiff::SignedDuration::from_hours(24);
    turn_spanish_off(&mut db, Uuid::from_u128(0x590), now)
        .await
        .expect("off");
    let sent = no_reply_step(&mut db, &secret(), &wait, now)
        .await
        .expect("remind")
        .expect("the reminder is queued");
    let body: String = sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE id = $1")
        .bind(sent.outbox_id)
        .fetch_one(&mut *db)
        .await
        .expect("body");
    let number = job_number(&mut db, wait.job)
        .await
        .expect("number")
        .to_string();
    let values = [("job", number.as_str())];
    let english = render(REMINDER_TEMPLATE, Language::En, false, &values).expect("en");
    let spanish = render(REMINDER_TEMPLATE, Language::Es, true, &values).expect("es");
    assert_ne!(english.body, spanish.body, "the two templates differ");
    assert_eq!(body, english.body, "English once the switch is off");
}

/// TR-16: business HELP without provider reply reaches the originating unlisted line once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_16_business_help_reply(pool: PgPool) {
    keyword_case(&pool, "+19285550108", "HELP", HELP_TEMPLATE, false).await;
}

/// QH-001, QH-004, L-2229: force the worker to wait inside the claim, after
/// the initial window and phone checks. Advance only once it is blocked.
async fn cross_during_claim(
    pool: &PgPool,
    before: &str,
    after: &str,
    exemption: Option<Exemption>,
) {
    let mut gate = pool.begin().await.expect("gate");
    let contact = homeowner(&mut gate, "+19285550109").await;
    let id = queue(&mut gate, contact, exemption).await;
    gate.commit().await.expect("publish text");
    let mut gate = pool.begin().await.expect("claim gate");
    let pid: i32 = sqlx::query_scalar(
        "SELECT pg_backend_pid() FROM messaging.outbox WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_one(&mut *gate)
    .await
    .expect("lock row");
    let clock = Arc::new(ManualClock::new(at(before)));
    let carrier = Carrier::default();
    let advance = async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted AND $1 = ANY(pg_blocking_pids(pid)))",
            )
            .bind(pid)
            .fetch_one(&mut *gate)
            .await
            .expect("observe worker");
            if waiting {
                break;
            }
            tokio::task::yield_now().await;
        }
        clock.set(at(after));
        gate.commit().await.expect("release claim");
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(run(pool, &carrier, clock.clone(), false), advance);
    })
    .await
    .expect("worker crossed boundary");
    assert!(carrier.0.lock().expect("lock").is_empty());
    assert_eq!(
        status(pool, id).await,
        ("queued".to_owned(), Some(at(MORNING)))
    );
    clock.set(at(MORNING));
    run(pool, &carrier, clock, false).await;
    assert_eq!(carrier.0.lock().expect("lock").len(), 1);
    assert_eq!(status(pool, id).await.0, "sent");
}

/// TD-QH-01: local 20:00 closes the ordinary window.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ordinary_text_rechecks_at_handoff(pool: PgPool) {
    cross_during_claim(&pool, "2026-12-01T02:59:59Z", "2026-12-01T03:00:00Z", None).await;
}

/// TD-QH-01: a direct reply's exemption can expire while the claim waits.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn direct_reply_rechecks_at_handoff(pool: PgPool) {
    let reply = Exemption::DirectReply {
        inbound_at: at("2026-12-01T04:00:00Z"),
    };
    cross_during_claim(
        &pool,
        "2026-12-01T04:14:59Z",
        "2026-12-01T04:15:00Z",
        Some(reply),
    )
    .await;
}
