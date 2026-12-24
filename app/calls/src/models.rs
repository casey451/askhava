//! The `calls` rows and their queries, all in the `calls` schema (CALL-001, CALL-017).
//!
//! `calls.number_pool` holds one row per connected job's masked line (job, homeowner, business,
//! the pool number, whether it is shared, when given and closed); `calls.pool_alert` each
//! number-pool alert raised and the assignment that raised it (append-only, D-231, D-1680).
//! T262 (CALL-003, CALL-025, SEC-017, D-1755, D-1836): each line's stored `pin`, the per-day
//! `calls.pin_try` count (a digest of the calling number, never the number), the per-call
//! `calls.pin_call` record and `calls.call_start`.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_privacy::api::VaultError;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

/// Why a `calls` call failed. No variant carries a number or any other value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CallsError {
    /// The database refused or dropped the statement.
    #[error("the calls database statement failed")]
    Database,
    /// `ops` refused the audit row or the alert.
    #[error("the audit row or alert could not be written")]
    Ops,
    /// `messaging` could not check the suppression list.
    #[error("the suppression list could not be checked")]
    Messaging,
    /// A homeowner's contact could not be read: erased, sealed under another key, or refused. No
    /// value is kept (PRIV-016, L-2403).
    #[error("the homeowner's contact could not be read")]
    Contact,
    /// The job already has an open line with another business or homeowner.
    #[error("the job already has an open line with another business or homeowner")]
    LineOpen,
    /// The pool holds no number; settings refuse an empty pool, so this means a broken build.
    #[error("the masked-number pool holds no number")]
    PoolEmpty,
    /// The job's open line uses a number no longer in the settings' pool.
    #[error("the job's open line uses a number no longer in the pool")]
    NumberRetired,
    /// No unused PIN was drawn for the number within the bounded retries; the pool alert was
    /// raised and no line was stored (CALL-003, CALL-017, D-1755).
    #[error("no free PIN was found on the pool number")]
    NoFreePin,
}

/// A failed contact read as this crate's: a database fault stays [`CallsError::Database`] (the
/// webhook's 500), an audit row or alert that could not be written is `Ops`, and anything else is
/// [`CallsError::Contact`], so a sealed or erased contact is never reported as a database or
/// suppression-list fault (L-2403, D-7653).
pub(crate) fn contact_error(error: VaultError) -> CallsError {
    match error {
        VaultError::Database => CallsError::Database,
        VaultError::Audit => CallsError::Ops,
        _ => CallsError::Contact,
    }
}

/// A pool number's open lines as the assignment rule weighs them (CALL-017).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NumberLoad {
    pub(crate) number: String,
    /// Open lines of the same homeowner or the same business.
    pub(crate) mine: i64,
    /// Every open line.
    pub(crate) open: i64,
}

/// A job's open line as stored: what a repeat assignment checks and returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JobLine {
    pub(crate) id: Uuid,
    pub(crate) number: String,
    pub(crate) homeowner: Uuid,
    pub(crate) business: Uuid,
    pub(crate) shared: bool,
}

/// A stored line: its ID and its place in assignment order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stored {
    pub(crate) id: Uuid,
    pub(crate) seq: i64,
}

/// Maps any database error to [`CallsError::Database`], keeping no message (PRIV-016).
fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, CallsError> {
    result.map_err(|_| CallsError::Database)
}

/// Serializes number assignments, so two jobs connected at once never both take the last free
/// number and two pool alerts never open together (CALL-017, D-231).
pub(crate) async fn lock_pool(tx: &mut PgConnection) -> Result<(), CallsError> {
    db(
        sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended('calls.number_pool', 76))")
            .execute(tx)
            .await,
    )?;
    Ok(())
}

/// The job's open line, if any.
pub(crate) async fn open_line_of(
    tx: &mut PgConnection,
    job: Uuid,
) -> Result<Option<JobLine>, CallsError> {
    let row = db(sqlx::query!(
        "SELECT id, pool_number, homeowner_id, business_id, shared FROM calls.number_pool \
         WHERE job_id = $1 AND closed_at IS NULL",
        job
    )
    .fetch_optional(tx)
    .await)?;
    Ok(row.map(|r| JobLine {
        id: r.id,
        number: r.pool_number,
        homeowner: r.homeowner_id,
        business: r.business_id,
        shared: r.shared,
    }))
}

/// The open lines on each of `numbers` that has any, counted by the database under the pool lock:
/// one row a number, however many jobs are open (CALL-017, L-2383).
pub(crate) async fn number_loads(
    tx: &mut PgConnection,
    numbers: &[String],
    (homeowner, business): (Uuid, Uuid),
) -> Result<Vec<NumberLoad>, CallsError> {
    let rows = db(sqlx::query!(
        "SELECT pool_number, count(*) AS \"open!\", \
         count(*) FILTER (WHERE homeowner_id = $2 OR business_id = $3) AS \"mine!\" \
         FROM calls.number_pool WHERE closed_at IS NULL AND pool_number = ANY($1) \
         GROUP BY pool_number",
        numbers,
        homeowner,
        business
    )
    .fetch_all(tx)
    .await)?;
    Ok(rows
        .into_iter()
        .map(|r| NumberLoad {
            number: r.pool_number,
            mine: r.mine,
            open: r.open,
        })
        .collect())
}

/// Stores a job's line on `number`, shared or not, with its `pin`, given at `at`.
pub(crate) async fn insert_line(
    tx: &mut PgConnection,
    (job, homeowner, business): (Uuid, Uuid, Uuid),
    (number, shared, pin): (&str, bool, &str),
    at: Timestamp,
) -> Result<Stored, CallsError> {
    let row = db(sqlx::query!(
        "INSERT INTO calls.number_pool \
         (job_id, homeowner_id, business_id, pool_number, shared, pin, assigned_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, seq",
        job,
        homeowner,
        business,
        number,
        shared,
        pin,
        at.to_sqlx() as _
    )
    .fetch_one(tx)
    .await)?;
    Ok(Stored {
        id: row.id,
        seq: row.seq,
    })
}

/// Whether a pool alert is open: one was raised after the last assignment that found a free
/// number (D-1680).
pub(crate) async fn alert_open(tx: &mut PgConnection) -> Result<bool, CallsError> {
    db(sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM calls.pool_alert WHERE line_seq > \
         coalesce((SELECT max(seq) FROM calls.number_pool WHERE NOT shared), 0)) AS \"open!\""
    )
    .fetch_one(tx)
    .await)
}

/// Records the pool alert `alert` raised by the line numbered `seq`.
pub(crate) async fn insert_alert(
    tx: &mut PgConnection,
    alert: Uuid,
    seq: i64,
    at: Timestamp,
) -> Result<(), CallsError> {
    db(sqlx::query!(
        "INSERT INTO calls.pool_alert (alert_id, line_seq, raised_at) VALUES ($1, $2, $3)",
        alert,
        seq,
        at.to_sqlx() as _
    )
    .execute(tx)
    .await)?;
    Ok(())
}

/// The PINs of the open lines on `number`, read under the pool lock (CALL-003, D-1755).
pub(crate) async fn used_pins(
    tx: &mut PgConnection,
    number: &str,
) -> Result<Vec<String>, CallsError> {
    db(sqlx::query_scalar!(
        "SELECT pin AS \"pin!\" FROM calls.number_pool \
         WHERE pool_number = $1 AND closed_at IS NULL AND pin IS NOT NULL",
        number
    )
    .fetch_all(tx)
    .await)
}

/// The stored PIN of line `line`, open or closed.
pub(crate) async fn line_pin(
    conn: &mut PgConnection,
    line: Uuid,
) -> Result<Option<String>, CallsError> {
    let row = db(
        sqlx::query_scalar!("SELECT pin FROM calls.number_pool WHERE id = $1", line)
            .fetch_optional(conn)
            .await,
    )?;
    Ok(row.flatten())
}

/// Who tried, where and on which Arizona day: the `calls.pin_try` key (CALL-025).
pub(crate) struct TryKey<'a> {
    pub(crate) digest: &'a [u8],
    pub(crate) version: i16,
    pub(crate) number: &'a str,
    pub(crate) day: jiff::civil::Date,
}

/// Holds `key`'s transaction lock, so one caller's tries on one pool number and day are compared
/// and counted one at a time (CALL-025, D-7639).
pub(crate) async fn lock_tries(tx: &mut PgConnection, key: &TryKey<'_>) -> Result<(), CallsError> {
    db(sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended(encode($1::bytea, 'hex') || ':' || $2::text || ':' || $3::date::text, 7639))) AS lock"#,
        key.digest,
        key.number,
        key.day.to_sqlx() as _
    )
    .fetch_one(tx)
    .await)
    .map(|_| ())
}

/// The wrong tries counted today for `key` (0 when none).
pub(crate) async fn tries_today(
    conn: &mut PgConnection,
    key: &TryKey<'_>,
) -> Result<i16, CallsError> {
    let row = db(sqlx::query_scalar!(
        "SELECT tries FROM calls.pin_try \
         WHERE caller_digest = $1 AND pool_number = $2 AND az_day = $3",
        key.digest,
        key.number,
        key.day.to_sqlx() as _
    )
    .fetch_optional(conn)
    .await)?;
    Ok(row.unwrap_or(0))
}

/// Counts one wrong try for `key`, never past `cap`: the day's count after it, or `None` when the
/// count was already at `cap`. One atomic statement, so concurrent tries cannot pass the cap.
pub(crate) async fn count_try(
    tx: &mut PgConnection,
    key: &TryKey<'_>,
    cap: i16,
) -> Result<Option<i16>, CallsError> {
    db(sqlx::query_scalar!(
        "INSERT INTO calls.pin_try (caller_digest, key_version, pool_number, az_day, tries) \
         VALUES ($1, $2, $3, $4, 1) \
         ON CONFLICT (caller_digest, pool_number, az_day) \
         DO UPDATE SET tries = calls.pin_try.tries + 1 WHERE calls.pin_try.tries < $5 \
         RETURNING tries",
        key.digest,
        key.version,
        key.number,
        key.day.to_sqlx() as _,
        cap
    )
    .fetch_optional(tx)
    .await)
}

/// Records try `try_no` of call `sid`, judged on `before` tries that day; `false` when that try
/// was already recorded (a repeated callback, SEC-017).
pub(crate) async fn record_call_try(
    tx: &mut PgConnection,
    (sid, try_no): (&str, i16),
    before: i16,
) -> Result<bool, CallsError> {
    let row = db(sqlx::query_scalar!(
        "INSERT INTO calls.pin_call (call_sid, try_no, today_before) VALUES ($1, $2, $3) \
         ON CONFLICT DO NOTHING RETURNING today_before",
        sid,
        try_no,
        before
    )
    .fetch_optional(tx)
    .await)?;
    Ok(row.is_some())
}

/// The day's count try `try_no` of call `sid` was judged on, when it was recorded.
pub(crate) async fn call_try(
    conn: &mut PgConnection,
    (sid, try_no): (&str, i16),
) -> Result<Option<i16>, CallsError> {
    db(sqlx::query_scalar!(
        "SELECT today_before FROM calls.pin_call WHERE call_sid = $1 AND try_no = $2",
        sid,
        try_no
    )
    .fetch_optional(conn)
    .await)
}

/// Stores the start of call `parent` on `line` at `at`, once per parent CallSid; `false` when it
/// was already stored (FEE-022, D-1836).
pub(crate) async fn insert_call_start(
    conn: &mut PgConnection,
    parent: &str,
    line: Uuid,
    at: Timestamp,
) -> Result<bool, CallsError> {
    let row = db(sqlx::query_scalar!(
        "INSERT INTO calls.call_start (parent_sid, line_id, started_at) VALUES ($1, $2, $3) \
         ON CONFLICT DO NOTHING RETURNING line_id",
        parent,
        line,
        at.to_sqlx() as _
    )
    .fetch_optional(conn)
    .await)?;
    Ok(row.is_some())
}

/// TXT-027: only a pending assignment should cause another attempt.
pub(crate) enum NotificationLine {
    Pending,
    Inactive,
    Open(String),
}

/// CALL-009, D-4349: the first assignment from this release, even if a later
/// connection has the same participants. Lock it against closure through enqueue.
/// Without a release reader only the first assignment can be attributed safely.
pub(crate) async fn notification_line(
    tx: &mut PgConnection,
    (job, business, homeowner): (Uuid, Uuid, Uuid),
    released: Option<Timestamp>,
    now: Timestamp,
) -> Result<NotificationLine, CallsError> {
    let row = db(sqlx::query!(
        "SELECT pool_number, assigned_at, closed_at FROM calls.number_pool
         WHERE job_id = $1 AND business_id = $2 AND homeowner_id = $3
           AND ($4::timestamptz IS NULL OR assigned_at >= $4)
         ORDER BY seq LIMIT 1 FOR SHARE",
        job,
        business,
        homeowner,
        released.map(|at| at.to_sqlx()) as _
    )
    .fetch_optional(tx)
    .await)?;
    let Some(row) = row else {
        return Ok(NotificationLine::Pending);
    };
    if row.closed_at.is_some() || crate::lifecycle::expired(row.assigned_at.to_jiff(), now) {
        return Ok(NotificationLine::Inactive);
    }
    Ok(NotificationLine::Open(row.pool_number))
}

/// How many times [`lock_parent`] tries the parent lock, [`PARENT_LOCK_PAUSE`] apart (D-6377).
const PARENT_LOCK_TRIES: u8 = 8;

/// The pause between two tries of [`lock_parent`], in seconds (`pg_sleep`, D-6377).
const PARENT_LOCK_PAUSE: f64 = 0.25;

/// Takes the session-level advisory lock of parent CallSid `parent` with `pg_try_advisory_lock`,
/// tried [`PARENT_LOCK_TRIES`] times [`PARENT_LOCK_PAUSE`] apart (at most 2 s, no session setting);
/// `false` when another turn of the call still holds it, and the caller then fails closed (no
/// contact read, no dial, no start). Every caller releases it with [`unlock_parent`] on every path
/// that returns; a dropped turn's connection is closed, not pooled, by the voice route's guard
/// (`server::inbound_voice`). Held outside any transaction, so the vault read of the bridge runs
/// under it (SEC-017, CALL-002, D-1836, D-6343, D-6377).
pub(crate) async fn lock_parent(conn: &mut PgConnection, parent: &str) -> Result<bool, CallsError> {
    for tried in 1..=PARENT_LOCK_TRIES {
        let locked = db(sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_lock(hashtextextended('calls.call_start:' || $1::text, 0))
                 AS "locked!""#,
            parent
        )
        .fetch_one(&mut *conn)
        .await)?;
        if locked {
            return Ok(true);
        }
        if tried < PARENT_LOCK_TRIES {
            db(sqlx::query_scalar!(
                r#"SELECT 1 AS "slept!" FROM pg_sleep($1)"#,
                PARENT_LOCK_PAUSE
            )
            .fetch_one(&mut *conn)
            .await)?;
        }
    }
    Ok(false)
}

/// Releases the lock [`lock_parent`] took for `parent` (D-6343).
pub(crate) async fn unlock_parent(conn: &mut PgConnection, parent: &str) -> Result<(), CallsError> {
    db(sqlx::query_scalar!(
        r#"SELECT pg_advisory_unlock(hashtextextended('calls.call_start:' || $1::text, 0))
             AS "unlocked!""#,
        parent
    )
    .fetch_one(conn)
    .await)?;
    Ok(())
}

/// The stored start of the call with parent CallSid `parent`: its line and start time.
pub(crate) async fn call_start(
    conn: &mut PgConnection,
    parent: &str,
) -> Result<Option<(Uuid, Timestamp)>, CallsError> {
    let row = db(sqlx::query!(
        "SELECT line_id, started_at FROM calls.call_start WHERE parent_sid = $1",
        parent
    )
    .fetch_optional(conn)
    .await)?;
    Ok(row.map(|r| (r.line_id, r.started_at.to_jiff())))
}
