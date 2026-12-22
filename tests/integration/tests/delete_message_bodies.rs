//! "Delete my data" also deletes her kept message words (PRIV-011, PRIV-006, PRIV-030; T757,
//! D-4765).
//!
//! On a fresh database, as `askhava_app`: a homeowner's problem words are kept under her job and
//! her help-request words under each request's own ID (`open_help` in `intake`). After
//! `delete_my_data` no `privacy.message_body` row of her jobs or her help requests remains,
//! another homeowner's rows and a business's request under the same ID stay, and the
//! confirmation is the PRIV-011 sentence. Every name, phone and word is fake.

use askhava_integration::set_app_role;
use askhava_ops::api::{Asker, HelpLimits, HelpOpened, open_help_request};
use askhava_privacy::api::{DELETE_CONFIRMATION, NewContact, Vault, delete_my_data, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const HER_JOB: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0757_0001);
const OTHER_JOB: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0757_0002);
const HOUR: SignedDuration = SignedDuration::from_hours(1);

fn vault() -> Vault {
    let key = |byte: u8| SecretString::from(format!("1:{}", STANDARD.encode([byte; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid:5432/askhava".to_owned());
    Vault::new(&key(0x57), &key(0x75), &url).expect("vault keys")
}

async fn app(pool: &PgPool) -> PgConnection {
    let mut conn = pool.acquire().await.expect("connection").detach();
    set_app_role(&mut conn).await.expect("SET ROLE askhava_app");
    conn
}

async fn contact(pool: &PgPool, name: &str, phone: &str) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from(name.to_owned())),
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    store_contact(&mut app(pool).await, &vault(), &new)
        .await
        .expect("contact")
}

/// Opens a help request for `asker` at `at` and returns its ID.
async fn ask(pool: &PgPool, asker: Asker, at: Timestamp) -> Uuid {
    let key = (Uuid::new_v4(), at, at + HOUR * 24);
    let opened = open_help_request(&mut app(pool).await, asker, key, HelpLimits::default())
        .await
        .expect("help request");
    let HelpOpened::Opened { request, .. } = opened else {
        panic!("a new request was expected");
    };
    request
}

/// Keeps one fake word row under `key` (a job or a help request ID).
async fn keep(pool: &PgPool, key: Uuid) {
    sqlx::query(
        "INSERT INTO privacy.message_body (inbox_id, job_id, words, safety, created_at) \
         VALUES (gen_random_uuid(), $1, 'fake words about a leaky tap', false, now())",
    )
    .bind(key)
    .execute(pool)
    .await
    .expect("kept words");
}

async fn kept(pool: &PgPool, keys: &[Uuid]) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM privacy.message_body WHERE job_id = ANY($1)")
        .bind(keys)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// PRIV-011, PRIV-006, PRIV-030, D-4765: after "Delete my data" none of her kept words remain,
/// under her job or under any help request she asked, open or closed; another homeowner's words
/// and a business's request stay, and the confirmation is unchanged.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn delete_my_data_deletes_her_kept_words_and_no_one_elses(pool: PgPool) {
    let her = contact(&pool, "Fakey Testerson", "(928) 555-0157").await;
    let other = contact(&pool, "Mocky Placeholder", "(928) 555-0158").await;
    let start = Timestamp::now() - HOUR * 6;
    let first = ask(&pool, Asker::Homeowner(her), start).await;
    let second = ask(&pool, Asker::Homeowner(her), start + HOUR * 2).await;
    sqlx::query("UPDATE ops.help_request SET closed_at = now() WHERE id = $1")
        .bind(first)
        .execute(&pool)
        .await
        .expect("closed");
    let theirs = ask(&pool, Asker::Homeowner(other), start).await;
    let business = ask(&pool, Asker::Business(her), start).await;
    let hers = [HER_JOB, first, second];
    let others = [OTHER_JOB, theirs, business];
    for key in hers.iter().chain(&others) {
        keep(&pool, *key).await;
    }
    keep(&pool, first).await;
    let said = delete_my_data(&mut app(&pool).await, her, &[HER_JOB]).await;
    assert_eq!(said, Ok(DELETE_CONFIRMATION));
    assert_eq!(
        DELETE_CONFIRMATION,
        "We keep your phone number, locked, for 5 years only as proof of your texting permission and opt-out."
    );
    assert_eq!(kept(&pool, &hers).await, 0, "none of her words remain");
    assert_eq!(kept(&pool, &others).await, 3, "no one else's words go");
}

/// PRIV-011, D-4765: a homeowner with no help request and no job still gets the confirmation, and
/// another homeowner's words stay.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn delete_my_data_with_nothing_kept_leaves_the_rest(pool: PgPool) {
    let her = contact(&pool, "Fakey Testerson", "(928) 555-0157").await;
    let other = contact(&pool, "Mocky Placeholder", "(928) 555-0158").await;
    let theirs = ask(&pool, Asker::Homeowner(other), Timestamp::now()).await;
    keep(&pool, theirs).await;
    keep(&pool, OTHER_JOB).await;
    let said = delete_my_data(&mut app(&pool).await, her, &[]).await;
    assert_eq!(said, Ok(DELETE_CONFIRMATION));
    assert_eq!(kept(&pool, &[theirs, OTHER_JOB]).await, 2);
}

/// PRIV-011, L-0871: with no photos to queue, more jobs cost no extra statements.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn deletion_statement_count_is_independent_of_job_count(pool: PgPool) {
    use askhava_core::api::{DbMetrics, log_subscriber};
    use std::sync::Arc;

    let one = contact(&pool, "Fakey Testerson", "(928) 555-0157").await;
    let many = contact(&pool, "Mocky Placeholder", "(928) 555-0158").await;
    let jobs = [(); 50].map(|()| Uuid::new_v4());
    for id in jobs.into_iter().chain([HER_JOB, OTHER_JOB]) {
        keep(&pool, id).await;
    }
    let mut db = app(&pool).await;
    let metrics = Arc::new(DbMetrics::new());
    let subscriber = log_subscriber(tracing::Level::INFO, std::io::sink, &metrics);
    let _guard = tracing::subscriber::set_default(subscriber);
    sqlx::query("SELECT 1")
        .execute(&mut db)
        .await
        .expect("warm-up");
    tracing::callsite::rebuild_interest_cache();

    let before = metrics.snapshot().statements;
    assert_eq!(
        delete_my_data(&mut db, one, &[HER_JOB]).await,
        Ok(DELETE_CONFIRMATION)
    );
    let after = metrics.snapshot().statements;
    assert!(after > before, "statement counting is active");
    assert_eq!(kept(&pool, &jobs).await, 50);
    let start = metrics.snapshot().statements;
    assert_eq!(
        delete_my_data(&mut db, many, &jobs).await,
        Ok(DELETE_CONFIRMATION)
    );
    let count = metrics.snapshot().statements - start;
    assert_eq!(kept(&pool, &jobs).await, 0);
    assert_eq!(kept(&pool, &[HER_JOB]).await, 0);
    assert_eq!(kept(&pool, &[OTHER_JOB]).await, 1);
    assert_eq!(count, after - before);
}

async fn photo_state(pool: &PgPool, her: Uuid) -> (bool, Vec<String>, Vec<String>) {
    let named = sqlx::query_scalar("SELECT name IS NOT NULL FROM privacy.contact WHERE id = $1")
        .bind(her)
        .fetch_one(pool)
        .await
        .expect("contact");
    let stored = sqlx::query_scalar("SELECT storage_key FROM privacy.photo ORDER BY storage_key")
        .fetch_all(pool)
        .await
        .expect("photos");
    let queued =
        sqlx::query_scalar("SELECT payload->>'name' FROM core.task WHERE kind = $1 ORDER BY 1")
            .bind(askhava_privacy::api::PHOTO_DELETE_KIND)
            .fetch_all(pool)
            .await
            .expect("tasks");
    (named, stored, queued)
}

/// PRIV-009, PRIV-011, L-0871: a failed object enqueue rolls back the whole
/// request. Retrying with duplicate job IDs queues each of her objects once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn deletion_is_atomic_and_queues_each_photo_once(pool: PgPool) {
    let her = contact(&pool, "Fakey Testerson", "(928) 555-0157").await;
    let second = Uuid::new_v4();
    let jobs = [HER_JOB, second, HER_JOB];
    keep(&pool, HER_JOB).await;
    for (job, key) in [
        (HER_JOB, "photos/a"),
        (second, "photos/b"),
        (OTHER_JOB, "photos/c"),
    ] {
        sqlx::query(
            "INSERT INTO privacy.photo (id, job_id, key_version, storage_key, stored_at)
             VALUES (gen_random_uuid(), $1, 1, $2, now())",
        )
        .bind(job)
        .bind(key)
        .execute(&pool)
        .await
        .expect("photo");
    }
    sqlx::query(
        "ALTER TABLE core.task ADD CONSTRAINT refuse_photo
         CHECK (kind <> 'privacy.photo_delete' OR payload->>'name' <> 'photos/b')",
    )
    .execute(&pool)
    .await
    .expect("block second object");
    let mut db = app(&pool).await;
    assert_eq!(
        delete_my_data(&mut db, her, &jobs).await,
        Err(askhava_privacy::api::VaultError::Database)
    );
    // Flush the queued rollback on this connection before inspecting state or taking DDL locks.
    sqlx::query("SELECT 1")
        .execute(&mut db)
        .await
        .expect("rollback");
    let (named, stored, queued) = photo_state(&pool, her).await;
    assert!(named);
    assert_eq!(stored, ["photos/a", "photos/b", "photos/c"]);
    assert!(queued.is_empty());
    assert_eq!(kept(&pool, &jobs).await, 1);
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_photo")
        .execute(&pool)
        .await
        .expect("allow retry");
    assert_eq!(
        delete_my_data(&mut db, her, &jobs).await,
        Ok(DELETE_CONFIRMATION)
    );
    let (named, stored, queued) = photo_state(&pool, her).await;
    assert!(!named);
    assert_eq!(stored, ["photos/c"]);
    assert_eq!(queued, ["photos/a", "photos/b"]);
    assert_eq!(kept(&pool, &jobs).await, 0);
}
