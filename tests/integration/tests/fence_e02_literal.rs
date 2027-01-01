//! CR-T862 E02; INT-050, PICK-029, PRIV-001, D-5997; Fable rulings 1–3.
//! Fake data only. The bare update-choice API must not extract a mailbox from prose.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laftly_integration::set_app_role;
use laftly_privacy::api::{
    CONVERSATION_EMAIL_STORED, NewContact, Vault, keep_conversation_address,
    read_conversation_for_pick_code, store_contact,
};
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

/// Verify each rejected input independently, with or without an existing address.
async fn refuses(pool: PgPool, typed: &str, existing: bool) {
    let mut db = pool.acquire().await.expect("db");
    set_app_role(&mut db).await.expect("app role");
    let contact = seed(&mut db).await;
    if existing {
        assert!(store(&mut db, contact, "zelda@example.invalid").await);
    }
    let before = held(&mut db, contact).await;
    let log = audits(&mut db, contact).await;
    assert_eq!(before.len(), if existing { 1 } else { 0 });
    assert_eq!(log.len(), if existing { 1 } else { 0 });
    let kept = store(&mut db, contact, typed).await;
    let after = held(&mut db, contact).await;
    let after_log = audits(&mut db, contact).await;
    assert!(
        !kept && after == before && after_log == log,
        "nonliteral answer: kept={kept}, row unchanged={}, audit unchanged={}",
        after == before,
        after_log == log
    );
    if existing {
        check_value(&mut db, contact, "zelda@example.invalid").await;
    }
}

/// Outer whitespace and case are allowed for a single literal address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_trim_and_lowercase_literal(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    set_app_role(&mut db).await.expect("app role");
    let contact = seed(&mut db).await;
    assert!(store(&mut db, contact, "  Zelda@Example.Invalid  ").await);
    let rows = held(&mut db, contact).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(audits(&mut db, contact).await, [rows[0].0]);
    check_value(&mut db, contact, "zelda@example.invalid").await;
}

/// Reject the prose vector on a fresh contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_prose_fresh(pool: PgPool) {
    refuses(
        pool,
        "My contractor's email is <contractor@example.invalid>",
        false,
    )
    .await;
}

/// Reject the prose vector on a populated contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_prose_existing(pool: PgPool) {
    refuses(
        pool,
        "My contractor's email is <contractor@example.invalid>",
        true,
    )
    .await;
}

/// Reject the display name vector on a fresh contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_display_name_fresh(pool: PgPool) {
    refuses(pool, "Zelda <contractor@example.invalid>", false).await;
}

/// Reject the display name vector on a populated contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_display_name_existing(pool: PgPool) {
    refuses(pool, "Zelda <contractor@example.invalid>", true).await;
}

/// Reject the two addresses vector on a fresh contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_two_addresses_fresh(pool: PgPool) {
    refuses(
        pool,
        "contractor@example.invalid <other@example.invalid>",
        false,
    )
    .await;
}

/// Reject the two addresses vector on a populated contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e02_two_addresses_existing(pool: PgPool) {
    refuses(
        pool,
        "contractor@example.invalid <other@example.invalid>",
        true,
    )
    .await;
}
