//! CR-WEBCHAT W08_CARRIER_PROVENANCE; PICK-015, PICK-016, PICK-031, TERMS-016, TD-PICK-71; D-4727, D-5646. Fake data only.
//! Tests-first against main 3cb8aef; no implementation changes.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::Timestamp;
use laftly_intake::api::rules::Settings;
use laftly_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, check_code, send_code_pooled,
};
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

/// Count only with a fixed SQL literal.
async fn count(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
};
use laftly_core::api::Environment;
use laftly_intake::api::{RawReply, chat_raw_message};
use laftly_privacy::api::{CommonWords, Known, NameMemory, scrub};
use laftly_site::api::{ChatClientIp, ChatCsrf, ChatKeys, ChatRead, chat_routes};
use secrecy::ExposeSecret;
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

/// Recorder at the actual site's composition seam; all effects are real intake calls.
#[derive(Default)]
struct Calls {
    reads: Mutex<Vec<usize>>,
    code: Verify,
}
struct Keys {
    secret: SecretString,
    vault: Vault,
    calls: Arc<Calls>,
}
impl ChatKeys for Keys {
    /// Fixture secret.
    fn secret(&self) -> &SecretString {
        &self.secret
    }
    /// Delegate to real intake send with recorded Verify.
    async fn send(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (number, _): (&SecretString, Option<std::net::IpAddr>),
        now: Timestamp,
    ) -> Result<bool, ChatError> {
        send_code_pooled(pool, (&self.vault, &self.calls.code), key, number, now).await
    }
    /// Delegate to real intake check.
    async fn check(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        typed: (&SecretString, &str),
        at: (ChatSettings, Timestamp),
    ) -> Result<Checked, ChatError> {
        check_code(
            db,
            (&self.secret, &self.vault, &self.calls.code),
            key,
            typed,
            at,
        )
        .await
    }
    /// Record raw length only; use the real empty-context scrub as on pre-code messages.
    async fn read(
        &self,
        _: &mut PgConnection,
        _: &SecretString,
        raw: &SecretString,
    ) -> Result<ChatRead, ChatError> {
        self.calls
            .reads
            .lock()
            .expect("reads")
            .push(raw.expose_secret().chars().count());
        Ok(ChatRead {
            words: scrubbed(raw.expose_secret()),
            go_on: true,
        })
    }
    /// Drive the actual raw chat service, not a fake answer.
    async fn turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        (msg, raw): (&ChatIn<'_>, &SecretString),
        settings: Settings,
    ) -> Result<ChatAnswer, ChatError> {
        chat_raw_message(
            db,
            (&self.secret, key),
            (
                msg,
                (
                    RawReply {
                        raw,
                        vault: &self.vault,
                    },
                    &[],
                ),
            ),
            settings,
        )
        .await
    }
}
/// Empty-context scrub used by the server before verification.
fn scrubbed(raw: &str) -> String {
    scrub(
        raw,
        &Known {
            common: &CommonWords::default(),
            vault_name: None,
        },
        &mut NameMemory::default(),
    )
    .as_str()
    .to_owned()
}
/// Actual site router; server guard is not linked by this integration crate.
fn router(pool: &PgPool, calls: Arc<Calls>) -> Router {
    chat_routes(
        pool.clone(),
        (Environment::Dev, Settings::default()),
        (
            scrubbed,
            Some(Keys {
                secret: secret(),
                vault: vault(),
                calls,
            }),
        ),
    )
}
/// URL-encode bytes, including Unicode; no unescaped delimiters.
fn encode(raw: &str) -> String {
    raw.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
/// Posted form with synthetic defaults.
struct Form<'a> {
    key: u8,
    message: Uuid,
    words: &'a str,
    step: &'a str,
    number: &'a str,
    code: &'a str,
    g: &'a str,
    said: &'a str,
    token: &'a str,
    client: u8,
}
impl Default for Form<'_> {
    /// One ordinary first message.
    fn default() -> Self {
        Self {
            key: 1,
            message: Uuid::new_v4(),
            words: "my sink leaks",
            step: "message",
            number: "",
            code: "",
            g: "",
            said: "",
            token: "fake-token",
            client: 1,
        }
    }
}
/// POST to the production site handler after the guard extension boundary.
async fn post(app: &Router, f: Form<'_>) -> (u16, String) {
    let k = key(f.key);
    let message = f.message.to_string();
    let fields = [
        ("chat", k.expose_secret()),
        ("message", &message),
        ("words", f.words),
        ("step", f.step),
        ("number", f.number),
        ("code", f.code),
        ("g", f.g),
        ("said", f.said),
        ("csrf", f.token),
    ];
    let body = fields
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let mut req = Request::post("/request")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    req.extensions_mut().insert(ChatCsrf(f.token.to_owned()));
    req.extensions_mut()
        .insert(ChatClientIp(IpAddr::V4(Ipv4Addr::new(
            198, 51, 100, f.client,
        ))));
    let r = app.clone().oneshot(req).await.expect("response");
    let status = r.status().as_u16();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("html"))
}
/// Complete ordinary verification through the real site's forms.
async fn verified(app: &Router, token: &str, g: &str) {
    for step in ["message", "number", "code"] {
        let (status, _) = post(
            app,
            Form {
                step,
                number: A,
                code: RIGHT,
                token,
                g,
                ..Form::default()
            },
        )
        .await;
        assert_eq!(status, 200);
    }
}

use jiff::SignedDuration;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::AccountStatus;
use laftly_catalog::api::load_embedded;
use laftly_core::api::Guarded;
use laftly_intake::api::rules::Inbound;
use laftly_intake::api::{
    JobStart, Opened, TextIn, ZipStep, answer_zip, ask_name_address, begin_job, name_address_open,
    receive_raw_reply, terms_acceptances,
};
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_ops::api::Actor;
use laftly_picks::api::record_terms_line;
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, parse_quote,
    send_cards, submit_quote,
};
use std::collections::BTreeSet;
/// A fake business able to take an AC repair job in Lake Havasu City.
fn able(id: Uuid) -> CardBusiness {
    CardBusiness {
        id,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    }
}

/// The AC repair job as matching reads it.
fn card() -> CardJob {
    let candidates = vec![Job {
        category: "hvac_repair".to_owned(),
        job_type: "AC not cooling".to_owned(),
        license: LicenseKind::Roc,
        handyman_allowed: false,
        listed: true,
    }];
    let towns = vec![OfferTown {
        code: "lake_havasu_city".to_owned(),
        state: "AZ".to_owned(),
    }];
    CardJob {
        towns,
        candidates,
        text: String::new(),
    }
}

/// A firm $325 quote (fake wording).
fn firm() -> (QuoteForm, QuoteRules) {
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
    (form, rules)
}

/// Fake businesses 1 and 2 carded and quoting firm on `job`, the job in Quotes ready, and the
/// LIST text's Terms line recorded (PICK-016).
async fn quoted(db: &mut sqlx::PgConnection, job: Uuid, at: Timestamp) {
    let business = |n: u128| able(Uuid::from_u128(0xb000 + n));
    let map = ClassMap::shipped().expect("the shipped license map");
    send_cards(db, map, job, &card(), &[business(1), business(2)], at)
        .await
        .expect("cards");
    for n in 1..=2_u128 {
        let (form, rules) = firm();
        let quote = parse_quote(form, &rules).expect("quote");
        let when = at + SignedDuration::from_mins(i64::try_from(n).expect("small"));
        submit_quote(db, (job, Uuid::from_u128(0xb000 + n)), &quote, when)
            .await
            .expect("quoted");
    }
    // Applied, or already moved on by the second quote: either way the job is in Quotes ready.
    let ready = (JobStatus::Open, JobStatus::QuotesReady);
    let _moved = move_to(db, job, ready, at, Actor::System)
        .await
        .expect("ready");
    record_terms_line(db, (job, Uuid::new_v4()), "quote_list_end:en:1", at)
        .await
        .expect("terms");
}

/// Construct a raw text input from fixture identifiers, not real data.
fn text(contact: Uuid, inbox_id: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id,
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: Timestamp::now(),
    }
}
/// Verified browser with an open name/address ask and a quote-ready job (existing setup APIs).
async fn ready(pool: &PgPool, app: &Router) -> (Uuid, Uuid, Uuid) {
    verified(app, "fake-token", "").await;
    let mut db = pool.acquire().await.expect("db");
    let contact = laftly_intake::api::chat_contact(&mut db, &key(1))
        .await
        .expect("contact")
        .expect("verified");
    let conversation: Uuid =
        sqlx::query_scalar("SELECT conversation_id FROM intake.web_chat_session")
            .fetch_one(&mut *db)
            .await
            .expect("request");
    load_embedded(&mut db).await.expect("catalog");
    asked(&mut db, contact, conversation).await;
    let now = Timestamp::now();
    let start = JobStart {
        conversation,
        words: "my AC is not cooling",
        emergency: false,
        trade: "hvac",
        at: now,
    };
    let Opened::Created(job) = begin_job(&mut db, &start).await.expect("job") else {
        panic!("job not created")
    };
    record_job_facts(&mut db, job, "hvac_repair", &["AC not cooling".to_owned()])
        .await
        .expect("facts");
    // T978 plumbing (SEC-031): the transition is bound outside the macro.
    let open = (JobStatus::Intake, JobStatus::Open);
    assert!(matches!(
        move_to(&mut db, job, open, now, Actor::System).await,
        Ok(Guarded::Applied(()))
    ));
    quoted(&mut db, job, now).await;
    assert!(name_address_open(&mut db, contact).await.expect("open ask"));
    (contact, conversation, job)
}

/// T978 plumbing (T535, D-6594): the request's own `sms` record, its ZIP and the open
/// name-and-address question, through the existing setup APIs.
async fn asked(db: &mut PgConnection, contact: Uuid, conversation: Uuid) {
    let consent = "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, \
         inbox_id, consent_version, consented_at) SELECT homeowner_id, id, 'sms', $2, \
         'consent', opened_at FROM intake.conversation WHERE id = $1";
    sqlx::query(consent)
        .bind(conversation)
        .bind(Uuid::new_v4())
        .execute(&mut *db)
        .await
        .expect("fixture sms consent");
    let zip = text(contact, Uuid::new_v4(), "86403");
    assert!(matches!(
        answer_zip(
            &mut *db,
            &secret(),
            (&zip, conversation),
            Settings::default()
        )
        .await
        .expect("zip"),
        ZipStep::Stored(_)
    ));
    let reply = text(contact, Uuid::new_v4(), "ok");
    assert!(
        ask_name_address(&mut *db, &secret(), &reply, conversation, false)
            .await
            .expect("ask")
            .is_some()
    );
    assert!(
        name_address_open(&mut *db, contact)
            .await
            .expect("open ask")
    );
}
/// Create a synthetic inbox row (no real carrier data).
async fn inbox(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let id = sqlx::query_scalar(
        "INSERT INTO messaging.inbox (message_sid, received_at) VALUES ($1,$2) RETURNING id",
    )
    .bind("SM00000000000000000000000000000081")
    .bind(Timestamp::now().to_sqlx())
    .fetch_one(&mut *db)
    .await
    .expect("inbox");
    sqlx::query(
        "INSERT INTO messaging.inbox_contact (inbox_id, contact_id, received_at) VALUES ($1,$2,$3)",
    )
    .bind(id)
    .bind(contact)
    .bind(Timestamp::now().to_sqlx())
    .execute(db)
    .await
    .expect("inbox contact");
    id
}
/// Count picks, terms and pick-related outbox rows; no contact data printed.
async fn effects(db: &mut PgConnection, conversation: Uuid, job: Uuid) -> (i64, usize, i64) {
    let picks = sqlx::query_scalar("SELECT count(*) FROM picks.pick WHERE job_id=$1")
        .bind(job)
        .fetch_one(&mut *db)
        .await
        .expect("picks");
    let terms = terms_acceptances(db, conversation)
        .await
        .expect("terms")
        .len();
    let queued = count(
        db,
        "SELECT count(*) FROM messaging.outbox WHERE template_id LIKE 'text_pick%'",
    )
    .await;
    (picks, terms, queued)
}
/// Carrier service entry with a real fixture inbox is the positive eligibility control.
// BLOCKED: signed HTTP carrier control belongs in app/server/tests/text_pick_route.rs (no server dependency here).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w08_carrier_service_control(pool: PgPool) {
    let app = router(&pool, Arc::new(Calls::default()));
    let (contact, conversation, job) = ready(&pool, &app).await;
    let mut db = pool.acquire().await.expect("db");
    let id = inbox(&mut db, contact).await;
    let msg = text(contact, id, "2 YES");
    let raw = SecretString::from("2 YES");
    let _reply = receive_raw_reply(
        &mut db,
        &secret(),
        (
            &msg,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
        ),
        (Settings::default(), &[]),
    )
    .await
    .expect("carrier service");
    let (picks, terms, _) = effects(&mut db, conversation, job).await;
    assert_eq!(
        (picks, terms),
        (1, 1),
        "fixture must permit a genuine carrier pick"
    );
}
/// Browser with a fresh ID never records a text pick.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w08_fresh_browser_id_control(pool: PgPool) {
    let app = router(&pool, Arc::new(Calls::default()));
    let (_, conversation, job) = ready(&pool, &app).await;
    let mut db = pool.acquire().await.expect("db");
    let before = effects(&mut db, conversation, job).await;
    let _reply = post(
        &app,
        Form {
            words: "2 YES",
            ..Form::default()
        },
    )
    .await;
    assert_eq!(effects(&mut db, conversation, job).await, before);
}
/// A browser-provided message ID that equals an unrelated inbox row is not carrier proof.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w08_existing_inbox_id_not_carrier_proof(pool: PgPool) {
    let app = router(&pool, Arc::new(Calls::default()));
    let (_, conversation, job) = ready(&pool, &app).await;
    let mut db = pool.acquire().await.expect("db");
    let new = laftly_privacy::api::NewContact {
        phone: Some(SecretString::from("928-555-0122")),
        ..Default::default()
    };
    let unrelated = laftly_privacy::api::store_contact(&mut db, &vault(), &new)
        .await
        .expect("other contact");
    let id = inbox(&mut db, unrelated).await;
    let before = effects(&mut db, conversation, job).await;
    let _reply = post(
        &app,
        Form {
            words: "2 YES",
            message: id,
            ..Form::default()
        },
    )
    .await;
    assert_eq!(
        effects(&mut db, conversation, job).await,
        before,
        "browser acquired carrier-only effects"
    );
}

/// T978, D-6342: even at the carrier service entry, an inbox ID whose carrier-recorded sender is
/// another fake contact never picks, records Terms or queues a text-pick text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn w08_unbound_inbox_id_at_carrier_entry_never_picks(pool: PgPool) {
    let app = router(&pool, Arc::new(Calls::default()));
    let (contact, conversation, job) = ready(&pool, &app).await;
    let mut db = pool.acquire().await.expect("db");
    let new = laftly_privacy::api::NewContact {
        phone: Some(SecretString::from("928-555-0123")),
        ..Default::default()
    };
    let unrelated = laftly_privacy::api::store_contact(&mut db, &vault(), &new)
        .await
        .expect("other contact");
    let id = inbox(&mut db, unrelated).await;
    let before = effects(&mut db, conversation, job).await;
    let msg = text(contact, id, "2 YES");
    let raw = SecretString::from("2 YES");
    let reply = receive_raw_reply(
        &mut db,
        &secret(),
        (
            &msg,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
        ),
        (Settings::default(), &[]),
    )
    .await
    .expect("reply");
    assert!(
        !matches!(reply, laftly_intake::api::Reply::Picked(_)),
        "picked on an unbound inbox ID"
    );
    assert_eq!(
        effects(&mut db, conversation, job).await,
        before,
        "unbound inbox ID acquired pick effects"
    );
}
