//! Makes the nightly encrypted backup of the database.
//!
//! Each night it queues the next run, then dumps the database as a read-only role, encrypts the
//! stream to a key whose private half is never on this machine, and stores it. So this machine can
//! write a backup but never read one. Today the store is a local folder (see `docs/status.md`).
//! Every run is recorded, stored or failed. A failure raises one High alert a day, which never
//! starts safe mode. [`EXPORT_DEADLINE`] stops a run that hangs before the worker would drop it
//! unrecorded. `pg_dump` starts with a cleared environment, so no secret of the host reaches it.
//!
//! Requirements: OPS-013, OPS-051, PRIV-018, PRIV-024, PRIV-029.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{IdempotencyKey, StorageAdapter};
use laftly_core::api::database_failure;
use laftly_core::api::{Clock, Environment, HandlerError, NewTask, Registry, Settings, enqueue};
use laftly_ops::api::{
    Actor, AuditEntry, BACKUP_EXPORT_FAILED_ACTION, BACKUP_EXPORTED_ACTION, Change, NewAlert,
    Severity, audit, raise_alert,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::models::{ExportSettings, RecoveryError};

/// The `core.task` kind of the nightly encrypted export (OPS-013).
pub const EXPORT_KIND: &str = "recovery.nightly_export";

/// The storage prefix of every export object, `exports/<date>/<task>.age` (PRIV-029).
pub const EXPORT_PREFIX: &str = "exports";

/// OPS-013, PRIV-029: the High alert a failed or timed-out export raises, at most once per
/// Arizona day, with no subject (so it names no path, key or size); never a safe-mode kind.
pub const EXPORT_FAILED_ALERT: &str = "recovery.export_failed";

/// The PostgreSQL major version of the tools and the server; never a newer one.
pub const PG_MAJOR: u32 = 16;

/// OPS-013: the export's hour in UTC, 3 a.m. in Arizona (a fixed UTC-7), outside business hours.
const EXPORT_HOUR_UTC: i64 = 10;
const DAY_SECS: i64 = 86_400;
/// Arizona's fixed offset from UTC in seconds (UTC-7, no daylight saving).
const ARIZONA_OFFSET_SECS: i64 = -7 * 3_600;

/// OPS-013: one export's deadline, under the worker's 2-minute lease so a slow run is still
/// recorded (as `timeout`) rather than dropped by the worker unrecorded.
pub const EXPORT_DEADLINE: Duration = Duration::from_secs(100);

/// A PostgreSQL 16 binary found on `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgTool {
    /// The binary's full path.
    pub path: PathBuf,
    /// Its `--version` major, always [`PG_MAJOR`].
    pub major: u32,
}

/// The first `tool` on this process's `PATH` whose `--version` major is [`PG_MAJOR`];
/// another major is skipped, never used. Blocking: call it off the async runtime.
///
/// # Errors
///
/// [`RecoveryError::ToolMissing`] naming `tool` and the `PATH` searched.
pub fn pg_tool(tool: &'static str) -> Result<PgTool, RecoveryError> {
    pg_tool_on(tool, &std::env::var_os("PATH").unwrap_or_default())
}

fn pg_tool_on(tool: &'static str, search: &OsStr) -> Result<PgTool, RecoveryError> {
    std::env::split_paths(search)
        .map(|dir| dir.join(tool))
        .filter(|path| path.is_file())
        .find_map(|path| {
            tool_major(&path)
                .filter(|major| *major == PG_MAJOR)
                .map(|major| PgTool { path, major })
        })
        .ok_or_else(|| RecoveryError::ToolMissing {
            tool,
            major: PG_MAJOR,
            searched: search.to_string_lossy().into_owned(),
        })
}

fn tool_major(path: &Path) -> Option<u32> {
    let out = Command::new(path).arg("--version").output().ok()?;
    parse_major(&String::from_utf8_lossy(&out.stdout))
}

/// The major of a `--version` line such as `pg_dump (PostgreSQL) 16.15 (Ubuntu ...)`.
fn parse_major(version: &str) -> Option<u32> {
    let (_, rest) = version.split_once("(PostgreSQL) ")?;
    rest.split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// The database URL without its password, and the decoded password for `PGPASSWORD`, so the
/// secret never shows in the process list (SEC-052).
fn split_password(url: &SecretString) -> Result<(String, Option<String>), RecoveryError> {
    let bad = RecoveryError::Settings("LAFTLY_BACKUP_DATABASE_URL");
    let mut parsed = reqwest::Url::parse(url.expose_secret()).map_err(|_| bad.clone())?;
    if !matches!(parsed.scheme(), "postgres" | "postgresql") {
        return Err(bad);
    }
    let password = match parsed.password() {
        Some(p) => Some(percent_decode(p).ok_or_else(|| bad.clone())?),
        None => None,
    };
    parsed.set_password(None).map_err(|()| bad)?;
    Ok((parsed.into(), password))
}

/// The percent-decoded form of a URL's password, for `PGPASSWORD` (SEC-052): `None` on a bad
/// escape or bytes that are not UTF-8, so a garbled password is a settings error, never a guess.
pub(crate) fn percent_decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// OPS-051, SEC-052: the `pg_dump -Fc` command for `url`, its stdout piped, nothing read from a
/// prompt, and its environment cleared to `PATH` and `PGPASSWORD` so no host key reaches it.
fn dump_command(tool: &PgTool, url: &SecretString) -> Result<Command, RecoveryError> {
    let (dbname, password) = split_password(url)?;
    let mut cmd = Command::new(&tool.path);
    cmd.env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default());
    cmd.args(["--format=custom", "--no-password", "--dbname"])
        .arg(dbname)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(password) = password {
        cmd.env("PGPASSWORD", password);
    }
    Ok(cmd)
}

/// PRIV-018, PRIV-024: `input` encrypted to `recipient` as a binary `age` file.
#[expect(deprecated, reason = "PRIV-024 keeps the offline X25519 recovery key")]
fn encrypt_stream(
    mut input: impl Read,
    recipient: &age::x25519::Recipient,
) -> Result<Vec<u8>, RecoveryError> {
    let to = std::iter::once(recipient as &dyn age::Recipient);
    let encryptor = age::Encryptor::with_recipients(to).map_err(|_| RecoveryError::Encrypt)?;
    let mut out = Vec::new();
    let mut writer = encryptor
        .wrap_output(&mut out)
        .map_err(|_| RecoveryError::Encrypt)?;
    std::io::copy(&mut input, &mut writer).map_err(|_| RecoveryError::Encrypt)?;
    writer.finish().map_err(|_| RecoveryError::Encrypt)?;
    Ok(out)
}

/// OPS-013: a running `pg_dump`, killed and reaped when dropped before it exited (a failed
/// encryption, or the export dropped at [`EXPORT_DEADLINE`]), so no dump outlives its run.
struct Dump(std::process::Child);

impl Drop for Dump {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            self.0.kill().ok();
            self.0.wait().ok();
        }
    }
}

/// OPS-051, PRIV-024: runs the dump and encrypts it as it streams, off the async runtime.
async fn dump_encrypted(tool: &PgTool, export: ExportSettings) -> Result<Vec<u8>, RecoveryError> {
    let child = dump_command(tool, &export.backup_url)?
        .spawn()
        .map_err(|_| RecoveryError::Dump)?;
    let mut dump = Dump(child);
    let stdout = dump.0.stdout.take().ok_or(RecoveryError::Dump)?;
    let recipient = export.recipient;
    let encrypted = tokio::task::spawn_blocking(move || encrypt_stream(stdout, &recipient))
        .await
        .map_err(|_| RecoveryError::Dump)??;
    let status = tokio::task::spawn_blocking(move || dump.0.wait())
        .await
        .map_err(|_| RecoveryError::Dump)?
        .map_err(|_| RecoveryError::Dump)?;
    if !status.success() {
        return Err(RecoveryError::Dump);
    }
    Ok(encrypted)
}

/// Refuses a `pg_dump` whose major is not the server's.
async fn check_server_major(pool: &PgPool, tool: &PgTool) -> Result<(), RecoveryError> {
    let server = sqlx::query_scalar!(
        r#"SELECT current_setting('server_version_num')::int / 10000 AS "major!""#
    )
    .fetch_one(pool)
    .await
    .map_err(database_failure(RecoveryError::Database))?;
    let server_major = u32::try_from(server).map_err(|_| RecoveryError::Database)?;
    if server_major == tool.major {
        return Ok(());
    }
    Err(RecoveryError::VersionMismatch {
        tool: "pg_dump",
        tool_major: tool.major,
        server_major,
    })
}

/// One stored export object (PRIV-029).
struct Stored {
    name: String,
    bytes: i64,
    sha256: Vec<u8>,
}

/// OPS-013, PRIV-018, PRIV-029: one dump by the `pg_dump` found on `search`, encrypted and
/// stored as `name`.
async fn export_once<S: StorageAdapter>(
    pool: &PgPool,
    (store, secret): (&S, &SecretString),
    export: &Result<ExportSettings, RecoveryError>,
    (name, search): (String, OsString),
) -> Result<Stored, RecoveryError> {
    let export = export.as_ref().map_err(Clone::clone)?.clone();
    let tool = tokio::task::spawn_blocking(move || pg_tool_on("pg_dump", &search))
        .await
        .map_err(|_| RecoveryError::Dump)??;
    check_server_major(pool, &tool).await?;
    let bytes = dump_encrypted(&tool, export).await?;
    let sha256 = Sha256::digest(&bytes).to_vec();
    let size = i64::try_from(bytes.len()).map_err(|_| RecoveryError::Storage)?;
    let key = IdempotencyKey::derive(secret, EXPORT_KIND, &[&name]);
    store
        .put_object(&key, &name, bytes)
        .await
        .map_err(|_| RecoveryError::Storage)?;
    Ok(Stored {
        name,
        bytes: size,
        sha256,
    })
}

/// OPS-013, PRIV-028: one `recovery.backup_check` row for `result` and its audit entry, and for a
/// failure the day's one High [`EXPORT_FAILED_ALERT`], in one transaction; returns the
/// row's ID.
async fn record(
    pool: &PgPool,
    (started, finished): (Timestamp, Timestamp),
    result: &Result<Stored, RecoveryError>,
) -> Result<Uuid, RecoveryError> {
    let (stored, failure) = match result {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(e.code())),
    };
    let mut tx = pool
        .begin()
        .await
        .map_err(database_failure(RecoveryError::Database))?;
    let id = sqlx::query_scalar!(
        "INSERT INTO recovery.backup_check (kind, ok, object_name, object_bytes, object_sha256, \
         failure, started_at, finished_at) VALUES ('export', $1, $2, $3, $4, $5, $6, $7) RETURNING id",
        failure.is_none(),
        stored.map(|s| s.name.as_str()),
        stored.map(|s| s.bytes),
        stored.map(|s| s.sha256.as_slice()),
        failure,
        started.to_sqlx(),
        finished.to_sqlx(),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(RecoveryError::Database))?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: stored.map_or(BACKUP_EXPORT_FAILED_ACTION, |_| BACKUP_EXPORTED_ACTION),
        subject_kind: "recovery.backup_check",
        subject_id: id,
        change: Change::Action,
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| RecoveryError::Database)?;
    if failure.is_some() {
        alert_first_failure(&mut tx, id, started).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(RecoveryError::Database))?;
    Ok(id)
}

/// OPS-013, PRIV-029: raises the High [`EXPORT_FAILED_ALERT`], with no subject, unless a
/// failed export other than row `id` started the same Arizona day as `started`.
async fn alert_first_failure(
    tx: &mut PgConnection,
    id: Uuid,
    started: Timestamp,
) -> Result<(), RecoveryError> {
    let local = started.as_second() + ARIZONA_OFFSET_SECS;
    let from = local.div_euclid(DAY_SECS) * DAY_SECS - ARIZONA_OFFSET_SECS;
    let day = |s| Timestamp::from_second(s).map_err(|_| RecoveryError::Database);
    let (from, to) = (day(from)?, day(from + DAY_SECS)?);
    let earlier = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM recovery.backup_check WHERE kind = 'export' AND NOT ok
           AND id <> $1 AND started_at >= $2 AND started_at < $3) AS "earlier!""#,
        id,
        from.to_sqlx(),
        to.to_sqlx(),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(RecoveryError::Database))?;
    if earlier {
        return Ok(());
    }
    let alert = NewAlert {
        kind: EXPORT_FAILED_ALERT,
        severity: Severity::High,
        subject: None,
    };
    raise_alert(tx, &alert)
        .await
        .map(|_| ())
        .map_err(|_| RecoveryError::Database)
}

/// The first export hour strictly after `now` (OPS-013).
fn next_export_at(now: Timestamp) -> Timestamp {
    let today = now.as_second().div_euclid(DAY_SECS) * DAY_SECS + EXPORT_HOUR_UTC * 3_600;
    let next = if today > now.as_second() {
        today
    } else {
        today + DAY_SECS
    };
    Timestamp::from_second(next).unwrap_or(Timestamp::MAX)
}

/// OPS-013: queues the next nightly [`EXPORT_KIND`] after `now`, once per night (its dedupe key),
/// so a restart or a retry never doubles it.
///
/// # Errors
///
/// [`RecoveryError::Database`].
pub async fn schedule_export(db: &mut PgConnection, now: Timestamp) -> Result<(), RecoveryError> {
    let run_at = next_export_at(now);
    let mut task = NewTask::new(EXPORT_KIND, json!({}), run_at);
    task.dedupe_key = Some(format!("{EXPORT_KIND}:{}", run_at.as_second() / DAY_SECS));
    enqueue(db, &task)
        .await
        .map(|_| ())
        .map_err(|_| RecoveryError::Database)
}

/// OPS-013, PRIV-018, PRIV-029: one nightly run with the `pg_dump` on this process's `PATH`.
async fn run_export<S: StorageAdapter>(
    pool: &PgPool,
    parts: (&S, &SecretString, &dyn Clock),
    export: &Result<ExportSettings, RecoveryError>,
    run: (i64, Duration),
) -> Result<(), HandlerError> {
    let search = std::env::var_os("PATH").unwrap_or_default();
    run_export_on(pool, parts, export, run, search).await
}

/// OPS-013, PRIV-018, PRIV-029: one nightly run with the `pg_dump` found on `search`:
/// queue the next, export within `deadline` (past it the dump is killed and the run is a
/// `timeout` failure), record the result (a failure alerts once a day).
pub(crate) async fn run_export_on<S: StorageAdapter>(
    pool: &PgPool,
    parts: (&S, &SecretString, &dyn Clock),
    export: &Result<ExportSettings, RecoveryError>,
    (task, deadline): (i64, Duration),
    search: OsString,
) -> Result<(), HandlerError> {
    let (store, secret, clock) = parts;
    let started = clock.now();
    let mut conn = pool.acquire().await.map_err(|_| HandlerError("database"))?;
    schedule_export(&mut conn, started)
        .await
        .map_err(|e| HandlerError(e.code()))?;
    drop(conn);
    let name = format!(
        "{EXPORT_PREFIX}/{}/{task}.age",
        started.strftime("%Y-%m-%d")
    );
    let once = export_once(pool, (store, secret), export, (name, search));
    let result = tokio::time::timeout(deadline, once)
        .await
        .unwrap_or(Err(RecoveryError::Timeout));
    let finished = clock.now().max(started);
    record(pool, (started, finished), &result)
        .await
        .map_err(|e| HandlerError(e.code()))?;
    result.map(|_| ()).map_err(|e| HandlerError(e.code()))
}

/// OPS-013, PRIV-024: registers [`EXPORT_KIND`] (always) over `store`, deriving
/// each upload's idempotency key from `secret`, timed by `clock`.
///
/// # Errors
///
/// In test and live, [`RecoveryError::Settings`] when `LAFTLY_EXPORT_RECIPIENT` or
/// `LAFTLY_BACKUP_DATABASE_URL` is missing or invalid, which stops the worker's start-up; in dev
/// and CI the handler is registered and each run fails closed instead.
pub fn register_export<S>(
    registry: &mut Registry,
    settings: &Settings,
    (store, secret, clock): (Arc<S>, SecretString, Arc<dyn Clock>),
) -> Result<(), RecoveryError>
where
    S: StorageAdapter + Send + Sync + 'static,
{
    let export = ExportSettings::from_settings(settings);
    if let Err(e) = &export
        && matches!(
            settings.environment(),
            Environment::Test | Environment::Live
        )
    {
        return Err(e.clone());
    }
    let export = Arc::new(export);
    registry.register(EXPORT_KIND, move |pool, task| {
        let (store, secret) = (Arc::clone(&store), secret.clone());
        let (clock, export) = (Arc::clone(&clock), Arc::clone(&export));
        let run = (task.id, EXPORT_DEADLINE);
        async move { run_export(&pool, (&*store, &secret, &*clock), &export, run).await }
    });
    Ok(())
}

#[cfg(test)]
#[expect(deprecated, reason = "PRIV-024 keeps the offline X25519 recovery key")]
mod tests;
