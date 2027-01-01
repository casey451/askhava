//! The task queue in the database: every timer and event the worker runs.
//!
//! A module queues a task in the same transaction as the change that needs it, so a timer survives
//! a restart. A worker claims due tasks with a lease; if the lease runs out and another worker
//! takes the task, the first one can change nothing. A failed task waits longer each time and stops
//! for good after its last try. [`Ran::WaitUntil`] puts a task back without using up a try. A task
//! may run twice, so every handler first checks that the job is still where it was.
//! [`reap_expired`] runs at least every [`REAP_EVERY`], even when the worker is busy. The handlers
//! are registered in `app/server/src/registry.rs`.
//!
//! Requirements: JOB-006, OPS-049.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::types::{JsonValue, Uuid};
use sqlx::{Connection, PgConnection, PgPool};
use thiserror::Error;
use tokio::task::JoinSet;

use crate::clock::Clock;

/// `last_error` of a task whose kind has no registered handler.
pub const NO_HANDLER: &str = "no handler registered for this kind";
/// `last_error` of a task whose handler ran past [`Lease::timeout`].
pub const TIMED_OUT: &str = "the handler ran past its timeout";
/// `last_error` of a task whose lease ran out on its last attempt ([`reap_expired`]).
pub const LEASE_EXPIRED: &str = "the lease expired on the last attempt";
/// Maximum delay between failed renewal attempts while a confirmed lease remains.
const RENEW_RETRY: Duration = Duration::from_secs(1);
/// Attempts a task gets unless [`NewTask::max_attempts`] says otherwise.
pub const DEFAULT_MAX_ATTEMPTS: i32 = 5;
const BACKOFF_FIRST: SignedDuration = SignedDuration::from_secs(30);
const BACKOFF_MAX: SignedDuration = SignedDuration::from_hours(1);

/// Why a queue call failed. No variant carries the database's message, which can quote a value.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TaskError {
    /// The database refused or dropped the statement.
    #[error("the task queue could not be reached")]
    Db,
    /// This worker no longer holds the task's lease: it expired and another claim took it.
    #[error("this worker no longer holds the task's lease")]
    LeaseLost,
}

fn db_error(error: sqlx::Error) -> TaskError {
    crate::logging::database_failure(TaskError::Db)(error)
}

/// A handler's failure: a fixed sentence, so no personal detail can reach `last_error`.
#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
#[error("{0}")]
pub struct HandlerError(pub &'static str);

/// A task to enqueue. `payload` holds IDs only, never a contact value (PRIV-002).
#[derive(Debug, Clone)]
pub struct NewTask {
    /// The handler kind, as registered in `register_handlers()`.
    pub kind: &'static str,
    /// IDs the handler needs, as JSON.
    pub payload: JsonValue,
    /// When the task is due.
    pub run_at: Timestamp,
    /// Claims allowed before the task is dead-lettered.
    pub max_attempts: i32,
    /// A key derived from what the task is for; a second enqueue with it is refused.
    pub dedupe_key: Option<String>,
}

impl NewTask {
    /// A task due at `run_at` with [`DEFAULT_MAX_ATTEMPTS`] and no dedupe key.
    #[must_use]
    pub fn new(kind: &'static str, payload: JsonValue, run_at: Timestamp) -> Self {
        let max_attempts = DEFAULT_MAX_ATTEMPTS;
        let dedupe_key = None;
        Self {
            kind,
            payload,
            run_at,
            max_attempts,
            dedupe_key,
        }
    }
}

/// A claimed task, as the handler receives it. `attempts` counts this claim and fences it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimed {
    /// The task's row ID.
    pub id: i64,
    /// The handler kind.
    pub kind: String,
    /// The IDs-only payload.
    pub payload: JsonValue,
    /// Claims so far, this one included.
    pub attempts: i32,
}

/// One worker process's lease owner ID, unique per process start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerId(Uuid);

impl WorkerId {
    /// A fresh owner ID from the database's `gen_random_uuid()`.
    ///
    /// # Errors
    ///
    /// [`TaskError::Db`] when the database cannot be reached.
    pub async fn new(pool: &PgPool) -> Result<Self, TaskError> {
        let id = sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
            .fetch_one(pool)
            .await
            .map_err(db_error)?;
        Ok(Self(id))
    }
}

/// How long a claim holds a task and how long its handler may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lease {
    /// The lease length; it is renewed at half-life while the handler runs.
    pub length: SignedDuration,
    /// The longest a handler may run before it is stopped and the task failed.
    pub timeout: Duration,
}

impl Lease {
    /// The worker's lease: 60 seconds, renewed every 30, and a 2-minute handler timeout.
    pub const WORKER: Self = Self {
        length: SignedDuration::from_secs(60),
        timeout: Duration::from_secs(120),
    };
}

/// What a handler's run asks of the queue (JOB-006). A handler that returns `()` is
/// [`Ran::Done`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ran {
    /// The task's work is done.
    Done,
    /// What the task needs is held until this instant (an email the provider holds to its daily
    /// reset, OPS-038): run the task again then, its attempt given back, so it is not failed.
    WaitUntil(Timestamp),
}

impl Ran {
    /// Both runs' answer: the later wait of the two, or [`Ran::Done`] when neither waits.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::WaitUntil(a), Self::WaitUntil(b)) => Self::WaitUntil(a.max(b)),
            (Self::WaitUntil(at), Self::Done) | (Self::Done, Self::WaitUntil(at)) => {
                Self::WaitUntil(at)
            }
            (Self::Done, Self::Done) => Self::Done,
        }
    }
}

impl From<()> for Ran {
    fn from((): ()) -> Self {
        Self::Done
    }
}

/// What became of a task after one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The handler succeeded and the task is done.
    Done,
    /// The handler waits on something held; the task runs again at this instant, its attempt
    /// given back.
    Waiting(Timestamp),
    /// The handler failed; the task runs again at this instant.
    Retry(Timestamp),
    /// The handler failed on the last attempt; the task is dead-lettered.
    Dead,
}

fn later(at: Timestamp, by: SignedDuration) -> Timestamp {
    at.checked_add(by).unwrap_or(Timestamp::MAX)
}

/// The wait before attempt `attempts + 1`: 30 seconds doubled per failed attempt, at most an hour.
#[must_use]
pub fn backoff(attempts: i32) -> SignedDuration {
    (BACKOFF_FIRST * (1 << (attempts.clamp(1, 8) - 1))).min(BACKOFF_MAX)
}

/// Inserts a task over `db`, the caller's transaction (`&mut tx`) or a pooled connection
/// (JOB-006). Returns its ID,
/// or `None` when a task with the same dedupe key exists, so a timer is never set twice.
///
/// # Errors
///
/// [`TaskError::Db`] when the insert fails.
pub async fn enqueue(db: &mut PgConnection, task: &NewTask) -> Result<Option<i64>, TaskError> {
    sqlx::query_scalar!(
        "INSERT INTO core.task (kind, payload, run_at, max_attempts, dedupe_key) \
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (dedupe_key) DO NOTHING RETURNING id",
        task.kind,
        task.payload,
        task.run_at.to_sqlx() as _,
        task.max_attempts,
        task.dedupe_key.as_deref(),
    )
    .fetch_optional(db)
    .await
    .map_err(db_error)
}

/// JOB-006: seed a recurring task only if its kind has no open run. Replicas
/// serialize this check even across a dedupe-key boundary. A running handler
/// stays open until after it queues its successor. Leased, future and backing-off
/// tasks all count, while done and dead-lettered rows keep their original keys.
/// Use for single-chain schedulers only, not independent tasks of the same kind.
///
/// # Errors
/// [`TaskError::Db`] on a failed transaction, lock, queue read or insert.
pub async fn enqueue_if_idle(db: &mut PgConnection, task: &NewTask) -> Result<(), TaskError> {
    let mut tx = db.begin().await.map_err(db_error)?;
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1::text, 2132))",
        task.kind
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    // READ COMMITTED needs a fresh statement after waiting for another seed.
    let open = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task
           WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL) AS "open!""#,
        task.kind
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db_error)?;
    if !open {
        enqueue(&mut tx, task).await?;
    }
    tx.commit().await.map_err(db_error)
}

/// Claims up to `limit` due tasks for `owner` with `FOR UPDATE SKIP LOCKED`, so two workers never
/// take one task; a task whose lease ran out is claimable again (JOB-006).
///
/// # Errors
///
/// [`TaskError::Db`] when the claim fails.
pub async fn claim(
    pool: &PgPool,
    owner: WorkerId,
    now: Timestamp,
    lease: SignedDuration,
    limit: i64,
) -> Result<Vec<Claimed>, TaskError> {
    sqlx::query_as!(
        Claimed,
        "UPDATE core.task SET lease_owner = $1, lease_until = $2, attempts = attempts + 1 \
         WHERE id IN (SELECT id FROM core.task WHERE done_at IS NULL AND dead_at IS NULL \
           AND run_at <= $3 AND attempts < max_attempts \
           AND (lease_until IS NULL OR lease_until < $3) \
           ORDER BY run_at, id LIMIT $4 FOR UPDATE SKIP LOCKED) \
         RETURNING id, kind, payload, attempts",
        owner.0,
        later(now, lease).to_sqlx() as _,
        now.to_sqlx() as _,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)
}

/// Marks a claimed task done if `owner` still holds this claim; `false` means the lease was lost
/// and another worker owns the task now (fencing).
///
/// # Errors
///
/// [`TaskError::Db`] when the update fails.
pub async fn finish(
    pool: &PgPool,
    owner: WorkerId,
    task: &Claimed,
    now: Timestamp,
) -> Result<bool, TaskError> {
    let row = sqlx::query_scalar!(
        "UPDATE core.task SET done_at = $4, lease_owner = NULL, lease_until = NULL \
         WHERE id = $1 AND lease_owner = $2 AND attempts = $3 AND done_at IS NULL RETURNING id",
        task.id,
        owner.0,
        task.attempts,
        now.to_sqlx() as _,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    Ok(row.is_some())
}

/// Extends a held lease to `until`; `false` means the lease was lost.
///
/// # Errors
///
/// [`TaskError::Db`] when the update fails.
pub async fn renew(
    pool: &PgPool,
    owner: WorkerId,
    task: &Claimed,
    until: Timestamp,
) -> Result<bool, TaskError> {
    let row = sqlx::query_scalar!(
        "UPDATE core.task SET lease_until = $4 \
         WHERE id = $1 AND lease_owner = $2 AND attempts = $3 AND done_at IS NULL RETURNING id",
        task.id,
        owner.0,
        task.attempts,
        until.to_sqlx() as _,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    Ok(row.is_some())
}

/// Records a failed run: the lease is cleared and the task runs again after [`backoff`], or, on
/// its last attempt, is dead-lettered. `error` is a fixed sentence.
///
/// # Errors
///
/// [`TaskError::LeaseLost`] when `owner` no longer holds this claim; [`TaskError::Db`] otherwise.
pub async fn fail(
    pool: &PgPool,
    owner: WorkerId,
    task: &Claimed,
    now: Timestamp,
    error: &'static str,
) -> Result<Outcome, TaskError> {
    let retry_at = later(now, backoff(task.attempts));
    let dead = sqlx::query_scalar!(
        r#"UPDATE core.task SET lease_owner = NULL, lease_until = NULL, last_error = $4, run_at = $5,
             dead_at = CASE WHEN attempts >= max_attempts THEN $6::timestamptz END
           WHERE id = $1 AND lease_owner = $2 AND attempts = $3 AND done_at IS NULL AND dead_at IS NULL
           RETURNING dead_at IS NOT NULL AS "dead!""#,
        task.id,
        owner.0,
        task.attempts,
        error,
        retry_at.to_sqlx() as _,
        now.to_sqlx() as _,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?
    .ok_or(TaskError::LeaseLost)?;
    Ok(if dead {
        Outcome::Dead
    } else {
        Outcome::Retry(retry_at)
    })
}

/// Puts a claimed task that answered [`Ran::WaitUntil`] back to run at `until` (at least
/// [`backoff`]'s first wait after `now`, so a wait already over never spins), clearing the lease and
/// giving back the attempt this claim took, so a known wait never dead-letters it. Fenced
/// like [`fail`].
///
/// # Errors
///
/// [`TaskError::LeaseLost`] when `owner` no longer holds this claim; [`TaskError::Db`] otherwise.
pub async fn wait(
    pool: &PgPool,
    owner: WorkerId,
    task: &Claimed,
    now: Timestamp,
    until: Timestamp,
) -> Result<Outcome, TaskError> {
    let run_at = until.max(later(now, BACKOFF_FIRST));
    sqlx::query_scalar!(
        "UPDATE core.task SET lease_owner = NULL, lease_until = NULL, run_at = $4, \
           attempts = attempts - 1 \
         WHERE id = $1 AND lease_owner = $2 AND attempts = $3 AND done_at IS NULL \
           AND dead_at IS NULL RETURNING id",
        task.id,
        owner.0,
        task.attempts,
        run_at.to_sqlx() as _,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?
    .ok_or(TaskError::LeaseLost)?;
    Ok(Outcome::Waiting(run_at))
}

/// Gives back every lease `owner` holds, and the attempt each claim took, so a worker stopping on
/// SIGTERM leaves its unfinished tasks due at once for the next worker. Returns the count.
///
/// # Errors
///
/// [`TaskError::Db`] when the update fails.
pub async fn release_leases(pool: &PgPool, owner: WorkerId) -> Result<u64, TaskError> {
    let done = sqlx::query!(
        "UPDATE core.task SET lease_owner = NULL, lease_until = NULL, attempts = attempts - 1 \
         WHERE lease_owner = $1 AND done_at IS NULL AND dead_at IS NULL",
        owner.0,
    )
    .execute(pool)
    .await
    .map_err(db_error)?;
    Ok(done.rows_affected())
}

/// Dead-letters every task whose lease ran out on its last attempt (a worker died mid-run), since
/// [`claim`] will never take it again. Returns the count.
///
/// # Errors
///
/// [`TaskError::Db`] when the update fails.
pub async fn reap_expired(pool: &PgPool, now: Timestamp) -> Result<u64, TaskError> {
    let done = sqlx::query!(
        "UPDATE core.task SET dead_at = $1, lease_owner = NULL, lease_until = NULL, last_error = $2 \
         WHERE done_at IS NULL AND dead_at IS NULL AND attempts >= max_attempts AND lease_until < $1",
        now.to_sqlx() as _,
        LEASE_EXPIRED,
    )
    .execute(pool)
    .await
    .map_err(db_error)?;
    Ok(done.rows_affected())
}

/// The future a registered handler runs as: its result as a [`Ran`].
pub type HandlerFuture = Pin<Box<dyn Future<Output = Result<Ran, HandlerError>> + Send>>;
type Handler = Arc<dyn Fn(PgPool, Claimed) -> HandlerFuture + Send + Sync>;

/// Which handler runs each task kind; built once by `register_handlers()`.
#[derive(Clone, Default)]
pub struct Registry {
    handlers: HashMap<&'static str, Handler>,
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.handlers.keys()).finish()
    }
}

impl Registry {
    /// A registry with no handlers.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers the handler for `kind`, replacing any earlier one. The handler must re-check the
    /// current status first and do nothing if things moved on (JOB-006). It answers `()` when
    /// done, or a [`Ran`] when it may wait.
    pub fn register<F, Fut, R>(&mut self, kind: &'static str, handler: F)
    where
        F: Fn(PgPool, Claimed) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<R, HandlerError>> + Send + 'static,
        R: Into<Ran>,
    {
        let boxed: Handler = Arc::new(move |pool, task| {
            let run = handler(pool, task);
            Box::pin(async move { run.await.map(Into::into) })
        });
        self.handlers.insert(kind, boxed);
    }

    /// Runs one claimed task to the end: its handler under the lease (renewed at half-life) and
    /// the timeout, then the fenced [`finish`], [`wait`] or [`fail`] (JOB-006).
    ///
    /// # Errors
    ///
    /// [`TaskError::LeaseLost`] when another claim took the task meanwhile; [`TaskError::Db`].
    pub async fn run(
        &self,
        pool: &PgPool,
        clock: &dyn Clock,
        owner: WorkerId,
        task: Claimed,
        lease: Lease,
    ) -> Result<Outcome, TaskError> {
        // Log only a registered name. Unrecognized queue values can contain arbitrary text.
        let registered = self.handlers.get_key_value(task.kind.as_str());
        let kind = registered.map_or("core.unregistered_task", |(name, _)| *name);
        let result = match registered {
            None => Err(HandlerError(NO_HANDLER)),
            // One deadline covers the handler and every lease read and renewal.
            // Drop both before fenced cleanup, even if a renewal is still waiting.
            Some((_, handler)) => tokio::select! {
                biased;
                () = tokio::time::sleep(lease.timeout) => Err(HandlerError(TIMED_OUT)),
                result = hold_lease(pool, clock, owner, &task, lease, handler) => {
                    result.inspect_err(|e| log_lost_lease(e, task.id, kind))?
                }
            },
        };
        let outcome = match result {
            Ok(Ran::Done) if finish(pool, owner, &task, clock.now()).await? => Ok(Outcome::Done),
            Ok(Ran::Done) => Err(TaskError::LeaseLost),
            Ok(Ran::WaitUntil(until)) => wait(pool, owner, &task, clock.now(), until).await,
            Err(e) => fail(pool, owner, &task, clock.now(), e.0).await,
        };
        tracing::info!(task = task.id, kind, outcome = ?outcome, "task run");
        outcome
    }
}

mod worker;
pub use worker::{ClaimTick, REAP_EVERY, WORKER_CONCURRENCY, Worker};
use worker::{hold_lease, log_lost_lease};
