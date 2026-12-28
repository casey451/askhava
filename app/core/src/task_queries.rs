//! Questions other modules ask the task queue before they decide something. Read only.
//!
//! The purge of old data must know about a hold that is still on its way. A task that should place
//! one and has not finished means the hold may not be stored yet, so the purge keeps the contact.
//! [`unfinished`] answers that, by kind and the start of the task's key.
//! Requirements: JOB-006, PRIV-007.

use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::JsonValue;

use crate::tasks::{Claimed, NewTask, TaskError};

/// PRIV-007: true while any `core.task` of `kind` whose dedupe key starts with
/// `key_prefix` has not finished: still due, running, or dead-lettered after its last attempt
/// (`done_at` unset). The prefix is compared as plain text, so `%` and `_` match only themselves.
/// The two byte-order bounds (the prefix, and the prefix with Unicode's last character) say the same
/// again in the form `task_unfinished_idx` can search under a plan kept for any prefix.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn unfinished(
    db: &mut PgConnection,
    kind: &str,
    key_prefix: &str,
) -> Result<bool, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task WHERE kind = $1 AND done_at IS NULL
           AND starts_with(dedupe_key, $2)
           AND dedupe_key ~>=~ $2 AND dedupe_key ~<~ ($2 || chr(1114111))) AS "unfinished!""#,
        kind,
        key_prefix,
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// A complaint event still due, running or dead can protect any of this person's jobs.
/// Ignore only a complete event for a different job. Compare IDs as canonical text so a
/// malformed UUID keeps the hold without failing the query. A missing key or field gives
/// SQL NULL, which must also block the purge.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn unfinished_complaint_hold(
    db: &mut PgConnection,
    kind: &str,
    jobs: &[sqlx::types::Uuid],
) -> Result<bool, TaskError> {
    let ids: Vec<String> = jobs.iter().map(ToString::to_string).collect();
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
           SELECT 1 FROM core.task WHERE kind = $1 AND done_at IS NULL AND (
             payload->>'job' <> ALL($2::text[])
             AND payload->>'job' ~ $3 AND payload->>'complaint' ~ $3
             AND jsonb_typeof(payload->'open') = 'boolean'
             AND payload = jsonb_build_object('job', payload->>'job',
               'complaint', payload->>'complaint', 'open', payload->'open')
             AND dedupe_key = kind || ':' || (payload->>'complaint') || ':' ||
               CASE WHEN payload->>'open' = 'true' THEN 'open' ELSE 'closed' END
           ) IS NOT TRUE) AS "unfinished!""#,
        kind,
        &ids,
        "^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$",
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// PRIV-027: those of `ids` with no `core.task` under the dedupe key `<kind>:<id>`, in one
/// statement. A done or dead-lettered task counts, since its key is never queued again.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn without_task(
    db: &mut PgConnection,
    kind: &str,
    ids: &[String],
) -> Result<Vec<String>, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT t.id AS "id!" FROM unnest($2::text[]) AS t(id) WHERE NOT EXISTS
           (SELECT 1 FROM core.task WHERE dedupe_key = $1::text || ':' || t.id)"#,
        kind,
        ids
    )
    .fetch_all(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// JOB-006: [`enqueue`](crate::tasks::enqueue) for many tasks in one statement, in their
/// order: all are stored or, on an error, none; one whose dedupe key exists is passed over. Returns
/// how many were new. The caller hands over a bounded number at a time.
///
/// # Errors
/// [`TaskError::Db`] when the insert fails.
pub async fn enqueue_all(db: &mut PgConnection, tasks: &[NewTask]) -> Result<u64, TaskError> {
    let kinds: Vec<String> = tasks.iter().map(|t| t.kind.to_owned()).collect();
    let payloads: Vec<JsonValue> = tasks.iter().map(|t| t.payload.clone()).collect();
    let run_at: Vec<jiff_sqlx::Timestamp> = tasks.iter().map(|t| t.run_at.to_sqlx()).collect();
    let max_attempts: Vec<i32> = tasks.iter().map(|t| t.max_attempts).collect();
    let keys: Vec<Option<String>> = tasks.iter().map(|t| t.dedupe_key.clone()).collect();
    sqlx::query!(
        "INSERT INTO core.task (kind, payload, run_at, max_attempts, dedupe_key) \
         SELECT t.kind, t.payload, t.run_at, t.max_attempts, t.dedupe_key \
         FROM unnest($1::text[], $2::jsonb[], $3::timestamptz[], $4::integer[], $5::text[]) \
         WITH ORDINALITY AS t (kind, payload, run_at, max_attempts, dedupe_key, at) ORDER BY t.at \
         ON CONFLICT (dedupe_key) DO NOTHING",
        &kinds,
        &payloads,
        run_at as _,
        &max_attempts,
        keys as _,
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected())
    .map_err(|_| TaskError::Db)
}

/// JOB-006: verify the exact dedupe key of a claimed task whose older payload
/// omitted its timer counters. A different task with the right key cannot match.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn task_has_key(db: &mut PgConnection, id: i64, key: &str) -> Result<bool, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task WHERE id = $1 AND dedupe_key = $2) AS "matches!""#,
        id,
        key,
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// JOB-006: the immutable dedupe key of this claim's task. A recurring task
/// can recover its original period even when a retry has moved `run_at`.
///
/// # Errors
/// [`TaskError::Db`] when the task cannot be read.
pub async fn task_dedupe_key(
    db: &mut PgConnection,
    task: &Claimed,
) -> Result<Option<String>, TaskError> {
    sqlx::query_scalar!(
        "SELECT dedupe_key FROM core.task WHERE id = $1 AND kind = $2",
        task.id,
        task.kind.as_str(),
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// JOB-006: fast recurring-schedule probe over the partial `task_due_idx`.
/// This is a hint, not a reservation. Replacements must still use dedupe keys.
///
/// # Errors
/// [`TaskError::Db`] when the queue cannot be read.
pub async fn has_live_task(db: &mut PgConnection, kind: &str) -> Result<bool, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task
           WHERE kind = $1 AND done_at IS NULL AND dead_at IS NULL) AS "open!""#,
        kind
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}

/// JOB-006: the oldest missing or exhausted hour through `last` for a chain
/// carrying integer `hour` payloads. Completed rows are durable checkpoints.
/// Pending tasks (including leases and retries) already own their hours.
/// For an exhausted hour return its last dead ID for a unique recovery key.
///
/// # Errors
/// [`TaskError::Db`] when the schedule cannot be read.
pub async fn missing_task_hour(
    db: &mut PgConnection,
    kind: &str,
    last: i64,
) -> Result<Option<(i64, Option<i64>)>, TaskError> {
    let gap = sqlx::query!(
        r#"WITH hours AS (
               SELECT (payload->>'hour')::bigint AS period, max(id) AS latest,
                      bool_and(dead_at IS NOT NULL) AS exhausted,
                      bool_or(done_at IS NOT NULL) AS completed
               FROM core.task
               WHERE kind = $1 AND jsonb_typeof(payload->'hour') = 'number'
                 AND payload->>'hour' ~ '^-?[0-9]{1,10}$'
               GROUP BY 1
           ), gaps AS (
               SELECT period, latest FROM hours WHERE exhausted
               UNION ALL
               SELECT h.period + 1, NULL FROM hours h
               WHERE h.completed AND NOT EXISTS (SELECT 1 FROM hours n WHERE n.period = h.period + 1)
               UNION ALL
               SELECT $2::bigint, NULL WHERE NOT EXISTS (SELECT 1 FROM hours)
           )
           SELECT period AS "period!", latest AS "latest?" FROM gaps
           WHERE period <= $2 ORDER BY period LIMIT 1"#,
        kind,
        last
    )
    .fetch_optional(db)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(gap.map(|row| (row.period, row.latest)))
}

/// JOB-006, OPS-004: recover the last observation carried by the newest scheduled
/// health check only when that task died. The key still owns its slot after death.
/// Return the slot, predecessor flag and original observation ID. Repeated
/// recovery uses the same ID so a second failure cannot orphan the observation.
///
/// # Errors
/// [`TaskError::Db`] if the queue cannot be read.
pub async fn dead_health_slot(
    db: &mut PgConnection,
    kind: &str,
) -> Result<Option<(i64, bool, i64)>, TaskError> {
    let row = sqlx::query!(
        r#"SELECT id AS "id!", dedupe_key, payload->'health_failed' = 'true'::jsonb AS failed,
                  payload->>'recover' AS recover
           FROM (SELECT id, dedupe_key, payload, dead_at FROM core.task
                 WHERE kind = $1 ORDER BY id DESC LIMIT 1) AS latest
           WHERE dead_at IS NOT NULL"#,
        kind
    )
    .fetch_optional(db)
    .await
    .map_err(|_| TaskError::Db)?;
    Ok(row.and_then(|r| {
        let (prefix, slot) = r.dedupe_key.as_deref()?.rsplit_once('.')?;
        if prefix != kind {
            return None;
        }
        let original = r.recover.and_then(|id| id.parse().ok()).unwrap_or(r.id);
        Some((slot.parse().ok()?, r.failed.unwrap_or_default(), original))
    }))
}

/// PRIV-032: whether any `core.task` that has not finished (due, running or dead-lettered) names
/// record `id` anywhere in its payload.
///
/// # Errors
/// [`TaskError::Db`] when the read fails.
pub async fn task_names(db: &mut PgConnection, id: sqlx::types::Uuid) -> Result<bool, TaskError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM core.task
           WHERE done_at IS NULL AND strpos(payload::text, $1::uuid::text) > 0) AS "named!""#,
        id
    )
    .fetch_one(db)
    .await
    .map_err(|_| TaskError::Db)
}
