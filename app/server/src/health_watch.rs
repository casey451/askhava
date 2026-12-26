//! Checks every 5 minutes that the database and worker are healthy, and alerts after two failures.
//!
//! Each run hands its result to the next through the task payload, and a failure is also saved in
//! object storage, so it still counts when the database is the thing that is down. The alert clears
//! itself on the next good check. In dev and CI it checks but never alerts. A web process that
//! can't be reached at all is for the outside uptime monitor to notice.
//! Requirements: OPS-004, OPS-007, OPS-023.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::{AdapterError, IdempotencyKey, LocalStorage, StorageAdapter};
use laftly_core::api::{Claimed, Environment, HandlerError, NewTask, Registry, TaskError, enqueue};
use laftly_ops::api::{HEALTH_ALERT, Severity, acknowledge_cleared, raise_kind_once};
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, PgPool};

use crate::healthz::{HealthLimits, check};
use crate::offdb_stream::OffDbStream;

/// The `core.task` kind of the 5-minute health check.
pub const CHECK_KIND: &str = "ops.health_check";
/// The length of one slot, in seconds: the check runs once per 5 minutes (OPS-004).
pub const SLOT_SECS: i64 = 300;
/// The handler's failure when the queue or the alert table cannot be reached.
const DB_FAILED: HandlerError = HandlerError("the health check could not reach the database");
/// The handler's failure when a run's payload is not the one [`schedule`] and [`run_check`] write.
const BAD_PAYLOAD: HandlerError = HandlerError("the health check run has a malformed payload");

/// One queued run: its own slot and whether the check before it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthRun {
    /// The 5-minute slot this run is due in, the one its dedupe key names.
    pub slot: i64,
    /// Whether the previous check failed. An initial seed has no predecessor.
    pub health_failed: bool,
}

impl HealthRun {
    /// Parses a run's payload, `{"health_failed": bool, "slot": i64}`; anything else is `None`.
    #[must_use]
    pub fn from_payload(payload: &Value) -> Option<Self> {
        Some(Self {
            slot: payload.get("slot")?.as_i64()?,
            health_failed: payload.get("health_failed")?.as_bool()?,
        })
    }
}

/// The 5-minute slot holding `at`.
#[must_use]
pub fn slot_of(at: Timestamp) -> i64 {
    at.as_second().div_euclid(SLOT_SECS)
}

/// The slot after a run of `own` slot that ran at `now`: 1 plus the larger of the two, so
/// a clock behind the run's due time still moves the chain on.
#[must_use]
pub fn next_slot(own: i64, now: Timestamp) -> i64 {
    own.max(slot_of(now)).saturating_add(1)
}

/// OPS-004: registers [`CHECK_KIND`]; `environment` decides whether it raises (test and
/// live only). The worker stream supplies the clock and independent observation store.
pub fn register(
    registry: &mut Registry,
    environment: Environment,
    limits: HealthLimits,
    stream: Arc<OffDbStream<LocalStorage>>,
) {
    registry.register(CHECK_KIND, move |pool, task| {
        let stream = Arc::clone(&stream);
        async move { run_observed(&pool, environment, &limits, &stream, task).await }
    });
}

/// JOB-006: keep any live run, including a lease or a delayed retry.
/// Only a new chain starts with no predecessor. After exhaustion carry forward the
/// previous result and skip the slot whose key is still held by the dead task.
///
/// # Errors
/// [`TaskError::Db`] when the queue cannot be reached.
pub async fn schedule(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    use laftly_core::api::{dead_health_slot, enqueue_if_idle, has_live_task};
    if has_live_task(db, CHECK_KIND).await? {
        return Ok(());
    }
    let current = slot_of(now);
    let task = if let Some((dead, failed, original)) = dead_health_slot(db, CHECK_KIND).await? {
        let mut task = check_task(current.max(dead.saturating_add(1)), failed)?;
        task.payload["recover"] = json!(original);
        task
    } else {
        check_task(current, false)?
    };
    // Recheck under the kind lock: two replicas can start in different slots.
    enqueue_if_idle(db, &task).await
}

/// Queue the successor while the current handler is still live.
async fn queue(db: &mut PgConnection, slot: i64, health_failed: bool) -> Result<(), TaskError> {
    enqueue(db, &check_task(slot, health_failed)?)
        .await
        .map(drop)
}

/// Both startup and chaining use the slot start as due time and the same key.
fn check_task(slot: i64, health_failed: bool) -> Result<NewTask, TaskError> {
    let start = slot.saturating_mul(SLOT_SECS);
    let due = Timestamp::from_second(start).map_err(|_| TaskError::Db)?;
    let payload = json!({"health_failed": health_failed, "slot": slot});
    let mut task = NewTask::new(CHECK_KIND, payload, due);
    task.dedupe_key = Some(format!("{CHECK_KIND}.{slot}"));
    Ok(task)
}

/// The handler body: parses `payload` once, then [`run_check`].
///
/// # Errors
/// A fixed sentence for a malformed payload or an unreachable database.
pub async fn run_payload(
    pool: &PgPool,
    environment: Environment,
    limits: &HealthLimits,
    payload: &Value,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let run = HealthRun::from_payload(payload).ok_or(BAD_PAYLOAD)?;
    run_check(pool, environment, limits, run, now).await
}

/// Checks the database and the worker at `now`, then in one transaction queues the next slot's run
/// with this result and, in test and live, raises one High [`HEALTH_ALERT`] on a second failure in
/// a row or acknowledges an open one on a pass (OPS-004, OPS-023).
///
/// # Errors
/// A fixed sentence when the queue or the alert table cannot be reached.
pub async fn run_check(
    pool: &PgPool,
    environment: Environment,
    limits: &HealthLimits,
    run: HealthRun,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let failed = !check(pool, now, limits).await.healthy();
    persist(pool, environment, run, now, failed, None).await
}

/// OPS-004: commit the observation and successor atomically.
async fn persist(
    pool: &PgPool,
    environment: Environment,
    run: HealthRun,
    now: Timestamp,
    failed: bool,
    claim: Option<&Claimed>,
) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    let mut tx = conn.begin().await.map_err(|_| DB_FAILED)?;
    if let Some(task) = claim
        && !laftly_core::api::may_chain_task(&mut tx, task)
            .await
            .map_err(|_| DB_FAILED)?
    {
        return Ok(());
    }
    queue(&mut tx, next_slot(run.slot, now), failed)
        .await
        .map_err(|_| DB_FAILED)?;
    if !matches!(environment, Environment::Dev | Environment::Ci) {
        alert(&mut tx, run.health_failed && failed, failed, now).await?;
    }
    tx.commit().await.map_err(|_| DB_FAILED)
}

/// Raises the alert on a second failure (`twice`), clears it on a pass, else does nothing.
async fn alert(
    db: &mut PgConnection,
    twice: bool,
    failed: bool,
    now: Timestamp,
) -> Result<(), HandlerError> {
    if twice {
        let raised = raise_kind_once(db, HEALTH_ALERT, Severity::High)
            .await
            .map_err(|_| DB_FAILED)?;
        if raised.is_some() {
            tracing::error!("the health check failed twice in a row");
        }
    } else if !failed {
        acknowledge_cleared(db, HEALTH_ALERT, now)
            .await
            .map_err(|_| DB_FAILED)?;
    }
    Ok(())
}

/// OPS-004: preserve a failed observation before another database
/// checkout can block. Replay it under the original task ID, even after a
/// dead-letter restart. The successor gets a fresh ID and probes normally.
async fn run_observed(
    pool: &PgPool,
    environment: Environment,
    limits: &HealthLimits,
    stream: &OffDbStream<LocalStorage>,
    task: Claimed,
) -> Result<(), HandlerError> {
    let run = HealthRun::from_payload(&task.payload).ok_or(BAD_PAYLOAD)?;
    let now = stream.clock.now();
    let recovery = task.payload.get("recover").and_then(Value::as_i64);
    let name = format!("health/{}", recovery.unwrap_or(task.id));
    // A graceful shutdown can return the claim's attempt. Consult the store
    // even on attempt one, but keep fresh probes running during storage outages.
    match observed(&stream.storage, &name).await {
        Ok(Some(failed)) => return persist(pool, environment, run, now, failed, Some(&task)).await,
        Ok(None) => {}
        Err(error) if task.attempts > 1 || recovery.is_some() => return Err(error),
        Err(_) => tracing::warn!("health observation store unavailable for a new check"),
    }
    let failed = !check(pool, now, limits).await.healthy();
    if failed {
        remember(stream, &name, true).await;
    }
    let result = persist(pool, environment, run, now, failed, Some(&task)).await;
    if !failed && result.is_err() {
        // Keep an intervening pass from being mistaken for a second failure.
        remember(stream, &name, false).await;
    }
    result
}

/// Only absence permits a retry to make a fresh observation. A storage outage
/// must not replace an unknown result with a successful check.
async fn observed(storage: &LocalStorage, name: &str) -> Result<Option<bool>, HandlerError> {
    match storage.read_object(name).await {
        Ok(bytes) if bytes == [1] => Ok(Some(true)),
        Ok(bytes) if bytes == [0] => Ok(Some(false)),
        Err(AdapterError::Vendor { status: 404, .. }) => Ok(None),
        _ => Err(HandlerError("the health observation could not be read")),
    }
}

/// SEC-018: immutable one-byte evidence, with no database details. Still try
/// the queue when storage fails so either destination alone can retain it.
async fn remember(stream: &OffDbStream<LocalStorage>, name: &str, failed: bool) {
    let key = IdempotencyKey::derive(&stream.id_secret, CHECK_KIND, &[name]);
    if stream
        .storage
        .put_object(&key, name, vec![u8::from(failed)])
        .await
        .is_err()
    {
        tracing::error!("the independent health observation could not be stored");
    }
}
