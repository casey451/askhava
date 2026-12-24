//! The off-database stream on a fresh database and a local storage stand-in (TD-OPS-03,
//! TD-OPS-19; OPS-010, OPS-011, PRIV-029).
//!
//! Proves that an audit row (direct or from a pause switch), a web request line and an AI reading
//! each queue a `core.task` in the writing transaction and reach the storage stand-in when the
//! worker runs it; that a rolled-back change queues nothing; that a request line holds the route
//! template and never the path; that the nightly hash-chain check passes an untouched chain and
//! names the first tampered or missing object, raising a High alert; and that the request-log purge
//! removes days older than 30 only. The 403 on read and delete and object-lock cases are the Phase
//! 2 drill's (T134, T109). All data is fake.
//!
//! The layer table lets a test crate depend on modules but not on `laftly-server`, so the writer
//! file is compiled in place below and the request case builds its router from the same layers
//! `build_router` uses (D-736).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, IdempotencyKey, LocalStorage, StorageAdapter, StorageList,
};
use laftly_core::api::Settings;
use laftly_core::api::{ManualClock, Outcome, Registry, WorkerId, claim};
use laftly_integration::set_app_role;
use laftly_ops::api::{Actor, AuditEntry, StreamEvent, Switch, audit, set_switch, stream_event};
use offdb_stream::{
    ChainError, OffDbStream, RequestLog, audit_name, log_request, purge_request_log, register,
    schedule_verify, verify_audit_chain,
};
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};

/// The writer under test, `app/server/src/offdb_stream.rs`, compiled into this test crate.
#[path = r"../../../app/server/src/offdb_stream.rs"]
mod offdb_stream;

const JOB: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0000_0011);
const READING: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0000_0012);
const OWNER: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0000_0013);

/// A fresh temporary directory, removed when the test ends, pass or fail.
struct TempDir(PathBuf);

impl TempDir {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("laftly-offdb-{test}-{}", std::process::id()));
        let _fresh = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh stand-in directory, a stream over it with a clock three hours ahead (past the settle
/// time and the nightly lag), and the registry holding its handlers.
fn setup(test: &str) -> (TempDir, Arc<OffDbStream<LocalStorage>>, Registry) {
    let root = TempDir::new(test);
    let base = format!("file://{}", root.display());
    let pairs = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_STORAGE_BASE_URL", base.as_str()),
        ("LAFTLY_ID_SECRET", " fake-id-secret-for-tests\n"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let missing = pairs
        .iter()
        .filter(|(k, _)| k != "LAFTLY_ID_SECRET")
        .cloned();
    let clock = Arc::new(ManualClock::new(
        Timestamp::now() + SignedDuration::from_hours(3),
    ));
    assert!(OffDbStream::from_settings(&settings, missing, clock.clone()).is_err());
    let stream = Arc::new(OffDbStream::from_settings(&settings, pairs, clock).expect("stream"));
    let mut registry = Registry::new();
    register(&mut registry, Arc::clone(&stream));
    (root, stream, registry)
}

/// Claims and runs every due task once; each must finish.
async fn run_due(pool: &PgPool, stream: &OffDbStream<LocalStorage>, registry: &Registry) -> usize {
    let owner = WorkerId::new(pool).await.expect("worker id");
    let now = stream.clock.now();
    let tasks = claim(pool, owner, now, SignedDuration::from_secs(60), 100)
        .await
        .expect("claim");
    let count = tasks.len();
    for task in tasks {
        let lease = laftly_core::api::Lease::WORKER;
        let outcome = registry
            .run(pool, stream.clock.as_ref(), owner, task, lease)
            .await;
        assert_eq!(outcome, Ok(Outcome::Done));
    }
    count
}

fn object(root: &Path, name: &str) -> serde_json::Value {
    let bytes = std::fs::read(root.join(name)).expect("object written");
    serde_json::from_slice(&bytes).expect("object is JSON")
}

/// Writes `n` audit rows, each in its own transaction, and streams them.
async fn audit_rows(pool: &PgPool, n: u32) -> Vec<i64> {
    let mut ids = Vec::new();
    for _ in 0..n {
        let mut tx = pool.begin().await.expect("begin");
        let entry = AuditEntry::status_change(Actor::System, ("jobs.job", JOB), "open", "picked");
        ids.push(audit(&mut tx, &entry).await.expect("audit"));
        tx.commit().await.expect("commit");
    }
    ids
}

/// TD-OPS-03 (OPS-010, OPS-011): audit rows, a switch change, a request line and an AI reading
/// reach the storage stand-in when their task runs; a rolled-back audit row queues nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_stream_event_reaches_storage_as_it_happens(pool: PgPool) {
    let (root, stream, registry) = setup("events");
    let ids = audit_rows(&pool, 1).await;
    let mut conn = pool.acquire().await.expect("connection");
    set_app_role(&mut conn).await.expect("SET ROLE laftly_app");
    set_switch(&mut conn, Switch::Texting, true, Actor::Owner(OWNER))
        .await
        .expect("switch");
    let mut tx = pool.begin().await.expect("begin");
    let entry = AuditEntry::status_change(Actor::System, ("jobs.job", JOB), "open", "closed");
    audit(&mut tx, &entry).await.expect("audit");
    tx.rollback().await.expect("rollback");
    let fields = [("trade", "plumbing"), ("urgency", "this_week")];
    let reading = StreamEvent::AiReading {
        reading_id: READING,
        fields: &fields,
    };
    stream_event(&mut conn, &reading)
        .await
        .expect("queue reading");
    assert_eq!(
        run_due(&pool, &stream, &registry).await,
        3,
        "rolled-back row queued nothing"
    );
    let first = object(&root, &audit_name(ids[0]));
    assert_eq!(first["line"]["to_status"], "picked");
    assert_eq!(first["prev_id"], 0, "the first row starts the chain");
    let switch = object(&root, &audit_name(ids[0] + 1));
    assert_eq!(switch["line"]["action"], "switch_on");
    assert_eq!(switch["prev_id"], ids[0]);
    let ai = object(&root, &format!("ai_reading/{READING}.json"));
    assert_eq!(ai["fields"]["urgency"], "this_week");
    let bad = [("trade", "Call 928-555-0100")];
    let refused = StreamEvent::AiReading {
        reading_id: READING,
        fields: &bad,
    };
    assert!(
        stream_event(&mut conn, &refused).await.is_err(),
        "free text never streams"
    );
}

/// TD-OPS-03 (OPS-011): a web request queues one line holding the request ID, route template and
/// status, never the path.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_request_line_holds_the_route_template_not_the_path(pool: PgPool) {
    let (root, stream, registry) = setup("request");
    let request = Request::get("/q/fake-token-7e57")
        .body(Body::empty())
        .expect("request");
    let (log, writer) = RequestLog::spawn(pool.clone());
    let router = Router::new()
        .layer(axum::middleware::from_fn_with_state(
            log.clone(),
            log_request,
        ))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid));
    let response = router.oneshot(request).await;
    let response = response.expect("response");
    assert_eq!(log.dropped(), 0, "the line was handed over");
    drop(log);
    writer
        .await
        .expect("the writer queued the handed-over line and ended");
    let request_id = response.headers()["x-request-id"]
        .to_str()
        .expect("id")
        .to_owned();
    let sql = "SELECT left(payload->>'at', 10) FROM core.task WHERE payload->>'stream' = 'request'";
    let today: String = sqlx::query_scalar(sql).fetch_one(&pool).await.expect("day");
    assert_eq!(run_due(&pool, &stream, &registry).await, 1);
    let day = std::fs::read_dir(root.join(format!("request/{today}"))).expect("today's folder");
    let files: Vec<_> = day.map(|entry| entry.expect("entry").path()).collect();
    assert_eq!(files.len(), 1, "one line per request");
    let bytes = std::fs::read(&files[0]).expect("request line written");
    let line: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    assert_eq!(line["request_id"].as_str(), Some(request_id.as_str()));
    assert_eq!(
        (line["route"].as_str(), line["status"].as_u64()),
        (Some("unmatched"), Some(404))
    );
    assert!(
        !String::from_utf8_lossy(&bytes).contains("fake-token"),
        "the path never reaches the log"
    );
}

/// TD-OPS-19 (PRIV-029, OPS-010): the nightly check passes the untouched chain, then names a
/// tampered and a missing object and raises a High alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_tampered_audit_object_fails_the_nightly_chain_check(pool: PgPool) {
    let (root, stream, registry) = setup("chain");
    let ids = audit_rows(&pool, 3).await;
    run_due(&pool, &stream, &registry).await;
    let mut conn = pool.acquire().await.expect("connection");
    let now = stream.clock.now();
    assert_eq!(
        verify_audit_chain(&mut conn, &stream.storage, now).await,
        Ok(3)
    );
    let path = root.join(audit_name(ids[1]));
    let original = std::fs::read(&path).expect("object");
    let tampered = String::from_utf8(original.clone())
        .expect("utf8")
        .replace("picked", "closed");
    std::fs::write(&path, tampered).expect("tamper");
    let broken = verify_audit_chain(&mut conn, &stream.storage, now).await;
    assert_eq!(broken, Err(ChainError::Broken(ids[1])));
    std::fs::write(&path, &original).expect("restore");
    std::fs::remove_file(root.join(audit_name(ids[2]))).expect("remove");
    let missing = verify_audit_chain(&mut conn, &stream.storage, now).await;
    assert_eq!(missing, Err(ChainError::Broken(ids[2])));
    schedule_verify(&mut conn, Timestamp::now())
        .await
        .expect("schedule");
    assert_eq!(
        run_due(&pool, &stream, &registry).await,
        1,
        "the nightly run"
    );
    let alerts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE kind = 'ops.audit_chain_broken' AND severity = 'high'",
    )
    .fetch_one(&mut *conn)
    .await
    .expect("alerts");
    assert_eq!(alerts, 1);
    let queued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'ops.offdb_verify' AND done_at IS NULL",
    )
    .fetch_one(&mut *conn)
    .await
    .expect("queued runs");
    assert!(queued >= 1, "the next night's run is queued");
}

/// Deletes audit row `id` on the test's owner connection: owner-level access, the threat the
/// off-database chain exists for, since the app role cannot delete (D-729).
async fn delete_audit_row(pool: &PgPool, id: i64) {
    sqlx::query("DELETE FROM ops.audit_log WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .expect("owner delete");
}

/// Verifies the chain at the stream's clock, three hours ahead (past SETTLE and the nightly lag).
async fn verify(pool: &PgPool, stream: &OffDbStream<LocalStorage>) -> Result<u64, ChainError> {
    let mut conn = pool.acquire().await.expect("connection");
    verify_audit_chain(&mut conn, &stream.storage, stream.clock.now()).await
}

/// TD-OPS-19 (PRIV-029, L-1507, D-7404): deleting the newest audit row leaves its object in the
/// append-only bucket; once a later row links past it (after SETTLE) the chain check still names
/// the deleted row, because an object with no row is a break.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_deleted_newest_audit_row_fails_the_chain_check(pool: PgPool) {
    let (_root, stream, registry) = setup("deleted-newest");
    let ids = audit_rows(&pool, 3).await;
    run_due(&pool, &stream, &registry).await;
    delete_audit_row(&pool, ids[2]).await;
    let later = audit_rows(&pool, 1).await;
    run_due(&pool, &stream, &registry).await;
    assert_eq!(later[0], ids[2] + 1);
    assert_eq!(
        verify(&pool, &stream).await,
        Err(ChainError::Broken(ids[2]))
    );
}

/// TD-OPS-19 (PRIV-029, L-1507): deleted tail rows with no row after them are named too, as are
/// a deleted first row and a deleted middle row: each case names the lowest deleted ID.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn deleted_tail_rows_fail_the_chain_check(pool: PgPool) {
    let (_root, stream, registry) = setup("deleted-tail");
    let ids = audit_rows(&pool, 6).await;
    run_due(&pool, &stream, &registry).await;
    let cases: [(&[usize], usize); 4] = [(&[5], 5), (&[4], 4), (&[2], 2), (&[0], 0)];
    for (deleted, named) in cases {
        for &i in deleted {
            delete_audit_row(&pool, ids[i]).await;
        }
        let got = verify(&pool, &stream).await;
        assert_eq!(
            got,
            Err(ChainError::Broken(ids[named])),
            "deleted {deleted:?}"
        );
    }
}

/// TD-OPS-19 (PRIV-029, L-1507) controls: an untouched chain passes, and a rolled-back insert
/// leaves an identity gap with no object, which is not a break.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn identity_gaps_without_an_object_pass_the_chain_check(pool: PgPool) {
    let (_root, stream, registry) = setup("identity-gap");
    let first = audit_rows(&pool, 2).await;
    let mut tx = pool.begin().await.expect("begin");
    let entry = AuditEntry::status_change(Actor::System, ("jobs.job", JOB), "open", "picked");
    let rolled_back = audit(&mut tx, &entry).await.expect("audit");
    tx.rollback().await.expect("rollback");
    let later = audit_rows(&pool, 2).await;
    run_due(&pool, &stream, &registry).await;
    assert!(first[1] < rolled_back && rolled_back < later[0]);
    assert_eq!(verify(&pool, &stream).await, Ok(4));
}

/// L-1513: a missing directory is empty. A file blocking traversal fails the
/// purge even when the test process has permission to read every file.
#[test]
fn request_log_purge_distinguishes_absence_from_a_blocked_path() {
    let root = TempDir::new("blocked-purge");
    let now: Timestamp = "2026-10-30T12:00:00Z".parse().expect("time");
    assert_eq!(purge_request_log(&root, now).expect("absent"), 0);
    let blocked = root.join("blocked");
    std::fs::write(&blocked, b"fake").expect("blocking file");
    let error = purge_request_log(&blocked, now).expect_err("cannot inspect request directory");
    assert_eq!(error.kind(), std::io::ErrorKind::NotADirectory);
}

/// TD-OPS-19 (PRIV-029): the request-log purge removes days older than 30 and keeps the rest.
#[test]
fn the_request_log_purge_keeps_thirty_days() {
    let root = TempDir::new("purge");
    let now: Timestamp = "2026-10-30T12:00:00Z".parse().expect("time");
    for day in ["2026-09-29", "2026-09-30", "2026-10-29"] {
        let dir = root.join("request").join(day);
        std::fs::create_dir_all(&dir).expect("day folder");
        std::fs::write(dir.join("fake.json"), b"{}").expect("line");
    }
    assert_eq!(purge_request_log(&root, now).expect("purge"), 1);
    assert!(
        !root.join("request/2026-09-29").exists(),
        "31 days old goes"
    );
    assert!(
        root.join("request/2026-09-30").exists(),
        "30 days old stays"
    );
    assert!(root.join("request/2026-10-29").exists());
}

/// TD-OPS-19, L-1506: a failed request-log purge is retryable without
/// suppressing or duplicating the alert for a previously verified break.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn purge_failure_still_reports_a_confirmed_break_once(pool: PgPool) {
    use laftly_core::api::HandlerError;
    use offdb_stream::{CHAIN_ALERT, finish_verify};

    let root = TempDir::new("purge-failure");
    let request = root.join("request");
    std::fs::write(&request, b"not a directory").expect("block the purge");
    let now = Timestamp::now();
    let mut conn = pool.acquire().await.expect("connection");
    let count = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = 'high'",
        )
        .bind(CHAIN_ALERT)
        .fetch_one(&pool)
    };
    for checked in [Ok(1), Err(ChainError::Database), Err(ChainError::Storage)] {
        assert!(
            finish_verify(&mut conn, Some(&root), now, checked)
                .await
                .is_err()
        );
    }
    assert_eq!(count().await.expect("no confirmed break"), 0);
    let broken = Err(ChainError::Broken(1));
    for _ in 0..2 {
        let result = finish_verify(&mut conn, Some(&root), now, broken).await;
        assert_eq!(result, Err(HandlerError("request log purge failed")));
        assert_eq!(count().await.expect("high alert"), 1);
    }
    std::fs::remove_file(&request).expect("unblock purge");
    let old = request.join("2000-01-01");
    std::fs::create_dir_all(&old).expect("old logs");
    finish_verify(&mut conn, Some(&root), now, broken)
        .await
        .expect("purge recovered");
    assert!(!old.exists());
    assert_eq!(count().await.expect("still one open alert"), 1);
}

/// TD-OPS-19, PRIV-029, L-1505: purge the same decoded directory the writer uses.
#[tokio::test]
async fn request_log_purge_uses_the_decoded_storage_directory() {
    use laftly_adapters::api::{IdempotencyKey, StorageAdapter};

    let root = TempDir::new("encoded-purge");
    let directory = root.join("stream logs");
    let base = format!("file://{}/stream%20logs", root.display());
    let pairs = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_STORAGE_BASE_URL", base.as_str()),
        ("LAFTLY_ID_SECRET", "fake-id-secret-for-tests"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let now: Timestamp = "2026-10-30T12:00:00Z".parse().expect("time");
    let clock = Arc::new(ManualClock::new(now));
    let stream = OffDbStream::from_settings(&settings, pairs, clock).expect("stream");
    let expired = "request/2026-09-29/old.json";
    let fresh = "request/2026-10-29/new.json";
    for name in [expired, fresh] {
        let key = IdempotencyKey::derive(&stream.id_secret, "offdb.put", &[name]);
        stream
            .storage
            .put_object(&key, name, b"{}".to_vec())
            .await
            .expect("write");
        assert!(directory.join(name).is_file());
    }
    let purge = stream.purge_root.as_deref().expect("local purge");
    assert_eq!(purge, directory);
    assert_eq!(purge_request_log(purge, now).expect("purge"), 1);
    assert!(!directory.join(expired).exists());
    assert!(directory.join(fresh).is_file());
}

/// The stand-in store with its reads counted; its listing is the store's own, fails, or leaves out the
/// name given.
struct Counted<'a> {
    inner: &'a LocalStorage,
    reads: AtomicUsize,
    listing: Listing,
}

enum Listing {
    Whole,
    Fails,
    Without(String),
}

impl StorageAdapter for Counted<'_> {
    async fn put_object(
        &self,
        key: &IdempotencyKey,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<(), AdapterError> {
        self.inner.put_object(key, name, bytes).await
    }

    async fn read_object(&self, name: &str) -> Result<Vec<u8>, AdapterError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.read_object(name).await
    }
}

impl StorageList for Counted<'_> {
    async fn names_under(&self, prefix: &str) -> Result<Vec<String>, AdapterError> {
        let mut names = self.inner.names_under(prefix).await?;
        match &self.listing {
            Listing::Whole => {}
            Listing::Fails => return Err(AdapterError::OutcomeUnknown),
            Listing::Without(name) => names.retain(|n| n != name),
        }
        Ok(names)
    }
}

/// The chain check over `stream`'s store with `listing`: its answer and how many objects it read.
async fn verify_counted(
    pool: &PgPool,
    stream: &OffDbStream<LocalStorage>,
    listing: Listing,
) -> (Result<u64, ChainError>, usize) {
    let storage = Counted {
        inner: &stream.storage,
        reads: AtomicUsize::new(0),
        listing,
    };
    let mut conn = pool.acquire().await.expect("connection");
    let checked = verify_audit_chain(&mut conn, &storage, stream.clock.now()).await;
    (checked, storage.reads.into_inner())
}

/// Moves the audit log's next ID on by `by`, as rolled-back inserts would.
async fn skip_audit_ids(pool: &PgPool, by: i64) {
    sqlx::query(
        "SELECT setval(pg_get_serial_sequence('ops.audit_log', 'id'), \
         (SELECT max(id) FROM ops.audit_log) + $1)",
    )
    .bind(by)
    .execute(pool)
    .await
    .expect("setval");
}

/// TD-OPS-19 (PRIV-029, L-3343, D-7404): a wide gap in the IDs costs no storage read, and an object
/// anywhere without its row is still a break: inside the gap, and far past the highest row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3343_a_wide_gap_costs_no_read_and_hides_no_deleted_row(pool: PgPool) {
    let (_root, stream, registry) = setup("wide-gap");
    let mut ids = audit_rows(&pool, 2).await;
    for _ in 0..2 {
        skip_audit_ids(&pool, 300).await;
        ids.extend(audit_rows(&pool, 1).await);
    }
    run_due(&pool, &stream, &registry).await;
    assert!(ids[3] - ids[2] > 300 && ids[2] - ids[1] > 300);
    let checked = verify_counted(&pool, &stream, Listing::Whole).await;
    assert_eq!(checked, (Ok(4), 4), "one read a row");
    for named in [3, 2] {
        delete_audit_row(&pool, ids[named]).await;
        let (checked, _) = verify_counted(&pool, &stream, Listing::Whole).await;
        assert_eq!(checked, Err(ChainError::Broken(ids[named])));
    }
    audit_rows(&pool, 1).await;
    run_due(&pool, &stream, &registry).await;
    let (checked, _) = verify_counted(&pool, &stream, Listing::Whole).await;
    assert_eq!(checked, Err(ChainError::Broken(ids[2])), "inside the gap");
}

/// PRIV-029, D-5081 (L-3343): a listing that failed, or that lacks an object just read, is a storage
/// error that is tried again, never "no gap" and never a break.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3343_a_failed_or_short_listing_is_a_storage_error(pool: PgPool) {
    let (_root, stream, registry) = setup("listing");
    let ids = audit_rows(&pool, 3).await;
    run_due(&pool, &stream, &registry).await;
    delete_audit_row(&pool, ids[2]).await;
    for listing in [Listing::Fails, Listing::Without(audit_name(ids[1]))] {
        let (checked, _) = verify_counted(&pool, &stream, listing).await;
        assert_eq!(checked, Err(ChainError::Storage));
    }
}
