//! T924; TD-PICK-10, TD-PRIV-30, TD-INT-11; D-6194; fake data only.
//! Real SMS/chat intake, vault address/read-back, verified paid release and request spans.
use axum::http::Request;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, Charge, Delivery, IdempotencyKey, IntentMetadata, MaskedPool, PaymentIntent,
    PaymentsAdapter, TwilioConfig, WebhookVendor, verify_webhook,
};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, Handled, IntakeError, RawReply, Reply,
    TextIn, chat_contact, chat_message, chat_raw_message, check_code, receive_raw_reply, send_code,
    start_chat,
};
use laftly_jobs::api::{JobStatus, move_to};
use laftly_messaging::api::Language;
use laftly_ops::api::Actor;
use laftly_payments::api::{Releasable, StripeAccount, VerifiedStripeEvent, paid_release};
use laftly_picks::api::Released;
use laftly_privacy::api::{
    Field, NewContact, Purpose, Reader, Vault, grant_for, read_contact, read_for_readback,
    store_contact,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sha2::Sha256;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tracing::field::{Field as LogField, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};
/// The existing composition root, compiled in place as in problem_complaint.rs.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only selected composition entry points are used")]
mod server;
use server::*;

const RIGHT: &str = "246810";

/// The fake code step: the right code is [`RIGHT`]; every call is counted.
#[derive(Default)]
struct FakeVerify {
    sends: AtomicUsize,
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
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Ok(code == RIGHT)
    }
}

/// Test fixture or assertion helper.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Test fixture or assertion helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Test fixture or assertion helper.
fn at(minute: i64) -> Timestamp {
    static START: std::sync::OnceLock<Timestamp> = std::sync::OnceLock::new();
    let start = *START.get_or_init(Timestamp::now);
    start + jiff::SignedDuration::from_mins(minute)
}

/// Test fixture or assertion helper.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Test fixture or assertion helper.
fn number(n: &str) -> SecretString {
    SecretString::from(n.to_owned())
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

/// Test fixture or assertion helper.
fn chat(settings: Settings, language: Language) -> ChatSettings {
    ChatSettings {
        language,
        settings,
        ip: None,
    }
}

/// Test fixture or assertion helper.
fn said(id: u128, words: &str, minute: i64) -> ChatIn<'_> {
    ChatIn {
        message_id: Uuid::from_u128(id),
        words,
        received_at: at(minute),
    }
}

/// Starts chat `k`, sends one message, the code to [`phone`]`(k)` and checks `code`.
async fn verify(
    db: &mut PgConnection,
    fake: &FakeVerify,
    k: u8,
    code: &str,
    s: ChatSettings,
) -> Checked {
    let (secret, vault) = (secret(), vault());
    start_chat(db, &key(k), Some("Flyer-7"), at(0))
        .await
        .expect("start");
    let first = said(u128::from(k), "my sink leaks", 1);
    chat_message(db, &secret, &key(k), &first, s.settings)
        .await
        .expect("message");
    send_code(db, (&vault, fake), &key(k), &number(&phone(k)), at(2))
        .await
        .expect("send");
    let typed = (&number(&phone(k)), code);
    check_code(db, (&secret, &vault, fake), &key(k), typed, (s, at(3)))
        .await
        .expect("check")
}

/// Test fixture or assertion helper.
fn text(contact: Uuid, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(contact.as_u128() ^ (0x572_0000 + minute.unsigned_abs() as u128)),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: words.contains("gas"),
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// A fake vault contact holding only a fake phone, as the inbound route finds or makes it.
async fn contact(db: &mut PgConnection, phone: &str) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// The reply to `msg` through the route's entry.
async fn try_reply(db: &mut PgConnection, msg: &TextIn<'_>) -> Result<Reply, IntakeError> {
    let raw = SecretString::from(msg.inbound.words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    receive_raw_reply(db, &secret(), (msg, keys), (Settings::default(), &[])).await
}

/// Test fixture or assertion helper.
async fn reply(db: &mut PgConnection, msg: &TextIn<'_>) -> Reply {
    try_reply(db, msg).await.expect("reply")
}

/// Test fixture or assertion helper.
fn handled(reply: Reply) -> Handled {
    match reply {
        Reply::Handled(handled) => handled,
        other => panic!("handled after its screen, got {other:?}"),
    }
}

/// A request opened by a first text; its ID.
async fn request(db: &mut PgConnection, who: Uuid, minute: i64) -> Uuid {
    let first = text(who, "my kitchen sink is leaking under the cabinet", minute);
    handled(reply(db, &first).await)
        .conversation
        .expect("request")
}

/// Marks the name-and-address question asked in request `id`.
async fn ask_name_address(db: &mut PgConnection, id: Uuid, minute: i64) {
    sqlx::query(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
         VALUES ($1, 'name_address_asked', 'asked', to_timestamp($2))",
    )
    .bind(id)
    .bind(at(minute).as_second() as f64)
    .execute(&mut *db)
    .await
    .expect("ask");
}

const PICK: Uuid = Uuid::from_u128(0x332_0042);
const INTENT: &str = "pi_FakeT332";
const WEBHOOK_SECRET: &str = "whsec_fake_t332_not_a_real_secret";
const NOW: i64 = 1_794_100_000;

/// A scripted Stripe: fetches take the next answer (`"down"`: unreachable); refunds are counted.
struct FakeStripe {
    fetches: Mutex<VecDeque<&'static str>>,
    refunds: Mutex<u32>,
}

/// Creates a scripted Stripe stand-in.
fn fake(fetches: &[&'static str]) -> FakeStripe {
    FakeStripe {
        fetches: Mutex::new(fetches.iter().copied().collect()),
        refunds: Mutex::new(0),
    }
}

impl PaymentsAdapter for FakeStripe {
    /// No customer creation in this vector.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }

    /// No charge creation in this vector.
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("nothing is charged here")
    }

    /// Returns the scripted verified success.
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        assert_eq!(id, INTENT);
        let status = self
            .fetches
            .lock()
            .expect("lock")
            .pop_front()
            .expect("scripted");
        if status == "down" {
            return Err(AdapterError::NotSent);
        }
        Ok(PaymentIntent {
            id: INTENT.to_owned(),
            status: status.to_owned(),
            amount: 7500,
            currency: "usd".to_owned(),
            customer: "cus_FakeT332".to_owned(),
            metadata: IntentMetadata {
                pick_id: PICK.to_string(),
            },
            livemode: Some(false),
            latest_charge: (status == "succeeded").then(|| "ch_FakeT332".to_owned()),
        })
    }

    /// Counts fake refunds.
    async fn create_refund(
        &self,
        _: &IdempotencyKey,
        intent: &str,
    ) -> Result<String, AdapterError> {
        assert_eq!(intent, INTENT);
        *self.refunds.lock().expect("lock") += 1;
        Ok("re_FakeT332".to_owned())
    }
}

/// The fake Stripe account.
fn account() -> StripeAccount {
    StripeAccount {
        live: false,
        account: "acct_testfake".to_owned(),
    }
}

/// A signature-checked `payment_intent.succeeded` for the pick's own intent.
fn succeeded() -> VerifiedStripeEvent {
    let body = json!({"id": "evt_FakeT332", "type": "payment_intent.succeeded", "livemode": false,
        "data": {"object": {"id": INTENT, "object": "payment_intent"}}})
    .to_string();
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(WEBHOOK_SECRET.as_bytes()).expect("key");
    mac.update(format!("{NOW}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let header = format!("t={NOW},v1={sig}");
    let headers = [("Stripe-Signature", header.as_str())];
    let delivery = Delivery {
        url: "https://hooks.example.test/webhooks/stripe",
        body: body.as_bytes(),
        headers: &headers,
    };
    let secret = SecretString::from(WEBHOOK_SECRET.to_owned());
    let hook = verify_webhook(WebhookVendor::Stripe, &secret, delivery, NOW).expect("signed");
    VerifiedStripeEvent::from_webhook(&hook).expect("event")
}

/// A recorded payment intent and pending charge attempt, as in late_success_ended.rs.
async fn cleared(pool: &PgPool, job: Uuid, business: Uuid) -> Releasable {
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, 'cus_FakeT332')")
        .bind(business).execute(pool).await.expect("customer");
    sqlx::query("INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, stripe_intent_id, emergency, created_at) VALUES ($1,$2,$3,7500,$4,false,to_timestamp($5 - 18000))")
        .bind(PICK).bind(business).bind(job).bind(INTENT).bind(NOW).execute(pool).await.expect("intent");
    sqlx::query("INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at) VALUES ($1,1,$2,'sent',to_timestamp($3 - 18000))")
        .bind(PICK).bind(business).bind(NOW).execute(pool).await.expect("attempt");
    paid_release(
        pool,
        &fake(&["succeeded"]),
        &account(),
        &succeeded(),
        PICK,
        stamp(),
    )
    .await
    .expect("verified payment")
}

/// The manual release time.
fn stamp() -> Timestamp {
    Timestamp::from_second(NOW).expect("time")
}

/// Connected job and paid pick, seeded as in release_fraud_race.rs.
async fn paid_job(pool: &PgPool, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("connection");
    let job = laftly_jobs::api::create(&mut db, stamp(), false, Actor::System)
        .await
        .expect("job");
    let path = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    for pair in path.windows(2) {
        let moved = move_to(&mut db, job, (pair[0], pair[1]), stamp(), Actor::System)
            .await
            .expect("move");
        assert!(moved.applied().is_some());
    }
    sqlx::query("INSERT INTO picks.pick (id, job_id, business_id, quote_number, channel, status, picked_at) VALUES ($1,$2,$3,1,'page','paid',to_timestamp($4))")
        .bind(PICK).bind(job).bind(business).bind(NOW).execute(&mut *db).await.expect("pick");
    job
}
/// A masked pool of one fake number.
fn masked() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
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
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = laftly_core::api::Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

/// Every log line's message and fields, for the test's thread.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

struct Line<'a>(&'a mut String);

impl Visit for Line<'_> {
    fn record_debug(&mut self, field: &LogField, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl Subscriber for Lines {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, span: &Attributes<'_>) -> Id {
        let mut line = String::new();
        span.record(&mut Line(&mut line));
        self.0.lock().expect("lines").push(line);
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, values: &Record<'_>) {
        let mut line = String::new();
        values.record(&mut Line(&mut line));
        self.0.lock().expect("lines").push(line);
    }
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut line = String::new();
        event.record(&mut Line(&mut line));
        self.0.lock().expect("lines").push(line);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// The stored address, opened by the registered messaging grant; never printed.
async fn address(db: &mut PgConnection, who: Uuid) -> Option<String> {
    let details = read_contact(
        db,
        &vault(),
        (Reader::Messaging, Purpose::Send),
        who,
        &[Field::Address],
    )
    .await
    .expect("address read");
    details.address.map(|s| s.expose_secret().to_owned())
}

/// Fake callback spellings, each independent of the actual contact phone.
const CALLBACKS: [&str; 6] = [
    "928-555-0142",
    "9285550142",
    "928.555.0142",
    "(928) 555-0142",
    "928 555 0142",
    "555-0142",
];

/// Rejecting or stripping a callback is allowed; if stored, retain the house/street and no callback.
fn safe_address(got: Option<&str>, callback: &str) {
    if let Some(got) = got {
        assert!(!got.contains(callback), "callback survived address intake");
        assert!(got.starts_with("12 Test St"), "legitimate address was lost");
        assert!(
            !got.chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
                .contains("5550142"),
            "normalized callback survived"
        );
    }
}

/// V03: real SMS name/address reply with each phone spelling, plus ZIP/unit/house controls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v03_sms_callback_not_sealed(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    for (n, callback) in CALLBACKS.iter().enumerate() {
        let phone = format!("+192855501{:02}", n + 60);
        let who = contact(&mut db, &phone).await;
        let id = request(&mut db, who, 0).await;
        ask_name_address(&mut db, id, 1).await;
        let words = format!("Zelda 12 Test St call {callback}");
        let _answer = reply(&mut db, &text(who, &words, 2)).await;
        let got = address(&mut db, who).await;
        safe_address(got.as_deref(), callback);
    }
    let who = contact(&mut db, "+19285550189").await;
    let id = request(&mut db, who, 0).await;
    ask_name_address(&mut db, id, 1).await;
    let _answer = reply(&mut db, &text(who, "Zelda 12 Test St Unit 12 86403", 2)).await;
    assert!(
        address(&mut db, who).await.as_deref() == Some("12 Test St Unit 12 86403"),
        "address control failed"
    );
}

/// V03: verified web chat drives the actual chat raw-reply entry, not just the splitter.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v03_chat_callback_not_sealed(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    for (n, callback) in CALLBACKS.iter().enumerate() {
        let k = u8::try_from(n + 70).expect("case");
        let checked = verify(
            &mut db,
            &FakeVerify::default(),
            k,
            RIGHT,
            chat(Settings::default(), Language::En),
        )
        .await;
        let Checked::Verified(id, _) = checked else {
            panic!("chat not verified")
        };
        let who = chat_contact(&mut db, &key(k))
            .await
            .expect("contact")
            .expect("verified contact");
        ask_name_address(&mut db, id, 4).await;
        let words = format!("Zelda 12 Test St call {callback}");
        let raw = SecretString::from(words.clone());
        let msg = said(u128::from(k) + 1000, &words, 5);
        let keys = RawReply {
            raw: &raw,
            vault: &vault(),
        };
        chat_raw_message(
            &mut db,
            (&secret(), &key(k)),
            (&msg, (keys, &[])),
            Settings::default(),
        )
        .await
        .expect("chat reply");
        safe_address(address(&mut db, who).await.as_deref(), callback);
    }
}

/// V03: a legacy stored address whose first comma follows the callback cannot be spoken.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v03_readback_legacy_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let who = store_contact(
        &mut db,
        &vault(),
        &NewContact {
            name: Some("Zelda".into()),
            phone: Some("+19285550177".into()),
            address: Some("12 Test St call 928-555-0142, Test City AZ 86403".into()),
            ..NewContact::default()
        },
    )
    .await
    .expect("contact");
    let read = read_for_readback(&mut db, &vault(), who)
        .await
        .expect("readback");
    assert!(read.first_name().is_some());
    let street = read.street().map(ExposeSecret::expose_secret);
    safe_address(street, "928-555-0142");
}

/// V03: paid release of a clean address still shows only the allowed first name and street.
/// The proof comes from the existing server singleton, using a signed, verified payment event.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v03_paid_release_clean_control(pool: PgPool) {
    paid_address(&pool, "Zelda 12 Test St", false).await;
}

/// V03: callback supplied through SMS must not appear at the real paid-release sink.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v03_paid_release_callback(pool: PgPool) {
    paid_address(&pool, "Zelda 12 Test St call 928-555-0142", true).await;
}

/// Records the conversation's answer naming the paid job, so the release finds its homeowner.
async fn name_job(pool: &PgPool, conversation: Uuid, job: Uuid) {
    let mut db = pool.acquire().await.expect("connection");
    let code = job.simple().to_string();
    let answer = laftly_intake::api::Answer {
        conversation,
        question: "job.plumbing.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::new_v4(), at(3)),
    };
    laftly_intake::api::record_answer(&mut db, &answer)
        .await
        .expect("job named");
    link_job(&mut db, answer.conversation, job).await;
}

/// Mirror intake's set_first_job for this pre-created integration fixture.
async fn link_job(db: &mut sqlx::PgConnection, conversation: Uuid, job: Uuid) {
    sqlx::query("UPDATE intake.conversation SET job_id = COALESCE(job_id, $2) WHERE id = $1")
        .bind(conversation)
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("first job");
    sqlx::query(
        "INSERT INTO intake.request_job (conversation_id, job_id, opened_at) \
         SELECT $1, $2, COALESCE((SELECT max(answered_at) FROM intake.intake_answer \
         WHERE conversation_id = $1 AND question_id LIKE 'job.%' AND choice = $3), now()) \
         ON CONFLICT (conversation_id, job_id) DO NOTHING",
    )
    .bind(conversation)
    .bind(job)
    .bind(job.simple().to_string())
    .execute(db)
    .await
    .expect("request job");
}

/// Takes the real SMS answer then releases the contact via the real paid proof and release API.
async fn paid_address(pool: &PgPool, words: &str, may_reject: bool) {
    let mut db = pool.acquire().await.expect("connection");
    let who = contact(&mut db, "+19285550190").await;
    let id = request(&mut db, who, 0).await;
    ask_name_address(&mut db, id, 1).await;
    let _answer = reply(&mut db, &text(who, words, 2)).await;
    let stored = address(&mut db, who).await;
    let business = laftly_businesses::api::create(&mut db, false, stamp())
        .await
        .expect("business");
    drop(db);
    let job = paid_job(pool, business).await;
    name_job(pool, id, job).await;
    let sink = release_sink::PickReleaser::new(
        pool.clone(),
        vault(),
        masked(),
        Arc::new(laftly_core::api::ManualClock::new(stamp())),
    );
    let answer = sink
        .settle_and_release(cleared(pool, job, business).await)
        .await
        .expect("release");
    if may_reject && stored.is_none() {
        // Intake rejected: do not require a release of an address that was never supplied.
        if let Released::Shown(view) = answer {
            assert!(view.address().is_none(), "unexpected address");
        }
        return;
    }
    let Released::Shown(view) = answer else {
        panic!("paid release not shown")
    };
    assert!(
        view.first_name()
            .is_some_and(|s| s.expose_secret() == "Zelda")
    );
    let got = view.address().map(ExposeSecret::expose_secret);
    assert!(got.is_some(), "missing legitimate street");
    safe_address(got, "928-555-0142");
}

/// Capture the real request span's fields, without needing a tracing-subscriber dev dependency.
fn span_fields(id: &str) -> String {
    let capture = Lines::default();
    tracing::subscriber::with_default(capture.clone(), || {
        let req = Request::get("/")
            .header("x-request-id", id)
            .body(())
            .expect("request");
        let span = laftly_core::api::request_span(&req);
        let _entered = span.enter();
        tracing::info!("handled");
    });
    capture.0.lock().expect("capture").join("\n")
}

/// V10: phone-shaped, numeric-only and letter-plus-seven-digit IDs are invalid.
#[test]
fn v10_request_id_phone_shapes() {
    for id in [
        "928-555-0142",
        "9285550142",
        "555-0142",
        "42",
        "req-1234567",
    ] {
        let text = span_fields(id);
        assert!(
            text.contains("request_id=\"invalid\""),
            "unsafe ID was not rejected"
        );
        assert!(
            !text.contains(&format!("request_id=\"{id}\"")),
            "unsafe ID reached span"
        );
    }
}

/// V10: short letter-bearing IDs with fewer than seven digits remain usable.
#[test]
fn v10_request_id_control() {
    for id in ["req-42", "req-123456"] {
        assert!(span_fields(id).contains(&format!("request_id=\"{id}\"")));
    }
}

/// V11: the registered release grant refuses the withdrawn on-site contact (D-440). No test mints
/// a `ReleaseProof` (D-1894); with `v03_paid_release_clean_control` showing the real release read
/// still works, this meets V11 (D-6222).
#[test]
fn v11_onsite_release_refused() {
    assert!(grant_for(Reader::Picks, Purpose::Release, &[Field::OnsiteContact]).is_none());
    assert!(
        grant_for(
            Reader::Picks,
            Purpose::Release,
            &[Field::Name, Field::Address]
        )
        .is_some()
    );
    assert!(grant_for(Reader::Picks, Purpose::Release, &[Field::Phone]).is_none());
}

/// V03: callback-bearing addresses are rejected, ordinary ZIP/unit/house controls survive.
#[test]
fn v03_splitter_callback_controls() {
    use laftly_intake::api::rules::split_name_address;
    for raw in [
        "Zelda 12 Test St call (928) 555.0142",
        "Zelda 12 Test St 928-555-0142 / 555-0143",
        "Zelda 9285550142 12 Test St",
        "Zelda 12 Test St 555-0142",
        "Zelda 12 Test St Apt 4 555-0142",
        "Zelda 12 Test St Unit 12 555-0142",
        "Zelda 555-0142 12 Test St",
    ] {
        assert!(split_name_address(raw).is_none());
    }
    for address in [
        "12 Test St Unit 12 86403",
        "12345 Test St",
        "12 Test St AZ 86403-1234",
        "12 Test St Apt 12 86403-1234",
        "12 Test St Unit 5 86403-1234",
    ] {
        let raw = format!("Zelda {address}");
        assert_eq!(
            split_name_address(&raw),
            Some(("Zelda".to_owned(), address.to_owned()))
        );
    }
}

/// V03 boundaries (D-6385): the nearest phone and the nearest address on each side of the rule.
#[test]
fn v03_phone_shaped_boundaries() {
    use laftly_privacy::api::phone_shaped;
    for phone in [
        "+1 928 555 0142",
        "928555-0142",
        "12-555-0142",
        "Apt 403 555-0142",
        "555 0142",
        "928 5550142",
        "Zelda 12 Test St 5550142",
        "Zelda 12 Test St 928555 0142",
        "Zelda 12 Test St 92855 50142",
        "Zelda 12 Test St 928 555 01 42",
        "Zelda 12 Test St 928/555/0142",
        "Zelda 12 Test St 928_555_0142",
        "Zelda 12 Test St 555/0142",
        "Apt 12 9285550142 86403",
        "Zelda 12 Test St (928) 555\u{2011}0142",
        "Zelda 12 Test St 928\u{2013}555\u{2013}0142",
        "Zelda 12 Test St 928\u{a0}555\u{a0}0142",
        "Zelda 12 Test St 555\u{2011}0142",
        "Zelda 12 Test St 928\u{2010}555\u{2014}0142",
        "Zelda 12 Test St 928\u{2212}555\u{2003}0142",
        "Zelda 12 Test St \u{669}\u{662}\u{668}-\u{665}\u{665}\u{665}-\u{660}\u{661}\u{664}\u{662}",
        "Zelda 12 Test St \u{ff19}\u{ff12}\u{ff18}-\u{ff15}\u{ff15}\u{ff15}-\u{ff10}\u{ff11}\u{ff14}\u{ff12}",
        "Zelda 12 Test St 928\u{200b}555\u{200b}0142",
        "Zelda 12 Test St 928\u{2012}555\u{2012}0142",
        "Zelda 12 Test St 555\u{2015}0142",
        "Zelda 12 Test St \u{96f}\u{968}\u{96e} \u{96b}\u{96b}\u{96b} \u{966}\u{967}\u{96a}\u{968}",
    ] {
        assert!(phone_shaped(phone), "missed {phone}");
    }
}

/// V03: a house number, unit, ZIP or ZIP+4, in any script or joiner, is never phone-shaped.
#[test]
fn v03_phone_shaped_keeps_addresses() {
    use laftly_privacy::api::phone_shaped;
    for address in [
        "12 Test St Apt 123 86403-1234",
        "12 Test St 86403 1234",
        "Unit 1234 86403",
        "Apt 4 555 01420",
        "Zelda 12 Test St",
        "Zelda 123456 Test St",
        "12 Test St Unit 12",
        "12 Test St 86403",
        "12 Test St Unit 1234 86403-1234",
        "12 Test St Unit 12 86403/1234",
        "12 Test St Unit\u{a0}12 86403\u{2011}1234",
        "12 Test St Unit 12\u{a0}86403\u{2013}1234",
        "12 Test St\u{a0}86403\u{2212}1234",
        "Zelda 12 Test St 928,555,0142",
        "\u{ff11}\u{ff12} Test St Unit \u{ff11}\u{ff12} 86403",
        "12 Test St Unit 12\u{200b} 86403\u{2012}1234",
    ] {
        assert!(!phone_shaped(address), "flagged {address}");
    }
}

/// V10: preserve canonical UUID correlation IDs as well as the existing req-42 control.
#[test]
fn v10_canonical_uuid_control() {
    let id = "01234567-89ab-4cde-8fab-0123456789ab";
    assert!(span_fields(id).contains(&format!("request_id=\"{id}\"")));
}
