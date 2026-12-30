//! Maintains task leases and schedules worker claims.
//! Requirements: JOB-006, OPS-004, OPS-049.

use super::*;

/// JOB-006: a handler stopped with its lease leaves a trace; its work may be half done.
pub(super) fn log_lost_lease(error: &TaskError, task: i64, kind: &str) {
    if *error == TaskError::LeaseLost {
        tracing::warn!(task, kind, "task lease lost");
    }
}

/// Read the exact claim expiry before constructing the handler. Time spent
/// between claim and dispatch has already consumed part of this lease.
async fn claim_expiry(
    pool: &PgPool,
    owner: WorkerId,
    task: &Claimed,
) -> Result<Timestamp, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT lease_until AS "expiry!" FROM core.task
           WHERE id = $1 AND lease_owner = $2 AND attempts = $3
             AND done_at IS NULL AND dead_at IS NULL AND lease_until IS NOT NULL"#,
        task.id,
        owner.0,
        task.attempts,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?
    .map(jiff_sqlx::Timestamp::to_jiff)
    .ok_or(TaskError::LeaseLost)
}

/// JOB-006: cap both work and a stalled renewal at the last confirmed
/// deadline. Check the injected clock before each poll as it may jump forward.
struct LeaseEnd {
    pub(super) until: Timestamp,
    pub(super) deadline: tokio::time::Instant,
}

impl LeaseEnd {
    pub(super) fn new(clock: &dyn Clock, until: Timestamp) -> Result<Self, TaskError> {
        let now = tokio::time::Instant::now();
        let remaining = until.duration_since(clock.now());
        if !remaining.is_positive() {
            return Err(TaskError::LeaseLost);
        }
        let deadline = now
            .checked_add(remaining.unsigned_abs())
            .ok_or(TaskError::LeaseLost)?;
        Ok(Self { until, deadline })
    }

    pub(super) async fn guard<F: Future>(
        &self,
        clock: &dyn Clock,
        future: F,
    ) -> Result<F::Output, TaskError> {
        let mut future = std::pin::pin!(future);
        let checked = std::future::poll_fn(|cx| {
            if clock.now() >= self.until || tokio::time::Instant::now() >= self.deadline {
                return std::task::Poll::Ready(Err(TaskError::LeaseLost));
            }
            future.as_mut().poll(cx).map(Ok)
        });
        tokio::select! {
            biased;
            () = tokio::time::sleep_until(self.deadline) => Err(TaskError::LeaseLost),
            result = checked => result,
        }
    }
}

/// Only a confirmed renewal extends the work window. On loss leave the
/// expired claim available to another worker or the last-attempt reaper.
pub(super) async fn hold_lease(
    pool: &PgPool,
    clock: &dyn Clock,
    owner: WorkerId,
    task: &Claimed,
    lease: Lease,
    handler: &Handler,
) -> Result<Result<Ran, HandlerError>, TaskError> {
    let mut end = LeaseEnd::new(clock, claim_expiry(pool, owner, task).await?)?;
    let mut work = std::pin::pin!(async { handler(pool.clone(), task.clone()).await });
    let every = (lease.length / 2)
        .unsigned_abs()
        .max(Duration::from_millis(1));
    let mut delay = every;
    loop {
        let remaining = end
            .deadline
            .saturating_duration_since(tokio::time::Instant::now());
        let wait = delay.min((remaining / 2).max(Duration::from_millis(1)));
        let step = async {
            tokio::select! {
                biased;
                () = tokio::time::sleep(wait) => None,
                done = &mut work => Some(done),
            }
        };
        if let Some(done) = end.guard(clock, step).await? {
            return Ok(done);
        }
        let until = later(clock.now(), lease.length);
        match end.guard(clock, renew(pool, owner, task, until)).await? {
            Ok(true) => {
                end = LeaseEnd::new(clock, until)?;
                delay = every;
            }
            Ok(false) | Err(TaskError::LeaseLost) => return Err(TaskError::LeaseLost),
            Err(TaskError::Db) => {
                tracing::warn!(task = task.id, "the lease could not be renewed");
                delay = every.min(RENEW_RETRY);
            }
        }
    }
}

/// Runs one worker process starts at once.
pub const WORKER_CONCURRENCY: usize = 4;
/// The shortest and longest wait between claims while the queue is empty.
const POLL_MIN: Duration = Duration::from_millis(200);
const POLL_MAX: Duration = Duration::from_secs(5);
/// The longest the claim loop goes without reaping, busy or not (OPS-004).
pub const REAP_EVERY: SignedDuration = SignedDuration::from_mins(1);

/// One worker process: its pool, the handlers from `register_handlers()`, the clock and its lease
/// owner ID. `app/server/src/bin/worker.rs` builds it and calls [`Worker::run`].
#[derive(Clone)]
pub struct Worker {
    /// The app-role pool every claim and handler uses.
    pub pool: PgPool,
    /// Which handler runs each kind.
    pub registry: Arc<Registry>,
    /// Where every "now" comes from.
    pub clock: Arc<dyn Clock>,
    /// This process's lease owner ID.
    pub owner: WorkerId,
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker")
            .field("owner", &self.owner)
            .finish()
    }
}

impl Worker {
    /// The claim loop (JOB-006): claims due tasks with `SKIP LOCKED` up to
    /// [`WORKER_CONCURRENCY`], runs each through [`Registry::run`], polls with a backoff while the
    /// queue is empty and reaps expired last attempts. When `shutdown` finishes it stops claiming,
    /// waits up to `drain` for running handlers, aborts the rest and gives back its leases with
    /// [`release_leases`]. Returns how many leases it gave back.
    ///
    /// # Errors
    ///
    /// [`TaskError::Db`] when the leases cannot be given back; they then expire on their own.
    pub async fn run(
        &self,
        shutdown: impl Future<Output = ()>,
        drain: Duration,
    ) -> Result<u64, TaskError> {
        self.run_watched(shutdown, drain, &ClaimTick::default())
            .await
    }

    /// [`Worker::run`], stamping `tick` once per pass of the claim loop, so a watcher can tell a
    /// loop that stopped turning (OPS-049, TD-OPS-24).
    ///
    /// # Errors
    ///
    /// As [`Worker::run`].
    pub async fn run_watched(
        &self,
        shutdown: impl Future<Output = ()>,
        drain: Duration,
        tick: &ClaimTick,
    ) -> Result<u64, TaskError> {
        let mut running = self.claim_loop(shutdown, tick).await;
        if tokio::time::timeout(drain, join_all(&mut running))
            .await
            .is_err()
        {
            running.abort_all();
            join_all(&mut running).await;
        }
        release_leases(&self.pool, self.owner).await
    }

    /// Claims and spawns tasks until `shutdown` finishes; returns the runs still going.
    pub(super) async fn claim_loop(
        &self,
        shutdown: impl Future<Output = ()>,
        tick: &ClaimTick,
    ) -> JoinSet<()> {
        let mut shutdown = std::pin::pin!(shutdown);
        let mut running = JoinSet::new();
        let mut idle = POLL_MIN;
        let mut last_reap = None;
        loop {
            tick.stamp();
            while running.try_join_next().is_some() {}
            let free = WORKER_CONCURRENCY.saturating_sub(running.len());
            let started = self.spawn_due(&mut running, free, &mut last_reap).await;
            let wait = if started > 0 { Duration::ZERO } else { idle };
            idle = if started > 0 {
                POLL_MIN
            } else {
                (idle * 2).min(POLL_MAX)
            };
            let full = running.len() >= WORKER_CONCURRENCY;
            // A full worker still wakes every POLL_MAX, so it reaps once a minute.
            let nap = if full { POLL_MAX } else { wait };
            tokio::select! {
                () = &mut shutdown => return running,
                Some(_) = running.join_next(), if full => {}
                () = tokio::time::sleep(nap) => {}
            }
        }
    }

    /// Claims up to `free` due tasks (none when `free` is 0) and spawns a run for each; reaps
    /// leases that expired on a last attempt when it claimed fewer than `free` or [`REAP_EVERY`]
    /// has passed since `last_reap` (OPS-004). Returns how many runs started. A
    /// database error is logged once with a fixed sentence and counts as an empty
    /// queue.
    pub(super) async fn spawn_due(
        &self,
        running: &mut JoinSet<()>,
        free: usize,
        last_reap: &mut Option<Timestamp>,
    ) -> usize {
        let now = self.clock.now();
        let tasks = if free == 0 {
            Vec::new()
        } else {
            let limit = i64::try_from(free).unwrap_or(1);
            claim(&self.pool, self.owner, now, Lease::WORKER.length, limit)
                .await
                .unwrap_or_else(|_| {
                    tracing::warn!("the worker could not claim tasks");
                    Vec::new()
                })
        };
        let minute = last_reap.is_none_or(|at| now.duration_since(at) >= REAP_EVERY);
        if tasks.len() < free || minute {
            *last_reap = Some(now);
            if reap_expired(&self.pool, now).await.is_err() {
                tracing::warn!("the worker could not reap expired leases");
            }
        }
        let started = tasks.len();
        for task in tasks {
            let worker = self.clone();
            running.spawn(async move {
                let clock = worker.clock.as_ref();
                let run =
                    worker
                        .registry
                        .run(&worker.pool, clock, worker.owner, task, Lease::WORKER);
                let _logged_by_run = run.await;
            });
        }
        started
    }
}

/// How many passes the claim loop has made (OPS-049): [`Worker::run_watched`] stamps it,
/// a liveness watch reads it; a count that stops rising means the loop is stuck.
#[derive(Debug, Default)]
pub struct ClaimTick(AtomicU64);

impl ClaimTick {
    /// Counts one pass of the claim loop.
    pub fn stamp(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    /// The passes counted so far.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Waits for every run in `running` to end.
async fn join_all(running: &mut JoinSet<()>) {
    while running.join_next().await.is_some() {}
}

impl Registry {
    /// Whether this worker can run a kind, for schedules that depend on configuration.
    #[must_use]
    pub fn handles(&self, kind: &str) -> bool {
        self.handlers.contains_key(kind)
    }
}
