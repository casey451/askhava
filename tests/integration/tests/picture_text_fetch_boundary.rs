//! T993: INT-044, CON-021, PRIV-014, SEC-041. Real intake and photo storage; fake carrier.
use askhava_core::api::Claimed;
use askhava_intake::api::rules::{AgeStop, Inbound};
use askhava_intake::api::{
    PHOTO_CHECK_TEMPLATE, PICTURE_TEXT_KIND, PictureKeys, PictureSource, TextIn,
    run_picture_text_at, stop_if_under_18,
};
use askhava_messaging::api::{RevokeChannel, optout_records, suppress};
use askhava_privacy::api::{MediaState, PhotoError, PhotoTaken, PreparedPicture};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, PgPool, types::Uuid};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Barrier;

// Reuse the existing route/step-nine fixture rather than fabricate an intake stage.
#[path = "intake_order_photos.rs"]
mod fixture;
use fixture::{
    Kit, StandIn, at, due, make_kit, me, media_url, mm, photos, picture, png, setup, texts,
    to_step_9, vault,
};

struct Paused {
    real: Arc<PictureKeys<StandIn>>,
    fetched: Barrier,
    resume: Barrier,
    pool: PgPool,
}

impl PictureSource for Paused {
    async fn fetch(&self, url: &str, min: u32) -> Result<Option<PreparedPicture>, PhotoError> {
        let prepared = self.real.source.fetch(url, min).await?;
        self.fetched.wait().await;
        self.resume.wait().await;
        Ok(prepared)
    }
    async fn store(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        prepared: PreparedPicture,
        now: Timestamp,
    ) -> Result<PhotoTaken, PhotoError> {
        self.real.source.store(db, job, prepared, now).await
    }
    async fn delete(&self, job: Uuid, url: &str) -> MediaState {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM privacy.photo WHERE job_id=$1")
            .bind(job)
            .fetch_one(&self.pool)
            .await
            .expect("committed photo");
        assert_eq!(
            count, 1,
            "provider deletion precedes neither row nor object commit"
        );
        assert!(self.real.source.has_objects());
        self.real.source.delete(job, url).await
    }
    async fn discard(&self, url: &str) -> bool {
        self.real.source.discard(url).await
    }
}

#[derive(Clone, Copy)]
enum Change {
    Close,
    Job,
    Channel,
    Rebind,
    Stop,
    Purge,
    None,
}

async fn request(kit: &Kit) -> (Uuid, Uuid) {
    sqlx::query_as("SELECT c.id,c.job_id FROM intake.conversation c JOIN intake.homeowner h ON h.id=c.homeowner_id WHERE h.contact_id=$1 AND c.closed_at IS NULL")
        .bind(kit.her).fetch_one(&kit.pool).await.expect("open request with job")
}

/// Appends a web-chat consent row after her SMS one: the channel changes mid-fetch.
async fn web_consent(kit: &mut Kit, a: Uuid) {
    let key = secrecy::SecretString::from("0123456789abcdef0123456789abcdef".to_owned());
    let session = askhava_intake::api::start_chat(&mut kit.db, &key, None, at(9))
        .await
        .expect("web session");
    let result = sqlx::query("INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, web_chat_session, consent_version, consented_at) SELECT homeowner_id, conversation_id, 'web_chat', $2, consent_version, $3 FROM intake.consent_record WHERE conversation_id=$1 AND channel='sms' ORDER BY consented_at DESC LIMIT 1")
        .bind(a).bind(session).bind(at(9).to_sqlx()).execute(&mut kit.db).await.expect("append web consent");
    assert_eq!(result.rows_affected(), 1);
}

/// Her STOP lands mid-fetch.
async fn stop(kit: &mut Kit) {
    let phone = kit.phone.clone();
    let revoke = (RevokeChannel::Text, "stop");
    suppress(&mut kit.db, &vault(), &phone, revoke, Timestamp::now())
        .await
        .expect("STOP");
    let records = optout_records(&mut kit.db, kit.her).await.expect("records");
    assert!(records.last().is_some_and(|r| !r.start));
}

/// An under-13 text purges request `a` mid-fetch.
async fn purge(kit: &mut Kit, a: Uuid) {
    let inbound = Inbound {
        words: "I am 12 years old",
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: kit.her,
        inbound,
        received_at: at(9),
    };
    let result = stop_if_under_18(&mut kit.db, &kit.keys.secret, &msg, a, false)
        .await
        .expect("age stop");
    assert!(matches!(result, Some((AgeStop::Under13, _))));
}

async fn alter(kit: &mut Kit, a: Uuid, (b, job): (Uuid, Uuid), change: Change) {
    let (sql, target) = match change {
        Change::Close => (
            "UPDATE intake.conversation SET closed_at=now() WHERE id=$1 AND $2::uuid IS NOT NULL",
            job,
        ),
        Change::Job => ("UPDATE intake.conversation SET job_id=$2 WHERE id=$1", job),
        Change::Rebind => (
            "UPDATE intake.intake_answer SET conversation_id=$2 WHERE conversation_id=$1 AND question_id='photo_pending'",
            b,
        ),
        Change::Channel => return web_consent(kit, a).await,
        Change::Stop => return stop(kit).await,
        Change::Purge => return purge(kit, a).await,
        Change::None => return,
    };
    let result = sqlx::query(sql)
        .bind(a)
        .bind(target)
        .execute(&mut kit.db)
        .await
        .expect("change during fetch");
    assert!(result.rows_affected() > 0);
}

async fn state(pool: &PgPool) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let answers = sqlx::query_scalar("SELECT to_jsonb(a) FROM intake.intake_answer a ORDER BY id")
        .fetch_all(pool)
        .await
        .expect("answers of A and B");
    let notices = sqlx::query_scalar("SELECT to_jsonb(o) FROM messaging.outbox o ORDER BY id")
        .fetch_all(pool)
        .await
        .expect("outbox of A and B");
    (answers, notices)
}

/// Requests A and B at step 9, A's picture text queued; A's claimed task and media URL.
/// `n` numbers A (B is `n + 1`); each test uses its own pair, so the per-process photo
/// directories `askhava-t675-{n}-{pid}` of tests running in parallel never collide.
async fn two_requests(pool: &PgPool, n: u32) -> (Kit, Kit, Claimed, String) {
    let mut a = setup(pool, n, ("handyman", "door repair"), false).await;
    let mut db = pool.acquire().await.expect("B connection").detach();
    askhava_integration::set_app_role(&mut db)
        .await
        .expect("role");
    let mut b = make_kit(pool, db, n + 1, false).await;
    to_step_9(&mut a).await;
    to_step_9(&mut b).await;
    let (message, media) = (mm(n), me(n));
    let url = media_url(&message, &media);
    a.serve(&media, png(640, 480));
    assert_eq!(
        picture(&a, (&message, "here"), &[&url], 7).await,
        axum::http::StatusCode::OK
    );
    let (id, payload) = due(&a, 8).await.pop().expect("queued picture");
    let task = Claimed {
        id,
        kind: PICTURE_TEXT_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    (a, b, task, url)
}

async fn boundary(pool: PgPool, change: Change) {
    let n = 901 + 2 * change as u32;
    let (mut a, b, task, url) = two_requests(&pool, n).await;
    let (a_id, _) = request(&a).await;
    let b_ids = request(&b).await;
    let keys = Arc::new(PictureKeys {
        secret: a.keys.secret.clone(),
        source: Paused {
            real: Arc::clone(&a.keys),
            fetched: Barrier::new(2),
            resume: Barrier::new(2),
            pool: pool.clone(),
        },
    });
    let worker = tokio::spawn(run_picture_text_at(
        pool.clone(),
        Arc::clone(&keys),
        task,
        at(8),
    ));
    tokio::time::timeout(Duration::from_secs(10), keys.source.fetched.wait())
        .await
        .expect("fetch reached barrier");
    assert!(photos(&a).await.is_empty());
    assert!(!a.keys.source.has_objects());
    tokio::time::timeout(Duration::from_secs(10), alter(&mut a, a_id, b_ids, change))
        .await
        .expect("no DB lock across fetch");
    let before = state(&pool).await;
    let notices = texts(&a, PHOTO_CHECK_TEMPLATE).await;
    keys.source.resume.wait().await;
    tokio::time::timeout(Duration::from_secs(10), worker)
        .await
        .expect("worker completed")
        .expect("join")
        .expect("task");
    assert_eq!(a.fetched(), std::slice::from_ref(&url));
    assert_eq!(a.deleted(), [url]);
    assert!(b.deleted().is_empty());
    if matches!(change, Change::None) {
        assert_eq!(photos(&a).await.len(), 1);
        assert!(a.keys.source.has_objects());
        assert_eq!(texts(&a, PHOTO_CHECK_TEMPLATE).await, notices + 1);
    } else {
        assert!(photos(&a).await.is_empty());
        assert!(!a.keys.source.has_objects() && !b.keys.source.has_objects());
        let after = state(&pool).await;
        assert_eq!(after, before, "no step or outbox change on either request");
    }
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn closed_during_fetch(pool: PgPool) {
    boundary(pool, Change::Close).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn job_changed_during_fetch(pool: PgPool) {
    boundary(pool, Change::Job).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn web_only_consent_during_fetch(pool: PgPool) {
    boundary(pool, Change::Channel).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn inbox_rebound_during_fetch(pool: PgPool) {
    boundary(pool, Change::Rebind).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stop_during_fetch(pool: PgPool) {
    boundary(pool, Change::Stop).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn under_13_purge_during_fetch(pool: PgPool) {
    boundary(pool, Change::Purge).await;
}
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn own_sms_stores_before_delete(pool: PgPool) {
    boundary(pool, Change::None).await;
}
