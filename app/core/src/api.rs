//! The public face of `laftly-core`: everything other crates may call (D-481).
//!
//! Settings (SEC-001, SEC-002, SEC-003, SEC-036), the clock and business clock
//! (JOB-007), the database pool, migrations and the guarded-update outcome
//! (JOB-004, D-092), and logging with `Redacted` contact values and the Sentry
//! scrubber (PRIV-016, PRIV-017, PRIV-028), the numbers-only database metrics (D-3292), the task queue and its `unfinished` and `due_or_running` reads (JOB-006, PRIV-007, LIC-039), its dead-letter reads and one-row revive (OPS-004, JOB-006, T327, T366) and the rate-limit counters with
//! the client IP they are keyed on (SEC-014, SEC-040), and the test-control router and clock,
//! whose routes exist only under the `test-control` feature (SEC-035), derived IDs and link tokens
//! (CARD-017, PICK-028, SEC-037) and the webhook dedupe outcome and event key (SEC-017, SEC-039), and
//! the brand as data: `brand()`, `install_brand` and `Brand::fill` (WORD-001, WORD-008, D-1932), and
//! the published homeowner Terms, `homeowner_terms()` (TERMS-016, D-4727), and the one text
//! normalization every screen reads through: `visible_text`, `unify_text` and `fold_text` (D-7425),
//! and the number words a phone number can be spelled in, [`spoken_digits`] over [`number_tokens`] (D-7653).

pub use crate::brand::{Brand, BrandError, BrandEs, brand, install as install_brand};
pub use crate::clock::{
    BUSINESS_CLOSE_HOUR, BUSINESS_OPEN_HOUR, Clock, ClockError, ManualClock, SystemClock,
    add_business_minutes, arizona, arizona_time, is_business_hours, local_time, zone,
};
pub use crate::db::{DbError, Guarded, MIGRATOR, app_pool, migrate};
pub use crate::db_metrics::{
    DbMetrics, DbSnapshot, MetricsLayer, PoolSnapshot, WAIT_BUCKETS_US, WaitBucket,
    global as db_metrics,
};
pub use crate::homeowner_terms::homeowner_terms;
pub use crate::ids::{
    IdError, IdKind, IdSecret, LinkKind, LinkSalt, LinkToken, card_id, derive_id, link_token,
    pick_id, quote_id, sha256_hex,
};
pub use crate::logging::{
    LogGuard, LoggingError, REDACTED, Redacted, init as init_logging, json_filter, json_layer,
    metrics_filter, request_span, scrub_breadcrumb, scrub_event, scrub_own_text, scrub_text,
    sentry_options, subscriber as log_subscriber,
};
pub use crate::money::parse_dollar_cents;
pub use crate::queue_health::{QueueHealth, queue_health};
pub use crate::rate_limit::{
    CF_CONNECTING_IP, CLOUDFLARE_RANGES, ClientIpPolicy, DEFAULT_CLIENT_IP_HEADER,
    LONGEST_WINDOW as RATE_LIMIT_LONGEST_WINDOW, PRUNE_BATCH as RATE_LIMIT_PRUNE_BATCH,
    PRUNE_KIND as RATE_LIMIT_PRUNE_KIND, RateDecision, RateLimitError, hit as rate_limit_hit,
    hit_on as rate_limit_hit_on, ip_bucket, prune as prune_rate_limits,
    prune_batch as prune_rate_limit_batch, prune_cutoff as rate_limit_prune_cutoff,
    run_prune_at as run_rate_limit_prune_at, run_prune_on as run_rate_limit_prune_on,
    schedule_prune as schedule_rate_limit_prune,
};
pub use crate::settings::{
    DEFAULT_GOLDEN_TARGET_PERCENT, DEFAULT_SPOT_CHECK_EVERY_DAYS, Environment,
    MAX_SPOT_CHECK_EVERY_DAYS, OwnerFlagLimits, Settings, SettingsError, Vendor, check_base_url,
    is_local_base_url,
};
pub use crate::spoken_numbers::{number_tokens, spoken_digits};
pub use crate::task_queries::{
    dead_health_slot, enqueue_all, has_live_task, missing_task_hour, task_dedupe_key, task_has_key,
    task_names, unfinished, without_task,
};
pub use crate::tasks::{
    ClaimTick, Claimed, DEFAULT_MAX_ATTEMPTS, HandlerError, HandlerFuture, LEASE_EXPIRED, Lease,
    NO_HANDLER, NewTask, Outcome, REAP_EVERY, Ran, Registry, TIMED_OUT, TaskError,
    WORKER_CONCURRENCY, Worker, WorkerId, backoff, claim, enqueue, enqueue_if_idle, fail, finish,
    reap_expired, release_leases, renew, wait,
};
pub use crate::test_control::{TEST_CONTROL_COMPILED, TestControl, TestControlError};
pub use crate::text_fold::{
    ascii_digit, disguises as text_disguises, fold as fold_text, is_bidi_control, is_dash,
    is_invisible, is_top_label, unify as unify_text, visible as visible_text,
};
pub use crate::webhooks::{Dedupe, EventKey, WebhookError};

/// LIC-007, LIC-039, JOB-006, D-3416: true while any `core.task` of `kind` whose dedupe key
/// starts with `key_prefix` is due or running: not done and not dead-lettered (unlike
/// [`unfinished`], which counts a dead letter). The daily license lists' start-up seed reads it, so
/// a live chain is never doubled and a dead one is seeded again (T371). It searches
/// `task_unfinished_idx` as [`unfinished`] does.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn due_or_running(
    db: &mut sqlx::PgConnection,
    kind: &str,
    key_prefix: &str,
) -> Result<bool, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task WHERE kind = $1 AND done_at IS NULL
           AND dead_at IS NULL AND starts_with(dedupe_key, $2)
           AND dedupe_key ~>=~ $2 AND dedupe_key ~<~ ($2 || chr(1114111))) AS "live!""#,
        kind,
        key_prefix,
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// PRIV-007 to PRIV-009, D-2641: of `keys`, the dedupe keys no `core.task` row holds yet, in
/// `keys`' order; one statement over the unique dedupe index, so `jobs`' daily purge sweep skips a
/// page of jobs whose stages are all queued without one insert each (T367).
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn keys_not_queued(
    db: &mut sqlx::PgConnection,
    keys: &[String],
) -> Result<Vec<String>, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT k.key AS "key!" FROM unnest($1::text[]) WITH ORDINALITY AS k(key, n)
           WHERE NOT EXISTS (SELECT 1 FROM core.task t WHERE t.dedupe_key = k.key) ORDER BY k.n"#,
        keys,
    )
    .fetch_all(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// OPS-004, JOB-006, D-2285: each task kind with a dead-lettered `core.task` whose last error is
/// [`NO_HANDLER`], with how many, in kind order. Kinds and counts only, never a payload; the
/// server's hourly no-handler check reads it (`app/server/src/no_handler_alert.rs`, T327).
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn dead_without_handler(
    db: &mut sqlx::PgConnection,
) -> Result<Vec<(String, i64)>, TaskError> {
    let rows = sqlx::query!(
        r#"SELECT kind, count(*) AS "count!" FROM core.task
           WHERE dead_at IS NOT NULL AND last_error = $1 GROUP BY kind ORDER BY kind"#,
        NO_HANDLER,
    )
    .fetch_all(db)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(rows.into_iter().map(|r| (r.kind, r.count)).collect())
}

/// OPS-004, JOB-006, D-2640: consume the oldest pending UTC day and kind with
/// its count of ordinary dead letters. Migration 0250 retains the count across
/// downtime and timer revival. Commit only with the alert or its prior audit mark.
///
/// # Errors
/// [`TaskError::Db`] when the queue cannot be reached.
pub async fn take_dead_day(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<Option<(String, i64, i64)>, TaskError> {
    let row = sqlx::query!(
        r#"DELETE FROM core.pending_dead_day
           WHERE (utc_day, kind) = (SELECT utc_day, kind FROM core.pending_dead_day
                                    ORDER BY utc_day, kind LIMIT 1 FOR UPDATE SKIP LOCKED)
           RETURNING kind, utc_day, deaths"#,
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(row.map(|r| (r.kind, r.utc_day, r.deaths)))
}

/// What [`revive_dead`] found for a dedupe key (JOB-006, D-2640).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revival {
    /// The dead task was revived; how many times it has been revived now.
    Revived(i64),
    /// The task is dead and has been revived the most times allowed already; it stays dead.
    Exhausted,
    /// The task is waiting, running or done; nothing changed.
    Alive,
    /// No task holds the key.
    Missing,
}

/// JOB-006, D-2640: revives the dead-lettered task holding `dedupe_key` under a row lock.
/// It clears `dead_at` and `last_error`, resets attempts to 0, sets the task due at `now` and raises
/// the payload's `revived` count by one unless already revived `most` times. Answers what
/// it found; the jobs timer backstop (T366) calls it in its audit row's transaction.
///
/// # Errors
/// [`TaskError::Db`] when a statement fails.
pub async fn revive_dead(
    db: &mut sqlx::PgConnection,
    dedupe_key: &str,
    now: jiff::Timestamp,
    most: i64,
) -> Result<Revival, TaskError> {
    use jiff_sqlx::ToSqlx;
    use sqlx::Connection as _;

    let mut tx = db.begin().await.map_err(|_| TaskError::Db)?;
    // Lock even a live timer so a pending final failure is visible before classification.
    let prior = sqlx::query_scalar!(
        r#"SELECT CASE WHEN dead_at IS NOT NULL THEN COALESCE((payload->>'revived')::bigint, 0)
                  END AS "revived?"
           FROM core.task WHERE dedupe_key = $1 FOR UPDATE"#,
        dedupe_key,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| TaskError::Db)?;
    let result = match prior {
        None => Revival::Missing,
        Some(None) => Revival::Alive,
        Some(Some(times)) if times >= most => Revival::Exhausted,
        Some(Some(_)) => {
            let revived = sqlx::query_scalar!(
                r#"UPDATE core.task SET dead_at = NULL, last_error = NULL, attempts = 0, run_at = $2,
             payload = jsonb_set(payload, '{revived}',
               to_jsonb(COALESCE((payload->>'revived')::bigint, 0) + 1))
           WHERE dedupe_key = $1 AND dead_at IS NOT NULL
             AND COALESCE((payload->>'revived')::bigint, 0) < $3
           RETURNING (payload->>'revived')::bigint AS "revived!""#,
                dedupe_key,
                now.to_sqlx() as _,
                most,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| TaskError::Db)?;
            Revival::Revived(revived)
        }
    };
    tx.commit().await.map_err(|_| TaskError::Db)?;
    Ok(result)
}

/// OPS-004, JOB-006: mark a task's specific alert once, in the caller's alert transaction.
/// The handler can do this before the final failure is recorded. If that write fails or
/// the worker times out, the unmarked dead task remains available to the hourly check.
///
/// # Errors
/// [`TaskError::Db`] when the update fails.
pub async fn claim_task_alert(
    db: &mut sqlx::PgConnection,
    id: i64,
    kind: &str,
) -> Result<bool, TaskError> {
    let marked = sqlx::query!(
        "UPDATE core.task SET terminal_alerted = true
         WHERE id = $1 AND kind = $2 AND NOT terminal_alerted AND done_at IS NULL",
        id,
        kind
    )
    .execute(db)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(marked.rows_affected() == 1)
}

/// OPS-004, JOB-006: dead tasks still awaiting their individual alert, oldest first.
/// Expose only the task ID and optional alert UUID, never the entire payload. Racing
/// checks must each call [`claim_task_alert`] before raising an alert.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn pending_task_alerts(
    db: &mut sqlx::PgConnection,
    kind: &str,
) -> Result<Vec<(i64, Option<String>)>, TaskError> {
    let rows = sqlx::query!(
        "SELECT id, CASE WHEN payload->>'alert' ~*
           '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
           THEN payload->>'alert' END AS alert_id
         FROM core.task WHERE kind = $1 AND dead_at IS NOT NULL AND NOT terminal_alerted
         ORDER BY dead_at, id LIMIT 64",
        kind
    )
    .fetch_all(db)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(rows.into_iter().map(|r| (r.id, r.alert_id)).collect())
}

/// JOB-006, OPS-004: lock a single-chain task through its successor transaction.
/// A replay after commit but before queue completion must not enqueue a second
/// successor or apply the old observation again. The caller passes its transaction.
///
/// # Errors
/// [`TaskError::Db`] if the claim or queue cannot be read.
pub async fn may_chain_task(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    task: &Claimed,
) -> Result<bool, TaskError> {
    let current = sqlx::query_scalar!(
        "SELECT id FROM core.task WHERE id = $1 AND kind = $2 AND attempts = $3
         AND lease_owner IS NOT NULL AND done_at IS NULL AND dead_at IS NULL FOR UPDATE",
        task.id,
        task.kind.as_str(),
        task.attempts
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| TaskError::Db)?;
    if current.is_none() {
        return Ok(false);
    }
    // A new READ COMMITTED snapshot sees a successor committed while waiting.
    sqlx::query_scalar!(
        r#"SELECT NOT EXISTS (SELECT 1 FROM core.task WHERE kind = $1 AND id > $2) AS "latest!""#,
        task.kind.as_str(),
        task.id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| TaskError::Db)
}
