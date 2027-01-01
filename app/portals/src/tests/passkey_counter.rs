//! Checks that two passkey sign-ins at once keep the higher signature counter.
//!
//! A lower stored counter would let a copied passkey pass. Fake key material only.
//! Requirements: SEC-005.

use std::time::Duration;

use jiff::Timestamp;
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, PgPool};
use webauthn_rs::prelude::AuthenticationResult;

use crate::models as m;
use crate::owner_auth::{bootstrap_owner, store_use};

/// A fake passkey as `webauthn-rs` stores it, its counter at `counter`.
fn stored(counter: u32) -> Value {
    let zeros = "A".repeat(43);
    json!({"cred": {
        "cred_id": "ZmFrZS1rZXk",
        "cred": {"type_": "ES256", "key": {"EC_EC2":
            {"curve": "SECP256R1", "x": zeros, "y": zeros}}},
        "counter": counter,
        "transports": null,
        "user_verified": true,
        "backup_eligible": false,
        "backup_state": false,
        "registration_policy": "required",
        "extensions": {},
        "attestation": {"data": "None", "metadata": "None"},
        "attestation_format": "none",
    }})
}

/// A sign-in by that key whose authenticator counted `counter`.
fn used(counter: u32) -> AuthenticationResult {
    serde_json::from_value(json!({
        "cred_id": "ZmFrZS1rZXk",
        "needs_update": true,
        "user_verified": true,
        "backup_state": false,
        "backup_eligible": false,
        "counter": counter,
        "extensions": {},
    }))
    .expect("a fake result")
}

fn at() -> Timestamp {
    "2026-11-10T17:15:00Z".parse().expect("time")
}

/// Fake vault keys, all zero bytes and all one bytes.
fn vault() -> laftly_privacy::api::Vault {
    let text = |s: String| secrecy::SecretString::from(s);
    let seal = text(format!("1:{}=", "A".repeat(43)));
    let index = text(format!("1:{}AQE=", "AQEB".repeat(10)));
    let url = text("postgres://laftly_app@db.invalid/laftly".to_owned());
    laftly_privacy::api::Vault::new(&seal, &index, &url).expect("vault")
}

/// The bootstrapped owner's row ID.
async fn owned(db: &mut PgConnection) -> sqlx::types::Uuid {
    let token = Some("fake-bootstrap-token-for-tests-only-0001");
    bootstrap_owner(
        db,
        (token, &vault()),
        "fake long owner passphrase 0405",
        at(),
    )
    .await
    .expect("owner");
    (m::owner_password(db).await.expect("read"))
        .expect("owner")
        .0
}

/// The stored counter of the owner's one passkey.
async fn counter(db: &mut PgConnection, owner: sqlx::types::Uuid) -> Option<u64> {
    let keys = m::passkeys(db, owner, at()).await.expect("keys");
    keys[0].1["cred"]["counter"].as_u64()
}

/// The sign-in that counted 7 has written and not yet committed when the one that counted 6 runs:
/// the second waits, then keeps 7. A key the owner does not have stores nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0405_two_sign_ins_at_once_keep_the_higher_counter(pool: PgPool) {
    let mut first = pool.acquire().await.expect("db");
    let now = at();
    let owner = owned(&mut first).await;
    m::insert_passkey(&mut first, owner, stored(5), (now, None))
        .await
        .expect("passkey");
    let mut tx = first.begin().await.expect("tx");
    assert_eq!(store_use(&mut tx, owner, &used(7), at()).await, Ok(true));
    let mut second = pool.acquire().await.expect("db");
    let late = tokio::spawn(async move { store_use(&mut second, owner, &used(6), at()).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!late.is_finished(), "it waits for the first");
    tx.commit().await.expect("commit");
    assert_eq!(late.await.expect("joined"), Ok(true));
    assert_eq!(counter(&mut first, owner).await, Some(7));
    let mut other = serde_json::to_value(used(9)).expect("json");
    other["cred_id"] = json!("b3RoZXIta2V5");
    let other = serde_json::from_value(other).expect("another key");
    assert_eq!(store_use(&mut first, owner, &other, at()).await, Ok(false));
    assert_eq!(counter(&mut first, owner).await, Some(7));
}

/// A synced passkey never counts: its counter is 0 at every sign-in. Each one is still its key's
/// use (`true`), so the owner is let in, and the stored counter stays 0.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0405_a_synced_passkey_that_never_counts_still_signs_in(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let owner = owned(&mut db).await;
    m::insert_passkey(&mut db, owner, stored(0), (at(), None))
        .await
        .expect("passkey");
    for _ in 0..2 {
        assert_eq!(store_use(&mut db, owner, &used(0), at()).await, Ok(true));
        assert_eq!(counter(&mut db, owner).await, Some(0));
    }
}
