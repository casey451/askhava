//! Connects to the database, runs the migrations and reads the result of a guarded update.
//!
//! The site and the worker connect as a role that can't change tables; only `server migrate` uses
//! the role that owns them. `scripts/bootstrap_roles.sql` creates both, never a migration. A status
//! change is one `UPDATE ... WHERE id = $1 AND status = $2 RETURNING ...` in the module that owns
//! the table. A second writer waits for the row, finds the status changed and gets
//! [`Guarded::MovedOn`], so two people can't both win the same moment.
//! Requirements: JOB-004, SEC-052.

use std::str::FromStr;
use std::time::Duration;

use secrecy::SecretString;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, PgPool};
use thiserror::Error;

use crate::settings::{Settings, expose};

/// Every file in the repository's `migrations/`, embedded at build time; `build.rs` rebuilds
/// the crate when one is added. `server migrate` and `#[sqlx::test(migrator = ...)]` use it.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// How long a request waits for a free pooled connection before it fails.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// An acquire waiting longer than this logs sqlx's one slow-acquire WARN line, which holds the
/// wait and this threshold in seconds and nothing else.
pub const ACQUIRE_SLOW_THRESHOLD: Duration = Duration::from_millis(250);

/// The level of sqlx's per-statement and per-acquire events, which only the metrics layer's
/// filter lets through. sqlx takes `log` levels; parsing the name keeps `log` out of
/// the direct dependencies (`kit/allowed_crates.txt`).
const METRICS_EVENT_LEVEL: &str = "debug";

/// Why the database could not be reached or migrated. No variant carries the URL or the
/// driver's message, which can quote it (SEC-001, PRIV-016).
#[derive(Debug, Error)]
pub enum DbError {
    /// The database URL does not parse.
    #[error("the database URL is not valid")]
    BadUrl,
    /// The database refused or dropped the connection.
    #[error("could not connect to the database")]
    Connect,
    /// This migration failed and was rolled back; every migration before it stays applied.
    #[error("migration {0} failed")]
    Migration(i64),
    /// Migration `{0}` was applied and its file has changed since; applied migrations are
    /// frozen.
    #[error("applied migration {0} was edited")]
    Edited(i64),
    /// Migration `{0}` is in the history table but no longer in `migrations/`.
    #[error("applied migration {0} is missing from migrations/")]
    Removed(i64),
    /// Migration `{0}` is recorded as partly applied and needs a hand fix before any other runs.
    #[error("migration {0} is partly applied")]
    Dirty(i64),
    /// The migrations could not run for another reason: the history table, a lock or the
    /// connection.
    #[error("the migrations could not run")]
    Migrate,
}

/// The outcome of a status change made only while the row is still in the expected status
/// (JOB-004).
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a MovedOn outcome means nothing changed and the caller must not act on it"]
pub enum Guarded<T> {
    /// The row was in the expected status and now holds the new one; `T` is what `RETURNING` gave.
    Applied(T),
    /// Another change got there first: the row was not in the expected status and nothing changed.
    MovedOn,
}

impl<T> Guarded<T> {
    /// Reads a guarded `UPDATE … RETURNING` fetched with `fetch_optional`: a row means applied,
    /// none means moved on (JOB-004).
    pub fn from_returning(row: Option<T>) -> Self {
        row.map_or(Self::MovedOn, Self::Applied)
    }

    /// The returned row if the change applied, `None` if things moved on (JOB-004).
    #[must_use]
    pub fn applied(self) -> Option<T> {
        match self {
            Self::Applied(row) => Some(row),
            Self::MovedOn => None,
        }
    }
}

/// The app role's pool for `web` and `worker`, `LAFTLY_DB_POOL_MAX` connections at most, so
/// the replicas and the worker stay under the host's connection limit. The
/// pool connects on first use, so a down database fails requests, not startup. Call it inside
/// the Tokio runtime.
///
/// It also turns on sqlx's statement and acquire-time events and registers the pool with the
/// process's database metrics, so a snapshot reads its size and idle count; the
/// maximum and the acquire timeout are not touched by that.
///
/// # Errors
///
/// [`DbError::BadUrl`] when `LAFTLY_DATABASE_URL` does not parse.
pub fn app_pool(settings: &Settings) -> Result<PgPool, DbError> {
    let mut options = connect_options(settings.database_url())?;
    let mut pool = PgPoolOptions::new()
        .max_connections(settings.db_pool_max())
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .acquire_slow_threshold(ACQUIRE_SLOW_THRESHOLD);
    if let Ok(level) = METRICS_EVENT_LEVEL.parse() {
        options = options.log_statements(level);
        pool = pool.acquire_time_level(level);
    }
    let pool = pool.connect_lazy_with(options);
    crate::db_metrics::global().register_pool(&pool);
    Ok(pool)
}

/// Applies every migration not yet applied, in number order, over one connection as the
/// migration role: the `server migrate` release step. Applied migrations are
/// skipped, so a second run is a no-op.
///
/// # Errors
///
/// [`DbError::BadUrl`], [`DbError::Connect`], [`DbError::Migration`], [`DbError::Edited`],
/// [`DbError::Removed`], [`DbError::Dirty`] or [`DbError::Migrate`]; none of them echoes the URL
/// or the database's message.
pub async fn migrate(migration_url: &SecretString) -> Result<(), DbError> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_with(connect_options(migration_url)?)
        .await
        .map_err(|_| DbError::Connect)?;
    let outcome = MIGRATOR.run(&pool).await.map_err(migrate_error);
    pool.close().await;
    outcome
}

/// Keeps the migration number sqlx reports and drops the driver's message, which can quote the
/// URL or a value (SEC-001, PRIV-016).
fn migrate_error(err: MigrateError) -> DbError {
    match err {
        MigrateError::ExecuteMigration(_, version) => DbError::Migration(version),
        MigrateError::VersionMismatch(version) => DbError::Edited(version),
        MigrateError::VersionMissing(version) => DbError::Removed(version),
        MigrateError::Dirty(version) => DbError::Dirty(version),
        _ => DbError::Migrate,
    }
}

fn connect_options(url: &SecretString) -> Result<PgConnectOptions, DbError> {
    PgConnectOptions::from_str(expose(url)).map_err(|_| DbError::BadUrl)
}

/// PRIV-007. A complaint, dispute or hold takes this shared key before committing.
/// A purge holds it exclusively from before its source reads through its last write.
/// Writers lock the business or payment first, then take this key before inserts
/// and audit work. Purges read source rows without locking them.
///
/// # Errors
/// A database error if the transaction cannot take the lock.
pub async fn lock_retention_source(db: &mut sqlx::PgConnection) -> sqlx::Result<()> {
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock_shared(
           hashtextextended('privacy.retention', 274))) AS lock"#
    )
    .fetch_one(db)
    .await
    .map(|_| ())
}
