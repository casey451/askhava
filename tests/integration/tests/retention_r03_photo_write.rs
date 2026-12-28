//! R03 — PRIV-009, PRIV-011, INT-038; D-1793, D-1841.
//! Fake data only. Uses the split fetch and store path with its real consent and inbox checks.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::Claimed;
use laftly_intake::api::{JobStart, Opened, begin_job};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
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
async fn answer(
    db: &mut PgConnection,
    conversation: Uuid,
    (question, choice): (&str, &str),
    minute: i64,
) {
    sqlx::query(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(conversation)
    .bind(question)
    .bind(choice)
    .bind(at(minute).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("answer");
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

use laftly_adapters::api::{AdapterError, FetchError, IdempotencyKey, LocalStorage, StorageDelete};
use laftly_intake::api::{
    PICTURE_TEXT_KIND, PictureKeys, PictureSource, picture_payload, run_picture_text_at,
};
use laftly_privacy::api::{
    MediaState, PhotoError, PhotoSeal, PhotoTaken, PictureTextMedia, PreparedPicture,
    prepare_job_upload, prepare_picture_text, purge_photos, store_prepared_picture,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Barrier;

/// The test's isolated media adapter: barriers mark entry to real fetch and permit it to continue.
struct Media {
    entered: Arc<Barrier>,
    resume: Arc<Barrier>,
}
impl PictureTextMedia for Media {
    /// Pause only after worker admission; return synthetic PNG bytes.
    async fn fetch_media(&self, _: &str) -> Result<Vec<u8>, FetchError> {
        self.entered.wait().await;
        self.resume.wait().await;
        let mut out = Vec::new();
        image::RgbImage::from_pixel(640, 480, image::Rgb([120, 130, 140]))
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("PNG");
        Ok(out)
    }
    /// Fake provider deletion succeeds.
    async fn delete_media(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// Actual privacy storage pipeline, with only the remote provider replaced.
struct Source {
    storage: LocalStorage,
    seal: PhotoSeal,
    media: Media,
}
impl PictureSource for Source {
    /// Pause in the real fetch path before the final request lock.
    async fn fetch(&self, url: &str, min_side: u32) -> Result<Option<PreparedPicture>, PhotoError> {
        prepare_picture_text(&self.media, url, min_side)
            .await
            .map(Some)
    }

    /// Store the cleaned photo with the admission captured by intake.
    async fn store(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        prepared: PreparedPicture,
        at: Timestamp,
    ) -> Result<PhotoTaken, PhotoError> {
        let secret = SecretString::from("fake-picture-retention-secret-0123456789");
        store_prepared_picture(db, (&self.seal, &self.storage, &secret), job, prepared, at).await
    }

    /// Fake provider cleanup succeeds.
    async fn delete(&self, _: Uuid, _: &str) -> MediaState {
        MediaState::Deleted
    }
    /// Fake provider delete for discarded media.
    async fn discard(&self, _: &str) -> bool {
        true
    }
}

/// Photo-row count for the exact affected job.
async fn photos(pool: &PgPool, job: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM privacy.photo WHERE job_id = $1")
        .bind(job)
        .fetch_one(pool)
        .await
        .expect("photo count")
}

/// A temporary directory cleaned even when a test fails.
struct Temp(std::path::PathBuf);
impl Drop for Temp {
    /// Remove only this test's synthetic objects.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MESSAGE: &str = "SM00000000000000000000000000000001";

/// A real SMS permission row and inbox binding for the split worker's commit check.
async fn allow(db: &mut PgConnection, req: Uuid, inbox: Uuid) {
    sqlx::query("INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id, consent_version, consented_at) SELECT homeowner_id, id, 'sms', first_inbox_id, consent_template, consent_sent_at FROM intake.conversation WHERE id = $1")
        .bind(req).execute(&mut *db).await.expect("permission");
    sqlx::query("INSERT INTO messaging.inbox (id,message_sid,received_at) VALUES ($1,$2,$3)")
        .bind(inbox)
        .bind(MESSAGE)
        .bind(at(2).to_sqlx())
        .execute(db)
        .await
        .expect("inbox");
}

/// Temporary directory, object store, keys and the two provider barriers.
type Setup = (
    Temp,
    LocalStorage,
    Arc<PictureKeys<Source>>,
    Arc<Barrier>,
    Arc<Barrier>,
);

/// Build a local object store and a paused provider.
fn setup(a: Uuid) -> Setup {
    let temp =
        Temp(std::env::temp_dir().join(format!("retention-r03-{}-{}", std::process::id(), a)));
    std::fs::create_dir_all(&temp.0).expect("storage directory");
    let storage = LocalStorage::new(&format!("file://{}", temp.0.display())).expect("storage");
    let entered = Arc::new(Barrier::new(2));
    let resume = Arc::new(Barrier::new(2));
    let seal = PhotoSeal::new(&SecretString::from(format!(
        "1:{}",
        STANDARD.encode([5u8; 32])
    )))
    .expect("seal");
    let keys = Arc::new(PictureKeys {
        source: Source {
            storage: storage.clone(),
            seal,
            media: Media {
                entered: entered.clone(),
                resume: resume.clone(),
            },
        },
        secret: SecretString::from("fake-picture-retention-secret-0123456789"),
    });
    (temp, storage, keys, entered, resume)
}

/// Run a media worker with a deterministic delete-before-write or write-before-delete order.
async fn race(pool: &PgPool, delete_first: bool) -> (i64, usize) {
    let app = app_pool(pool).await;
    let mut db = app.acquire().await.expect("db");
    let contact = vault_contact(&mut db).await;
    let req = request(&mut db, contact, 0).await;
    let a = job(&mut db, req, "plumbing_repair", 1).await;
    let inbox = Uuid::from_u128(0x3301);
    allow(&mut db, req, inbox).await;
    let pending = inbox.simple().to_string();
    answer(&mut db, req, ("photo_pending", &pending), 2).await;
    let (_temp, storage, keys, entered, resume) = setup(a);
    let task = Claimed {
        id: 1,
        kind: PICTURE_TEXT_KIND.to_owned(),
        attempts: 1,
        payload: picture_payload(inbox, MESSAGE, &["ME00000000000000000000000000000001"]),
    };
    let worker = tokio::spawn(run_picture_text_at(app.clone(), keys, task, at(3)));
    tokio::time::timeout(Duration::from_secs(10), entered.wait())
        .await
        .expect("admitted fetch");
    if delete_first {
        tokio::time::timeout(Duration::from_secs(10), delete(&mut db, contact))
            .await
            .expect("deletion commits while fetch is suspended");
        assert_eq!(photos(pool, a).await, 0);
    }
    resume.wait().await;
    tokio::time::timeout(Duration::from_secs(20), worker)
        .await
        .expect("worker finishes")
        .expect("join")
        .expect("picture worker");
    if !delete_first {
        assert_eq!(photos(pool, a).await, 1, "upload positive control");
        delete(&mut db, contact).await;
    }
    // The inline delete task must suffice without a daily orphan sweep.
    drain_deletes(&app, &storage).await;
    (
        photos(pool, a).await,
        storage
            .list_objects("photos/")
            .await
            .expect("objects")
            .len(),
    )
}

/// Drive the public object-delete handler for durable cleanup tasks in this fixture.
async fn drain_deletes(pool: &PgPool, storage: &LocalStorage) {
    let tasks: Vec<(i64, serde_json::Value)> = sqlx::query_as(
        "SELECT id, payload FROM core.task WHERE kind = 'privacy.photo_delete' AND done_at IS NULL",
    )
    .fetch_all(pool)
    .await
    .expect("object delete tasks");
    let secret = SecretString::from("fake-picture-retention-secret-0123456789");
    for (id, payload) in tasks {
        let task = Claimed {
            id,
            kind: "privacy.photo_delete".to_owned(),
            payload,
            attempts: 1,
        };
        laftly_privacy::api::run_photo_delete(pool.clone(), (storage, &secret), task)
            .await
            .expect("object delete");
    }
}

/// Portal's real deletion function in the same committed transaction as its route uses.
async fn delete(db: &mut PgConnection, contact: Uuid) {
    use sqlx::Connection;
    let mut tx = db.begin().await.expect("delete transaction");
    let result = laftly_portals::api::delete_her_data(&mut tx, contact)
        .await
        .expect("delete");
    assert!(result == laftly_privacy::api::DELETE_CONFIRMATION);
    tx.commit().await.expect("committed deletion");
}

/// An already admitted worker must not recreate the deleted job photo.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r03_delete_before_photo_commit(pool: PgPool) {
    let after = race(&pool, true).await;
    assert_eq!(after, (0, 0), "deleted job has new photo row or object");
}

/// Reverse ordering: an already stored photo is removed by normal deletion.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn r03_photo_commit_before_delete(pool: PgPool) {
    let after = race(&pool, false).await;
    assert_eq!(after, (0, 0));
}

/// A purge with no prior photos still invalidates a prepared upload. The cleanup is
/// durable before the next sweep, and work admitted after the purge succeeds.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn empty_purge_fences_prepared_photo_then_permits_fresh_upload(pool: PgPool) {
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("db");
    let job = Uuid::new_v4();
    let (_temp, storage, source, _, _) = setup(job);
    let keys = (&source.source.seal, &storage, &source.secret);
    let mut bytes = Vec::new();
    image::RgbImage::from_pixel(640, 480, image::Rgb([120, 130, 140]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("PNG");
    let stale = prepare_job_upload(&app, job, bytes.clone(), 320)
        .await
        .expect("prepare");
    assert_eq!(purge_photos(&mut db, job).await.expect("purge"), 0);
    let refused = store_prepared_picture(&mut db, keys, job, stale, at(3))
        .await
        .expect("store");
    assert!(matches!(refused, PhotoTaken::Refused));
    assert_eq!(photos(&app, job).await, 0);
    assert_eq!(
        storage
            .list_objects("photos/")
            .await
            .expect("uploaded")
            .len(),
        1
    );
    drain_deletes(&app, &storage).await;
    assert!(
        storage
            .list_objects("photos/")
            .await
            .expect("clean")
            .is_empty()
    );
    let fresh = prepare_job_upload(&app, job, bytes, 320)
        .await
        .expect("fresh");
    let stored = store_prepared_picture(&mut db, keys, job, fresh, at(4))
        .await
        .expect("store");
    assert!(matches!(stored, PhotoTaken::Stored(_)));
    assert_eq!(photos(&app, job).await, 1);
}
