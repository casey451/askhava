//! R01 — PRIV-007; D-1799, D-1839, D-2152, D-2153.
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

use laftly_businesses::api::run_complaint_holds_at;
use laftly_payments::api::{DisputeOpened, record_dispute, run_dispute_holds_at};
use laftly_privacy::api::{
    HoldSource, RECHECK_KIND, place_hold, release_hold, run_purge_due_after_at,
};
const BUSINESS: Uuid = Uuid::from_u128(0x1101);
const PICK: Uuid = Uuid::from_u128(0x1102);
const INTENT: &str = "pi_FakeRetentionR01";
const DISPUTE: &str = "dp_FakeRetentionR01";
const NOW: i64 = 1_790_000_000;
const DAY: i64 = 86400;
/// Fixture or driver adapted from `disputes.rs`.
async fn charged(pool: &PgPool, job: Uuid) {
    for sql in [
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at) VALUES ($1, $2, $3, 7500, $4, false, to_timestamp($5))",
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at,
           decided_at) VALUES ($1, 1, $2, 'succeeded', to_timestamp($5), to_timestamp($5))",
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no,
           idempotency_label, stripe_customer_id, stripe_intent_id, authorization_version,
           amount_cents, pressed_at, charged_at) VALUES ($1, $2, $3, $2, 1,
           'pick-' || $1::text || '-try1', 'cus_FakeT066', $4, 1, 7500, to_timestamp($5),
           to_timestamp($5))",
    ] {
        sqlx::query(sql)
            .bind(PICK)
            .bind(BUSINESS)
            .bind(job)
            .bind(INTENT)
            .bind(NOW - DAY)
            .execute(pool)
            .await
            .expect("seed");
    }
}

/// A single closed job, charge evidence, and an application-role worker pool.
async fn fixture(pool: &PgPool) -> (PgPool, Uuid, Uuid, Timestamp) {
    let app = app_pool(pool).await;
    let mut db = app.acquire().await.expect("db");
    let contact = vault_contact(&mut db).await;
    let req = request(&mut db, contact, 0).await;
    let a = job(&mut db, req, "plumbing_repair", 1).await;
    close_from_page(&mut db, a, at(20)).await.expect("close");
    charged(pool, a).await;
    (
        app,
        contact,
        a,
        at(20) + SignedDuration::from_hours(181 * 24),
    )
}

/// Execute public steps in server/src/lib.rs:3063–3072 in that order.
async fn scan(pool: &PgPool, job: Uuid, now: Timestamp) {
    let mut task = contact_stage(job);
    task.kind = RECHECK_KIND.to_owned();
    let queued = run_complaint_holds_at(pool.clone(), task.clone(), now)
        .await
        .expect("complaints");
    run_dispute_holds_at(pool.clone(), task.clone(), now)
        .await
        .expect("disputes");
    run_purge_due_after_at(pool.clone(), task, (queued, now))
        .await
        .expect("recheck");
}

/// Read the actual durable handoff created by the recheck.
async fn handoff(pool: &PgPool, job: Uuid) -> Option<Claimed> {
    let row: Option<(i64, serde_json::Value)> = sqlx::query_as(
        "SELECT id, payload FROM core.task WHERE kind = 'privacy.purge'
         AND payload->>'job' = $1::text AND payload->>'stage' = 'contact'",
    )
    .bind(job)
    .fetch_optional(pool)
    .await
    .expect("handoff");
    row.map(|(id, payload)| Claimed {
        id,
        kind: PURGE_KIND.to_owned(),
        payload,
        attempts: 1,
    })
}

/// Commit a valid Stripe dispute on a separate connection after or before scan.
async fn dispute(pool: &PgPool, now: Timestamp) {
    let opened = DisputeOpened {
        dispute: DISPUTE,
        payment_intent: INTENT,
        amount_cents: 7500,
        due_at: now + SignedDuration::from_hours(24 * 7),
    };
    assert!(
        record_dispute(pool, &opened, now)
            .await
            .expect("record dispute")
    );
}

/// Dispute commits after recheck completes, before the handoff runs (deterministic ordering).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_dispute_after_scan_blocks_clear(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    scan(&app, a, now).await;
    let task = handoff(&app, a).await.expect("free handoff");
    dispute(&app, now).await;
    run_purge_at(app.clone(), task, now).await.expect("purge");
    let mut db = app.acquire().await.expect("db");
    assert_eq!(
        cleared(&mut db, contact).await,
        (false, false),
        "open dispute lost contact"
    );
}

/// Reverse order: source dispute exists before sampling, so no contact handoff.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_dispute_before_scan_keeps_contact(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    dispute(&app, now).await;
    scan(&app, a, now).await;
    assert!(handoff(&app, a).await.is_none());
    let mut db = app.acquire().await.expect("db");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
}

/// Free handoff clears eligible contact in the absence of a dispute.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_no_source_clears(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    scan(&app, a, now).await;
    run_purge_at(app.clone(), handoff(&app, a).await.expect("handoff"), now)
        .await
        .expect("purge");
    let mut db = app.acquire().await.expect("db");
    assert_eq!(cleared(&mut db, contact).await, (true, true));
}

/// A hold in the handoff gap must keep the contact and leave durable recheck debt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_materialized_hold_leaves_successor(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    scan(&app, a, now).await;
    let task = handoff(&app, a).await.expect("handoff");
    let mut db = app.acquire().await.expect("db");
    let hold = Uuid::from_u128(0x1103);
    place_hold(&mut db, HoldSource::Complaint, hold, a, now)
        .await
        .expect("hold");
    run_purge_at(app.clone(), task.clone(), now)
        .await
        .expect("held handoff");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
    release_hold(&mut db, HoldSource::Complaint, hold, a, now)
        .await
        .expect("release");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE id <> $1
        AND kind IN ('privacy.purge', 'privacy.purge_recheck') AND done_at IS NULL AND dead_at IS NULL
        AND payload->>'job' = $2::text AND payload->>'stage' = 'contact'")
        .bind(task.id).bind(a).fetch_one(&pool).await.expect("successor count");
    assert!(count > 0, "held handoff has no successor");
}
/// Record a qualifying open complaint using the public business API.
async fn complaint(pool: &PgPool, job: Uuid, now: Timestamp) {
    let mut db = pool.acquire().await.expect("db");
    let business = laftly_businesses::api::create(&mut db, false, now)
        .await
        .expect("business");
    let c = laftly_businesses::api::NewComplaint {
        business,
        job,
        kind: "no_show",
        words: "did not arrive",
    };
    laftly_businesses::api::record_complaint(&mut db, &c, now)
        .await
        .expect("complaint");
}

/// Source complaint commits after the free handoff, before the final clearing decision.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_complaint_after_scan_blocks_clear(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    scan(&app, a, now).await;
    let task = handoff(&app, a).await.expect("handoff");
    complaint(&app, a, now).await;
    run_purge_at(app.clone(), task, now).await.expect("purge");
    let mut db = app.acquire().await.expect("db");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
}

/// Source complaint before recheck queues a hold event and defers handoff.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r01_complaint_before_scan_defers_handoff(pool: PgPool) {
    let (app, contact, a, now) = fixture(&pool).await;
    complaint(&app, a, now).await;
    scan(&app, a, now).await;
    assert!(handoff(&app, a).await.is_none());
    let mut db = app.acquire().await.expect("db");
    assert_eq!(cleared(&mut db, contact).await, (false, false));
}
