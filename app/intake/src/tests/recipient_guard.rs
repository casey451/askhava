//! T895; TD-CON-03, TD-TXT-04; CON-021, CON-007, TXT-011;
//! D-5848, D-6038, D-6039, D-6157. Fake data only.
//! Exercise the crate-private real guarded sink, not a duplicate guard.

use jiff::Timestamp;
use laftly_messaging::api::{held_words, message_log};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::api::{IntakeError, JobStart, Opened, TextIn, begin_job, receive_text};
use crate::handlers::queue_body;
use crate::rules::{Inbound, Settings};

const TEMPLATE: &str = "zip_question";
const BODY: &str = "What is the ZIP code?";

/// Fake outbox key.
/// A distinct fake id per call (the crate's `uuid` has no `v4` feature).
fn fresh() -> Uuid {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x7e57_0000);
    Uuid::from_u128(u128::from(
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    ))
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-0895".to_owned())
}

/// Fixed fixture clock.
fn at() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("time")
}

/// Open through the carrier entry and verify its own SMS record.
async fn sms(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let msg = TextIn {
        inbox_id: fresh(),
        contact,
        inbound: Inbound {
            words: "my kitchen sink leaks",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(),
    };
    let request = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open")
        .conversation
        .expect("request");
    let records = sqlx::query_scalar!(
        "SELECT count(*) AS \"count!\" FROM intake.consent_record
        WHERE conversation_id = $1 AND channel = $2",
        request,
        "sms"
    )
    .fetch_one(db)
    .await
    .expect("consent");
    assert_eq!(records, 1);
    request
}

/// Two independently consented homeowners.
async fn pair(db: &mut PgConnection) -> [(Uuid, Uuid); 2] {
    let a = Uuid::from_u128(0x89501);
    let b = Uuid::from_u128(0x89502);
    let ra = sms(db, a).await;
    let rb = sms(db, b).await;
    assert_ne!(ra, rb);
    [(ra, a), (rb, b)]
}

/// D-6457: count fresh, body-bearing homeowner rows for each fake contact separately.
async fn rows(db: &mut PgConnection, contacts: &[Uuid]) -> Vec<usize> {
    let mut counts = Vec::with_capacity(contacts.len());
    for &contact in contacts {
        counts.push(held_words(db, contact).await.expect("held rows").len());
    }
    counts
}

/// Assert an exact new row, not just the returned success.
async fn accepted(db: &mut PgConnection, subject: &[Uuid], contact: Uuid, contacts: &[Uuid]) {
    let mut expected = rows(db, contacts).await;
    let index = contacts
        .iter()
        .position(|&id| id == contact)
        .expect("contact");
    expected[index] += 1;
    let queued = queue_body(db, &secret(), (contact, TEMPLATE), subject, BODY)
        .await
        .expect("matching recipient");
    assert_eq!(queued.template, TEMPLATE);
    let entry = message_log(db, queued.outbox_id).await.expect("row");
    let row = (entry.recipient, entry.template_id, entry.subject);
    assert_eq!(row, (contact, TEMPLATE.to_owned(), subject.to_vec()));
    assert_eq!(rows(db, contacts).await, expected);
}

/// Assert the precise refusal and no new row for any fake contact in the case.
async fn refused(db: &mut PgConnection, subject: &[Uuid], contact: Uuid, contacts: &[Uuid]) {
    let before = rows(db, contacts).await;
    let result = queue_body(db, &secret(), (contact, TEMPLATE), subject, BODY).await;
    assert!(matches!(result, Err(IntakeError::NoConsent)));
    assert_eq!(rows(db, contacts).await, before);
}

/// Matching contact must still receive exactly one row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn matching_recipient(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(ra, a), (_, b)] = pair(&mut db).await;
    accepted(&mut db, &[ra, fresh()], a, &[a, b]).await;
}

/// A's consent cannot authorize a text to B.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cross_a_b(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(ra, a), (_, b)] = pair(&mut db).await;
    refused(&mut db, &[ra, fresh()], b, &[a, b]).await;
}

/// B's consent cannot authorize a text to A.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cross_b_a(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(_, a), (rb, b)] = pair(&mut db).await;
    refused(&mut db, &[rb, fresh()], a, &[a, b]).await;
}

/// A fresh recipient that is not any homeowner is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unknown_contact(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(ra, a), (_, b)] = pair(&mut db).await;
    let unknown = fresh();
    let exists = sqlx::query_scalar!(
        "SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE",
        unknown
    )
    .fetch_optional(&mut *db)
    .await
    .expect("homeowner")
    .is_some();
    assert!(!exists);
    refused(&mut db, &[ra, fresh()], unknown, &[a, b, unknown]).await;
}

/// Matching identity does not replace the consent gate.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn correct_recipient_without_consent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = fresh();
    let home = crate::models::homeowner_for(&mut db, contact, at())
        .await
        .expect("home");
    let request = crate::models::open(&mut db, (home, fresh()), ("en", "consent"), at())
        .await
        .expect("request")
        .expect("open");
    refused(&mut db, &[request], contact, &[contact]).await;
}

/// Job subjects must resolve to the same recipient, with no bypass.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn job_subject(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(ra, a), (_, b)] = pair(&mut db).await;
    let start = JobStart {
        conversation: ra,
        words: "my sink leaks",
        emergency: false,
        trade: "plumbing",
        at: at(),
    };
    let Opened::Created(job) = begin_job(&mut db, &start).await.expect("job") else {
        panic!("new job");
    };
    accepted(&mut db, &[job, fresh()], a, &[a, b]).await;
    refused(&mut db, &[job, fresh()], b, &[a, b]).await;
}

/// An empty subject or unknown first ID is not rescued by a valid tail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn malformed_subject(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [(ra, a), (_, b)] = pair(&mut db).await;
    refused(&mut db, &[], a, &[a, b]).await;
    refused(&mut db, &[fresh(), ra], a, &[a, b]).await;
}

/// CON-027: a returning contact keeps the same locked row, including its
/// physical tuple version. PostgreSQL changes ctid even on a no-op update.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn returning_contact_keeps_the_homeowner_tuple(pool: PgPool) {
    let mut tx = pool.begin().await.expect("begin");
    let contact = fresh();
    let mut versions = Vec::new();
    for _ in 0..2 {
        let id = crate::models::homeowner_for(&mut tx, contact, at())
            .await
            .expect("home");
        let version =
            sqlx::query_scalar!("SELECT ctid::text FROM intake.homeowner WHERE id = $1", id)
                .fetch_one(&mut *tx)
                .await
                .expect("version")
                .expect("tuple");
        versions.push((id, version));
    }
    assert_eq!(versions[0], versions[1]);
}
