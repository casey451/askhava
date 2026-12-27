//! `server bootstrap-owner` as the operator runs it: the binary itself, its output and its terminal.
//! Requirements: SEC-044, SEC-007. Decisions: D-1918, D-7664.
//!
//! Proves that a run whose secrets could not be written stores no owner and no audit row, so the next
//! run works (L-1493), and that stopping it at the password prompt puts the terminal's echo back
//! (L-1495). The owner, token and pass phrase are fake; no secret the binary prints is printed here.

use std::fs::File;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laftly_core::api::MIGRATOR;
use sqlx::{ConnectOptions, PgPool};

const SERVER: &str = env!("CARGO_BIN_EXE_server");
const TOKEN: &str = "fake-bootstrap-token-0123456789abcdef";
const PASSWORD: &str = "fake bootstrap owner pass phrase";

/// `program` with nothing of this process's environment but `PATH`, and the command's settings for
/// the database at `url`.
fn with_settings(program: &str, url: &str) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("LAFTLY_APP_ENV", "ci")
        .env("LAFTLY_DATABASE_URL", url)
        .env("LAFTLY_MIGRATION_DATABASE_URL", url)
        .env("LAFTLY_OWNER_BOOTSTRAP_TOKEN", TOKEN)
        .env("VAULT_KEY", format!("1:{}", STANDARD.encode([1; 32])))
        .env("VAULT_INDEX_KEY", format!("1:{}", STANDARD.encode([2; 32])));
    command
}

/// Runs the command on `pool`'s database with the pass phrase on a pipe and standard output to `out`;
/// killed after 30 seconds.
fn bootstrap(pool: &PgPool, out: Stdio) -> Output {
    let url = pool.connect_options().to_url_lossy().to_string();
    let mut child = with_settings(SERVER, &url)
        .arg("bootstrap-owner")
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(Stdio::piped())
        .spawn()
        .expect("server binary");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{PASSWORD}").expect("pass phrase");
    let began = Instant::now();
    while child.try_wait().expect("wait").is_none() {
        if began.elapsed() > Duration::from_secs(30) {
            child.kill().expect("kill");
            panic!("bootstrap-owner did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().expect("output")
}

/// How many owners and how many "owner created" audit rows are stored, read through `query_to_xml`
/// as `rotate_keys_command.rs` does: `server` names no other schema in a query macro (SEC-029).
async fn stored(pool: &PgPool) -> [usize; 2] {
    let mut counts = [0, 0];
    for (count, sql) in counts.iter_mut().zip([
        "SELECT id AS v FROM portals.owner",
        "SELECT id AS v FROM ops.audit_log WHERE action = 'portals.owner_bootstrapped'",
    ]) {
        let read = sqlx::query_scalar!(
            r#"SELECT coalesce((xpath('/table/row/v/text()', query_to_xml($1::text, false, false, '')))::text[], '{}') AS "v!""#,
            sql
        );
        *count = read.fetch_one(pool).await.expect("rows").len();
    }
    counts
}

/// SEC-044 (L-1493): with standard output full or discarded (a closed one is opened on `/dev/null`),
/// the run fails and stores neither the owner nor the audit row; the next run shows the secret and the codes and stores one of each; a third is refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1493_a_run_that_could_not_show_the_secrets_can_be_repeated(pool: PgPool) {
    let full = File::options().write(true).open("/dev/full");
    for lost in [full.expect("/dev/full").into(), Stdio::null()] {
        let failed = bootstrap(&pool, lost);
        assert!(!failed.status.success(), "the write failed");
        assert_eq!(stored(&pool).await, [0, 0]);
        let said = String::from_utf8_lossy(&failed.stderr);
        assert!(said.contains("no owner was created"), "the reason is given");
        assert!(!said.contains("Authenticator secret"), "no secret there");
    }
    let shown = bootstrap(&pool, Stdio::piped());
    // LIC-001: even successful owner setup must leave the catalog load to the web process.
    let mut db = pool.acquire().await.expect("catalog connection");
    assert!(
        laftly_catalog::api::enabled_categories(&mut db)
            .await
            .expect("catalog")
            .is_empty()
    );
    drop(db);
    assert!(shown.status.success(), "the second run works");
    let text = String::from_utf8_lossy(&shown.stdout);
    let codes = text
        .lines()
        .filter(|l| l.len() == 20 && l.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(text.contains("Authenticator secret: ") && codes.count() == 10);
    assert_eq!(text.lines().last(), Some("Owner created."));
    assert_eq!(stored(&pool).await, [1, 1]);
    let again = bootstrap(&pool, Stdio::piped());
    assert!(!again.status.success(), "one owner only");
    assert!(!String::from_utf8_lossy(&again.stdout).contains("Authenticator"));
    assert_eq!(stored(&pool).await, [1, 1]);
}

/// Runs the binary on a terminal of its own, waits until the prompt hides the typing, stops it with
/// Ctrl-C or SIGTERM and says what was left behind; every wait ends after 20 seconds.
const AT_THE_PROMPT: &str = r#"
import fcntl, os, pty, signal, subprocess, sys, termios, time
server, how = sys.argv[1:]
keyboard, screen = pty.openpty()
def own_terminal():
    os.setsid()
    fcntl.ioctl(0, termios.TIOCSCTTY, 0)
child = subprocess.Popen([server, "bootstrap-owner"], stdin=screen, stdout=screen, stderr=screen,
                         preexec_fn=own_terminal)
def shows_typing():
    return bool(termios.tcgetattr(screen)[3] & termios.ECHO)
def until(done, what):
    end = time.monotonic() + 20
    while not done():
        if time.monotonic() > end:
            child.kill()
            sys.exit("never " + what)
        time.sleep(0.01)
until(lambda: not shows_typing(), "hid the typing")
if how == "ctrl-c":
    os.write(keyboard, b"\x03")
else:
    child.send_signal(signal.SIGTERM)
until(lambda: child.poll() is not None, "stopped")
if not shows_typing():
    sys.exit("the terminal was left silent")
if child.returncode == 0:
    sys.exit("a stopped run answered success")
"#;

/// SEC-044 (L-1495): stopped at the password prompt, the command ends with an error and the terminal
/// shows typing again. The database is never reached.
#[test]
fn l1495_a_stop_at_the_prompt_gives_the_terminal_its_echo_back() {
    for how in ["ctrl-c", "sigterm"] {
        let run = with_settings("python3", "postgres://fake@localhost/fake")
            .args(["-c", AT_THE_PROMPT, SERVER, how])
            .output()
            .expect("python3");
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(run.status.success(), "{how}: {said}");
    }
}
