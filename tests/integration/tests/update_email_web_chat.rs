//! T877; TD-PRIV-33, TXT-018, PRIV-001; D-5995, D-5997, D-6037. Fake data only.
//! Real vault stores, replacement, audit and database source constraint.
use askhava_privacy::api::{
    UpdateAddress, Vault, VaultError, confirm_update_address, mark_update_bounced,
    read_update_address, store_update_address, store_web_chat_address,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

/// Fake vault; no external connections.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x29), &key(0x72), &url).expect("vault")
}

/// Stable test clock.
fn at() -> Timestamp {
    Timestamp::from_second(1_793_000_000).expect("time")
}

/// Insert one contact using the existing update-email test fixture pattern.
async fn contact(db: &mut PgConnection, n: u128) -> Uuid {
    let id = Uuid::from_u128(n);
    sqlx::query("INSERT INTO privacy.contact (id) VALUES ($1)")
        .bind(id)
        .execute(db)
        .await
        .expect("contact");
    id
}

/// Invoke the public store for the chosen source.
async fn put(db: &mut PgConnection, id: Uuid, typed: &str, web: bool) -> Result<Uuid, VaultError> {
    let address = UpdateAddress::parse(typed).expect("valid fake address");
    if web {
        store_web_chat_address(db, &vault(), id, &address, at()).await
    } else {
        store_update_address(db, &vault(), id, &address, at()).await
    }
}

/// Count update rows for a contact.
async fn count(db: &mut PgConnection, id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM privacy.update_email WHERE contact_id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}

/// Read stored source and sealed bytes without exposing plaintext.
async fn stored(db: &mut PgConnection, id: Uuid) -> (String, Vec<u8>) {
    sqlx::query_as("SELECT source, email FROM privacy.update_email WHERE contact_id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("stored")
}

/// TD-PRIV-33: sealed web source, readable by the update sender, audited once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn web_chat_address_is_sealed_and_audited(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let id = contact(&mut db, 0x8770).await;
    let row = put(&mut db, id, "Zelda@Example.Invalid", true)
        .await
        .expect("store");
    let (source, sealed) = stored(&mut db, id).await;
    assert_eq!(source, "web_chat");
    assert_eq!(count(&mut db, id).await, 1);
    let plain = b"zelda@example.invalid";
    assert!(!sealed.windows(plain.len()).any(|w| w == plain), "sealed");
    let read = read_update_address(&mut db, &vault(), id)
        .await
        .expect("read")
        .expect("address");
    assert!(
        read.address.expose_secret() == "zelda@example.invalid",
        "round trip"
    );
    assert_eq!(read.status.row, row);
    assert!(!read.status.confirmed && !read.status.bounced);
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE subject_kind = 'privacy.update_email' \
         AND action = 'update_email_stored' AND subject_id = $1 AND actor_id = $2 AND field = 'email'",
    ).bind(row).bind(id).fetch_one(&mut *db).await.expect("audit");
    assert_eq!(audited, 1);
    let separate: bool =
        sqlx::query_scalar("SELECT email IS NULL FROM privacy.contact WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *db)
            .await
            .expect("contact email");
    assert!(separate);
}

/// TD-PRIV-33: replacing even the same address takes the new source in both directions.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn replacement_takes_new_source_both_ways(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    for (n, first_web, expected) in [(0x8771, false, "web_chat"), (0x8772, true, "quote_page")] {
        let id = contact(&mut db, n).await;
        let first = put(&mut db, id, "zelda@example.invalid", first_web)
            .await
            .expect("first");
        let second = put(&mut db, id, "zelda@example.invalid", !first_web)
            .await
            .expect("second");
        assert_ne!(first, second);
        assert_eq!(count(&mut db, id).await, 1);
        assert_eq!(stored(&mut db, id).await.0, expected);
    }
}

/// TD-PRIV-33: a replacement resets confirmation and bounce; stale links cannot confirm it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn replacement_resets_state_and_old_row(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let id = contact(&mut db, 0x8773).await;
    let first = put(&mut db, id, "zelda@example.invalid", true)
        .await
        .expect("first");
    assert!(
        confirm_update_address(&mut db, first, at())
            .await
            .expect("confirm")
    );
    assert!(
        mark_update_bounced(&mut db, first, at())
            .await
            .expect("bounce")
    );
    let second = put(&mut db, id, "sam@example.invalid", true)
        .await
        .expect("replace");
    assert_ne!(first, second);
    assert_eq!(count(&mut db, id).await, 1);
    assert!(
        !confirm_update_address(&mut db, first, at())
            .await
            .expect("stale confirm")
    );
    let read = read_update_address(&mut db, &vault(), id)
        .await
        .expect("read")
        .expect("address");
    assert_eq!(read.status.row, second);
    assert!(!read.status.confirmed && !read.status.bounced);
    assert!(
        read.address.expose_secret() == "sam@example.invalid",
        "replacement"
    );
}

/// TD-PRIV-33: exact SQL check, including case, whitespace and punctuation near misses.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn source_check_accepts_only_two_values(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let id = contact(&mut db, 0x8774).await;
    for source in [
        "sms",
        "WEB_CHAT",
        "web_chat ",
        "quote-page",
        "",
        "web_chat",
        "quote_page",
    ] {
        let result = sqlx::query(
            "INSERT INTO privacy.update_email (id, contact_id, email, source, confirm_salt, stored_at) \
             VALUES (gen_random_uuid(), $1, $2, $3, $4, now()) \
             ON CONFLICT (contact_id) DO UPDATE SET source = EXCLUDED.source",
        ).bind(id).bind(&[1_u8; 32][..]).bind(source).bind(&[2_u8; 16][..])
            .execute(&mut *db).await;
        if matches!(source, "web_chat" | "quote_page") {
            assert!(result.is_ok(), "allowed source");
            assert_eq!(stored(&mut db, id).await.0, source);
        } else {
            let err = result.expect_err("invalid source refused");
            assert_eq!(
                err.as_database_error().and_then(|e| e.constraint()),
                Some("update_email_source_check")
            );
            assert_eq!(count(&mut db, id).await, 0);
        }
    }
}

/// TD-PRIV-33: unknown contact and caller rollback leave neither a row nor a store audit.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unknown_contact_and_rollback_leave_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let unknown = Uuid::from_u128(0x8775);
    assert!(matches!(
        put(&mut db, unknown, "zelda@example.invalid", true).await,
        Err(VaultError::NotFound)
    ));
    assert_eq!(count(&mut db, unknown).await, 0);
    let id = contact(&mut db, 0x8776).await;
    let mut tx = db.begin().await.expect("tx");
    put(&mut tx, id, "zelda@example.invalid", true)
        .await
        .expect("store");
    assert_eq!(count(&mut tx, id).await, 1);
    tx.rollback().await.expect("rollback");
    assert_eq!(count(&mut db, id).await, 0);
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'update_email_stored'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("audit");
    assert_eq!(audited, 0);
}
