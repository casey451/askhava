//! Tests for business contacts.

use super::{
    BusinessContactError as E, BusinessPurpose, bare_address, mailbox_for, mailboxes_of,
    rotate_business_batch,
};
use crate::models::VaultError;
use crate::reader::email_index;
use crate::vault::Vault;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

#[test]
fn vault_errors_map_without_a_value() {
    assert_eq!(E::from(VaultError::InTransaction), E::InTransaction);
    assert_eq!(E::from(VaultError::BadPhone), E::BadPhone);
    assert_eq!(E::from(VaultError::Sealed), E::Sealed);
    assert_eq!(E::from(VaultError::Audit), E::Audit);
    assert_eq!(E::from(VaultError::NotFound), E::Database);
    let duplicate = E::DuplicateAddress.to_string();
    assert!(duplicate.contains("shares its sign-in address"));
    assert!(!duplicate.contains('@'), "the message names no address");
}

#[test]
fn an_address_is_bare_lower_case_and_bounded() {
    let wrapped = bare_address("Pat Example <Pat@Example.COM>");
    assert_eq!(wrapped.as_deref(), Ok("pat@example.com"));
    assert_eq!(bare_address("no-at-sign"), Err(E::BadAddress));
    let long = format!("{}@example.com", "a".repeat(250));
    assert_eq!(bare_address(&long), Err(E::BadAddress));
    let phones = BusinessPurpose::ALL.into_iter().filter(|p| p.opens_phone());
    let named = [
        BusinessPurpose::SignInCode,
        BusinessPurpose::BusinessText,
        BusinessPurpose::CallBack,
    ];
    assert_eq!(phones.collect::<Vec<_>>(), named);
}

fn key(version: u16, byte: u8) -> String {
    format!("{version}:{}", STANDARD.encode([byte; 32]))
}

fn vault(seal: &str, index: &str) -> Vault {
    let url = SecretString::from("postgres://laftly_app@db.invalid/test_database".to_owned());
    Vault::new(
        &SecretString::from(seal.to_owned()),
        &SecretString::from(index.to_owned()),
        &url,
    )
    .expect("vault keys")
}

fn v1() -> Vault {
    vault(&key(1, 0x31), &key(1, 0x41))
}

fn v2() -> Vault {
    let seal = format!("{},{}", key(2, 0x32), key(1, 0x31));
    vault(&seal, &format!("{},{}", key(2, 0x42), key(1, 0x41)))
}

/// One mailbox left on v1 that shares `address` with a v2 mailbox, as mid-deploy.
async fn duplicate_pair(db: &mut PgConnection, address: &str) -> (Uuid, Uuid) {
    let old = mailbox_for(db, &v1(), address).await.expect("mint v1");
    sqlx::query!(
        "DELETE FROM privacy.business_mailbox_index WHERE mailbox_id = $1",
        old,
    )
    .execute(&mut *db)
    .await
    .expect("unindex");
    let new = mailbox_for(db, &v2(), address).await.expect("mint v2");
    let (version, digest) = email_index(&v1(), address, true)[0];
    sqlx::query!(
        "INSERT INTO privacy.business_mailbox_index (purpose, key_version, digest, mailbox_id) \
         VALUES ('email', $1, $2, $3)",
        i32::from(version),
        &digest[..],
        old,
    )
    .execute(&mut *db)
    .await
    .expect("reindex v1");
    (old, new)
}

async fn candidate_mailboxes(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM privacy.business_mailbox WHERE key_version < 2 OR id IN \
         (SELECT mailbox_id FROM privacy.business_mailbox_index WHERE key_version < 2)",
    )
    .fetch_one(db)
    .await
    .expect("candidates")
}

static PAGE_ROWS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<i32, u64>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

async fn backend_pid(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar!(r#"SELECT pg_backend_pid() AS "pid!""#)
        .fetch_one(db)
        .await
        .expect("backend pid")
}

/// Records one mailbox-rotation candidate page for this connection.
pub(super) async fn note_mailbox_page(db: &mut PgConnection, rows: usize) {
    let pid = backend_pid(db).await;
    let mut pages = PAGE_ROWS.lock().expect("page rows");
    *pages.entry(pid).or_insert(0) += rows as u64;
}

async fn take_page_rows(db: &mut PgConnection) -> u64 {
    let pid = backend_pid(db).await;
    PAGE_ROWS
        .lock()
        .expect("page rows")
        .remove(&pid)
        .unwrap_or(0)
}

async fn seed_rotation_pages(db: &mut PgConnection) -> Vec<(Uuid, Uuid)> {
    let mut skipped_ids = Vec::new();
    for n in 0..6 {
        skipped_ids.push(duplicate_pair(db, &format!("dup{n}@example.com")).await);
    }
    for n in 0..4 {
        mailbox_for(db, &v1(), &format!("move{n}@example.com"))
            .await
            .expect("movable");
    }
    skipped_ids
}

async fn assert_pair_findable(db: &mut PgConnection, n: usize, old: Uuid, new: Uuid) {
    let mut both = vec![old, new];
    both.sort();
    let found = mailboxes_of(db, &v2(), &format!("dup{n}@example.com"))
        .await
        .expect("find");
    assert_eq!(found, both, "skipped duplicate stays findable");
}

/// Several pages of duplicate and movable mailboxes keep bounded candidate reads,
/// the duplicate skip and `DuplicateAddress` report, and the move counts (PRIV-024).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0808_rotation_pages_do_not_reread_skipped_mailboxes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let skipped_ids = seed_rotation_pages(&mut db).await;
    let vault = v2();
    let candidates = candidate_mailboxes(&mut db).await;
    assert_eq!(candidates, 10, "six leftover duplicates and four movables");
    let _ = take_page_rows(&mut db).await;
    assert_eq!(rotate_business_batch(&mut db, &vault, 2).await, Ok(2));
    assert_eq!(rotate_business_batch(&mut db, &vault, 2).await, Ok(2));
    let left = candidate_mailboxes(&mut db).await;
    assert_eq!(left, 6, "duplicates remain after the movable pages");
    let _ = take_page_rows(&mut db).await;
    assert_eq!(
        rotate_business_batch(&mut db, &vault, 10).await,
        Err(E::DuplicateAddress)
    );
    let read = take_page_rows(&mut db).await;
    assert!(
        read <= left as u64,
        "candidate pages re-read skipped IDs: {read} rows for {left} mailboxes"
    );
    for (n, (old, new)) in skipped_ids.iter().enumerate() {
        assert_pair_findable(&mut db, n, *old, *new).await;
    }
    recover_duplicates(&mut db, &skipped_ids).await;
    assert_eq!(rotate_business_batch(&mut db, &vault, 10).await, Ok(0));
    assert_eq!(candidate_mailboxes(&mut db).await, 0);
}

async fn recover_duplicates(db: &mut PgConnection, skipped_ids: &[(Uuid, Uuid)]) {
    for (old, _) in skipped_ids {
        sqlx::query!("DELETE FROM privacy.business_mailbox WHERE id = $1", old)
            .execute(&mut *db)
            .await
            .expect("recover");
    }
}
