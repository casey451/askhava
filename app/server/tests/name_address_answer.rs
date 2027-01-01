//! TD-INT-42 (T432, D-3431, D-3701 to D-3705; INT-027, INT-029, INT-002, PRIV-001): the
//! name-and-address question through Twilio's real inbound-text route on a real database. A regular
//! job is asked it once, after the area check; her answer lands on her own vault contact (the one
//! the release reads) and no second contact row is made; the scrubbed words, no audit row and no
//! log line hold the name or the street; an answer naming a street like a 911-list word opens no
//! 911 text; an answer with no street number is asked again once; an emergency job whose release
//! waited for the address has it released once through T255's path. A hazard sent while the
//! question is open keeps its 911 text, and SAFE is not her answer (D-3705).
//!
//! Setup (D-4544, INT-043): step 11 comes only after step 5 told a count, so `her_request` loads
//! the catalog, imports a fake city list and seeds two active handyman businesses serving her town
//! through module APIs only (when no job is named for her), sends her first text, a handyman door
//! job, through `intake::api::receive_raw_reply` (its trade reading and early job kept), then
//! stores her ZIP through `answer_zip`; her next reply gets the count, then the question. This
//! crate reads no module's table (TD-SEC-10), so what was asked is read through
//! `name_address_open`, the audit log and the intake replies. Fake data only (555-01xx numbers,
//! made-up names and streets).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, Charge, IdempotencyKey, MaskedPool, PaymentIntent, PaymentsAdapter, TwilioConfig,
};
use laftly_businesses::api::{
    AccountStatus, Checks, Event as BusinessEvent, JobTypeChoice, SignUpForm, add_owner, apply,
    request_welcome, save_business_name, set_job_types, set_towns, sign_up, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::{
    Claimed, Environment, Guarded, MIGRATOR, ManualClock, Settings, WorkerId, claim,
};
use laftly_intake::api::rules::{
    Check, Inbound, NAME_ADDRESS_TEMPLATE, Settings as IntakeSettings, check,
};
use laftly_intake::api::{
    ADDRESS_IN_KIND, JobStart, Opened, RawReply, Reply, Taken, TextIn, ZipStep, answer_zip,
    ask_last_question, begin_job, emergency_events, name_address_open, reads_as_address,
    receive_raw_reply, run_address_needed, safe_hold,
};
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind, import_city_list};
use laftly_ops::api::{Actor, export_audit};
use laftly_payments::api::{EntryKind, LedgerEntry, NewEntry, ledger_append, no_fee_release};
use laftly_picks::api::{ADDRESS_NEEDED_KIND, PagePick, Released, page_pick};
use laftly_privacy::api::{
    CONTACT_FIELDS_SET, InboundWords, NewContact, Vault, find_by_phone, read_inbound_for,
    store_contact,
};
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, Submitted, parse_quote,
    send_cards, submit_quote,
};
use laftly_server::inbound_text::{INBOUND_PATH, Webhooks, answer_words, routes};
use laftly_server::release_sink::{PickReleaser, address_in};
use secrecy::{ExposeSecret, SecretString};
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HER: &str = "+19285550172";
const LAFTLY: &str = "+19285550100";
/// Her answer: a made-up first name and street.
const ANSWER: &str = "Testa 12 Sample Ave";
/// An answer whose street holds a 911-list word, in lower case with a 3-digit number and no
/// suffix (a street under D-6818), so neither the scrubber nor the address strip removes it.
const SMOKE_STREET: &str = "Testa 210 smoke tree";
/// A hazard with a digit in it, sent while the question is open (D-3705).
const OUTLET: &str = "smoke coming out of the outlet in 2 rooms";
/// November 12, 2026, 11:00 Arizona time.
const NOW: i64 = 1_794_506_400;

fn now() -> Timestamp {
    Timestamp::from_second(NOW).expect("time")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x43), &key(0x53), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(now())),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: secret(),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

/// Every log field written while the route runs, with every span's fields.
#[derive(Clone, Default)]
struct Logs(Arc<Mutex<String>>);

impl Visit for Logs {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let mut all = self.0.lock().expect("logs");
        let _ = writeln!(all, "{}={value:?}", field.name());
    }
}

impl Subscriber for Logs {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, span: &Attributes<'_>) -> Id {
        span.record(&mut self.clone());
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, values: &Record<'_>) {
        values.record(&mut self.clone());
    }
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        event.record(&mut self.clone());
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// POSTs inbound text `n` from her, signed by the fake token, with every log line kept in `logs`.
async fn text(pool: &PgPool, logs: &Logs, n: u32, words: &str) {
    let sid = format!("SM{n:032}");
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", HER),
        ("To", LAFTLY),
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
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let request = Request::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let _guard = tracing::subscriber::set_default(logs.clone());
    let answer = routes(hooks(pool)).oneshot(request).await.expect("answer");
    assert_eq!(answer.status(), StatusCode::OK);
}

/// One of her texts as `intake` reads it: plain scrubbed words, no flags.
fn her_text(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: now(),
    }
}

/// A fake city list naming the two seeded businesses (no name the privacy checks search for).
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Hinge Works One LLC,,,2019-03-04\nCL-7302,Hinge Works Two LLC,,,2019-03-04\n";
/// Her first text: a handyman door job, which needs no licence (D-4544).
const FIRST: &str = "my front door is sticking badly";

/// A Stripe that only makes customers, for `sign_up` (D-4544).
struct SignUpStripe;

impl PaymentsAdapter for SignUpStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok(format!("cus_fake{}", Uuid::new_v4().simple()))
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

/// D-4544, INT-043: the catalog, the fake city list and two active, welcomed handyman businesses
/// serving her town and ticking door repair, so step 5 tells a count (setup only).
async fn coverage(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let day = jiff::civil::date(2026, 11, 1);
    import_city_list(&mut db, day, CITY)
        .await
        .expect("city list");
    drop(db);
    for name in ["Hinge Works One LLC", "Hinge Works Two LLC"] {
        handyman(pool, name).await;
    }
}

/// One business signed up for the handyman trade, then made active as `business()` in
/// `tests/integration/tests/intake_order_area_trade.rs` does, with no raw SQL (D-4544).
async fn handyman(pool: &PgPool, name: &str) {
    let form = SignUpForm {
        categories: vec!["handyman".to_owned()],
        mailbox_id: Some(Uuid::new_v4()),
        heard_from: None,
        g_code: None,
    };
    let map = ClassMap::shipped().expect("map");
    let up = sign_up(pool, (&SignUpStripe, &secret()), map, &form, now()).await;
    let b = up.expect("signed up").business;
    let mut db = pool.acquire().await.expect("db");
    add_owner(&mut db, b, Uuid::new_v4(), now())
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(&mut db, b, BusinessEvent::Checked(ok), Actor::System, now()).await;
    checked.expect("active");
    request_welcome(&mut db, b, now()).await.expect("welcome");
    welcome_sent(&mut db, b, now()).await.expect("sent");
    save_business_name(&mut db, b, (name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    let town = "lake_havasu_city";
    set_towns(&mut db, b, &[town], actor).await.expect("towns");
    let choice = JobTypeChoice::new("handyman", "door repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(&mut db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
}

/// Her vault contact (phone only) and her request opened by her first text through
/// `receive_raw_reply`: `(contact, request)`.
async fn her_first_text(db: &mut PgConnection) -> (Uuid, Uuid) {
    let new = NewContact {
        phone: Some(SecretString::from(HER)),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let first = her_text(contact, FIRST);
    let raw = SecretString::from(FIRST);
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let settings = (IntakeSettings::default(), &[][..]);
    let handled = receive_raw_reply(db, &secret(), (&first, keys), settings).await;
    let Reply::Handled(handled) = handled.expect("first text") else {
        panic!("a first text");
    };
    (contact, handled.conversation.expect("open"))
}

/// Her ZIP checked on `request`.
async fn her_zip(db: &mut PgConnection, (contact, request): (Uuid, Uuid)) {
    let zip = her_text(contact, "86403");
    let settings = IntakeSettings::default();
    let step = answer_zip(db, &secret(), (&zip, request), settings).await;
    assert!(matches!(step.expect("zip"), ZipStep::Stored(_)));
}

/// [`her_first_text`] and her ZIP, two covering businesses seeded first (D-4544, INT-043):
/// `(contact, request)`.
async fn her_request(pool: &PgPool) -> (Uuid, Uuid) {
    coverage(pool).await;
    let mut db = pool.acquire().await.expect("db");
    let (contact, request) = her_first_text(&mut db).await;
    her_zip(&mut db, (contact, request)).await;
    (contact, request)
}

/// [`her_first_text`], her emergency AC job opened by `begin_job` (so linked by
/// `intake.request_job`, D-5553) and her ZIP: `(contact, job)`.
async fn her_job_request(pool: &PgPool) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, request) = her_first_text(&mut db).await;
    let start = JobStart {
        conversation: request,
        words: FIRST,
        emergency: true,
        trade: "hvac",
        at: now(),
    };
    let Ok(Opened::Created(job)) = begin_job(&mut db, &start).await else {
        panic!("a new job");
    };
    her_zip(&mut db, (contact, request)).await;
    (contact, job)
}

/// Whether her name-and-address question is open now.
async fn open(pool: &PgPool, contact: Uuid) -> bool {
    let mut db = pool.acquire().await.expect("db");
    name_address_open(&mut db, contact).await.expect("open")
}

/// The audit log, each row's `Debug` text, and the subjects of the `action` rows.
async fn audit(pool: &PgPool, action: &str) -> (String, Vec<Uuid>) {
    let mut db = pool.acquire().await.expect("db");
    let rows = export_audit(&mut db, 0, 1000).await.expect("export");
    let of = rows.iter().filter(|r| r.action == action);
    (format!("{rows:?}"), of.map(|r| r.subject_id).collect())
}

/// The scrubbed words the route reads from her `raw` text (PRIV-026, AI-003): the same reader,
/// her vault name and stated names, no sole-word lists. It keeps a first name it has not seen,
/// so the route hands on [`answer_words`] instead (D-3705).
async fn scrubbed(pool: &PgPool, contact: Uuid, raw: &str) -> String {
    let mut db = pool.acquire().await.expect("db");
    let words = InboundWords {
        emergency: &[],
        opt_out: &[],
        help: &[],
        start: &[],
    };
    let read = read_inbound_for(&mut db, &vault(), contact, raw, &words).await;
    read.expect("read").text.as_str().to_owned()
}

/// TD-INT-42: a regular job is asked once, after the area check; her answer goes onto her own
/// contact (no second contact row), and no scrubbed word, audit row or log line holds the name
/// or street. The
/// intake answers hold codes only (their `choice` column takes no capital letter or space).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_a_regular_answer_lands_on_her_own_contact(pool: PgPool) {
    let logs = Logs::default();
    let (contact, request) = her_request(&pool).await;
    assert!(!open(&pool, contact).await, "not before a reply");
    text(&pool, &logs, 2, "the unit upstairs").await;
    // D-4851: steps 6 to 8 come first: "How soon?" (2), then the four trade questions, then
    // "no" to step 9's photo ask (D-5459); the texts after them are numbered 30 and up, so the
    // timeline runs forward.
    for (n, words) in (20..).zip(["2", "1", "1", "1", "none", "no"]) {
        text(&pool, &logs, n, words).await;
    }
    assert!(open(&pool, contact).await, "asked after the area check");
    let mut db = pool.acquire().await.expect("db");
    let reply = her_text(contact, "the unit upstairs");
    let twice = ask_last_question(&mut db, &secret(), (&reply, request), false).await;
    assert_eq!(twice.expect("ask"), None, "asked once per request");
    drop(db);
    let read = scrubbed(&pool, contact, ANSWER).await;
    let words = answer_words(&read, reads_as_address(ANSWER));
    assert!(
        !read.contains("Sample Ave"),
        "the scrubber removes the street"
    );
    text(&pool, &logs, 30, ANSWER).await;
    assert!(!open(&pool, contact).await, "answered");
    let (_, set) = audit(&pool, CONTACT_FIELDS_SET).await;
    assert_eq!(
        set,
        vec![contact, contact],
        "name and street on her own contact"
    );
    let (_, made) = audit(&pool, "contact_created").await;
    assert_eq!(made.len(), 1, "no second contact row");
    let mut db = pool.acquire().await.expect("db");
    let found = find_by_phone(&mut db, &vault(), HER).await.expect("find");
    assert_eq!(found, Some(contact), "the contact the release reads");
    drop(db);
    text(&pool, &logs, 31, "thanks").await;
    assert!(!open(&pool, contact).await, "not asked again");
    let (all, set) = audit(&pool, CONTACT_FIELDS_SET).await;
    assert_eq!(set.len(), 2, "a later text is no answer");
    let lines = logs.0.lock().expect("logs").clone();
    for needle in ["Testa", "Sample Ave"] {
        assert!(!words.contains(needle), "the scrubbed words hold {needle}");
        assert!(!all.contains(needle), "an audit row holds {needle}");
        assert!(!lines.contains(needle), "a log line holds {needle}");
    }
}

/// TD-INT-42, D-165, D-5400: the second answer with no street number writes and sends nothing;
/// a later answer whose street reads like a 911-list word opens no 911 text and is stored.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_a_street_is_no_hazard_and_no_number_asks_again(pool: PgPool) {
    let logs = Logs::default();
    let (contact, request) = her_request(&pool).await;
    text(&pool, &logs, 2, "the unit upstairs").await;
    // D-4851: steps 6 to 8 come first: "How soon?" (2), then the four trade questions, then
    // "no" to step 9's photo ask (D-5459); the texts after them are numbered 30 and up, so the
    // timeline runs forward.
    for (n, words) in (20..).zip(["2", "1", "1", "1", "none", "no"]) {
        text(&pool, &logs, n, words).await;
    }
    text(&pool, &logs, 30, "Testa on Sample Avenue").await;
    assert!(open(&pool, contact).await, "still waiting for the address");
    assert!(audit(&pool, CONTACT_FIELDS_SET).await.1.is_empty());
    let raw = SecretString::from("Testa near Sample Avenue");
    let msg = her_text(contact, "Testa near Sample Avenue");
    let keys = RawReply {
        raw: &raw,
        vault: &vault(),
    };
    let mut db = pool.acquire().await.expect("db");
    let settings = (IntakeSettings::default(), &[][..]);
    let reply = receive_raw_reply(&mut db, &secret(), (&msg, keys), settings).await;
    let Reply::NameAddress(Taken::Again, handled) = reply.expect("reply") else {
        panic!("not asked again");
    };
    let asked: Vec<&str> = handled.texts.iter().map(|q| q.template).collect();
    assert!(asked.is_empty(), "no third ask");
    assert!(
        matches!(check(SMOKE_STREET, false), Check::Match(_)),
        "the same words in any other reply would be a 911-list match"
    );
    drop(db);
    text(&pool, &logs, 31, SMOKE_STREET).await;
    let mut db = pool.acquire().await.expect("db");
    let events = emergency_events(&mut db, request).await.expect("events");
    assert!(events.is_empty(), "no 911 text");
    assert!(!safe_hold(&mut db, request).await.expect("hold"));
    assert_eq!(audit(&pool, CONTACT_FIELDS_SET).await.1.len(), 2);
    assert!(!open(&pool, contact).await, "answered");
}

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
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

/// The AC job's card: one Lake Havasu City job type.
fn card_job() -> CardJob {
    let kind = Job {
        category: "hvac_repair".to_owned(),
        job_type: "AC not cooling".to_owned(),
        license: LicenseKind::Roc,
        handyman_allowed: false,
        listed: true,
    };
    CardJob {
        towns: vec![OfferTown {
            code: "lake_havasu_city".to_owned(),
            state: "AZ".to_owned(),
        }],
        candidates: vec![kind],
        text: String::new(),
    }
}

/// A firm $325 quote.
fn quote() -> laftly_quotes::api::Quote {
    let form = QuoteForm {
        price: Price::Firm(32_500),
        notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor included".to_owned(),
        ai_read: false,
        earliest_visit: None,
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: true,
        license: LicenseKind::Roc,
        handyman: false,
        certified: false,
    };
    parse_quote(form, &rules).expect("quote")
}

/// Her emergency `job`, opened, carded to `business` and quoted, so it is in Quotes ready.
async fn emergency_job(pool: &PgPool, (business, job): (Uuid, Uuid)) {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let types = ["AC not cooling".to_owned()];
    record_job_facts(&mut db, job, "hvac_repair", &types)
        .await
        .expect("facts");
    let moved = move_to(
        &mut db,
        job,
        (JobStatus::Intake, JobStatus::Open),
        now(),
        Actor::System,
    );
    assert_eq!(moved.await.expect("open"), Guarded::Applied(()));
    let town = || "lake_havasu_city".to_owned();
    let to = CardBusiness {
        id: business,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from([town()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    };
    let map = ClassMap::shipped().expect("the shipped license map");
    let sent = send_cards(&mut db, map, job, &card_job(), &[to], now()).await;
    assert_eq!(sent.expect("cards").len(), 1);
    let saved = submit_quote(&mut db, (job, business), &quote(), now()).await;
    assert_eq!(saved.expect("quote"), Submitted::Saved);
}

/// The $0 free-first-win release of `pick`, cleared and settled through the real sink.
async fn released_free(pool: &PgPool, (business, job, pick): (Uuid, Uuid, Uuid)) -> Released {
    let mut db = pool.acquire().await.expect("db");
    let key = format!("t432.free.{job}.{business}");
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::FreeFirstWin,
        business: Some(business),
        job: Some(job),
        amount_cents: 0,
        stripe_id: None,
        idempotency_key: &key,
    })
    .expect("entry");
    ledger_append(&mut db, &entry).await.expect("ledger");
    let cleared = no_fee_release(&mut db, pick, (business, job)).await;
    let clock = Arc::new(ManualClock::new(now()));
    let sink = PickReleaser::new(pool.clone(), vault(), masked(), clock);
    sink.settle_and_release(cleared.expect("cleared"))
        .await
        .expect("release")
}

async fn tasks(pool: &PgPool, kind: &str) -> Vec<Claimed> {
    let owner = WorkerId::new(pool).await.expect("worker");
    let later = Timestamp::from_second(1_900_000_000).expect("time");
    let all = claim(pool, owner, later, SignedDuration::from_secs(60), 1000).await;
    all.expect("claim")
        .into_iter()
        .filter(|t| t.kind == kind)
        .collect()
}

/// TD-INT-42, INT-029: an emergency job's release waited for the address; T255 asked again; her
/// answer through the route queues one `intake.address_in` event and the pick is released once
/// with her street.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_an_emergency_release_that_waited_gets_the_address_once(pool: PgPool) {
    let logs = Logs::default();
    let mut db = pool.acquire().await.expect("db");
    let business = laftly_businesses::api::create(&mut db, false, now())
        .await
        .expect("biz");
    add_owner(&mut db, business, Uuid::new_v4(), now())
        .await
        .expect("owner");
    drop(db);
    let (contact, job) = her_job_request(&pool).await;
    emergency_job(&pool, (business, job)).await;
    let mut tx = pool.begin().await.expect("tx");
    let picked = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = picked.expect("pick") else {
        panic!("no new pick");
    };
    let first = released_free(&pool, (business, job, pick)).await;
    assert!(matches!(first, Released::WaitingForAddress));
    for task in tasks(&pool, ADDRESS_NEEDED_KIND).await {
        run_address_needed(pool.clone(), secret(), task)
            .await
            .expect("asked again");
    }
    assert!(open(&pool, contact).await, "T255 asked again");
    text(&pool, &logs, 2, ANSWER).await;
    let arrived = tasks(&pool, ADDRESS_IN_KIND).await;
    assert_eq!(arrived.len(), 1, "one address_in event");
    let shown = address_in(&pool, (&vault(), &masked()), pick, now()).await;
    let Released::Shown(view) = shown.expect("re-release") else {
        panic!("not shown");
    };
    let street = view.address().expect("address").expose_secret().to_owned();
    assert_eq!(street, "12 Sample Ave");
    text(&pool, &logs, 3, ANSWER).await;
    assert!(
        tasks(&pool, ADDRESS_IN_KIND).await.is_empty(),
        "queued once"
    );
    let twice = address_in(&pool, (&vault(), &masked()), pick, now()).await;
    assert!(matches!(twice.expect("again"), Released::Already));
}

/// Sends `words` through the route while her name-and-address question is open, then checks that
/// the INT-038 stop closed the request, nothing reached the vault and the question is closed.
async fn age_answer_is_stopped(pool: &PgPool, words: &str) {
    assert!(reads_as_address(words), "{words} reads as an address");
    let logs = Logs::default();
    let (contact, _) = her_request(pool).await;
    text(pool, &logs, 2, "the unit upstairs").await;
    for (n, step) in (20..).zip(["2", "1", "1", "1", "none", "no"]) {
        text(pool, &logs, n, step).await;
    }
    assert!(open(pool, contact).await, "the question is open");
    text(pool, &logs, 30, words).await;
    let (_, stopped) = audit(pool, "intake.under_18_closed").await;
    assert_eq!(stopped.len(), 1, "{words}: the INT-038 stop");
    let (_, set) = audit(pool, CONTACT_FIELDS_SET).await;
    assert!(set.is_empty(), "{words}: nothing stored");
    assert!(!open(pool, contact).await, "{words}: no longer asked");
}

/// INT-038, D-3705, D-7414 (L-1848): an answer that reads as an address but states her age under
/// 18 is no address answer: through the route the INT-038 stop closes the request.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_an_age_beside_an_address_is_stopped_not_stored(pool: PgPool) {
    age_answer_is_stopped(&pool, "I'm 15, 21 Sample Dr").await;
}

/// INT-038, D-3705, D-7414 (L-1848): the same with a full age unit before the street.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_an_age_in_years_beside_an_address_is_stopped_not_stored(pool: PgPool) {
    age_answer_is_stopped(&pool, "I'm 15 years old 300 Test Dr").await;
}

/// D-3705, INT-002: only a name, a house number and a short or hazard-free street is her answer;
/// a hazard around it, or a street with no number, is screened as any reply.
#[test]
fn td_int_42_only_a_numbered_street_skips_the_screen() {
    for answer in [ANSWER, SMOKE_STREET, "Testa 12 Smoke Sample Ln Apt 4"] {
        assert!(reads_as_address(answer), "{answer} is her answer");
    }
    let hazards = [
        OUTLET,
        "Fire at 12 Sample St",
        "Testa 12 Sample St gas leak in the kitchen",
    ];
    for text in hazards {
        assert!(!reads_as_address(text), "{text} is screened");
        assert!(
            matches!(check(text, false), Check::Match(_)),
            "{text} opens a 911 text"
        );
    }
    for text in ["Testa, Smoke Tree Ave", "Testa on Fire Rd"] {
        assert!(!reads_as_address(text), "{text} has no house number");
    }
}

/// D-3705, INT-002, INT-025: a hazard with a digit sent while the question is open opens the 911
/// text through the route and is not stored; SAFE is not her answer and asks the question once
/// more; her answer after that lands on her contact.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_a_hazard_keeps_its_911_text_and_safe_asks_again(pool: PgPool) {
    let logs = Logs::default();
    let (contact, request) = her_request(&pool).await;
    text(&pool, &logs, 2, "the unit upstairs").await;
    // D-4851: steps 6 to 8 come first: "How soon?" (2), then the four trade questions, then
    // "no" to step 9's photo ask (D-5459); the texts after them are numbered 30 and up, so the
    // timeline runs forward.
    for (n, words) in (20..).zip(["2", "1", "1", "1", "none", "no"]) {
        text(&pool, &logs, n, words).await;
    }
    text(&pool, &logs, 30, OUTLET).await;
    let mut db = pool.acquire().await.expect("db");
    let events = emergency_events(&mut db, request).await.expect("events");
    assert_eq!(events.len(), 1, "the 911 text");
    assert!(
        audit(&pool, CONTACT_FIELDS_SET).await.1.is_empty(),
        "nothing stored"
    );
    assert!(open(&pool, contact).await, "still waiting for the address");
    let raw = SecretString::from("SAFE");
    let keys = RawReply {
        raw: &raw,
        vault: &vault(),
    };
    let settings = (IntakeSettings::default(), &[][..]);
    let safe = her_text(contact, "SAFE");
    let reply = receive_raw_reply(&mut db, &secret(), (&safe, keys), settings).await;
    let Reply::Handled(handled) = reply.expect("reply") else {
        panic!("SAFE taken as her answer");
    };
    let asked = handled
        .texts
        .iter()
        .filter(|q| q.template == NAME_ADDRESS_TEMPLATE);
    assert_eq!(asked.count(), 1, "asked again once");
    assert!(!safe_hold(&mut db, request).await.expect("hold"));
    drop(db);
    assert!(
        audit(&pool, CONTACT_FIELDS_SET).await.1.is_empty(),
        "SAFE is no answer"
    );
    text(&pool, &logs, 31, ANSWER).await;
    assert_eq!(
        audit(&pool, CONTACT_FIELDS_SET).await.1,
        vec![contact, contact]
    );
    assert!(!open(&pool, contact).await, "answered");
}

/// `words`, a hazard after a name and a number, sent while the question is open, is not her
/// answer: through the route it opens the 911 text, stores nothing and leaves the question open.
async fn hazard_keeps_its_911_text(pool: &PgPool, words: &str) {
    let logs = Logs::default();
    let (contact, request) = her_request(pool).await;
    text(pool, &logs, 2, "the unit upstairs").await;
    // The same steps 6 to 9 as the hazard test above, so the question is open at text 30.
    for (n, step) in (20..).zip(["2", "1", "1", "1", "none", "no"]) {
        text(pool, &logs, n, step).await;
    }
    assert!(open(pool, contact).await, "the question is open");
    text(pool, &logs, 30, words).await;
    let mut db = pool.acquire().await.expect("db");
    let events = emergency_events(&mut db, request).await.expect("events");
    assert_eq!(events.len(), 1, "the 911 text");
    drop(db);
    assert!(
        audit(pool, CONTACT_FIELDS_SET).await.1.is_empty(),
        "nothing stored"
    );
    assert!(open(pool, contact).await, "still waiting for the address");
}

/// D-7400, INT-002 (L-1847): a short number before a hazard.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_a_short_hazard_after_a_name_and_number_keeps_its_911_text(pool: PgPool) {
    hazard_keeps_its_911_text(&pool, "Testa 2 gas leak").await;
}

/// INT-002, INT-027: a number as long as a house number before smoke that names no real street.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_42_smoke_after_a_name_and_a_house_number_keeps_its_911_text(pool: PgPool) {
    hazard_keeps_its_911_text(&pool, "Joe 400 smoke everywhere").await;
}
