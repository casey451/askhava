//! LIC-001, SEC-004, SEC-014: observe the catalog and scheduled work of the real binaries on
//! fresh test databases. CI settings, local storage and fake values only.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use laftly_catalog::api::enabled_categories;
use laftly_core::api::{MIGRATOR, RATE_LIMIT_PRUNE_KIND, has_live_task};
use laftly_portals::api::SESSION_SWEEP_KIND;
use sqlx::{ConnectOptions, PgPool};

const SERVER: &str = env!("CARGO_BIN_EXE_server");
const WAIT: Duration = Duration::from_secs(30);

/// Reap a process even when an assertion fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command(program: &str, pool: &PgPool) -> Command {
    let url = pool.connect_options().to_url_lossy().to_string();
    let storage = env!("CARGO_TARGET_TMPDIR");
    let mut cmd = Command::new(program);
    cmd.env_clear()
        .env("LAFTLY_APP_ENV", "ci")
        .env("LAFTLY_DATABASE_URL", &url)
        .env("LAFTLY_MIGRATION_DATABASE_URL", &url)
        .env("LAFTLY_STORAGE_BASE_URL", format!("file://{storage}"))
        .env(
            "LAFTLY_ID_SECRET",
            "test-only-startup-id-secret-not-a-real-key",
        )
        .env(
            "LAFTLY_TEST_CONTROL_SECRET",
            "test-only-startup-clock-secret-not-a-real-key",
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// Wait for a response, not just a bound port. The server binds before loading the catalog.
fn first_response(port: u16) -> std::io::Result<String> {
    let mut socket = TcpStream::connect(("127.0.0.1", port))?;
    socket.set_read_timeout(Some(WAIT))?;
    socket.write_all(b"GET /services HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line)?;
    Ok(line)
}

/// TD-LIC-31: migrations leave the catalog empty. The first served request sees a loaded catalog.
#[sqlx::test(migrator = "MIGRATOR")]
async fn the_web_path_stores_the_catalog_before_serving(pool: PgPool) {
    let migrated = command(SERVER, &pool)
        .arg("migrate")
        .status()
        .expect("migrate");
    assert!(migrated.success());
    let mut db = pool.acquire().await.expect("catalog connection");
    assert!(
        enabled_categories(&mut db)
            .await
            .expect("catalog")
            .is_empty()
    );
    let port = TcpListener::bind(("127.0.0.1", 0))
        .expect("port")
        .local_addr()
        .expect("address")
        .port();
    let mut web = Running(
        command(SERVER, &pool)
            .env("PORT", port.to_string())
            .spawn()
            .expect("web"),
    );
    let reply = tokio::time::timeout(WAIT, async {
        loop {
            assert!(
                web.0.try_wait().expect("web status").is_none(),
                "web exited before serving"
            );
            if let Ok(line) = first_response(port) {
                break line;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("web startup");
    assert!(reply.starts_with("HTTP/1.1 200 "), "{reply}");
    assert!(
        !enabled_categories(&mut db)
            .await
            .expect("catalog")
            .is_empty()
    );
}

/// TD-SEC-54, TD-SEC-58: the worker starts both daily chains without a test scheduling them.
#[sqlx::test(migrator = "MIGRATOR")]
async fn worker_starts_both_cleanup_tasks(pool: PgPool) {
    let mut db = pool.acquire().await.expect("task connection");
    let mut worker = Running(
        command(env!("CARGO_BIN_EXE_worker"), &pool)
            .spawn()
            .expect("worker"),
    );
    tokio::time::timeout(WAIT, async {
        loop {
            assert!(
                worker.0.try_wait().expect("worker status").is_none(),
                "worker exited before scheduling"
            );
            if has_live_task(&mut db, SESSION_SWEEP_KIND)
                .await
                .expect("session sweep")
                && has_live_task(&mut db, RATE_LIMIT_PRUNE_KIND)
                    .await
                    .expect("rate limit prune")
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("worker startup");
}
