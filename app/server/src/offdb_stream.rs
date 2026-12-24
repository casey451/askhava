//! The off-database stream writer: audit rows, web request lines and AI readings to object storage
//! as they happen, the audit stream as a hash chain checked nightly (OPS-010, OPS-011, PRIV-029).
//!
//! `ops` only enqueues an `ops.offdb_stream` task in the writing transaction
//! (`ops::api::stream_event`); this `server` handler copies it to the storage adapter, since `ops`
//! may call nothing (D-491, D-734). Audit row `n` becomes `audit/<n>.json` holding the row's JSON
//! line, the ID of the row before it and the sha256 of that row's line, so editing, removing or
//! inserting an object breaks a link that [`verify_audit_chain`] finds, as does a deleted row's
//! object (L-1507, D-7404); the nightly `ops.offdb_verify` task queues the next night's run first,
//! then runs it, purges request lines older than 30 days on the local stand-in (the bucket lifecycle
//! rule in Phase 2) and raises a High alert on a break last, once while one is open. Only a not-found answer or a mismatch is a break;
//! any other storage error fails the run, which retries, and raises nothing (T779, D-5081, F33). Request lines go to `request/<date>/<task id>.json`, through
//! [`RequestLog`]'s background writer so no response waits on the database; AI readings go to
//! `ai_reading/<id>.json` (D-734, D-735, D-737).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::extract::{MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::Response;
use jiff::{SignedDuration, Timestamp, ToSpan};
use laftly_adapters::api::{
    AdapterError, IdempotencyKey, LocalStorage, StorageAdapter, StorageList,
};
use laftly_core::api::{
    Claimed, Clock, HandlerError, NewTask, Registry, Settings, SettingsError, arizona,
    check_base_url, enqueue,
};
use laftly_ops::api::{
    AuditRow, EXPORT_PAGE_MAX, STREAM_KIND, Severity, StreamEvent, export_audit, previous_audit_id,
    raise_kind_once, stream_event,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The `core.task` kind of the nightly hash-chain check and request-log purge (PRIV-029).
pub const VERIFY_KIND: &str = "ops.offdb_verify";
/// The alert kind raised when the audit chain does not verify (PRIV-029).
pub const CHAIN_ALERT: &str = "ops.audit_chain_broken";
/// How long request lines are kept (PRIV-029).
pub const REQUEST_LOG_DAYS: i64 = 30;
/// How long an audit row waits for a missing lower ID to commit before it is linked past it.
const SETTLE: SignedDuration = SignedDuration::from_mins(2);
/// Rows newer than this are not yet checked by the nightly run (their copy may be retrying).
const VERIFY_LAG: SignedDuration = SignedDuration::from_hours(1);
const BASE_URL: &str = "LAFTLY_STORAGE_BASE_URL";
const ID_SECRET: &str = "LAFTLY_ID_SECRET";
/// How many request lines may wait for the background writer before new ones are dropped.
const REQUEST_QUEUE: usize = 1024;
/// How long the background writer waits for a connection and the insert of one request line.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// What the stream handlers need: the store, the `ID_SECRET` for idempotency keys (SEC-018), the
/// clock, and the stand-in's directory for the 30-day purge (none for a real bucket).
pub struct OffDbStream<S> {
    /// Where objects are written.
    pub storage: S,
    /// The key under which each object's idempotency key is derived.
    pub id_secret: SecretString,
    /// Where every "now" comes from.
    pub clock: Arc<dyn Clock>,
    /// The local stand-in directory, purged nightly; none for a bucket with a lifecycle rule.
    pub purge_root: Option<PathBuf>,
}

impl OffDbStream<LocalStorage> {
    /// Reads `LAFTLY_STORAGE_BASE_URL` (a `file://` stand-in directory in Phase 1, D-726) and
    /// `LAFTLY_ID_SECRET` from the pairs `Settings::from_pairs` took (SEC-002, SEC-032).
    ///
    /// # Errors
    ///
    /// A missing key, or a base URL that is invalid or a stand-in in live.
    pub fn from_settings<I>(
        settings: &Settings,
        pairs: I,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, SettingsError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let (mut base, mut secret) = (None, None);
        for (name, value) in pairs.into_iter().filter(|(_, v)| !v.trim().is_empty()) {
            match name.as_str() {
                BASE_URL => base = Some(value.trim().to_owned()),
                ID_SECRET => secret = Some(SecretString::from(value.trim().to_owned())),
                _ => {}
            }
        }
        let base = base.ok_or(SettingsError::Missing(BASE_URL))?;
        check_base_url(settings.environment(), BASE_URL, &base)?;
        let storage = LocalStorage::new(&base).map_err(|_| SettingsError::Invalid(BASE_URL))?;
        let purge_root = Some(storage.root().to_path_buf());
        let id_secret = secret.ok_or(SettingsError::Missing(ID_SECRET))?;
        Ok(Self {
            storage,
            id_secret,
            clock,
            purge_root,
        })
    }
}

/// Registers the stream writer and the nightly check on `registry` (OPS-011, PRIV-029, D-491).
pub fn register<S>(registry: &mut Registry, stream: Arc<OffDbStream<S>>)
where
    S: StorageAdapter + StorageList + Send + Sync + 'static,
{
    let writer = Arc::clone(&stream);
    registry.register(STREAM_KIND, move |pool, task| {
        let stream = Arc::clone(&writer);
        async move { stream.write(&pool, &task).await }
    });
    registry.register(VERIFY_KIND, move |pool, _| {
        let stream = Arc::clone(&stream);
        async move { stream.nightly(&pool).await }
    });
}

impl<S: StorageAdapter + StorageList + Send + Sync> OffDbStream<S> {
    /// Copies one queued stream event to storage (OPS-011). A retry writes the same bytes under
    /// the same name, which the write-once store accepts (SEC-018).
    async fn write(&self, pool: &PgPool, task: &Claimed) -> Result<(), HandlerError> {
        let p = &task.payload;
        let (name, body) = match p["stream"].as_str() {
            Some("audit") => {
                let id = p["id"].as_i64().ok_or(HandlerError("bad stream payload"))?;
                let mut conn = pool.acquire().await.map_err(|_| HandlerError(DB))?;
                (audit_name(id), self.chain_link(&mut conn, id).await?)
            }
            Some("request") => {
                let at: Timestamp = p["at"].as_str().and_then(|a| a.parse().ok()).ok_or(BAD)?;
                let day = at.to_zoned(jiff::tz::TimeZone::UTC).date();
                (format!("request/{day}/{}.json", task.id), p.clone())
            }
            Some("ai_reading") => {
                let id = p["reading_id"].as_str().ok_or(BAD)?;
                (format!("ai_reading/{id}.json"), p.clone())
            }
            _ => return Err(BAD),
        };
        let bytes = serde_json::to_vec(&body).map_err(|_| BAD)?;
        let key = IdempotencyKey::derive(&self.id_secret, "offdb.put", &[&name]);
        let put = self.storage.put_object(&key, &name, bytes).await;
        put.map_err(|_| HandlerError("the stream object could not be stored"))
    }

    /// The chain object of audit row `id`: its line, and the ID and line hash of the row before
    /// it (PRIV-029). While the row before is missing and `id` is younger than [`SETTLE`], it
    /// fails so the task retries: identity IDs can commit out of order (D-729, D-735).
    async fn chain_link(&self, conn: &mut PgConnection, id: i64) -> Result<Value, HandlerError> {
        let row = audit_row(conn, id)
            .await?
            .ok_or(HandlerError("audit row missing"))?;
        let prev_id = previous_audit_id(conn, id)
            .await
            .map_err(|_| HandlerError(DB))?;
        let prev = match prev_id {
            Some(p) => audit_row(conn, p).await?,
            None => None,
        };
        let settled = self.clock.now().duration_since(row.at) >= SETTLE;
        if id > 1 && prev_id != Some(id - 1) && !settled {
            return Err(HandlerError("an earlier audit row may still commit"));
        }
        Ok(link(&row, prev.as_ref()))
    }

    /// The nightly run (PRIV-029, D-737, D-5081): first queues tomorrow's run, so a run that
    /// fails for good never ends the schedule; then checks the audit chain (a database or storage
    /// error fails the run, raising nothing) and purges request lines older than 30 days from the
    /// stand-in; the High alert on a break comes last and is raised once while one is open, so
    /// neither a retry nor the next night's break adds a second.
    async fn nightly(&self, pool: &PgPool) -> Result<(), HandlerError> {
        let now = self.clock.now();
        let mut conn = pool.acquire().await.map_err(|_| HandlerError(DB))?;
        schedule_verify(&mut conn, now)
            .await
            .map_err(|_| HandlerError(DB))?;
        let checked = verify_audit_chain(&mut conn, &self.storage, now).await;
        finish_verify(&mut conn, self.purge_root.as_deref(), now, checked).await
    }
}

/// PRIV-029, L-1506: only a confirmed break raises an alert. Keep D-737's
/// cleanup-before-alert order but defer any purge failure until the alert has
/// been attempted. Both failures leave the nightly task eligible for retry.
pub(crate) async fn finish_verify(
    conn: &mut PgConnection,
    root: Option<&Path>,
    now: Timestamp,
    checked: Result<u64, ChainError>,
) -> Result<(), HandlerError> {
    let broken = match checked {
        Ok(_) => false,
        Err(ChainError::Broken(_)) => true,
        Err(ChainError::Database) => return Err(HandlerError(DB)),
        Err(ChainError::Storage) => return Err(HandlerError(STORAGE)),
    };
    let purge = root.map(|path| purge_request_log(path, now)).transpose();
    if broken {
        raise_kind_once(conn, CHAIN_ALERT, Severity::High)
            .await
            .map_err(|_| HandlerError(DB))?;
    }
    purge
        .map(drop)
        .map_err(|_| HandlerError("request log purge failed"))
}

const DB: &str = "the database could not be reached";
const STORAGE: &str = "the audit stream storage could not be read";
const BAD: HandlerError = HandlerError("bad stream payload");

/// The object name of audit row `id`, zero-padded so names sort in ID order.
#[must_use]
pub fn audit_name(id: i64) -> String {
    format!("audit/{id:019}.json")
}

/// Audit row `id`, if it exists.
async fn audit_row(conn: &mut PgConnection, id: i64) -> Result<Option<AuditRow>, HandlerError> {
    let rows = export_audit(conn, id.saturating_sub(1), 1)
        .await
        .map_err(|_| HandlerError(DB))?;
    Ok(rows.into_iter().find(|r| r.id == id))
}

/// The sha256, in hex, of a row's JSON line.
fn line_hash(row: &AuditRow) -> String {
    let bytes = serde_json::to_vec(&row.to_json()).unwrap_or_default();
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The chain object for `row` linked to `prev` (none: the start of the chain).
fn link(row: &AuditRow, prev: Option<&AuditRow>) -> Value {
    json!({"line": row.to_json(), "prev_id": prev.map_or(0, |p| p.id),
        "prev_sha256": prev.map_or_else(|| GENESIS.to_owned(), line_hash)})
}

/// Why the chain check did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainError {
    /// The object of this audit row is missing, differs from the row, or does not link to the
    /// row before it (PRIV-029).
    Broken(i64),
    /// The database could not be read.
    Database,
    /// The storage answered with an error other than not found, so nothing is known about the
    /// object (D-5081): the run fails and retries, and no alert is raised.
    Storage,
}

/// The IDs of every audit object the store holds, from one listing (PRIV-029, L-3343); a listing that
/// failed is [`ChainError::Storage`], never an empty store.
async fn stored_ids<S: StorageList>(storage: &S) -> Result<BTreeSet<i64>, ChainError> {
    let names = storage.names_under("audit/").await;
    let id = |name: &String| {
        let id = name.strip_prefix("audit/")?.strip_suffix(".json")?;
        id.parse().ok().filter(|id| audit_name(*id) == *name)
    };
    let names = names.map_err(|_| ChainError::Storage)?;
    Ok(names.iter().filter_map(id).collect())
}

/// Checks every audit row older than an hour against its stored object, in ID order: each object
/// must hold exactly the row's line and link to the row before it by ID and line hash (PRIV-029,
/// TD-OPS-19). It also looks for an object of every ID with no row, inside gaps up to the first
/// unchecked row and everywhere past the highest row, since no audit row is ever deleted: an object
/// there is a deleted row's copy, a break (L-1507, D-7404). The names are listed once, first, so a
/// gap costs no read however wide it is (L-3343, D-7664), and a checked row's object that the listing
/// lacks makes the listing itself untrusted. Returns how many rows passed. The Phase 2 run reads and
/// lists with its own read key, never the app's write-only token (D-735).
///
/// # Errors
///
/// [`ChainError::Broken`] naming the first row that is not found or fails, or the first ID whose
/// object has no row, [`ChainError::Storage`] for any other storage error or an incomplete listing,
/// or [`ChainError::Database`].
pub async fn verify_audit_chain<S: StorageAdapter + StorageList>(
    db: &mut PgConnection,
    storage: &S,
    now: Timestamp,
) -> Result<u64, ChainError> {
    let horizon = now.checked_sub(VERIFY_LAG).unwrap_or(now);
    let stored = stored_ids(storage).await?;
    let (mut prev, mut checked): (Option<AuditRow>, u64) = (None, 0);
    loop {
        let after = prev.as_ref().map_or(0, |p| p.id);
        let page = export_audit(db, after, EXPORT_PAGE_MAX)
            .await
            .map_err(|_| ChainError::Database)?;
        for row in &page {
            let skipped = prev.as_ref().map_or(0, |p| p.id) + 1..row.id;
            no_orphan(db, stored.range(skipped)).await?;
            if row.at >= horizon {
                return no_orphan_past_end(db, &stored).await.map(|()| checked);
            }
            let object = stored_object(storage.read_object(&audit_name(row.id)).await)?;
            let object: Option<Value> = object.and_then(|b| serde_json::from_slice(&b).ok());
            if object != Some(link(row, prev.as_ref())) {
                return Err(ChainError::Broken(row.id));
            }
            if !stored.contains(&row.id) {
                return Err(ChainError::Storage);
            }
            prev = Some(row.clone());
            checked += 1;
        }
        if page.len() < EXPORT_PAGE_MAX as usize {
            return no_orphan_past_end(db, &stored).await.map(|()| checked);
        }
    }
}

/// PRIV-029, L-1507: `ids`, the stored objects whose IDs had no audit row when the walk passed them,
/// must be none. A found object is a break unless its row has committed since (a late identity
/// value, D-729), which is asked again so a race never raises a false alarm.
async fn no_orphan(
    db: &mut PgConnection,
    ids: impl Iterator<Item = &i64> + Send,
) -> Result<(), ChainError> {
    for &id in ids {
        let newest_to_id = previous_audit_id(db, id.saturating_add(1))
            .await
            .map_err(|_| ChainError::Database)?;
        if newest_to_id != Some(id) {
            return Err(ChainError::Broken(id));
        }
    }
    Ok(())
}

/// PRIV-029, L-1507: [`no_orphan`] for every stored ID past the highest audit row, where the objects
/// of deleted newest rows would be.
async fn no_orphan_past_end(
    db: &mut PgConnection,
    stored: &BTreeSet<i64>,
) -> Result<(), ChainError> {
    let last = previous_audit_id(db, i64::MAX)
        .await
        .map_err(|_| ChainError::Database)?
        .unwrap_or(0);
    no_orphan(db, stored.range(last.saturating_add(1)..)).await
}

/// PRIV-029, D-5081: a read's bytes, `None` for the storage's not-found answer, or
/// [`ChainError::Storage`] for any other error (an outage is not a broken chain).
fn stored_object(read: Result<Vec<u8>, AdapterError>) -> Result<Option<Vec<u8>>, ChainError> {
    match read {
        Ok(bytes) => Ok(Some(bytes)),
        Err(AdapterError::Vendor { status: 404, .. }) => Ok(None),
        Err(_) => Err(ChainError::Storage),
    }
}

/// Removes the stand-in's request-log days older than [`REQUEST_LOG_DAYS`] under `root`
/// (PRIV-029); a real bucket does this with its lifecycle rule on `request/`. Returns how many
/// day folders went.
///
/// # Errors
///
/// Errors opening, listing or removing entries. A missing request directory is empty.
pub fn purge_request_log(root: &Path, now: Timestamp) -> std::io::Result<usize> {
    let today = now.to_zoned(jiff::tz::TimeZone::UTC).date();
    let cutoff = today.checked_sub(REQUEST_LOG_DAYS.days()).unwrap_or(today);
    let entries = match std::fs::read_dir(root.join("request")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let mut removed = 0;
    for entry in entries {
        let path = entry?.path();
        let day = path
            .file_name()
            .and_then(|n| n.to_str()?.parse::<jiff::civil::Date>().ok());
        if day.is_some_and(|d| d < cutoff) {
            std::fs::remove_dir_all(path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Queues the nightly check for 3 a.m. Arizona time on `now`'s day and on the day after, once per
/// day (dedupe key by date, so calling it again is a no-op). The worker calls it at start and each
/// run calls it before its work, so tomorrow's run is queued even when today's dead-letters
/// (PRIV-029, D-737).
///
/// # Errors
///
/// The queue's error when an insert fails.
pub async fn schedule_verify(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<(), laftly_core::api::TaskError> {
    let today = now.to_zoned(arizona()).date();
    for day in [Some(today), today.tomorrow().ok()].into_iter().flatten() {
        let run_at = day
            .at(3, 0, 0, 0)
            .to_zoned(arizona())
            .map_or(now, |z| z.timestamp());
        let mut task = NewTask::new(VERIFY_KIND, json!({}), run_at);
        task.dedupe_key = Some(format!("offdb.verify.{day}"));
        enqueue(db, &task).await?;
    }
    Ok(())
}

/// One request's log line, waiting for the background writer.
struct RequestLine {
    request_id: Option<Uuid>,
    route: String,
    status: u16,
    at: Timestamp,
}

/// The request log's hand-off: the middleware puts each line on a bounded channel and never waits;
/// one background task queues the lines on `core.task`, at most [`REQUEST_TIMEOUT`] each. A line
/// that finds the channel full, or that cannot be queued in time, is dropped and counted
/// (OPS-011, D-737). Lines still waiting when the process stops are lost.
#[derive(Clone)]
pub struct RequestLog {
    lines: mpsc::Sender<RequestLine>,
    dropped: Arc<AtomicU64>,
}

impl RequestLog {
    /// Starts the background writer over `pool`. It ends when every clone of the returned log is
    /// dropped, after queuing the lines already handed over (OPS-011).
    #[must_use]
    pub fn spawn(pool: PgPool) -> (Self, JoinHandle<()>) {
        let (lines, waiting) = mpsc::channel(REQUEST_QUEUE);
        let log = Self {
            lines,
            dropped: Arc::new(AtomicU64::new(0)),
        };
        let writer = tokio::spawn(write_lines(pool, waiting, Arc::clone(&log.dropped)));
        (log, writer)
    }

    /// How many request lines were dropped so far (OPS-011).
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// Counts one dropped line, warning at the 1st, 2nd, 4th, 8th... so a flood logs little.
fn count_drop(dropped: &AtomicU64) {
    let total = dropped.fetch_add(1, Ordering::Relaxed).saturating_add(1);
    if total.is_power_of_two() {
        tracing::warn!(dropped = total, "request log lines were dropped");
    }
}

/// The background writer: queues each line as a stream event, bounded by [`REQUEST_TIMEOUT`].
async fn write_lines(
    pool: PgPool,
    mut waiting: mpsc::Receiver<RequestLine>,
    dropped: Arc<AtomicU64>,
) {
    while let Some(line) = waiting.recv().await {
        let event = StreamEvent::Request {
            request_id: line.request_id,
            route: &line.route,
            status: line.status,
            at: line.at,
        };
        let queued = tokio::time::timeout(REQUEST_TIMEOUT, async {
            let mut conn = pool.acquire().await.ok()?;
            stream_event(&mut conn, &event).await.ok()
        });
        if !matches!(queued.await, Ok(Some(()))) {
            count_drop(&dropped);
        }
    }
}

/// Middleware: hands one request-log line per request, with its request ID, route template and
/// status and never the path or a header value, to [`RequestLog`] without waiting (OPS-011,
/// PRIV-016, rust brain R15, D-737). A full channel drops and counts the line; the response goes
/// out either way.
pub async fn log_request(State(log): State<RequestLog>, request: Request, next: Next) -> Response {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "unmatched".to_owned(), |p| p.as_str().to_owned());
    let response = next.run(request).await;
    let line = RequestLine {
        request_id,
        route,
        status: response.status().as_u16(),
        at: Timestamp::now(),
    };
    if log.lines.try_send(line).is_err() {
        count_drop(&log.dropped);
    }
    response
}
