//! CR-T862 E03; INT-012, PRIV-003, D-5956; Fable rulings 3–4.
//! Fake data only. Two independent caller transactions, deterministic database lock barrier.

use laftly_integration::set_app_role;
use laftly_privacy::api::{
    CONVERSATION_EMAIL_STORED, NewContact, Vault, keep_conversation_address,
    read_conversation_for_pick_code, store_contact,
};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};

/// Synthetic sealing and index keys, matching the conversation-email fixture.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x62), &key(0x86), &url).expect("vault")
}

/// A phone-only contact and its homeowner row, under the production database role.
async fn seed(db: &mut PgConnection) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from("+19285550141".to_owned())),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    sqlx::query("INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now())")
        .bind(contact)
        .execute(db)
        .await
        .expect("homeowner");
    contact
}

/// Row identity and sealed bytes, not plaintext.
async fn held(db: &mut PgConnection, contact: Uuid) -> Vec<(Uuid, Vec<u8>)> {
    sqlx::query_as("SELECT id, email FROM privacy.conversation_email WHERE contact_id = $1")
        .bind(contact)
        .fetch_all(db)
        .await
        .expect("held rows")
}

/// The ordered subjects of capture audits for this contact, including replaced rows.
async fn audits(db: &mut PgConnection, contact: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT subject_id FROM ops.audit_log WHERE action = $1 AND actor_id = $2 \
         AND subject_kind = 'privacy.conversation_email' ORDER BY id",
    )
    .bind(CONVERSATION_EMAIL_STORED)
    .bind(contact)
    .fetch_all(db)
    .await
    .expect("capture audits")
}

/// The real pick-code reader, checked without printing contact values.
async fn check_value(db: &mut PgConnection, contact: Uuid, expected: &str) {
    let got = read_conversation_for_pick_code(db, &vault(), contact)
        .await
        .expect("pick-code read");
    assert!(
        got.is_some_and(|a| a.into_secret().expose_secret() == expected),
        "unexpected conversation address"
    );
}

/// Invoke the public bare-answer writer inside a committed caller transaction.
async fn store(db: &mut PgConnection, contact: Uuid, address: &str) -> bool {
    let mut tx = db.begin().await.expect("writer transaction");
    let kept = keep_conversation_address(&mut tx, &vault(), contact, address)
        .await
        .expect("keep");
    tx.commit().await.expect("commit");
    kept
}

/// PostgreSQL backend identity of this exact writer connection.
async fn pid(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("pid")
}

/// Wait for B to be blocked by A, not for a wall-clock delay.
async fn blocked(pool: &PgPool, a: i32, b: i32) {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT $1 = ANY(pg_blocking_pids($2))")
                .bind(a)
                .bind(b)
                .fetch_one(pool)
                .await
                .expect("lock observation");
            if waiting {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("second writer must wait on the first writer");
}

/// A commits first; B is already inside its public call and blocked on A.
async fn concurrent(pool: PgPool, replacing: bool) {
    let mut a = pool.acquire().await.expect("writer A");
    let mut b = pool.acquire().await.expect("writer B");
    set_app_role(&mut a).await.expect("app role A");
    set_app_role(&mut b).await.expect("app role B");
    let contact = seed(&mut a).await;
    if replacing {
        assert!(store(&mut a, contact, "old@example.invalid").await);
    }
    let mut expected = audits(&mut a, contact).await;
    assert_eq!(expected.len(), if replacing { 1 } else { 0 });
    let (pa, pb) = (pid(&mut a).await, pid(&mut b).await);
    let mut first = a.begin().await.expect("first transaction");
    let address = "zelda@example.invalid";
    assert!(
        keep_conversation_address(&mut first, &vault(), contact, address)
            .await
            .expect("first write")
    );
    let first_row = held(&mut first, contact).await;
    assert_eq!(first_row.len(), 1);
    expected.push(first_row[0].0);
    let second = tokio::spawn(async move { store(&mut b, contact, address).await });
    blocked(&pool, pa, pb).await;
    first.commit().await.expect("first commit");
    assert!(
        tokio::time::timeout(Duration::from_secs(15), second)
            .await
            .expect("second writer finishes")
            .expect("second writer joins")
    );
    let final_row = held(&mut a, contact).await;
    let final_log = audits(&mut a, contact).await;
    assert!(
        final_row == first_row && final_log == expected,
        "identical concurrent write: first row survives={}, audit count={}",
        final_row == first_row,
        final_log.len()
    );
    check_value(&mut a, contact, address).await;
}

/// Two concurrent stores from empty must write once, preserving A's row ID.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e03_concurrent_first_store(pool: PgPool) {
    concurrent(pool, false).await;
}

/// Two concurrent replacements must produce only one additional capture audit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e03_concurrent_same_replacement(pool: PgPool) {
    concurrent(pool, true).await;
}

/// Repeating an address sequentially preserves identity and ciphertext.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e03_sequential_same_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    set_app_role(&mut db).await.expect("app role");
    let contact = seed(&mut db).await;
    assert!(store(&mut db, contact, "zelda@example.invalid").await);
    let first = held(&mut db, contact).await;
    assert_eq!(first.len(), 1);
    assert!(store(&mut db, contact, "zelda@example.invalid").await);
    assert!(held(&mut db, contact).await == first, "same row and seal");
    assert_eq!(audits(&mut db, contact).await, [first[0].0]);
    check_value(&mut db, contact, "zelda@example.invalid").await;
}

/// A genuinely different address still replaces the row and records a second audit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e03_different_address_replaces(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    set_app_role(&mut db).await.expect("app role");
    let contact = seed(&mut db).await;
    assert!(store(&mut db, contact, "old@example.invalid").await);
    let first = held(&mut db, contact).await;
    assert_eq!(first.len(), 1);
    assert!(store(&mut db, contact, "zelda@example.invalid").await);
    let second = held(&mut db, contact).await;
    assert_eq!(second.len(), 1);
    assert_ne!(first[0].0, second[0].0, "new row identity");
    assert_eq!(audits(&mut db, contact).await, [first[0].0, second[0].0]);
    check_value(&mut db, contact, "zelda@example.invalid").await;
}
