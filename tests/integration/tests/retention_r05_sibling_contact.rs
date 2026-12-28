//! R05 — PRIV-007, INT-032; D-1799, D-5553.
//! Fake data only.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::Claimed;
use laftly_intake::api::{JobStart, Opened, begin_job, close_from_page, run_purge_at};
use laftly_privacy::api::{NewContact, PURGE_KIND, Vault, store_contact};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
const WORDS: &str = "the kitchen sink is leaking under the cabinet and the air is not cooling";
/// Fixture or driver adapted from `job_answers_reader.rs`.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + minute * 60).expect("time")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
async fn request(db: &mut PgConnection, contact: Uuid, minute: i64) -> Uuid {
    let known: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM intake.homeowner WHERE contact_id = $1 LIMIT 1")
            .bind(contact)
            .fetch_optional(&mut *db)
            .await
            .expect("her homeowner row");
    let homeowner: Uuid = match known {
        Some(id) => id,
        None => sqlx::query_scalar(
            "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
        )
        .bind(contact)
        .fetch_one(&mut *db)
        .await
        .expect("homeowner"),
    };
    sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at) VALUES ($1, 'en', gen_random_uuid(), \
         'consent_first', $2, $2) RETURNING id",
    )
    .bind(homeowner)
    .bind(at(minute).to_sqlx())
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

/// Fixture or driver adapted from `job_answers_reader.rs`.
fn vault() -> Vault {
    let key = |byte: u8| SecretString::from(format!("1:{}", STANDARD.encode([byte; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid:5432/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x41), &url).expect("vault keys")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
async fn vault_contact(db: &mut PgConnection) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from("Zelda".to_owned())),
        phone: None,
        email: Some(SecretString::from("zelda@example.invalid".to_owned())),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
async fn cleared(db: &mut PgConnection, contact: Uuid) -> (bool, bool) {
    sqlx::query_as("SELECT name IS NULL, email IS NULL FROM privacy.contact WHERE id = $1")
        .bind(contact)
        .fetch_one(&mut *db)
        .await
        .expect("contact row")
}

/// Fixture or driver adapted from `job_answers_reader.rs`.
fn contact_stage(job: Uuid) -> Claimed {
    Claimed {
        id: 1,
        kind: PURGE_KIND.to_owned(),
        payload: json!({ "job": job, "stage": "contact" }),
        attempts: 1,
    }
}

/// Pool using the production application role.
async fn app_pool(pool: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .after_connect(|conn, _| {
            Box::pin(async move { laftly_integration::set_app_role(conn).await })
        })
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app pool")
}

/// A new request with two jobs linked through the public writer.
async fn two(pool: &PgPool) -> (Uuid, Uuid, Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let contact = vault_contact(&mut db).await;
    let req = request(&mut db, contact, 0).await;
    let a = job(&mut db, req, "plumbing_repair", 1).await;
    let b = job(&mut db, req, "hvac_repair", 2).await;
    (contact, req, a, b)
}

use laftly_core::api::{NewTask, enqueue};
use laftly_privacy::api::{HoldSource, place_hold, release_hold};

/// Close A while B is live, then exercise the final intake contact stage.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r05_live_sibling_keeps_shared_contact(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, _, a, b) = two(&app).await;
    let mut db = app.acquire().await.expect("db");
    close_from_page(&mut db, a, at(20)).await.expect("close A");
    let now = at(20) + SignedDuration::from_hours(24 * 180);
    assert!(
        !laftly_jobs::api::current(&mut db, b)
            .await
            .expect("B status")
            .status
            .is_final()
    );
    run_purge_at(app.clone(), contact_stage(a), now)
        .await
        .expect("A purge");
    assert_eq!(
        cleared(&mut db, contact).await,
        (false, false),
        "live sibling lost contact"
    );
}

/// Final jobs without holds are eligible after both deadlines.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r05_both_final_clear(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, _, a, b) = two(&app).await;
    let mut db = app.acquire().await.expect("db");
    close_from_page(&mut db, a, at(20)).await.expect("close A");
    close_from_page(&mut db, b, at(21)).await.expect("close B");
    let now = at(21) + SignedDuration::from_hours(24 * 181);
    // Model the completed earlier stage, not an unfinished sibling contact task.
    sqlx::query("UPDATE core.task SET done_at = now() WHERE kind = 'jobs.purge_due'")
        .execute(&pool)
        .await
        .expect("settle fixture tasks");
    // A's 180 days have elapsed, but B still has one minute.
    let first_due = at(20) + SignedDuration::from_hours(24 * 180);
    run_purge_at(app.clone(), contact_stage(a), first_due)
        .await
        .expect("first deadline");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'privacy.purge'
        AND payload->>'job' = $1 AND run_at = $2 AND done_at IS NULL",
    )
    .bind(a.to_string())
    .bind((first_due + SignedDuration::from_hours(24)).to_sqlx())
    .fetch_one(&pool)
    .await
    .expect("daily successor");
    assert_eq!(pending, 1);
    run_purge_at(app.clone(), contact_stage(b), now)
        .await
        .expect("B purge");
    assert_eq!(cleared(&mut db, contact).await, (true, true));
}

/// An unfinished sibling contact stage blocks the final decision.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r05_pending_sibling_stage_blocks(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, _, a, b) = two(&app).await;
    let mut db = app.acquire().await.expect("db");
    close_from_page(&mut db, a, at(20)).await.expect("close A");
    let now = at(20) + SignedDuration::from_hours(24 * 180);
    let mut pending = NewTask::new("jobs.purge_due", json!({"job": b, "stage": "contact"}), now);
    pending.dedupe_key = Some(format!("jobs.purge_due:{b}:contact"));
    enqueue(&mut db, &pending).await.expect("pending stage");
    run_purge_at(app.clone(), contact_stage(a), now)
        .await
        .expect("A purge");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
}

/// A materialized sibling hold protects the shared contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r05_sibling_hold_blocks(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, _, a, b) = two(&app).await;
    let mut db = app.acquire().await.expect("db");
    close_from_page(&mut db, a, at(20)).await.expect("close A");
    let now = at(20) + SignedDuration::from_hours(24 * 180);
    let hold = Uuid::from_u128(0x5501);
    place_hold(&mut db, HoldSource::Complaint, hold, b, now)
        .await
        .expect("hold");
    run_purge_at(app.clone(), contact_stage(a), now)
        .await
        .expect("A purge");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
    release_hold(&mut db, HoldSource::Complaint, hold, b, now)
        .await
        .expect("release");
}

/// A separate fresh request must protect an old final job's shared contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r05_different_live_request_blocks(pool: PgPool) {
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("db");
    let contact = vault_contact(&mut db).await;
    let req = request(&mut db, contact, 0).await;
    let a = job(&mut db, req, "plumbing_repair", 1).await;
    close_from_page(&mut db, a, at(20)).await.expect("close");
    let next = request(&mut db, contact, 181 * 24 * 60).await;
    job(&mut db, next, "hvac_repair", 181 * 24 * 60 + 1).await;
    let now = at(20) + SignedDuration::from_hours(24 * 181);
    run_purge_at(app.clone(), contact_stage(a), now)
        .await
        .expect("purge");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
}
// BLOCKED: composed worker stage chain and subsequent automatic clearance not exercised;
// these tests drive its real final intake handler with the worker clock.
