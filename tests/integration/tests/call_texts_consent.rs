//! T693 (CON-005, CON-021, TXT-027, TXT-030; D-5848, D-6926): the who's-calling text and the
//! missed-call text go only to a request with its own `sms` consent record. Through the
//! composition's entry points (`run_whos_calling_consented`, `run_unreachable_step_consented`)
//! with the real `intake::api::job_sms_consented`: a released pick on a web-chat-only request
//! (only a `web_chat` record) queues no text and reads no phone, and the missed-call email copy
//! goes when an email is on file; the same pick on a texted-in request queues both as today,
//! also once that request is closed (INT-038); a failed consent read queues nothing and fails
//! the task; a job no request holds queues nothing.
//! Fake numbers (+192855501xx), names, words and IDs only.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use laftly_calls::api::{
    JobLanguage, JobSms, WHOS_CALLING_KIND, WhosCalling, queue_whos_calling,
    run_whos_calling_consented,
};
use laftly_core::api::{Claimed, Guarded, HandlerError};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, JobStart, Opened, TextIn, begin_job,
    chat_message, check_code, job_language, job_sms_consented, receive_text, send_code, start_chat,
};
use laftly_jobs::api::{JobStatus, move_to};
use laftly_messaging::api::Language;
use laftly_ops::api::Actor;
use laftly_picks::api::{
    ContactChoice, NOTICE_QUEUED_ACTION, Step, StepParts, UNREACHABLE_STEP_KIND,
    record_contact_choice, run_unreachable_step_consented,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const WORDS: &str = "Hi, I need help, my kitchen sink is leaking";
const NAME: &str = "Sample Pipe Co 693";
const LINE: &str = "+19285550199";
const CODE: &str = "246810";

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// How the request holding the job was opened.
#[derive(Clone, Copy, Debug)]
enum Request {
    /// By her first text: an `sms` consent record.
    Texted,
    /// By her first text, then closed (INT-038) before the business calls.
    TextedClosed,
    /// By the web chat only: a `web_chat` consent record and no `sms` one.
    WebOnly,
    /// No request holds the job.
    Unheld,
}

fn language(
    db: &mut PgConnection,
    job: Uuid,
) -> Pin<Box<dyn Future<Output = Option<Language>> + Send + '_>> {
    Box::pin(async move { job_language(db, job).await.ok() })
}

/// The composition's consent source: `intake::api::job_sms_consented`, `None` on a failed read.
fn consented(
    db: &mut PgConnection,
    job: Uuid,
) -> Pin<Box<dyn Future<Output = Option<bool>> + Send + '_>> {
    Box::pin(async move { job_sms_consented(db, job).await.ok() })
}

/// A consent source whose read always fails.
fn failed_read(
    _: &mut PgConnection,
    _: Uuid,
) -> Pin<Box<dyn Future<Output = Option<bool>> + Send + '_>> {
    Box::pin(async { None })
}

const LANGUAGE: JobLanguage = language;
const REAL: JobSms = consented;
const FAILS: JobSms = failed_read;

/// Arizona wall time on November `day`, 2026.
fn az(day: i8, hour: i8, minute: i8) -> Timestamp {
    let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(-7));
    let civil = date(2026, 11, day).at(hour, minute, 0, 0);
    civil.to_zoned(zone).expect("time").timestamp()
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://fake@localhost/fake".to_owned());
    Vault::new(&key(0x69), &key(0x93), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-t693-000".to_owned())
}

fn next() -> usize {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A fake vault contact with a fresh textable number, and an email when `email`.
async fn contact(db: &mut PgConnection, email: bool) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from("Dana Testperson")),
        phone: Some(SecretString::from(format!("+192855501{:02}", next()))),
        email: email.then(|| SecretString::from("dana@example.test")),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// A request opened by her first text (an `sms` consent record).
async fn texted_request(db: &mut PgConnection) -> Uuid {
    let her = contact(db, false).await;
    let inbound = Inbound {
        words: WORDS,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: her,
        inbound,
        received_at: az(1, 9, 0),
    };
    let handled = receive_text(db, &secret(), &msg, Settings::default()).await;
    handled.expect("open").conversation.expect("request")
}

/// The web chat's code step: a fake send, only [`CODE`] checks.
struct ChatVerify;

impl CodeStep for ChatVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == CODE)
    }
}

/// A verified web-chat-only request (a `web_chat` consent record, never an `sms` one).
async fn web_request(db: &mut PgConnection) -> Uuid {
    let n = next();
    let key = SecretString::from(format!("fake-t693-chat-session-{n}"));
    let phone = SecretString::from(format!("928-555-01{n:02}"));
    let (v, s, at) = (vault(), secret(), az(1, 9, 0));
    start_chat(db, &key, None, at).await.expect("chat");
    let first = ChatIn {
        message_id: Uuid::new_v4(),
        words: WORDS,
        received_at: at,
    };
    let settings = Settings::default();
    chat_message(db, &s, &key, &first, settings)
        .await
        .expect("message");
    send_code(db, (&v, &ChatVerify), &key, &phone, at)
        .await
        .expect("send");
    let chat = ChatSettings {
        language: Language::En,
        settings,
        ip: None,
    };
    let checked = check_code(db, (&s, &v, &ChatVerify), &key, (&phone, CODE), (chat, at)).await;
    let Ok(Checked::Verified(conversation, _)) = checked else {
        panic!("web request not verified")
    };
    conversation
}

/// A Connected job held by a request of kind `request` (none for [`Request::Unheld`]).
async fn connected_job(db: &mut PgConnection, request: Request) -> Uuid {
    let conversation = match request {
        Request::Texted | Request::TextedClosed => Some(texted_request(db).await),
        Request::WebOnly => Some(web_request(db).await),
        Request::Unheld => None,
    };
    let job = match conversation {
        Some(conversation) => {
            let start = JobStart {
                conversation,
                words: WORDS,
                emergency: false,
                trade: "plumbing",
                at: az(1, 9, 0),
            };
            let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
                panic!("a new job");
            };
            job
        }
        None => laftly_jobs::api::create(db, az(1, 9, 0), false, Actor::System)
            .await
            .expect("job"),
    };
    connect(db, job).await;
    if let (Request::TextedClosed, Some(conversation)) = (request, conversation) {
        close(db, conversation).await;
    }
    job
}

/// Closes request `conversation` as `models::close_request` does (INT-038): its close time set
/// and its `job.%` links dropped; its `intake.request_job` rows stay (D-4748).
async fn close(db: &mut PgConnection, conversation: Uuid) {
    sqlx::query("UPDATE intake.conversation SET closed_at = opened_at WHERE id = $1")
        .bind(conversation)
        .execute(&mut *db)
        .await
        .expect("close");
    sqlx::query(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%'",
    )
    .bind(conversation)
    .execute(&mut *db)
    .await
    .expect("links");
}

/// Moves `job` through its arrows to Connected.
async fn connect(db: &mut PgConnection, job: Uuid) {
    let path = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    for pair in path.windows(2) {
        let moved = move_to(db, job, (pair[0], pair[1]), az(1, 9, 0), Actor::System).await;
        assert_eq!(moved, Ok(Guarded::Applied(())));
    }
}

/// A fake business named [`NAME`].
async fn business(db: &mut PgConnection) -> Uuid {
    let id = laftly_businesses::api::create(db, false, az(1, 9, 0))
        .await
        .expect("business");
    laftly_businesses::api::save_business_name(db, id, (NAME, None), None)
        .await
        .expect("name");
    id
}

/// The masked line of `job` between her and `business`; its ID.
async fn open_line(db: &mut PgConnection, (job, homeowner, business): (Uuid, Uuid, Uuid)) -> Uuid {
    sqlx::query_scalar("INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared, assigned_at) VALUES ($1, $2, $3, $4, false, $5) RETURNING id")
        .bind(job).bind(homeowner).bind(business).bind(LINE).bind(az(1, 9, 0).to_sqlx())
        .fetch_one(&mut *db).await.expect("line")
}

/// The paid pick of `business` on `job`, released to `homeowner` as a masked call.
async fn released_pick(
    db: &mut PgConnection,
    (job, business, homeowner): (Uuid, Uuid, Uuid),
    released: Timestamp,
) -> Uuid {
    let at = az(1, 9, 0);
    let pick: Uuid = sqlx::query_scalar("INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) VALUES ($1, $2, 1, 'page', 'paid', $3) RETURNING id")
        .bind(job).bind(business).bind(at.to_sqlx()).fetch_one(&mut *db).await.expect("pick");
    sqlx::query("INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at, contact_id, mail_chosen) VALUES ($1, $2, $3, 'paid', $4, $5, false)")
        .bind(pick).bind(job).bind(business).bind(released.to_sqlx()).bind(homeowner)
        .execute(&mut *db).await.expect("release");
    record_contact_choice(db, pick, ContactChoice::Call, at)
        .await
        .expect("choice");
    pick
}

/// What a run left behind for one homeowner and pick.
#[derive(Debug, PartialEq, Eq)]
struct Left {
    texts: i64,
    emails: i64,
    phone_reads: i64,
    notice_marks: i64,
}

async fn left(pool: &PgPool, homeowner: Uuid, pick: Uuid) -> Left {
    let count = |sql: &'static str, id: Uuid| async move {
        sqlx::query_scalar::<_, i64>(sql)
            .bind(id)
            .fetch_one(pool)
            .await
            .expect("count")
    };
    Left {
        texts: count("SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1", homeowner).await,
        emails: count("SELECT count(*) FROM messaging.email_outbox WHERE recipient_id = $1", homeowner).await,
        phone_reads: count("SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action LIKE 'vault_read.%' AND field = 'phone'", homeowner).await,
        notice_marks: sqlx::query_scalar::<_, i64>("SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = $2")
            .bind(pick).bind(NOTICE_QUEUED_ACTION).fetch_one(pool).await.expect("marks"),
    }
}

/// The only template ID queued for `homeowner`, if any.
async fn templates(pool: &PgPool, homeowner: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT template_id FROM messaging.outbox WHERE recipient_id = $1 ORDER BY template_id",
    )
    .bind(homeowner)
    .fetch_all(pool)
    .await
    .expect("templates")
}

fn task(kind: &str, payload: serde_json::Value) -> Claimed {
    Claimed {
        id: 0,
        kind: kind.to_owned(),
        payload,
        attempts: 1,
    }
}

/// Queues and runs the who's-calling task for a pick on a job held by `request`, reading consent
/// through `sms`; the run's result, her contact and the pick.
async fn whos_calling(
    pool: &PgPool,
    request: Request,
    sms: JobSms,
) -> (Result<(), HandlerError>, Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("conn");
    let job = connected_job(&mut db, request).await;
    let business = business(&mut db).await;
    let homeowner = contact(&mut db, false).await;
    open_line(&mut db, (job, homeowner, business)).await;
    let call = WhosCalling {
        pick: released_pick(&mut db, (job, business, homeowner), az(1, 9, 0)).await,
        job,
        job_number: laftly_jobs::api::job_number(&mut db, job).await.expect("n"),
        business,
        homeowner,
        email_contact: false,
        emergency: false,
    };
    let now = az(2, 10, 0);
    assert!(
        queue_whos_calling(&mut db, &call, now)
            .await
            .expect("queue")
    );
    let payload = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'pick' = $2::text",
    )
    .bind(WHOS_CALLING_KIND)
    .bind(call.pick)
    .fetch_one(pool)
    .await
    .expect("task");
    let keys = (&vault(), &secret());
    let claimed = task(WHOS_CALLING_KIND, payload);
    let release: laftly_calls::api::CallRelease =
        |db, call| Box::pin(laftly_picks::api::calling_release(db, call));
    let ran =
        run_whos_calling_consented(pool.clone(), keys, (LANGUAGE, sms, release), claimed, now)
            .await;
    (ran, homeowner, call.pick)
}

/// The business-call step calls no Stripe method.
struct NoStripe;

impl PaymentsAdapter for NoStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("nothing is charged here")
    }
    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        panic!("no intent is read here")
    }
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("nothing is refunded here")
    }
}

fn parts() -> Arc<StepParts<NoStripe>> {
    let postal = laftly_messaging::api::PostalAddress::new(
        "PO Box 1234, Lake Havasu City, AZ 86405",
        laftly_messaging::api::MailboxKind::PoBox,
    )
    .expect("postal");
    Arc::new(StepParts {
        stripe: Some(NoStripe),
        secret: secret(),
        vault: Some(vault()),
        postal: Some(postal),
    })
}

/// A paid, released pick on a job held by `request` with one unanswered business call; her
/// textable contact has an email on file. Runs the business-call step reading consent through
/// `sms`; the run's result, her contact and the pick.
async fn missed_call(
    pool: &PgPool,
    request: Request,
    sms: JobSms,
) -> (Result<(), HandlerError>, Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("conn");
    let job = connected_job(&mut db, request).await;
    let business = business(&mut db).await;
    let homeowner = contact(&mut db, true).await;
    let line = open_line(&mut db, (job, homeowner, business)).await;
    let pick = released_pick(&mut db, (job, business, homeowner), az(2, 9, 0)).await;
    sqlx::query("INSERT INTO calls.call_log (line_id, call_sid, caller, answered_by, length_seconds, reached_45s, ended_at) VALUES ($1, 'CA' || md5($1::text), 'business', 'nobody', 20, false, $2)")
        .bind(line).bind(az(2, 10, 0).to_sqlx()).execute(&mut *db).await.expect("call");
    let payload = json!({"pick": pick, "step": Step::BusinessCall.code()});
    let claimed = task(UNREACHABLE_STEP_KIND, payload);
    let (now, p) = (az(2, 10, 1), parts());
    let ran = run_unreachable_step_consented(pool.clone(), p, (LANGUAGE, sms), claimed, now).await;
    (ran, homeowner, pick)
}

const NOTHING: Left = Left {
    texts: 0,
    emails: 0,
    phone_reads: 0,
    notice_marks: 0,
};

/// CON-005, CON-021, D-6926: a web-chat-only request gets no who's-calling text; the task
/// finishes without reading her phone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_web_only_request_gets_no_whos_calling_text_and_no_phone_read(pool: PgPool) {
    let (ran, homeowner, pick) = whos_calling(&pool, Request::WebOnly, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(left(&pool, homeowner, pick).await, NOTHING);
}

/// CON-005, TXT-030, FEE-022, D-6926: a web-chat-only request gets no missed-call text and no
/// phone read; the TXT-030 email copy goes instead and the notice counts as queued.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_web_only_request_gets_the_missed_call_email_copy_not_the_text(pool: PgPool) {
    let (ran, homeowner, pick) = missed_call(&pool, Request::WebOnly, REAL).await;
    assert_eq!(ran, Ok(()));
    let expected = Left {
        emails: 1,
        notice_marks: 1,
        ..NOTHING
    };
    assert_eq!(left(&pool, homeowner, pick).await, expected);
}

/// TXT-027, TXT-030: a request opened by her text gets both texts as before, after reading her
/// phone for her send window.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_texted_request_gets_both_texts(pool: PgPool) {
    let (ran, homeowner, _) = whos_calling(&pool, Request::Texted, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(templates(&pool, homeowner).await, ["whos_calling"]);
    let (ran, homeowner, pick) = missed_call(&pool, Request::Texted, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(templates(&pool, homeowner).await, ["caller_missed"]);
    let after = left(&pool, homeowner, pick).await;
    assert_eq!((after.emails, after.notice_marks), (0, 1));
    assert!(after.phone_reads > 0, "her send window read her phone");
}

/// CON-005, D-6926, D-6949: a texted-in request closed (INT-038) before the business calls
/// still gets both texts; its own `sms` consent is read whether or not it is still open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_closed_texted_request_still_gets_both_texts(pool: PgPool) {
    let (ran, homeowner, _) = whos_calling(&pool, Request::TextedClosed, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(templates(&pool, homeowner).await, ["whos_calling"]);
    let (ran, homeowner, _) = missed_call(&pool, Request::TextedClosed, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(templates(&pool, homeowner).await, ["caller_missed"]);
}

/// D-6926: a failed consent read queues nothing, reads no phone and fails the task (fail closed).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failed_consent_read_queues_nothing_and_fails_the_task(pool: PgPool) {
    let (ran, homeowner, pick) = whos_calling(&pool, Request::Texted, FAILS).await;
    assert!(ran.is_err(), "who's-calling task fails");
    assert_eq!(left(&pool, homeowner, pick).await, NOTHING);
    let (ran, homeowner, pick) = missed_call(&pool, Request::Texted, FAILS).await;
    assert!(ran.is_err(), "missed-call step fails");
    assert_eq!(left(&pool, homeowner, pick).await, NOTHING);
}

/// CON-021, D-6926: a job no request holds is never texted: no who's-calling text, no missed-call
/// text and no phone read (the email copy is the only notice).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_job_no_request_holds_queues_no_text(pool: PgPool) {
    let (ran, homeowner, pick) = whos_calling(&pool, Request::Unheld, REAL).await;
    assert_eq!(ran, Ok(()));
    assert_eq!(left(&pool, homeowner, pick).await, NOTHING);
    let (ran, homeowner, pick) = missed_call(&pool, Request::Unheld, REAL).await;
    assert_eq!(ran, Ok(()));
    let expected = Left {
        emails: 1,
        notice_marks: 1,
        ..NOTHING
    };
    assert_eq!(left(&pool, homeowner, pick).await, expected);
}
