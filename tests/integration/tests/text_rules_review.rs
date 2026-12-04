//! T922 — TD-CON-04, TD-CON-05, TD-CON-20, TD-TXT-03; D-6192; fake data only.
//! Real signed inbound route and real outbox sender; no external carrier.
//! TR-03 and TR-14 pin the D-6192 rulings, not the original review recommendations.
//! Requirements: CON-005 (consent first), CON-010 and CON-011 (phrase opt-outs), CON-035 (one
//! suppression list), TXT-039 (English consent while a lone word reads English); D-6216 to D-6218.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use askhava_core::api::{Claimed, Clock, Environment, ManualClock};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_messaging::api::{OutboxSender, SendingNumber, run_send_due};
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

use askhava_intake::api::rules::{SAFETY_TEMPLATE, consent_template};
use askhava_intake::api::{
    JobStart, Opened, ZIP_QUESTION_TEMPLATE, begin_job, name_address_open, paused_by_homeowner,
};
use askhava_jobs::api::current;
use askhava_messaging::api::{
    SpanishRecords, spanish_switch, spanish_template_versions, turn_spanish_on,
};
use askhava_privacy::api::{IndexPurpose, normalize_phone};
use jiff::SignedDuration;
use std::collections::HashMap;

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
const NIGHT: &str = "2026-12-01T05:00:00Z";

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

/// Asserts that this specific number is listed (or not) under each vault key.
async fn listed(pool: &PgPool, phone: &str, expected: bool) {
    let phone = normalize_phone(phone).expect("fake phone");
    for (_, digest) in vault().blind_index(IndexPurpose::HomeownerPhone, &phone) {
        let n: i64 =
            sqlx::query_scalar("SELECT count(*) FROM messaging.suppression WHERE digest = $1")
                .bind(digest.as_slice())
                .fetch_one(pool)
                .await
                .expect("listing");
        assert_eq!(n, i64::from(expected), "suppression");
    }
}

/// Finds the only open request and its contact in this fresh fixture.
async fn request(pool: &PgPool) -> (Uuid, Uuid) {
    sqlx::query_as("SELECT c.id, h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE c.closed_at IS NULL")
        .fetch_one(pool)
        .await
        .expect("open request")
}

/// Counts only address acceptance markers, not raw words.
async fn addresses(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE question_id = 'address_contact'",
    )
    .fetch_one(pool)
    .await
    .expect("address markers")
}

/// Opens the name/address question using the close_by_text.rs fixture marker.
async fn open_address(pool: &PgPool, conversation: Uuid, now: Timestamp) {
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, 'name_address_asked', 'asked', to_timestamp($2))")
        .bind(conversation)
        .bind(now.as_second() as f64)
        .execute(pool)
        .await
        .expect("ask marker");
}

/// A carrier call identified only by template, with its acceptance flag.
#[derive(Clone)]
struct Carrier {
    keys: Arc<HashMap<String, String>>,
    calls: Arc<Mutex<Vec<(String, bool)>>>,
    refuse_consent: bool,
}

impl SmsAdapter for Carrier {
    /// Refuses only the first consent attempt when configured; never records a body.
    async fn send_text(
        &self,
        key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        let template = self.keys.get(key.as_str()).expect("known outbox key");
        let mut calls = self.calls.lock().expect("lock");
        let refuse = self.refuse_consent
            && template == consent_template(false)
            && !calls.iter().any(|(t, _)| t == template);
        calls.push((template.clone(), !refuse));
        if refuse {
            return Err(AdapterError::Vendor {
                status: 400,
                code: None,
            });
        }
        Ok(SentText {
            sid: format!("SM{:032}", calls.len()),
            status: "queued".to_owned(),
        })
    }
}

/// Reads the actual queued keys, rather than comparing or printing message bodies.
async fn carrier(pool: &PgPool, refuse_consent: bool) -> Carrier {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT idempotency_key, template_id FROM messaging.outbox")
            .fetch_all(pool)
            .await
            .expect("outbox keys");
    Carrier {
        keys: Arc::new(rows.into_iter().collect()),
        calls: Arc::default(),
        refuse_consent,
    }
}

/// Runs the real sender on a controlled clock (no sleeping).
async fn send_due(pool: &PgPool, carrier: &Carrier, now: Timestamp) {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(now));
    let sender = OutboxSender::new(
        (secret(), vault()),
        carrier.clone(),
        (SendingNumber::parse(ASK_HAVA).ok(), None),
        clock,
    )
    .expect("sender");
    run_send_due(pool.clone(), Arc::new(sender), task())
        .await
        .expect("send due");
}

/// Returns template/acceptance pairs without message content.
fn calls(carrier: &Carrier) -> Vec<(String, bool)> {
    carrier.calls.lock().expect("lock").clone()
}

/// Opens a real first SMS conversation through the signed route.
async fn first(pool: &PgPool, phone: &str, now: Timestamp) {
    post(pool, now, 1, phone, "I need a plumber").await;
}

/// TR-01: the zero-width character must not erase the revocation; ordinary text is a control.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_01_zero_width_optout(pool: PgPool) {
    let now = at(DAY);
    post(&pool, now, 1, "+19285550110", "stop\u{200b}texting me").await;
    post(&pool, now, 2, "+19285550111", "I need a plumber").await;
    listed(&pool, "+19285550111", false).await;
    listed(&pool, "+19285550110", true).await;
}

/// TR-02: revocation wins over an open address question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_02_optout_wins_over_address(pool: PgPool) {
    let now = at(DAY);
    let phone = "+19285550112";
    first(&pool, phone, now).await;
    let (id, contact) = request(&pool).await;
    open_address(&pool, id, now).await;
    let mut db = pool.acquire().await.expect("connection");
    assert!(name_address_open(&mut db, contact).await.expect("open"));
    drop(db);
    assert!(askhava_intake::api::reads_as_address(
        "Stop texting me 12 Test St"
    ));
    post(
        &pool,
        now + SignedDuration::from_secs(1),
        2,
        phone,
        "Stop texting me 12 Test St",
    )
    .await;
    listed(&pool, phone, true).await;
    assert_eq!(addresses(&pool).await, 0, "no address acceptance");
}

/// TR-03 PIN: D-6192 deliberately keeps this broad phrase an opt-out.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_03_broad_phrase_stays_optout(pool: PgPool) {
    let phone = "+19285550113";
    post(
        &pool,
        at(DAY),
        1,
        phone,
        "Can you stop sending water into my yard?",
    )
    .await;
    listed(&pool, phone, true).await;
}

/// TR-06: tied transaction timestamps must not allow ZIP before carrier-accepted consent.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_06_consent_before_zip(pool: PgPool) {
    first(&pool, "+19285550102", at(DAY)).await;
    // Reverse physical order for tied timestamps without changing any row values.
    // This exposes the otherwise planner-dependent ORDER BY created_at tie.
    sqlx::query("CREATE INDEX tr06_reverse ON messaging.outbox (created_at, template_id DESC)")
        .execute(&pool)
        .await
        .expect("test-only index");
    sqlx::query("CLUSTER messaging.outbox USING tr06_reverse")
        .execute(&pool)
        .await
        .expect("reverse tied rows");
    let carrier = carrier(&pool, false).await;
    send_due(&pool, &carrier, at(DAY)).await;
    // A fix may defer the dependent row to the next batch.
    send_due(&pool, &carrier, at(DAY) + SignedDuration::from_secs(60)).await;
    assert_eq!(
        calls(&carrier),
        vec![
            (consent_template(false).to_owned(), true),
            (ZIP_QUESTION_TEMPLATE.to_owned(), true)
        ]
    );
}

/// TR-07: a definite refusal must hold every ordinary reply until consent is accepted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_07_refused_consent_blocks_zip(pool: PgPool) {
    let now = at(DAY);
    first(&pool, "+19285550103", now).await;
    let carrier = carrier(&pool, true).await;
    send_due(&pool, &carrier, now).await;
    send_due(&pool, &carrier, now + SignedDuration::from_secs(60)).await;
    assert_eq!(
        calls(&carrier),
        vec![(consent_template(false).to_owned(), false)]
    );
    send_due(&pool, &carrier, now + SignedDuration::from_mins(10)).await;
    send_due(&pool, &carrier, now + SignedDuration::from_mins(11)).await;
    assert_eq!(
        calls(&carrier),
        vec![
            (consent_template(false).to_owned(), false),
            (consent_template(false).to_owned(), true),
            (ZIP_QUESTION_TEMPLATE.to_owned(), true)
        ]
    );
}

/// TR-08: a fresh night emergency gets the 911 text then full consent in the same reply window.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_08_night_safety_then_consent(pool: PgPool) {
    let now = at(NIGHT);
    post(&pool, now, 1, "+19285550104", "There is a fire in my house").await;
    let carrier = carrier(&pool, false).await;
    send_due(&pool, &carrier, now).await;
    send_due(&pool, &carrier, now + SignedDuration::from_secs(60)).await;
    assert_eq!(
        calls(&carrier),
        vec![
            (SAFETY_TEMPLATE.to_owned(), true),
            (consent_template(false).to_owned(), true)
        ]
    );
}

/// TR-13: normalized sole CANCEL both opts out and pauses the job without closing it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_13_spaced_cancel_pauses_job(pool: PgPool) {
    let now = at(DAY);
    let phone = "+19285550114";
    first(&pool, phone, now).await;
    let (conversation, _) = request(&pool).await;
    let mut db = pool.acquire().await.expect("connection");
    let start = JobStart {
        conversation,
        words: "I need a plumber",
        emergency: false,
        trade: "plumbing",
        at: now,
    };
    let job = match begin_job(&mut db, &start).await.expect("job") {
        Opened::Created(job) | Opened::Existing(job) => job,
        _ => panic!("fixture requires a live job"),
    };
    let before = current(&mut db, job).await.expect("job").status;
    drop(db);
    post(
        &pool,
        now + SignedDuration::from_secs(1),
        2,
        phone,
        "C A N C E L",
    )
    .await;
    listed(&pool, phone, true).await;
    let mut db = pool.acquire().await.expect("connection");
    assert_eq!(current(&mut db, job).await.expect("job").status, before);
    assert!(paused_by_homeowner(&mut db, job).await.expect("pause"));
}

/// TR-14 PIN: a lone Hola still selects English consent with the persisted Spanish switch on.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_14_lone_hola_keeps_english_consent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    spanish_on(&mut db).await;
    drop(db);
    post(&pool, at(DAY), 1, "+19285550115", "Hola").await;
    let lang: String = sqlx::query_scalar("SELECT language FROM intake.conversation")
        .fetch_one(&pool)
        .await
        .expect("request language");
    assert_eq!(lang, "en");
    let language: Option<String> =
        sqlx::query_scalar("SELECT language FROM messaging.outbox WHERE template_id = $1")
            .bind(consent_template(false))
            .fetch_one(&pool)
            .await
            .expect("consent row");
    assert_eq!(language.as_deref(), Some("en"));
    post(
        &pool,
        at(DAY),
        2,
        "+19285550117",
        "Necesito ayuda con una fuga de agua",
    )
    .await;
    let spanish: i64 =
        sqlx::query_scalar("SELECT count(*) FROM intake.conversation WHERE language = 'es'")
            .fetch_one(&pool)
            .await
            .expect("Spanish control");
    assert_eq!(spanish, 1, "the enabled switch actually permits Spanish");
}

/// TR-13 boundary: only the sole word pauses; the spaced word inside a request does not, and
/// `messaging`'s consent-first list names exactly `intake`'s two consent templates (D-6218).
#[test]
fn tr_13_spaced_cancel_boundary_and_consent_templates() {
    assert!(askhava_intake::api::sole_cancel("C A N C E L"));
    assert!(askhava_intake::api::sole_cancel("c-a-n-c-e-l-a-r!"));
    assert!(!askhava_intake::api::sole_cancel("C A N C E L my request"));
    assert!(!askhava_intake::api::sole_cancel(
        "please cancel my request"
    ));
    let intake = [
        askhava_intake::api::rules::CONSENT_TEMPLATE,
        askhava_intake::api::rules::CONSENT_CALL_TEMPLATE,
    ];
    assert_eq!(askhava_messaging::api::CONSENT_TEMPLATES, intake);
}

/// TR-07 boundary: a refused consent text never holds the 911 text queued with it, which goes at
/// once while the consent text waits for its retry (INT-004, CON-001).
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn tr_07_refused_consent_never_holds_the_911_text(pool: PgPool) {
    let now = at(DAY);
    post(&pool, now, 1, "+19285550105", "There is a fire in my house").await;
    let carrier = carrier(&pool, true).await;
    send_due(&pool, &carrier, now).await;
    let safety = (SAFETY_TEMPLATE.to_owned(), true);
    let refused = (consent_template(false).to_owned(), false);
    assert_eq!(calls(&carrier), vec![safety, refused]);
}
