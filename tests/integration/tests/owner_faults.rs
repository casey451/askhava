//! What the owner's tools do when something stored can't be read: an unreadable passkey is logged by
//! its row ID (SEC-007, L-0436), and turning the AI off changes nothing when what it must say can't
//! be read (AI-008, L-0414, L-3222). Every password, token, key and ID is fake.

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use laftly_integration::log_capture;
use laftly_portals::api::{
    AiChange, CookieJar, OwnerAuth, OwnerPrincipal, OwnerToolError, SecondFactor, bootstrap_owner,
    owner_ai_change, owner_principal, owner_sign_in, passkey_registered,
};
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const PASSWORD: &str = "fake long owner passphrase 0436";
const TOKEN: &str = "fake-bootstrap-token-for-tests-only-0436";

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + secs).expect("time")
}

/// The bootstrapped owner's TOTP secret.
async fn bootstrapped(db: &mut PgConnection) -> Vec<u8> {
    bootstrap_owner(db, (Some(TOKEN), &vault()), PASSWORD, at(0))
        .await
        .expect("bootstrap");
    let (factor, owner, sealed): (Uuid, Uuid, Vec<u8>) =
        sqlx::query_as("SELECT id, owner_id, totp_secret FROM portals.owner_factor")
            .fetch_one(db)
            .await
            .expect("secret");
    let secret = vault().open_owner_totp((factor, owner), &sealed);
    secret.expect("opened").to_vec()
}

/// L-0436 (SEC-005, SEC-007): a stored passkey that can't be read still counts as none, and is one
/// warning with its row ID and nothing of what is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0436_an_unreadable_passkey_is_logged_by_its_id(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    bootstrapped(&mut db).await;
    let factor: Uuid = sqlx::query_scalar(
        "INSERT INTO portals.owner_factor (owner_id, kind, passkey, created_at) \
         SELECT owner_id, 'passkey', '{\"cred\": \"FAKE-DAMAGED\"}', now() \
         FROM portals.owner_factor RETURNING id",
    )
    .fetch_one(&mut *db)
    .await
    .expect("damaged passkey");
    let logs = log_capture::start_skipping("sqlx");
    assert_eq!(
        passkey_registered(&mut db, Timestamp::now()).await,
        Ok(false)
    );
    let all = logs.all();
    let said = "a stored owner passkey can't be read";
    assert_eq!(all.matches(said).count(), 1, "{all}");
    assert!(all.contains(&factor.to_string()), "{all}");
    assert!(!all.contains("FAKE-DAMAGED"), "{all}");
}

/// RFC 6238's 6-digit SHA-1 code for `secret` at `now`.
fn totp_code(secret: &[u8], now: Timestamp) -> String {
    let step = u64::try_from(now.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// The bootstrapped owner, signed in at 0 with a fresh second factor.
async fn signed_in(db: &mut PgConnection) -> OwnerPrincipal {
    let secret = bootstrapped(db).await;
    let code = totp_code(&secret, at(0));
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test")
        .expect("relying party")
        .with_vault(Some(std::sync::Arc::new(vault())));
    let factor = (PASSWORD, SecondFactor::Totp(&code));
    let jar = owner_sign_in(db, CookieJar::new(), factor, &auth, at(0)).await;
    let owner = owner_principal(db, &jar.expect("signed in"), at(10)).await;
    owner.expect("read").expect("live")
}

/// How many times the AI switch was moved, and its audit rows.
async fn moved(db: &mut PgConnection) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM ai.switch_history), \
         (SELECT count(*) FROM ops.audit_log WHERE action LIKE 'ai.switch_%')",
    )
    .fetch_one(db)
    .await
    .expect("moves")
}

/// L-0414, L-3222 (AI-008, D-5690): when it can't be read whether a zero-retention deal keeps the
/// AI on, "off" answers a failure and nothing was switched or audited; read again, it works.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3222_a_failed_off_switches_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let owner = signed_in(&mut db).await;
    for (away, back) in [("provider_terms", "gone"), ("gone", "provider_terms")] {
        let sql = format!("ALTER TABLE ai.{away} RENAME TO {back}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut *db)
            .await
            .expect("rename");
        let off = owner_ai_change(&mut db, &owner, AiChange::Switch(false), at(20)).await;
        if back == "gone" {
            assert_eq!(off.err(), Some(OwnerToolError::Database));
            assert_eq!(moved(&mut db).await, (0, 0), "nothing was switched");
        } else {
            assert!(off.is_ok(), "read again, off works");
            assert_eq!(moved(&mut db).await, (1, 1));
        }
    }
}

/// Fake vault keys; they seal the owner's authenticator secret (L-0393).
fn vault() -> laftly_privacy::api::Vault {
    use base64::Engine as _;
    let key = |b: u8| {
        let text = base64::engine::general_purpose::STANDARD.encode([b; 32]);
        secrecy::SecretString::from(format!("1:{text}"))
    };
    let url = secrecy::SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    laftly_privacy::api::Vault::new(&key(0x39), &key(0x93), &url).expect("vault")
}
