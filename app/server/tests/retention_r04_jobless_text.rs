//! R04 — PRIV-007, PRIV-008; D-1799, D-1801, D-3189. Fake data only.
//! A recognized short first text holds words under its request ID without opening a job.
//! Exercise the real worker registry at 180 and 1,097 days, plus a fresh-draft control.
//! Request-only text uses the same three-year deadline as job text.

#[path = "../../../tests/integration/tests/support/retention_jobless.rs"]
mod records;
use records::{assert_fixture, assert_jobless, cleared, consents, retained};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{
    Clock, Lease, MIGRATOR, ManualClock, NewTask, Outcome, Registry, Settings as CoreSettings,
    WorkerId, claim, enqueue,
};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{RawReply, Reply, TextIn, receive_raw_reply};
use laftly_jobs::api::SWEEP_KIND;
use laftly_picks::api::ConfirmSettings;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_server::{offdb_stream::OffDbStream, worker_registry};
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const SECRET: &str = "fake-retention-r04-secret-0123456789";
const WORDS: &str = "plumbing";

/// Fixed inbound clock; the worker uses the same epoch for its deadline checks.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + minute * 60).expect("time")
}

/// An entirely fake contact vault; no network connection is made to its URL.
fn vault() -> Vault {
    let key = |byte: u8| SecretString::from(format!("1:{}", STANDARD.encode([byte; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid:5432/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x41), &url).expect("vault keys")
}

/// Store non-null name and email so the day-180 check cannot pass vacuously.
async fn vault_contact(db: &mut PgConnection) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from("Zelda Canary".to_owned())),
        phone: Some(SecretString::from("+19285550142".to_owned())),
        email: Some(SecretString::from("zelda@example.invalid".to_owned())),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// Each worker connection has the real application role, as in `web_chat_stops.rs`.
async fn app_pool(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(5)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query!("SET ROLE laftly_app")
                    .execute(conn)
                    .await
                    .map(|_| ())
            })
        })
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool")
}

/// Open a jobless request through the actual carrier-intake entry, without seeding its text rows.
async fn draft(pool: &PgPool) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let contact = vault_contact(&mut db).await;
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x4401),
        contact,
        inbound: Inbound {
            words: WORDS,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(0),
    };
    let raw = SecretString::from(WORDS.to_owned());
    let vault = vault();
    let secret = SecretString::from(SECRET.to_owned());
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let reply = receive_raw_reply(&mut db, &secret, (&msg, keys), (Settings::default(), &[]))
        .await
        .expect("inbound");
    let Reply::Handled(handled) = reply else {
        panic!("expected handled draft");
    };
    (contact, handled.conversation.expect("request"))
}

/// The real composition root, not a local copy of its modules; no vendor credentials.
fn registry(clock: Arc<dyn Clock>) -> Registry {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("retention-r04-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("storage directory");
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@localhost/fake".into(),
        ),
        (
            "LAFTLY_STORAGE_BASE_URL",
            format!("file://{}", dir.display()),
        ),
        ("LAFTLY_ID_SECRET", SECRET.into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let settings = CoreSettings::from_pairs(pairs.clone()).expect("settings");
    let stream = OffDbStream::from_settings(&settings, pairs.clone(), clock).expect("stream");
    worker_registry(&settings, stream, (None, ConfirmSettings::default()), pairs).expect("registry")
}

/// Isolate unrelated preexisting audit-stream tasks only; never suppress a retention task.
async fn queue_first_sweep(admin: &PgPool, app: &PgPool, now: Timestamp) {
    records::isolate(admin).await;
    let mut db = app.acquire().await.expect("db");
    let task = NewTask::new(SWEEP_KIND, serde_json::json!({}), now);
    assert!(enqueue(&mut db, &task).await.expect("sweep").is_some());
}

/// Drain due work through the production registry and prove that a real sweep ran.
async fn drain(pool: &PgPool, registry: &Registry, clock: &ManualClock) {
    let owner = WorkerId::new(pool).await.expect("worker");
    let mut swept = false;
    for _ in 0..100 {
        let tasks = claim(pool, owner, clock.now(), Lease::WORKER.length, 50)
            .await
            .expect("claim");
        if tasks.is_empty() {
            assert!(swept, "daily sweep must actually run at this checkpoint");
            return;
        }
        for task in tasks {
            swept |= task.kind == SWEEP_KIND;
            let outcome = registry
                .run(pool, clock, owner, task, Lease::WORKER)
                .await
                .expect("run");
            assert_eq!(outcome, Outcome::Done, "retention work must succeed");
        }
    }
    panic!("retention drain did not settle");
}

/// Retention boundary: abandon without a job, clear contact at day 180, expire text by day 1097.
#[sqlx::test(migrator = "MIGRATOR")]
async fn r04_jobless_text_expires(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, req) = draft(&app).await;
    let before = assert_fixture(&pool, req).await;
    let consent = consents(&pool, req).await;
    assert!(consent > 0, "real consent evidence required");
    assert_eq!(cleared(&pool, contact).await, (false, false));
    records::abandon(&pool, req).await;
    let start = at(0) + SignedDuration::from_hours(180 * 24);
    let clock = Arc::new(ManualClock::new(start));
    let registry = registry(clock.clone());
    queue_first_sweep(&pool, &app, start).await;
    drain(&app, &registry, &clock).await;
    assert_eq!(cleared(&pool, contact).await, (true, true));
    assert_eq!(retained(&pool, req).await, before, "day 180 keeps text");
    assert_eq!(consents(&pool, req).await, consent);
    clock.advance(SignedDuration::from_hours((1097 - 180) * 24));
    drain(&app, &registry, &clock).await;
    assert_jobless(&pool, req).await;
    assert_eq!(consents(&pool, req).await, consent);
    assert_eq!(
        retained(&pool, req).await,
        (0, 0),
        "jobless text expiry by day 1097"
    );
}

/// A fresh draft must retain its text, contact and consent after the same daily sweep.
#[sqlx::test(migrator = "MIGRATOR")]
async fn r04_fresh_draft_kept(pool: PgPool) {
    let app = app_pool(&pool).await;
    let (contact, req) = draft(&app).await;
    let before = assert_fixture(&pool, req).await;
    let consent = consents(&pool, req).await;
    assert!(consent > 0);
    assert_eq!(cleared(&pool, contact).await, (false, false));
    let clock = Arc::new(ManualClock::new(at(1)));
    let registry = registry(clock.clone());
    queue_first_sweep(&pool, &app, at(1)).await;
    drain(&app, &registry, &clock).await;
    assert_jobless(&pool, req).await;
    assert_eq!(retained(&pool, req).await, before);
    assert_eq!(cleared(&pool, contact).await, (false, false));
    assert_eq!(consents(&pool, req).await, consent);
}
