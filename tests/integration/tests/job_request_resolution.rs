//! T894; TD-CON-03, TD-TXT-06, TD-TXT-04, TD-JOB-03, TD-JOB-05.
//! CON-021, CON-007, TXT-017, TXT-011; D-5848, D-6038, D-6158. Fake data only.
//! Real job text, quote update, job opening and numbered CLOSE paths.

use askhava_core::api::IdSecret;
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    JobStart, JobText, JobTextKeys, JobTextSkip, JobTextStep, Opened, QuoteUpdateStep, RawReply,
    Reply, TextIn, begin_job, job_homeowner, job_text_step, parse_job_text, quote_update_step,
    receive_raw_reply, receive_text,
};
use askhava_jobs::api::rules::Windows;
use askhava_jobs::api::{
    JobStatus, TEXT_KIND, all_windows_ended, create, current, job_number, move_to,
};
use askhava_messaging::api::{Language, UpdateChannel, set_update_channel};
use askhava_ops::api::Actor;
use askhava_privacy::api::{NewContact, Vault, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const WORDS: &str = "my kitchen sink is leaking under the cabinet";

/// Fake outbox secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Fixed daytime clock.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Open a request through the carrier entry and assert SMS consent.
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

/// Count every outbox row.
async fn all_rows(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(db)
        .await
        .expect("all rows")
}

/// Dispatcher keys for the fake vault.
fn keys() -> JobTextKeys {
    JobTextKeys::new(IdSecret::new(1, secret()).expect("id"), secret(), vault())
}

/// Count consent records for the exact request and channel.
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

/// Distinct inbox IDs, including numbered close turns.
fn text_in(contact: Uuid, words: &str) -> TextIn<'_> {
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
        received_at: at(0),
    }
}

/// A real fake vault phone, suitable for the daytime send-window check.
async fn contact(db: &mut PgConnection, phone: &str) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    let id = store_contact(db, &vault(), &new).await.expect("contact");
    set_update_channel(db, id, UpdateChannel::Text, at(0))
        .await
        .expect("channel");
    id
}

/// Open a job by the same production path as an ALSO/SPLIT fixture.
async fn open_job(db: &mut PgConnection, request: Uuid, trade: &str) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: WORDS,
        emergency: false,
        trade,
        at: at(1),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("new job");
    };
    job
}

/// An eligible job and actual all-quotes-in event, copied from guarded_direct_callers.
async fn quotes_in(db: &mut PgConnection) -> (Uuid, Uuid, JobText) {
    let her = contact(db, "+19285550141").await;
    let request = sms(db, her).await;
    let job = open_job(db, request, "plumbing").await;
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        assert!(
            move_to(db, job, step, at(1), Actor::System)
                .await
                .expect("move")
                .applied()
                .is_some()
        );
    }
    let windows = Windows {
        quoted: 2,
        sent: 3,
        choosable: 2,
    };
    assert!(
        all_windows_ended(db, job, windows, at(1))
            .await
            .expect("windows")
            .applied()
            .is_some()
    );
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 AND payload->>'template' = 'all_quotes_in' ORDER BY id LIMIT 1",
    ).bind(TEXT_KIND).bind(job.to_string()).fetch_one(&mut *db).await.expect("event");
    (request, her, parse_job_text(&payload).expect("parsed"))
}

/// Assert exact new row and subject IDs at the actual queued ID.
async fn exact(db: &mut PgConnection, text: &JobText, her: Uuid) {
    let before = all_rows(db).await;
    let result = job_text_step(db, &keys(), text, at(20))
        .await
        .expect("step");
    let JobTextStep::Queued(queued) = result else {
        panic!("expected queued: {result:?}");
    };
    assert_eq!(queued.template, text.template);
    let row: (String, Uuid, Vec<Uuid>) = sqlx::query_as(
        "SELECT template_id, recipient_id, subject_ids FROM messaging.outbox WHERE id = $1",
    )
    .bind(queued.outbox_id)
    .fetch_one(&mut *db)
    .await
    .expect("row");
    assert_eq!(row, (text.template.to_owned(), her, vec![text.job]));
    assert_eq!(all_rows(db).await, before + 1);
}

/// Real quote event on request B must not borrow the same contact's request A consent.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn quote_update_never_borrows_sms(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, her, text) = quotes_in(&mut db).await;
    // Fixture-only consent relocation, exactly as guarded_direct_callers does, as DB owner.
    let other: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, consent_template, consent_sent_at, opened_at, closed_at) SELECT homeowner_id, 'en', $2, 'consent', now(), now(), now() FROM intake.conversation WHERE id = $1 RETURNING id",
    ).bind(request).bind(Uuid::new_v4()).fetch_one(&mut *db).await.expect("other");
    sqlx::query("UPDATE intake.consent_record SET conversation_id = $2 WHERE conversation_id = $1")
        .bind(request)
        .bind(other)
        .execute(&mut *db)
        .await
        .expect("relocate");
    assert_eq!(records(&mut db, other, "sms").await, 1);
    assert_eq!(records(&mut db, request, "sms").await, 0);
    let owner = job_homeowner(&mut db, text.job)
        .await
        .expect("owner")
        .expect("open");
    assert_eq!((owner.conversation, owner.contact), (request, her));
    assert_eq!(
        current(&mut db, text.job).await.expect("job").status,
        JobStatus::QuotesReady
    );
    let before = all_rows(&mut db).await;
    let result = quote_update_step(&mut db, &keys(), (text.job, false), at(20))
        .await
        .expect("step");
    assert_eq!(result, QuoteUpdateStep::Skipped(JobTextSkip::NoConsent));
    assert_eq!(all_rows(&mut db).await, before);
}

/// Positive control: exact actual all-quotes-in row; a replay cannot duplicate it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn eligible_job_text_exact_row(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, her, text) = quotes_in(&mut db).await;
    assert_eq!(text.template, "all_quotes_in");
    exact(&mut db, &text, her).await;
    let before = all_rows(&mut db).await;
    assert_eq!(
        job_text_step(&mut db, &keys(), &text, at(20))
            .await
            .expect("replay"),
        JobTextStep::Skipped(JobTextSkip::AlreadyQueued)
    );
    assert_eq!(all_rows(&mut db).await, before);
}

/// Close one numbered job via the real text router, not a hand-set timestamp.
async fn close(db: &mut PgConnection, her: Uuid, job: Uuid, minute: i64) {
    let number = job_number(db, job).await.expect("number");
    let words = format!("CLOSE {number}");
    let mut msg = text_in(her, &words);
    msg.received_at = at(minute);
    let raw = SecretString::from(words.clone());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let reply = receive_raw_reply(db, &secret(), (&msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply");
    assert!(matches!(reply, Reply::Closed(_, _)));
    assert_eq!(
        current(db, job).await.expect("job").status,
        JobStatus::Cancelled
    );
}

/// Read whether the request was closed by the production close path.
async fn closed(db: &mut PgConnection, request: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
        .bind(request)
        .fetch_one(db)
        .await
        .expect("closed")
}

/// A synthetic supported dispatcher event with current job version, not a claimed CLOSE emission.
async fn event(db: &mut PgConnection, job: Uuid) -> JobText {
    let version = current(db, job).await.expect("job").version;
    let number = job_number(db, job).await.expect("number");
    JobText {
        job,
        version,
        template: "closed_no_quotes",
        values: json!({"job": number}),
    }
}

/// Second job survives removal of legacy answer markers when both real CLOSEs complete.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn second_job_after_real_close(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = contact(&mut db, "+19285550142").await;
    let request = sms(&mut db, her).await;
    let first = open_job(&mut db, request, "plumbing").await;
    let second = open_job(&mut db, request, "hvac").await;
    let first_link: Uuid =
        sqlx::query_scalar("SELECT job_id FROM intake.conversation WHERE id = $1")
            .bind(request)
            .fetch_one(&mut *db)
            .await
            .expect("first link");
    assert_eq!(first_link, first);
    close(&mut db, her, first, 10).await;
    assert!(!closed(&mut db, request).await);
    close(&mut db, her, second, 11).await;
    assert!(closed(&mut db, request).await);
    let links: Vec<Uuid> =
        sqlx::query_scalar("SELECT job_id FROM intake.request_job WHERE conversation_id = $1")
            .bind(request)
            .fetch_all(&mut *db)
            .await
            .expect("links");
    assert_eq!(links.len(), 2);
    assert!(links.contains(&first) && links.contains(&second));
    let markers: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%'")
        .bind(request).fetch_one(&mut *db).await.expect("markers");
    assert_eq!(markers, 0);
    assert_eq!(job_homeowner(&mut db, second).await.expect("owner"), None);
    let text = event(&mut db, second).await;
    exact(&mut db, &text, her).await;
}

/// Both public entry points must refuse ambiguity and leave the entire outbox alone.
async fn no_request(db: &mut PgConnection, text: &JobText) {
    let before = all_rows(db).await;
    assert_eq!(job_homeowner(db, text.job).await.expect("owner"), None);
    assert_eq!(
        job_text_step(db, &keys(), text, at(20))
            .await
            .expect("text"),
        JobTextStep::Skipped(JobTextSkip::NoRequest)
    );
    assert_eq!(
        quote_update_step(db, &keys(), (text.job, false), at(20))
            .await
            .expect("update"),
        QuoteUpdateStep::Skipped(JobTextSkip::NoRequest)
    );
    assert_eq!(all_rows(db).await, before);
}

/// Add a competing durable mapping, even when its request is closed.
async fn ambiguous(db: &mut PgConnection, close_other: bool) {
    let (_, _, text) = quotes_in(db).await;
    let other = contact(db, "+19285550143").await;
    let request = sms(db, other).await;
    if close_other {
        let job = open_job(db, request, "plumbing").await;
        close(db, other, job, 10).await;
        assert!(closed(db, request).await);
    }
    sqlx::query("INSERT INTO intake.request_job (conversation_id, job_id, opened_at) VALUES ($1, $2, now())")
        .bind(request).bind(text.job).execute(&mut *db).await.expect("mapping");
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM intake.request_job WHERE job_id = $1")
            .bind(text.job)
            .fetch_one(&mut *db)
            .await
            .expect("mappings");
    assert_eq!(count, 2);
    no_request(db, &text).await;
}

/// Two live candidates must not pick one arbitrarily.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ambiguous_job(pool: PgPool) {
    ambiguous(&mut pool.acquire().await.expect("db"), false).await;
}

/// Closing one candidate does not make a globally ambiguous job unique.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ambiguous_with_closed_candidate(pool: PgPool) {
    ambiguous(&mut pool.acquire().await.expect("db"), true).await;
}

/// First job and its redundant durable mapping count as one request, not two.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn first_job_unique(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, her, text) = quotes_in(&mut db).await;
    let owner = job_homeowner(&mut db, text.job)
        .await
        .expect("owner")
        .expect("one");
    assert_eq!(
        (owner.conversation, owner.contact, owner.language),
        (request, her, Language::En)
    );
    exact(&mut db, &text, her).await;
}

/// An open request's second job resolves through `intake.request_job`, not the first-job link.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn open_request_second_job(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = contact(&mut db, "+19285550146").await;
    let request = sms(&mut db, her).await;
    let first = open_job(&mut db, request, "plumbing").await;
    let second = open_job(&mut db, request, "hvac").await;
    assert_ne!(first, second);
    assert!(!closed(&mut db, request).await);
    let owner = job_homeowner(&mut db, second)
        .await
        .expect("owner")
        .expect("open");
    assert_eq!(
        (owner.conversation, owner.contact, owner.language),
        (request, her, Language::En)
    );
    let text = event(&mut db, second).await;
    exact(&mut db, &text, her).await;
}

/// A historical first-job-only link is still a supported unique association.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn first_job_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = contact(&mut db, "+19285550144").await;
    let request = sms(&mut db, her).await;
    let job = create(&mut db, at(1), false, Actor::System)
        .await
        .expect("job");
    sqlx::query("UPDATE intake.conversation SET job_id = $2 WHERE id = $1")
        .bind(request)
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("first link");
    let owner = job_homeowner(&mut db, job)
        .await
        .expect("owner")
        .expect("one");
    assert_eq!((owner.conversation, owner.contact), (request, her));
    let text = event(&mut db, job).await;
    exact(&mut db, &text, her).await;
}

/// Neither a missing association nor an old answer-only marker may name a recipient.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn missing_or_legacy_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = contact(&mut db, "+19285550145").await;
    let request = sms(&mut db, her).await;
    let job = create(&mut db, at(1), false, Actor::System)
        .await
        .expect("job");
    let text = event(&mut db, job).await;
    no_request(&mut db, &text).await;
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, 'job.plumbing.home', $2, now())")
        .bind(request).bind(job.simple().to_string()).execute(&mut *db).await.expect("legacy marker");
    no_request(&mut db, &text).await;
}
