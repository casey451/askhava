//! Cross-schema fixtures for the authenticated deletion route. Fake data only.
//! Requirements: PRIV-011, PRIV-031.

use jiff::Timestamp;
use laftly_intake::api::{Answer, JobStart, Opened, begin_job, close_from_page, record_answer};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
const WORDS: &str = "the kitchen sink is leaking under the cabinet and the air is not cooling";

/// Fixture or driver adapted from `job_answers_reader.rs`.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + minute * 60).expect("time")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
async fn intake_request(db: &mut PgConnection, contact: Uuid, minute: i64) -> Uuid {
    let known: Option<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM intake.homeowner WHERE contact_id = $1 LIMIT 1",
        contact
    )
    .fetch_optional(&mut *db)
    .await
    .expect("her homeowner row");
    let homeowner: Uuid = match known {
        Some(id) => id,
        None => sqlx::query_scalar!(
            "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
            contact
        )
        .fetch_one(&mut *db)
        .await
        .expect("homeowner"),
    };
    sqlx::query_scalar!(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at) VALUES ($1, 'en', gen_random_uuid(), \
         'consent_first', to_timestamp($2::bigint), to_timestamp($2::bigint)) RETURNING id",
        homeowner,
        at(minute).as_second()
    )
    .fetch_one(&mut *db)
    .await
    .expect("conversation")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
async fn job(db: &mut PgConnection, conversation: Uuid, trade: &str, minute: i64) -> Uuid {
    let start = JobStart {
        conversation,
        words: WORDS,
        emergency: false,
        trade,
        at: at(minute),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    job
}

/// Populate real job linkage, an approved answer, property and consent evidence.
pub(super) async fn seed(pool: &PgPool, contact: Uuid) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let req = intake_request(&mut db, contact, 0).await;
    let a = job(&mut db, req, "plumbing_repair", 1).await;
    let options = [("1", "sink")];
    let given = Answer {
        conversation: req,
        question: "bank.fixture",
        options: Some(&options),
        words: "sink",
        reply: (Uuid::new_v4(), at(2)),
    };
    record_answer(&mut db, &given).await.expect("record answer");
    sqlx::query!("INSERT INTO intake.property (homeowner_id, contact_id, town, zip, created_at)
        SELECT id, contact_id, 'test_town', '86400', now() FROM intake.homeowner WHERE contact_id = $1",contact).execute(&mut *db).await.expect("property");
    sqlx::query!("INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id,
        consent_version, consented_at) SELECT homeowner_id, id, 'sms', first_inbox_id, 'v1', opened_at
        FROM intake.conversation WHERE id = $1",req).execute(&mut *db).await.expect("consent");
    close_from_page(&mut db, a, at(3)).await.expect("close");
    (req, a)
}

/// Counts scoped to the subject; no contact or answer data is printed.
pub(super) async fn counts(pool: &PgPool, contact: Uuid) -> (i64, i64, i64) {
    let row = sqlx::query!(r#"SELECT (SELECT count(*) FROM intake.intake_answer a JOIN intake.conversation c
        ON c.id = a.conversation_id JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1) AS "answers!",
        (SELECT count(*) FROM intake.property WHERE contact_id = $1) AS "properties!",
        (SELECT count(*) FROM intake.consent_record c JOIN intake.homeowner h ON h.id = c.homeowner_id
         WHERE h.contact_id = $1) AS "consents!""#, contact)
        .fetch_one(pool).await.expect("counts");
    (row.answers, row.properties, row.consents)
}

/// Count successful confirmations for this fake homeowner.
pub(super) async fn confirmed(pool: &PgPool, contact: Uuid) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM ops.audit_log WHERE actor_id = $1
        AND action = 'portals.data_delete_confirmed'"#,
        contact
    )
    .fetch_one(pool)
    .await
    .expect("audit count")
}

/// Reject address removal on this isolated test database, after the intake deletes.
pub(super) async fn fault(pool: &PgPool) {
    sqlx::query!(
        "ALTER TABLE privacy.contact ADD CONSTRAINT retention_r02_fault
        CHECK (address IS NOT NULL) NOT VALID"
    )
    .execute(pool)
    .await
    .expect("install deletion fault");
}

/// Work scheduled for held rows.
pub(super) async fn rechecks(pool: &PgPool) -> Vec<(i64, serde_json::Value)> {
    sqlx::query!(
        "SELECT id, payload FROM core.task
        WHERE kind='intake.request_purge' AND payload->>'stage'='explicit'"
    )
    .fetch_all(pool)
    .await
    .expect("rechecks")
    .into_iter()
    .map(|r| (r.id, r.payload))
    .collect()
}
