//! CR-T862 E01; PRIV-007, PRIV-011, PICK-029, INT-012; D-5848, D-1839; Fable ruling 3.
//! Fake data only. Manual delete and scheduled request-retention vs an admitted inbound capture.
//! Related photo fence: CR-RETENTION R03 (existing retention_r03_photo_write acceptance).

use laftly_core::api::Claimed;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{REQUEST_PURGE_KIND, TextIn, receive_text, run_request_purge};
use laftly_portals::api::delete_her_data;
use laftly_privacy::api::{
    CONVERSATION_EMAIL_STORED, DELETE_CONFIRMATION, InboundWords, NewContact, Vault,
    read_conversation_for_pick_code, read_inbound_for, read_own_conversation_email, store_contact,
};
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the session minter is called here")]
mod server;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use server::*;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};
use std::time::Duration;

const WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &["stop"],
    help: &["help"],
    start: &["start"],
};

/// Three different preconditions, including the purge's zero-field-update path.
#[derive(Clone, Copy)]
enum Before {
    PhoneOnly,
    ExistingEmail,
    NoConversationEmail,
}

/// Actual deletion entry point to drive.
#[derive(Clone, Copy)]
enum Delete {
    Manual,
    Retention,
}

/// Synthetic vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x62), &key(0x86), &url).expect("vault")
}

/// One physical application-role connection per worker pool, so its PID is known.
async fn app_pool(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|db, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE laftly_app").execute(db).await?;
                Ok(())
            })
        })
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app pool")
}

/// Real inbound entry, on a bare connection as supported by the T862 integration tests.
async fn capture(db: &mut PgConnection, contact: Uuid, words: &str) {
    let got = read_inbound_for(db, &vault(), contact, words, &WORDS)
        .await
        .expect("inbound capture");
    assert!(got.text.as_str().contains("[removed]"), "scrubbed address");
}

/// An old, eligible jobless request and the exact contact the handler must clear.
async fn seed(db: &mut PgConnection, before: Before) -> (Uuid, Uuid) {
    let with_fields = matches!(before, Before::NoConversationEmail);
    let new = NewContact {
        phone: Some(SecretString::from("+19285550141".to_owned())),
        name: with_fields.then(|| SecretString::from("Zelda".to_owned())),
        email: with_fields.then(|| SecretString::from("page@example.invalid".to_owned())),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let homeowner: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
    )
    .bind(contact)
    .fetch_one(&mut *db)
    .await
    .expect("homeowner");
    let request = sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at, closed_at) VALUES \
         ($1, 'en', gen_random_uuid(), 'consent_first', now() - interval '220 days', \
         now() - interval '220 days', now() - interval '200 days') RETURNING id",
    )
    .bind(homeowner)
    .fetch_one(&mut *db)
    .await
    .expect("old request");
    if matches!(before, Before::ExistingEmail) {
        capture(db, contact, "my email is old@example.invalid").await;
    }
    (contact, request)
}

/// Test-only trigger: after the vault has opened the contact, before capture can write.
async fn install_barrier(pool: &PgPool) {
    sqlx::query(
        "CREATE FUNCTION ops.fence_e01_pause() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM pg_advisory_xact_lock(862, 101); RETURN NEW; END; $$",
    )
    .execute(pool)
    .await
    .expect("barrier function");
    sqlx::query(
        "CREATE TRIGGER fence_e01_pause BEFORE INSERT ON ops.audit_log FOR EACH ROW \
         WHEN (NEW.action = 'vault_read.messaging.inbound') \
         EXECUTE FUNCTION ops.fence_e01_pause()",
    )
    .execute(pool)
    .await
    .expect("barrier trigger");
}

/// The actual backend identity, not an inferred number of lock waiters.
async fn pid(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("pid")
}

/// Wait until the named backend is blocked by the named holder; caller bounds the wait.
async fn blocked(pool: &PgPool, holder: i32, waiter: i32) {
    loop {
        let waiting: bool = sqlx::query_scalar("SELECT $1 = ANY(pg_blocking_pids($2))")
            .bind(holder)
            .bind(waiter)
            .fetch_one(pool)
            .await
            .expect("lock observation");
        if waiting {
            return;
        }
        tokio::task::yield_now().await;
    }
}

/// Portal deletion or an eligible scheduled handler, both completing their real transaction.
async fn delete(pool: PgPool, contact: Uuid, request: Uuid, which: Delete) {
    match which {
        Delete::Manual => {
            let mut db = pool.acquire().await.expect("delete db");
            let mut tx = db.begin().await.expect("delete transaction");
            let line = delete_her_data(&mut tx, contact)
                .await
                .expect("delete her data");
            assert!(line == DELETE_CONFIRMATION, "delete confirmation");
            tx.commit().await.expect("delete commit");
        }
        Delete::Retention => {
            let task = Claimed {
                id: 1,
                kind: REQUEST_PURGE_KIND.to_owned(),
                payload: json!({ "conversation": request }),
                attempts: 1,
            };
            run_request_purge(pool, task)
                .await
                .expect("eligible retention purge");
        }
    }
}

/// Row count and capture audit count for the affected contact only.
async fn counts(db: &mut PgConnection, contact: Uuid) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM privacy.conversation_email WHERE contact_id = $1), \
         (SELECT count(*) FROM ops.audit_log WHERE actor_id = $1 AND action = $2 \
          AND subject_kind = 'privacy.conversation_email')",
    )
    .bind(contact)
    .bind(CONVERSATION_EMAIL_STORED)
    .fetch_one(db)
    .await
    .expect("row and audit counts")
}

/// Verify both independent read APIs and the retained, cleared contact.
async fn cleared(
    db: &mut PgConnection,
    contact: Uuid,
    expected_audits: std::ops::RangeInclusive<i64>,
) {
    let got = counts(db, contact).await;
    let code = read_conversation_for_pick_code(db, &vault(), contact)
        .await
        .expect("code reader");
    let proof = session_minter().homeowner(contact);
    let own = read_own_conversation_email(db, &vault(), &proof)
        .await
        .expect("own reader");
    let contact_cleared: bool = sqlx::query_scalar(
        "SELECT phone IS NOT NULL AND name IS NULL AND email IS NULL AND address IS NULL \
         AND onsite_contact IS NULL FROM privacy.contact WHERE id = $1",
    )
    .bind(contact)
    .fetch_one(db)
    .await
    .expect("retained contact");
    assert!(
        got.0 == 0
            && expected_audits.contains(&got.1)
            && code.is_none()
            && own.is_none()
            && contact_cleared,
        "post-delete rows/audits={got:?}, code empty={}, own empty={}, contact cleared={contact_cleared}",
        code.is_none(),
        own.is_none()
    );
}

/// A waits at its audited read; B either commits first or demonstrably waits on A's fence.
/// Returns true only for the delete-first ordering. Never infer ordering from elapsed time.
async fn order(
    pool: &PgPool,
    mut gate: sqlx::Transaction<'_, sqlx::Postgres>,
    mut a: tokio::task::JoinHandle<()>,
    mut b: tokio::task::JoinHandle<()>,
    (pa, pb): (i32, i32),
    contact: Uuid,
) -> bool {
    let delete_first = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::select! {
            result = &mut b => { result.expect("delete joins"); true }
            () = blocked(pool, pa, pb) => false,
        }
    })
    .await
    .expect("delete must finish or wait on the capture fence");
    if delete_first {
        assert_eq!(
            counts(&mut gate, contact).await.0,
            0,
            "delete committed before release"
        );
    }
    gate.commit().await.expect("release test barrier");
    tokio::time::timeout(Duration::from_secs(20), &mut a)
        .await
        .expect("capture finishes")
        .expect("capture joins");
    if !delete_first {
        tokio::time::timeout(Duration::from_secs(20), &mut b)
            .await
            .expect("serialized delete finishes")
            .expect("delete joins");
    }
    delete_first
}

/// Run the stale-read interleaving, also accepting a proven write-before-delete serialization.
async fn race(pool: PgPool, before: Before, which: Delete) {
    let writers = app_pool(&pool).await;
    let deleters = app_pool(&pool).await;
    let mut a = writers.acquire().await.expect("A");
    let (contact, request) = seed(&mut a, before).await;
    let baseline = if matches!(before, Before::ExistingEmail) {
        1
    } else {
        0
    };
    assert_eq!(counts(&mut a, contact).await, (baseline, baseline));
    install_barrier(&pool).await;
    let pa = pid(&mut a).await;
    let pb = {
        let mut b = deleters.acquire().await.expect("B");
        pid(&mut b).await
    };
    let mut control = pool.acquire().await.expect("barrier controller");
    let pc = pid(&mut control).await;
    let mut gate = control.begin().await.expect("barrier transaction");
    sqlx::query("SELECT pg_advisory_xact_lock(862, 101)")
        .execute(&mut *gate)
        .await
        .expect("hold barrier");
    let a = tokio::spawn(async move {
        capture(&mut a, contact, "my email is zelda@example.invalid").await;
    });
    tokio::time::timeout(Duration::from_secs(20), blocked(&pool, pc, pa))
        .await
        .expect("contact read reached barrier");
    let b = tokio::spawn(delete(deleters.clone(), contact, request, which));
    let delete_first = order(&pool, gate, a, b, (pa, pb), contact).await;
    let mut db = writers.acquire().await.expect("check db");
    let upper = if delete_first { baseline } else { baseline + 1 };
    cleared(&mut db, contact, baseline..=upper).await;
}

/// After deletion a genuinely new request and new inbound message may store fresh data.
async fn fresh(pool: PgPool, which: Delete) {
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("db");
    let (contact, request) = seed(&mut db, Before::ExistingEmail).await;
    drop(db);
    delete(app.clone(), contact, request, which).await;
    let mut db = app.acquire().await.expect("db after deletion");
    cleared(&mut db, contact, 1..=1).await;
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x862_0001),
        contact,
        inbound: Inbound {
            words: "my kitchen sink leaks again",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: Timestamp::now(),
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let opened = receive_text(&mut db, &secret, &msg, Settings::default())
        .await
        .expect("new request");
    assert!(
        opened.conversation.is_some_and(|id| id != request),
        "fresh request"
    );
    capture(&mut db, contact, "my email is fresh@example.invalid").await;
    assert_eq!(counts(&mut db, contact).await, (1, 2));
    fresh_readers(&mut db, contact).await;
}

/// Both authorized readers open only the newly supplied value.
async fn fresh_readers(db: &mut PgConnection, contact: Uuid) {
    let code = read_conversation_for_pick_code(db, &vault(), contact)
        .await
        .expect("code reader");
    let proof = session_minter().homeowner(contact);
    let own = read_own_conversation_email(db, &vault(), &proof)
        .await
        .expect("own reader");
    assert!(
        code.is_some_and(|a| a.into_secret().expose_secret() == "fresh@example.invalid"),
        "fresh code address"
    );
    assert!(
        own.is_some_and(|a| a.into_secret().expose_secret() == "fresh@example.invalid"),
        "fresh own address"
    );
}

/// Manual deletion races capture with the phone only precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_manual_phone_only(pool: PgPool) {
    race(pool, Before::PhoneOnly, Delete::Manual).await;
}

/// Manual deletion races capture with the existing email precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_manual_existing_email(pool: PgPool) {
    race(pool, Before::ExistingEmail, Delete::Manual).await;
}

/// Manual deletion races capture with the no conversation email precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_manual_no_conversation_email(pool: PgPool) {
    race(pool, Before::NoConversationEmail, Delete::Manual).await;
}

/// New authorized request after manual deletion may store a newly typed address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_manual_fresh_message(pool: PgPool) {
    fresh(pool, Delete::Manual).await;
}

/// Retention deletion races capture with the phone only precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_retention_phone_only(pool: PgPool) {
    race(pool, Before::PhoneOnly, Delete::Retention).await;
}

/// Retention deletion races capture with the existing email precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_retention_existing_email(pool: PgPool) {
    race(pool, Before::ExistingEmail, Delete::Retention).await;
}

/// Retention deletion races capture with the no conversation email precondition.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_retention_no_conversation_email(pool: PgPool) {
    race(pool, Before::NoConversationEmail, Delete::Retention).await;
}

/// New authorized request after retention deletion may store a newly typed address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn e01_retention_fresh_message(pool: PgPool) {
    fresh(pool, Delete::Retention).await;
}
