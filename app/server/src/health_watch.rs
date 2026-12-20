//! The 5-minute in-process health check and its alert (T624, D-4280; OPS-004, OPS-023, D-220).
//!
//! OPS-004 alerts Casey when "the 5-minute health check fails twice". This worker task runs, once
//! per 5-minute slot (the epoch second divided by [`SLOT_SECS`]), the check `/healthz` runs
//! (`healthz::check`: the database round trip and the worker-down test; an unreachable web process
//! is UptimeRobot's alone, OPS-007). Each run checks first, writing nothing, then in one
//! transaction queues the next slot's run carrying this check's result in its payload
//! (`{"health_failed": bool, "slot": <slot>}`, D-4463) and, in test and live only, raises or
//! clears the alert: a failure after a failure raises one High [`HEALTH_ALERT`] through
//! `ops::api::raise_kind_once`, a pass acknowledges an open one through
//! `ops::api::acknowledge_cleared` (OPS-023). Before attempting persistence, the worker saves
//! a failed observation in the separate object store. A retry or replacement reads the same
//! task's observation so that recovery cannot turn the second failure into a pass (L-0064).
//! In dev and ci each run still checks and queues the next slot but raises
//! nothing, as `no_handler_alert` does.
//!
//! Every run's due time is its slot's start and its dedupe key is `<kind>.<slot>`, shared by the
//! startup seed ([`schedule`]) and every chained run. Startup keeps even an overdue run and its
//! predecessor flag. The next slot is 1 plus the larger of the run's
//! own slot and the slot holding `now` ([`next_slot`]), so an application clock behind the
//! database clock never repeats the run's own key and ends the chain. A dead-lettered run stops the
//! chain until the next start-up seeds it again; T366's dead-letter alert reports that.

use std::sync::Arc;

use askhava_adapters::api::{AdapterError, IdempotencyKey, LocalStorage, StorageAdapter};
use askhava_core::api::{
    Claimed, Environment, HandlerError, NewTask, Registry, TaskError, enqueue,
};
use askhava_ops::api::{HEALTH_ALERT, Severity, acknowledge_cleared, raise_kind_once};
use jiff::Timestamp;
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

/// One queued run: its own slot and whether the check before it failed (D-4463).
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

/// D-4280: the slot after a run of `own` slot that ran at `now`: 1 plus the larger of the two, so
/// a clock behind the run's due time still moves the chain on.
#[must_use]
pub fn next_slot(own: i64, now: Timestamp) -> i64 {
    own.max(slot_of(now)).saturating_add(1)
}

/// OPS-004, D-4280: registers [`CHECK_KIND`]; `environment` decides whether it raises (test and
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

/// JOB-006, D-4280, L-0065: keep any live run, including a lease or a delayed retry.
/// Only a new chain starts with no predecessor. After exhaustion carry forward the
/// previous result and skip the slot whose key is still held by the dead task.
///
/// # Errors
/// [`TaskError::Db`] when the queue cannot be reached.
pub async fn schedule(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    use askhava_core::api::{dead_health_slot, enqueue_if_idle, has_live_task};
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

/// OPS-004, OPS-023, D-220, D-4280: checks the database and the worker at `now`, then in one
/// transaction queues the next slot's run with this result and, in test and live, raises one High
/// [`HEALTH_ALERT`] on a second failure in a row or acknowledges an open one on a pass.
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
        && !askhava_core::api::may_chain_task(&mut tx, task)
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

/// OPS-004, L-0064: preserve a failed observation before another database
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
