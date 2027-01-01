//! TD-PRIV-09 (export half), TD-PRIV-14, TD-OPS-19 (export half) and the backup-role dump
//! (PRIV-018, PRIV-024, PRIV-029, OPS-013, OPS-051). Fake data only.

use std::str::FromStr;

use laftly_adapters::api::LocalStorage;
use laftly_core::api::{SettingsError, SystemClock};
use laftly_ops::api::latest_audit;

use super::*;
use crate::models::parse_recipient;

fn pairs(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/x"),
    ]
    .iter()
    .chain(extra)
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("t109-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes an executable script through a child shell, so this process never holds a write
/// descriptor a concurrent fork could inherit (ETXTBSY on exec).
fn write_script(path: &Path, text: &str) {
    let status = std::process::Command::new("/bin/sh")
        .args(["-c", r#"printf %s "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .arg(text)
        .status()
        .unwrap();
    assert!(status.success(), "writing {} failed", path.display());
}

/// A fake binary printing `version` to `--version`.
fn fake_tool(dir: &Path, name: &str, version: &str) {
    let text = format!("#!/bin/sh\necho '{name} (PostgreSQL) {version}'\n");
    write_script(&dir.join(name), &text);
}

/// A thread body spawning `/bin/true` in a loop until `stop` is set.
fn fork_until(stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> impl FnOnce() {
    move || {
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            std::process::Command::new("/bin/true").status().unwrap();
        }
    }
}

#[test]
fn scripts_written_while_other_threads_fork_always_run() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let forkers: Vec<_> = (0..4)
        .map(|_| std::thread::spawn(fork_until(std::sync::Arc::clone(&stop))))
        .collect();
    let path = scratch("race").join("script");
    let ran = (0..200).all(|round| {
        write_script(&path, &format!("#!/bin/sh\nexit 0\n# {round}\n"));
        std::process::Command::new(&path)
            .status()
            .is_ok_and(|s| s.success())
    });
    stop.store(true, Ordering::Relaxed);
    for forker in forkers {
        forker.join().unwrap();
    }
    assert!(ran);
}

#[test]
fn the_path_helper_takes_only_postgresql_16_and_names_what_it_searched() {
    let (newer, older) = (scratch("pg18"), scratch("pg16"));
    fake_tool(&newer, "pg_dump", "18.1 (Ubuntu 18.1-1)");
    fake_tool(&older, "pg_dump", "16.15 (Ubuntu 16.15-1.pgdg24.04+2)");
    let both = std::env::join_paths([&newer, &older]).unwrap();
    let found = pg_tool_on("pg_dump", &both).unwrap();
    assert_eq!((found.path, found.major), (older.join("pg_dump"), 16));
    let only_newer = newer.clone().into_os_string();
    let err = pg_tool_on("pg_dump", &only_newer).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("pg_dump") && message.contains(newer.to_str().unwrap()));
    assert_eq!(err.code(), "tool_missing");
    assert_eq!(parse_major("psql (PostgreSQL) 16.2"), Some(16));
    assert_eq!(parse_major("no version"), None);
}

#[test]
fn td_priv_09_the_recipient_is_x25519_only_and_no_private_key_is_a_setting() {
    let public = age::x25519::Identity::generate().to_public().to_string();
    let ok = Settings::from_pairs(pairs(&[("LAFTLY_EXPORT_RECIPIENT", &public)])).unwrap();
    assert_eq!(ok.export_recipient(), Ok(public.as_str()));
    assert!(parse_recipient(&public).is_ok());
    let ssh = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFakeFakeFakeFakeFakeFakeFakeFakeFakeFake t@example.test";
    for bad in [ssh, "correct horse battery staple", "AGE-SECRET-KEY-1FAKE"] {
        let refused = Settings::from_pairs(pairs(&[("LAFTLY_EXPORT_RECIPIENT", bad)]));
        assert_eq!(
            refused.unwrap_err(),
            SettingsError::Invalid("LAFTLY_EXPORT_RECIPIENT")
        );
        assert!(parse_recipient(bad).is_err());
    }
    for key in [
        "LAFTLY_EXPORT_IDENTITY",
        "LAFTLY_EXPORT_PASSPHRASE",
        "LAFTLY_EXPORT_PRIVATE_KEY",
        "LAFTLY_EXPORT_KEY",
        "LAFTLY_BACKUP_IDENTITY",
        "LAFTLY_AGE_IDENTITY",
    ] {
        let refused = Settings::from_pairs(pairs(&[(key, "x")])).unwrap_err();
        assert_eq!(
            refused,
            SettingsError::Unknown(key.to_owned()),
            "{key} must not be a setting"
        );
    }
    let missing = Settings::from_pairs(pairs(&[])).unwrap();
    let err = ExportSettings::from_settings(&missing).unwrap_err();
    assert_eq!(err, RecoveryError::Settings("LAFTLY_EXPORT_RECIPIENT"));
}

#[test]
fn td_priv_14_an_export_is_unreadable_without_the_offline_key() {
    let (own, other) = (
        age::x25519::Identity::generate(),
        age::x25519::Identity::generate(),
    );
    let plain = b"PGDMP fake dump of a fake row: Pat Example".repeat(64);
    let sealed = encrypt_stream(&plain[..], &own.to_public()).unwrap();
    assert!(sealed.starts_with(b"age-encryption.org/v1"));
    assert!(!sealed.windows(11).any(|w| w == b"Pat Example"));
    assert_eq!(age::decrypt(&own, &sealed).unwrap(), plain);
    assert!(age::decrypt(&other, &sealed).is_err());
}

#[test]
fn the_password_leaves_the_url_and_the_export_runs_nightly() {
    let url = SecretString::from("postgres://laftly_backup:f%40ke@localhost:5432/db");
    let (bare, password) = split_password(&url).unwrap();
    assert_eq!(
        (bare.as_str(), password.as_deref()),
        ("postgres://laftly_backup@localhost:5432/db", Some("f@ke"))
    );
    assert!(split_password(&SecretString::from("https://x/y")).is_err());
    assert_eq!(percent_decode("%zz"), None);
    let at = |t: &str| Timestamp::from_str(t).unwrap();
    assert_eq!(
        next_export_at(at("2026-11-19T09:59:59Z")),
        at("2026-11-19T10:00:00Z")
    );
    assert_eq!(
        next_export_at(at("2026-11-19T10:00:00Z")),
        at("2026-11-20T10:00:00Z")
    );
}

/// The superuser URL with `user`, `password` and `database` swapped in.
fn url_for(database: &str, login: Option<(&str, &str)>) -> SecretString {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL for #[sqlx::test]");
    let mut url = reqwest::Url::parse(&base).unwrap();
    url.set_path(database);
    if let Some((user, password)) = login {
        url.set_username(user).unwrap();
        url.set_password(Some(password)).unwrap();
    }
    SecretString::from(String::from(url))
}

/// OPS-051: runs `scripts/bootstrap_roles.sql` as the superuser, `laftly_backup` with
/// a fake password, and returns that URL.
async fn bootstrap_backup_role(pool: &PgPool) -> SecretString {
    let db = current_db(pool).await;
    let fake: String = sqlx::query_scalar!(r#"SELECT gen_random_uuid()::text AS "p!""#)
        .fetch_one(pool)
        .await
        .unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bootstrap_roles.sql");
    let (admin, password) = split_password(&url_for(&db, None)).unwrap();
    let psql = pg_tool("psql").unwrap();
    let mut cmd = Command::new(psql.path);
    cmd.args(["-q", "-v", "ON_ERROR_STOP=1", "-f"])
        .arg(script)
        .arg(admin);
    cmd.env_remove("LAFTLY_APP_PASSWORD")
        .env_remove("LAFTLY_MIGRATOR_PASSWORD");
    cmd.env("LAFTLY_BACKUP_PASSWORD", &fake)
        .env("PGPASSWORD", password.unwrap_or_default());
    assert!(
        cmd.status().unwrap().success(),
        "bootstrap_roles.sql failed"
    );
    url_for(&db, Some(("laftly_backup", &fake)))
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_19_the_backup_role_dumps_what_the_app_role_cannot(pool: PgPool) {
    let backup_url = bootstrap_backup_role(&pool).await;
    let role = sqlx::query!(r#"SELECT rolinherit AS "inherit!", rolconnlimit AS "limit!", rolconfig::text AS "config!" FROM pg_roles WHERE rolname = 'laftly_backup'"#)
        .fetch_one(&pool).await.unwrap();
    assert!(
        !role.inherit && role.limit == 2,
        "NOINHERIT, CONNECTION LIMIT 2"
    );
    for setting in [
        "default_transaction_read_only=on",
        "statement_timeout=4h",
        "idle_in_transaction_session_timeout=60s",
    ] {
        assert!(role.config.contains(setting), "{setting}");
    }
    let members: Vec<String> = sqlx::query_scalar!(
        r#"SELECT m.rolname || '>' || g.rolname AS "m!" FROM pg_auth_members a JOIN pg_roles m ON m.oid = a.member JOIN pg_roles g ON g.oid = a.roleid WHERE g.rolname IN ('pg_read_all_data', 'laftly_backup')"#
    ).fetch_all(&pool).await.unwrap();
    assert_eq!(members, ["laftly_backup>pg_read_all_data"]);
    let owned: i64 = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM pg_class c JOIN pg_roles r ON r.oid = c.relowner WHERE r.rolname = 'laftly_backup'"#).fetch_one(&pool).await.unwrap();
    assert_eq!(owned, 0);
    let tool = pg_tool("pg_dump").unwrap();
    check_server_major(&pool, &tool).await.unwrap();
    let mut as_app = dump_command(&tool, &url_for(&current_db(&pool).await, None)).unwrap();
    let app_dump = as_app
        .arg("--role=laftly_app")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(
        !app_dump.success(),
        "a dump as laftly_app fails on the sequences"
    );
    export_and_read_back(&pool, backup_url).await;
}

async fn current_db(pool: &PgPool) -> String {
    sqlx::query_scalar!(r#"SELECT current_database() AS "d!""#)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// TD-PRIV-09, TD-OPS-19: one run stores an `age` file only the test's identity opens, and
/// records it as a check row and the audit entry the health page reads.
async fn export_and_read_back(pool: &PgPool, backup_url: SecretString) {
    let (own, other) = (
        age::x25519::Identity::generate(),
        age::x25519::Identity::generate(),
    );
    let dir = scratch("store");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let export = Ok(ExportSettings {
        recipient: own.to_public(),
        backup_url,
    });
    let secret = SecretString::from("fake-id-secret-for-tests-only-000000");
    run_export(
        pool,
        (&store, &secret, &SystemClock),
        &export,
        (7, EXPORT_DEADLINE),
    )
    .await
    .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let entry = latest_audit(&mut conn, BACKUP_EXPORTED_ACTION)
        .await
        .unwrap()
        .unwrap();
    let row = sqlx::query!(r#"SELECT ok, object_name AS "name!", object_bytes AS "bytes!", object_sha256 AS "sha!" FROM recovery.backup_check WHERE id = $1"#, entry.subject_id)
        .fetch_one(&mut *conn).await.unwrap();
    let sealed = store.read_object(&row.name).await.unwrap();
    assert!(row.ok && row.name.starts_with("exports/") && row.name.ends_with("/7.age"));
    assert_eq!(
        (row.bytes, row.sha),
        (
            i64::try_from(sealed.len()).unwrap(),
            Sha256::digest(&sealed).to_vec()
        )
    );
    assert!(age::decrypt(&own, &sealed).unwrap().starts_with(b"PGDMP"));
    assert!(age::decrypt(&other, &sealed).is_err());
    a_run_past_its_deadline_is_recorded(pool, (&store, &secret), &export).await;
    a_failed_run_is_recorded_and_the_next_night_queued_once(pool, &store, &secret).await;
}

/// OPS-013: a run without its settings fails closed, is recorded as a failure, and every run
/// queued the same next night once.
async fn a_failed_run_is_recorded_and_the_next_night_queued_once(
    pool: &PgPool,
    store: &LocalStorage,
    secret: &SecretString,
) {
    let missing = Err(RecoveryError::Settings("LAFTLY_EXPORT_RECIPIENT"));
    let failed = run_export(
        pool,
        (store, secret, &SystemClock),
        &missing,
        (8, EXPORT_DEADLINE),
    )
    .await;
    assert_eq!(failed, Err(HandlerError("settings")));
    let mut conn = pool.acquire().await.unwrap();
    let entry = latest_audit(&mut conn, BACKUP_EXPORT_FAILED_ACTION)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(entry.subject_kind, "recovery.backup_check");
    let next = NewTask::new(EXPORT_KIND, json!({}), next_export_at(Timestamp::now()));
    let mut again = next.clone();
    again.dedupe_key = Some(format!(
        "{EXPORT_KIND}:{}",
        next.run_at.as_second() / DAY_SECS
    ));
    let prefix = format!("{EXPORT_KIND}:");
    assert!(
        laftly_core::api::unfinished(&mut conn, EXPORT_KIND, &prefix)
            .await
            .unwrap()
    );
    let doubled = enqueue(&mut conn, &again).await.unwrap();
    assert_eq!(doubled, None, "both runs queued the same next night once");
}

/// OPS-013: a run past its deadline is dropped and still recorded as a `timeout` failure.
async fn a_run_past_its_deadline_is_recorded(
    pool: &PgPool,
    (store, secret): (&LocalStorage, &SecretString),
    export: &Result<ExportSettings, RecoveryError>,
) {
    let run = (9, Duration::ZERO);
    let late = run_export(pool, (store, secret, &SystemClock), export, run).await;
    assert_eq!(late, Err(HandlerError("timeout")));
    let mut conn = pool.acquire().await.unwrap();
    let entry = latest_audit(&mut conn, BACKUP_EXPORT_FAILED_ACTION)
        .await
        .unwrap()
        .unwrap();
    let failure = sqlx::query_scalar!(
        "SELECT failure FROM recovery.backup_check WHERE id = $1",
        entry.subject_id
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(failure.as_deref(), Some("timeout"));
}

/// A fake `pg_dump` running `body`, and export settings to a fresh fake recipient.
fn fake_dump(dir: &Path, body: &str) -> (PgTool, ExportSettings, age::x25519::Identity) {
    let path = dir.join("pg_dump");
    write_script(&path, &format!("#!/bin/sh\n{body}\n"));
    let own = age::x25519::Identity::generate();
    let export = ExportSettings {
        recipient: own.to_public(),
        backup_url: SecretString::from("postgres://fake_user:fake-pw@localhost/fake_db"),
    };
    (PgTool { path, major: 16 }, export, own)
}

#[tokio::test]
async fn the_dump_sees_only_path_and_its_password() {
    let (tool, export, own) = fake_dump(&scratch("env"), "env");
    let sealed = dump_encrypted(&tool, export).await.unwrap();
    let plain = String::from_utf8(age::decrypt(&own, &sealed).unwrap()).unwrap();
    assert!(plain.lines().any(|l| l == "PGPASSWORD=fake-pw"));
    let names: Vec<&str> = plain.lines().filter_map(|l| l.split('=').next()).collect();
    let shell_own = ["PATH", "PGPASSWORD", "PWD", "OLDPWD", "SHLVL", "_"];
    for name in names {
        assert!(shell_own.contains(&name), "{name} reached pg_dump");
    }
}

#[tokio::test]
async fn a_dump_dropped_at_its_deadline_is_killed() {
    let dir = scratch("slow");
    let pid_file = dir.join("pid");
    let body = format!("echo $$ > {}\nexec sleep 30", pid_file.display());
    let (tool, export, _) = fake_dump(&dir, &body);
    let started = std::time::Instant::now();
    let late = tokio::time::timeout(Duration::from_millis(500), dump_encrypted(&tool, export));
    assert!(late.await.is_err(), "the slow dump passed its deadline");
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    assert!(
        !Path::new("/proc").join(pid.trim()).exists(),
        "pg_dump {pid} still runs"
    );
    assert!(started.elapsed() < Duration::from_secs(5));
}
