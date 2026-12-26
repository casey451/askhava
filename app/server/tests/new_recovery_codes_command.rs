//! `server new-recovery-codes` as the operator runs it: the binary itself and its output.
//! Requirements: SEC-005, SEC-007, SEC-048. Decisions: D-1917, D-7664, D-7686.
//!
//! Proves that the new paper codes work and the old ones stop, that every owner session ends with one
//! audit row and one alert, and that a wrong password, a missing owner or codes that could not be
//! shown change nothing. The owner and pass phrase are fake; no code the binary prints is printed.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::process::{Command, Output, Stdio};

use jiff::Timestamp;
use laftly_core::api::MIGRATOR;
use laftly_portals::api::SecondFactor;
use sqlx::PgPool;

#[path = "support/owner_command.rs"]
mod owner_command;
use owner_command::{PASSWORD, command, on, owner, run, signs_in, url, values, waiting};

const NAME: &str = "new-recovery-codes";

/// The stored code digests, and how many owner sessions, audit rows and alerts of the change, and
/// failed sign-in events there are.
async fn stored(pool: &PgPool) -> (BTreeSet<String>, [usize; 4]) {
    let mut all = Vec::new();
    for sql in [
        "SELECT encode(code_sha256, 'hex') AS v FROM portals.owner_recovery_code",
        "SELECT session_id AS v FROM portals.owner_session",
        "SELECT id AS v FROM ops.audit_log WHERE action = 'portals.owner_recovery_codes_replaced'",
        "SELECT id AS v FROM ops.alert WHERE kind = 'portals.owner_recovery_codes_replaced' AND severity = 'high'",
        "SELECT id AS v FROM portals.security_event WHERE kind = 'auth_failed'",
    ] {
        all.push(values(pool, sql).await);
    }
    let counts = [all[1].len(), all[2].len(), all[3].len(), all[4].len()];
    (all.swap_remove(0).into_iter().collect(), counts)
}

/// The codes a run printed.
fn printed(out: &Output) -> Vec<String> {
    let text = String::from_utf8_lossy(&out.stdout);
    let code = |l: &&str| l.len() == 20 && l.bytes().all(|b| b.is_ascii_hexdigit());
    text.lines().filter(code).map(str::to_owned).collect()
}

/// SEC-007, D-7686: ten new codes that work, the old ones gone, every session ended, one audit row
/// and one High alert; the last line says it is done.
#[sqlx::test(migrator = "MIGRATOR")]
async fn new_codes_replace_the_old_ones(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let old = owner(&mut db, true).await.0.swap_remove(0);
    let (before, counts) = stored(&pool).await;
    assert_eq!((before.len(), counts), (10, [1, 0, 0, 0]));
    let ran = run(on(NAME, &pool), &[PASSWORD]);
    assert!(ran.status.success(), "it works");
    let codes = printed(&ran);
    assert_eq!(codes.len(), 10);
    let text = String::from_utf8_lossy(&ran.stdout);
    let last = "Recovery codes replaced. You were signed out everywhere.";
    assert_eq!(text.lines().last(), Some(last));
    assert!(!text.contains("will not work until"), "two methods");
    let (after, counts) = stored(&pool).await;
    assert_eq!((after.len(), counts), (10, [0, 1, 1, 0]));
    assert!(before.is_disjoint(&after));
    for (code, works) in [(&old, false), (&codes[0], true), (&codes[0], false)] {
        let factor = SecondFactor::RecoveryCode(code);
        let signed = signs_in(&mut db, PASSWORD, factor, Timestamp::now()).await;
        assert_eq!(signed, works);
    }
}

/// SEC-007, SEC-048, L-1493, D-7686: no owner, a wrong password, and codes that could not be shown
/// each fail with the reason and change nothing; with one method the codes come with a warning.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_run_leaves_the_old_codes(pool: PgPool) {
    let said = |out: &Output| String::from_utf8_lossy(&out.stderr).into_owned();
    let none = run(on(NAME, &pool), &[PASSWORD]);
    assert!(!none.status.success() && said(&none).contains("there is no owner yet"));
    let mut db = pool.acquire().await.expect("db");
    owner(&mut db, false).await;
    let (codes, counts) = stored(&pool).await;
    assert_eq!(counts, [1, 0, 0, 0]);
    let wrong = run(on(NAME, &pool), &["fake wrong pass phrase"]);
    assert!(!wrong.status.success() && said(&wrong).contains("the password is wrong"));
    assert!(printed(&wrong).is_empty());
    let full = File::options().write(true).open("/dev/full");
    for lost in [full.expect("/dev/full").into(), Stdio::null()] {
        let failed = run(command(NAME, &url(&pool), lost), &[PASSWORD]);
        assert!(!failed.status.success(), "the write failed");
        assert!(said(&failed).contains("the codes could not be shown"));
    }
    let kept = (codes, [1, 0, 0, 1]);
    assert_eq!(stored(&pool).await, kept, "one event, nothing changed");
    let ran = run(on(NAME, &pool), &[PASSWORD]);
    assert!(ran.status.success());
    let text = String::from_utf8_lossy(&ran.stdout);
    assert!(text.contains("will not work until you add a second sign-in method"));
}

/// SEC-007, D-7680, D-7686: a method added with paper codes keeps waiting, and the run says so.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_waiting_method_is_kept_and_named(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (codes, _) = owner(&mut db, true).await;
    waiting(&mut db, &codes).await;
    let methods = "SELECT id AS v FROM portals.owner_factor ORDER BY id";
    let before = values(&pool, methods).await;
    assert_eq!(before.len(), 3, "two methods and the waiting one");
    let ran = run(on(NAME, &pool), &[PASSWORD]);
    assert!(ran.status.success());
    let text = String::from_utf8_lossy(&ran.stdout);
    assert!(text.contains("added with recovery codes is still waiting"));
    assert_eq!(values(&pool, methods).await, before, "the method stays");
}

/// L-1495, D-7686: SIGTERM ends a run whose database never answers, with a word on what it left.
#[test]
fn a_stop_ends_a_run_that_hangs() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let at = silent.local_addr().expect("address");
    let url = format!("postgres://fake@{at}/fake?sslmode=disable");
    let mut child = command(NAME, &url, Stdio::piped()).spawn().expect("server");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{PASSWORD}").expect("pass phrase");
    let (_open, _) = silent.accept().expect("the run connects");
    let kill = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    assert!(kill.expect("kill").success());
    let out = child.wait_with_output().expect("output");
    assert_eq!(out.status.code(), Some(1), "it ends itself");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("the new codes may not be stored"), "{said}");
}
