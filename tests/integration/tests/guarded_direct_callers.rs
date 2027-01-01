//! The direct outbox callers and the background text gates go through the per-request guard
//! (T865; CON-005, CON-007, CON-021, TXT-034, INT-043; D-5848).
//!
//! `routing::apply`/`tell_coverage`, `closing::answer_close` and `zip_step` reach the outbox only
//! through T857's guarded sink: an `sms` request's reply is queued; a web-chat-only request or
//! a request with no record is refused with its close rolled back (T535, D-6594).
//! Each has a `..._for_page` variant that returns a web request's reply with zero outbox rows.
//! The job-text gate reads the job's own request's `sms` record, never another request's of the
//! same contact. Fake IDs, words and 928-555-01xx numbers only.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_core::api::IdSecret;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    COUNT_MANY_TEMPLATE, ChatError, ChatIn, ChatSettings, Checked, Closing, CodeStep, IntakeError,
    JOB_CLOSED_TEMPLATE, JobStart, JobText, JobTextKeys, JobTextSkip, JobTextStep,
    OUT_OF_AREA_TEMPLATE, Opened, Outcome, Request, Routing, TextIn, ZIP_AGAIN_TEMPLATE,
    ZIP_QUESTION_TEMPLATE, ZipStep, answer_close, answer_close_for_page, answer_zip,
    answer_zip_for_page, apply_for_page, ask_zip, ask_zip_for_page, auto_answer_for_page,
    begin_job, chat_message, check_code, job_text_step, parse_job_text, receive_text, send_code,
    start_chat, tell_coverage_for_page,
};
use laftly_jobs::api::rules::Windows;
use laftly_jobs::api::{JobStatus, TEXT_KIND, all_windows_ended, move_to};
use laftly_messaging::api::{HelpAsked, HelpQuestion, Language};
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use laftly_privacy::api::{NewContact, store_contact};
use laftly_quotes::api::Coverage;
use secrecy::SecretString;
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const RIGHT: &str = "246810";
const WORDS: &str = "my kitchen sink is leaking under the cabinet";

/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;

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
        Ok(())
    }
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

fn text_in(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(contact.as_u128() + 1),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(0),
    }
}

/// A verified web-chat request on fake number `phone(k)`: (request, session, contact).
async fn web(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8570_0000 + u128::from(k)),
        words: "my sink leaks",
        received_at: at(1),
    };
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, s.settings)
        .await
        .expect("message");
    let number = SecretString::from(phone(k));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let checked = check_code(
        db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT),
        (s, at(3)),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(&mut *db)
            .await
            .expect("contact");
    (request, session, contact)
}

/// A text-opened request of `contact`; its first text writes its own `sms` record (T856).
async fn sms(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let msg = text_in(contact, WORDS);
    let handled = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open");
    let request = handled.conversation.expect("request");
    assert_eq!(
        records(db, request, "sms").await,
        1,
        "the fixture's sms record"
    );
    request
}

/// An open request of a new homeowner `contact` with no consent record at all.
async fn no_consent(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let home: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
    )
    .bind(contact)
    .fetch_one(&mut *db)
    .await
    .expect("homeowner");
    sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at) \
         VALUES ($1, 'en', $2, 'consent', now(), now()) RETURNING id",
    )
    .bind(home)
    .bind(Uuid::from_u128(contact.as_u128() + 1))
    .fetch_one(&mut *db)
    .await
    .expect("request")
}

/// Outbox rows of `template` whose subject names `about` (a request or a job).
async fn rows(db: &mut PgConnection, about: Uuid, template: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM messaging.outbox WHERE $1 = ANY(subject_ids) AND template_id = $2",
    )
    .bind(about)
    .bind(template)
    .fetch_one(db)
    .await
    .expect("rows")
}

async fn all_rows(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(db)
        .await
        .expect("all rows")
}

/// A plumbing job opened on `request` (any consent or none).
async fn job_of(db: &mut PgConnection, request: Uuid) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: WORDS,
        emergency: false,
        trade: "plumbing",
        at: at(1),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("a new job")
    };
    job
}

fn routing<'a>(request: Uuid, msg: &'a TextIn<'a>) -> Routing<'a> {
    Routing {
        conversation: request,
        msg,
        language: Language::En,
        spanish_on: false,
        label: "plumbing",
        job_type: None,
    }
}

fn plumbing<'a>() -> Request<'a> {
    Request {
        town: "out_of_area",
        area: &[],
        trade: "plumbing",
        trade_open: true,
        words: WORDS,
        move_states: None,
        job_types: &[],
    }
}

async fn closed(db: &mut PgConnection, request: Uuid) -> bool {
    !still_open(db, request).await
}

async fn still_open(db: &mut PgConnection, request: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NULL FROM intake.conversation WHERE id = $1")
        .bind(request)
        .fetch_one(db)
        .await
        .expect("open")
}

/// D-5848, D-6594, CON-007: a web-only request's legacy INT-022 out-of-area text is refused
/// by the guarded routing sink, and the close rolls back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_web_chat_only_out_of_area_reply_is_refused(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 51).await;
    let msg = text_in(contact, "86401");
    assert_eq!(all_rows(&mut db).await, 0);
    let step = answer_zip(&mut db, &secret(), (&msg, request), Settings::default()).await;
    assert_eq!(step, Err(IntakeError::NoConsent));
    assert_eq!(rows(&mut db, request, OUT_OF_AREA_TEMPLATE).await, 0);
    assert_eq!(all_rows(&mut db).await, 0);
    assert!(still_open(&mut db, request).await);
}

/// D-5848, CON-021: a request with no consent record gets no routing text, and the close rolls
/// back with it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_request_with_no_record_gets_no_routing_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let request = no_consent(&mut db, Uuid::from_u128(0x86502)).await;
    let msg = text_in(Uuid::from_u128(0x86502), "86401");
    let step = answer_zip(&mut db, &secret(), (&msg, request), Settings::default()).await;
    assert_eq!(step, Err(IntakeError::NoConsent));
    assert_eq!(rows(&mut db, request, OUT_OF_AREA_TEMPLATE).await, 0);
    assert!(still_open(&mut db, request).await);
}

/// INT-049, D-5848: an `sms` request's unusable ZIP is asked again once, then waited on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_sms_request_zip_is_asked_again_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x86503);
    let request = sms(&mut db, contact).await;
    let (s, settings) = (secret(), Settings::default());
    let ask = text_in(contact, "hello");
    ask_zip(&mut db, &s, (&ask, request), settings)
        .await
        .expect("ask");
    assert_eq!(rows(&mut db, request, ZIP_QUESTION_TEMPLATE).await, 1);
    let reply = TextIn {
        inbox_id: Uuid::from_u128(0x86505),
        received_at: at(2),
        ..text_in(contact, "not sure")
    };
    let step = answer_zip(&mut db, &s, (&reply, request), settings).await;
    let Ok(ZipStep::AskedAgain(queued)) = step else {
        panic!("asked again")
    };
    assert_eq!(queued.template, ZIP_AGAIN_TEMPLATE);
    let last = TextIn {
        inbox_id: Uuid::from_u128(0x86506),
        received_at: at(3),
        ..text_in(contact, "not sure")
    };
    let waited = answer_zip(&mut db, &s, (&last, request), settings).await;
    assert_eq!(waited, Ok(ZipStep::Waiting));
    assert_eq!(rows(&mut db, request, ZIP_AGAIN_TEMPLATE).await, 1);
}

/// TXT-034, D-5848: the ZIP page variants return the question, the second ask and the
/// out-of-area reply with zero outbox rows; the close and marker effects are the text path's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_zip_page_variants_return_replies_and_queue_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 52).await;
    let (before, settings) = (all_rows(&mut db).await, Settings::default());
    let ask = text_in(contact, "hello");
    let page = ask_zip_for_page(&mut db, session, (&ask, request), settings).await;
    assert_eq!(page.expect("page").template, ZIP_QUESTION_TEMPLATE);
    let unsure = TextIn {
        inbox_id: Uuid::from_u128(0x86521),
        ..text_in(contact, "not sure")
    };
    let again = answer_zip_for_page(&mut db, session, (&unsure, request), settings).await;
    let Ok(ZipStep::AskedAgain(page)) = again else {
        panic!("asked again")
    };
    assert_eq!(page.template, ZIP_AGAIN_TEMPLATE);
    let far = TextIn {
        inbox_id: Uuid::from_u128(0x86522),
        ..text_in(contact, "86401")
    };
    let out = answer_zip_for_page(&mut db, session, (&far, request), settings).await;
    let Ok(ZipStep::OutOfArea(Some(page))) = out else {
        panic!("out of area")
    };
    assert_eq!(
        (page.template, page.conversation),
        (OUT_OF_AREA_TEMPLATE, request)
    );
    assert_eq!(all_rows(&mut db).await, before);
    assert!(closed(&mut db, request).await);
}

/// TXT-034, D-5848: a wrong session, or an `sms` request, gets no page reply and nothing closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_page_variant_refuses_a_wrong_session_and_an_sms_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 53).await;
    let settings = Settings::default();
    let far = text_in(contact, "86401");
    let wrong = answer_zip_for_page(&mut db, Uuid::from_u128(9), (&far, request), settings).await;
    assert_eq!(wrong, Err(IntakeError::UnknownRequest));
    assert!(still_open(&mut db, request).await);
    let texter = Uuid::from_u128(0x86531);
    let by_text = sms(&mut db, texter).await;
    let before = all_rows(&mut db).await;
    let msg = text_in(texter, "86401");
    let page = answer_zip_for_page(&mut db, Uuid::from_u128(9), (&msg, by_text), settings).await;
    assert_eq!(page, Err(IntakeError::UnknownRequest));
    assert!(still_open(&mut db, by_text).await);
    assert_eq!(all_rows(&mut db).await, before);
}

/// INT-017, D-5848: the routing page variants return the count line and the close reply with no
/// outbox row, and the request closes as on the text path.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_routing_page_variants_return_replies_and_queue_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 54).await;
    let job = job_of(&mut db, request).await;
    let before = all_rows(&mut db).await;
    let msg = text_in(contact, WORDS);
    let (req, route) = (plumbing(), routing(request, &msg));
    let told =
        tell_coverage_for_page(&mut db, session, (&req, Coverage::Send(3), job), &route).await;
    let page = told.expect("told").expect("a reply");
    assert_eq!(page.template, COUNT_MANY_TEMPLATE);
    assert!(page.body.contains('3'));
    assert!(still_open(&mut db, request).await);
    let out = apply_for_page(&mut db, session, (&req, Outcome::OutOfArea), &route).await;
    assert_eq!(
        out.expect("out").expect("reply").template,
        OUT_OF_AREA_TEMPLATE
    );
    assert_eq!(all_rows(&mut db).await, before);
    assert!(closed(&mut db, request).await);
}

/// D-5848: a refused routing page variant rolls the close back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_refused_routing_page_variant_keeps_the_request_open(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 55).await;
    let msg = text_in(contact, WORDS);
    let (req, route) = (plumbing(), routing(request, &msg));
    let out = apply_for_page(
        &mut db,
        Uuid::from_u128(9),
        (&req, Outcome::OutOfArea),
        &route,
    )
    .await;
    assert_eq!(out, Err(IntakeError::UnknownRequest));
    assert!(still_open(&mut db, request).await);
}

/// JOB-021, D-5848: an `sms` request's single-job close keeps its `[job]` subject on the guarded
/// text; a request with no record is refused and its job stays open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_last_job_close_keeps_its_job_subject(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x86561);
    let request = sms(&mut db, contact).await;
    let job = job_of(&mut db, request).await;
    let msg = text_in(contact, "close");
    let (closing, queued) = answer_close(&mut db, &secret(), &msg).await.expect("close");
    assert!(matches!(closing, Closing::Closed(ref n) if n.len() == 1));
    assert_eq!(queued.expect("text").template, JOB_CLOSED_TEMPLATE);
    assert_eq!(rows(&mut db, job, JOB_CLOSED_TEMPLATE).await, 1);
    assert!(closed(&mut db, request).await);
    let bare = Uuid::from_u128(0x86562);
    let other = no_consent(&mut db, bare).await;
    let job = job_of(&mut db, other).await;
    let refused = answer_close(&mut db, &secret(), &text_in(bare, "close")).await;
    assert_eq!(refused.err(), Some(IntakeError::NoConsent));
    assert!(still_open(&mut db, other).await);
    assert_eq!(rows(&mut db, job, JOB_CLOSED_TEMPLATE).await, 0);
}

/// TXT-034, D-5848: the close page variant returns the confirmation with no outbox row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_close_page_variant_returns_the_confirmation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 56).await;
    job_of(&mut db, request).await;
    let before = all_rows(&mut db).await;
    let msg = text_in(contact, "close");
    let done = answer_close_for_page(&mut db, session, &msg)
        .await
        .expect("close");
    assert_eq!(done.1.expect("page").template, JOB_CLOSED_TEMPLATE);
    assert_eq!(all_rows(&mut db).await, before);
    assert!(closed(&mut db, request).await);
}

/// CON-034, D-5848: the help auto-answer page variant returns the answer, writes its audit row
/// once and queues nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_help_page_variant_returns_the_answer_and_audits_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 57).await;
    let before = all_rows(&mut db).await;
    let msg = text_in(contact, "what does it cost");
    let asked = HelpAsked {
        question: HelpQuestion::Cost,
        spanish: false,
    };
    let to = (&secret(), session);
    let page = auto_answer_for_page(&mut db, to, &msg, (request, false), asked).await;
    assert!(!page.expect("page").expect("answer").body.is_empty());
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'help.auto_answered'",
    )
    .bind(msg.inbox_id)
    .fetch_one(&mut *db)
    .await
    .expect("audits");
    assert_eq!(audits, 1);
    assert_eq!(all_rows(&mut db).await, before);
}

fn keys() -> JobTextKeys {
    JobTextKeys::new(IdSecret::new(1, secret()).expect("id"), secret(), vault())
}

/// A homeowner with a fake vault number texts in; her job walks to Quotes ready and every window
/// ends, which queues TXT-042's event: (request, event).
async fn quotes_in(db: &mut PgConnection) -> (Uuid, JobText) {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from("+19285550141".to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let request = sms(db, her).await;
    let job = job_of(db, request).await;
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, at(1), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    let windows = Windows {
        quoted: 2,
        sent: 3,
        choosable: 2,
    };
    let ended = all_windows_ended(db, job, windows, at(1)).await;
    assert!(ended.expect("windows").applied().is_some());
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 ORDER BY id LIMIT 1",
    )
    .bind(TEXT_KIND)
    .bind(job.to_string())
    .fetch_one(&mut *db)
    .await
    .expect("event");
    (request, parse_job_text(&payload).expect("parsed"))
}

/// CON-021, D-5848: a job text of a request with its own `sms` record is not skipped for consent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_job_text_of_a_request_with_its_own_sms_record_goes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, text) = quotes_in(&mut db).await;
    let step = job_text_step(&mut db, &keys(), &text, at(0))
        .await
        .expect("step");
    assert!(!matches!(
        step,
        JobTextStep::Skipped(JobTextSkip::NoConsent)
    ));
}

/// CON-021, D-5848: the same contact's `sms` record on another request never lets this request's
/// job text go (the old per-contact gate would have passed it).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_job_text_never_borrows_another_requests_consent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, text) = quotes_in(&mut db).await;
    let other: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at, closed_at) \
         SELECT homeowner_id, 'en', $2, 'consent', now(), now(), now() \
         FROM intake.conversation WHERE id = $1 RETURNING id",
    )
    .bind(request)
    .bind(Uuid::from_u128(0x86581))
    .fetch_one(&mut *db)
    .await
    .expect("other request");
    sqlx::query("UPDATE intake.consent_record SET conversation_id = $2 WHERE conversation_id = $1")
        .bind(request)
        .bind(other)
        .execute(&mut *db)
        .await
        .expect("move record");
    let before = all_rows(&mut db).await;
    let step = job_text_step(&mut db, &keys(), &text, at(0))
        .await
        .expect("step");
    assert!(matches!(step, JobTextStep::Skipped(JobTextSkip::NoConsent)));
    assert_eq!(all_rows(&mut db).await, before);
}

async fn records(db: &mut PgConnection, request: Uuid, channel: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1 AND channel = $2",
    )
    .bind(request)
    .bind(channel)
    .fetch_one(db)
    .await
    .expect("records")
}

/// T801, D-5848: the old out-of-area SMS sink refuses and rolls back a web-only request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t801_web_only_routing_text_refused(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 61).await;
    let msg = text_in(contact, "86401");
    assert_eq!(all_rows(&mut db).await, 0);
    let step = answer_zip(&mut db, &secret(), (&msg, request), Settings::default()).await;
    assert_eq!(step, Err(IntakeError::NoConsent));
    assert_eq!(all_rows(&mut db).await, 0);
    assert!(still_open(&mut db, request).await);
}
