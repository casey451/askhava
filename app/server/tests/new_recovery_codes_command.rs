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
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::MIGRATOR;
use laftly_portals::api::{
    CookieJar, FactorNote, NewMethod, OwnerAuth, OwnerPrincipal, SecondFactor, bootstrap_owner,
    confirm_owner_totp, new_authenticator_page, owner_principal, owner_sign_in,
    recover_with_method, start_owner_totp,
};
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{ConnectOptions, PgConnection, PgPool};
use totp_rs::Secret;

const TOKEN: &str = "fake-bootstrap-token-0123456789abcdef";
const PASSWORD: &str = "fake paper code owner pass phrase";
const ROUTE: &str = "/owner/security";

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(1), &key(2), &url).expect("vault")
}

fn auth() -> OwnerAuth {
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test").expect("party");
    auth.with_vault(Some(Arc::new(vault())))
}

/// RFC 6238's 6-digit SHA-1 code for `secret` at `at`.
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// The command over the database at `url`, with piped input and errors and standard output to `out`.
fn command(url: &str, out: Stdio) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_server"));
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("LAFTLY_APP_ENV", "ci")
        .env("LAFTLY_DATABASE_URL", url)
        .env("LAFTLY_MIGRATION_DATABASE_URL", url)
        .arg("new-recovery-codes")
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(Stdio::piped());
    command
}

/// Runs the command on `pool`'s database with `password` on a pipe and standard output to `out`;
/// killed after 30 seconds.
fn run(pool: &PgPool, password: &str, out: Stdio) -> Output {
    let url = pool.connect_options().to_url_lossy().to_string();
    let mut child = command(&url, out).spawn().expect("server binary");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{password}").expect("pass phrase");
    let began = Instant::now();
    while child.try_wait().expect("wait").is_none() {
        if began.elapsed() > Duration::from_secs(30) {
            child.kill().expect("kill");
            panic!("new-recovery-codes did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().expect("output")
}

/// Column `v` of every row of `sql`, through `query_to_xml` as `bootstrap_owner_command.rs` does
/// (SEC-029).
async fn values(pool: &PgPool, sql: &str) -> Vec<String> {
    let read = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/table/row/v/text()', query_to_xml($1::text, false, false, '')))::text[], '{}') AS "v!""#,
        sql
    );
    read.fetch_one(pool).await.expect("rows")
}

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

/// A new authenticator started for `owner`: its challenge and its code at `now`.
async fn started(db: &mut PgConnection, owner: &OwnerPrincipal, now: Timestamp) -> (Uuid, String) {
    let new = start_owner_totp(db, owner, (&auth(), ROUTE), now).await;
    let page = new_authenticator_page("fake-csrf", &new.expect("key"), false).expect("page");
    let part = |start: &str, end: &str| {
        let rest = page.split_once(start).expect("start").1;
        rest.split_once(end).expect("end").0.replace(' ', "")
    };
    let key = Secret::try_from_base32(part("<p id=\"new-key\">", "</p>")).expect("base32");
    let id = part("name=\"challenge\" value=\"", "\"");
    (id.parse().expect("ID"), totp_code(key.as_bytes(), now))
}

/// The owner made at `now`, signed in; with a second authenticator when `second`. His codes.
async fn owner(db: &mut PgConnection, second: bool) -> Vec<String> {
    let now = Timestamp::now() - SignedDuration::from_mins(2);
    let made = bootstrap_owner(db, (Some(TOKEN), &vault()), PASSWORD, now).await;
    let made = made.expect("owner");
    let first = Secret::try_from_base32(made.totp_secret.expose_secret()).expect("base32");
    let code = totp_code(first.as_bytes(), now);
    let auth = auth();
    let signing = (PASSWORD, SecondFactor::Totp(&code));
    let jar = owner_sign_in(db, CookieJar::new(), signing, &auth, now).await;
    if second {
        let owner = owner_principal(db, &jar.expect("signed in"), now).await;
        let owner = owner.expect("read").expect("owner");
        let new = start_owner_totp(db, &owner, (&auth, ROUTE), now).await;
        let page = new_authenticator_page("fake-csrf", &new.expect("key"), false).expect("page");
        let part = |start: &str, end: &str| {
            let rest = page.split_once(start).expect("start").1;
            rest.split_once(end).expect("end").0.replace(' ', "")
        };
        let key = Secret::try_from_base32(part("<p id=\"new-key\">", "</p>")).expect("base32");
        let id = part("name=\"challenge\" value=\"", "\"")
            .parse()
            .expect("ID");
        let code = totp_code(key.as_bytes(), now);
        let done = confirm_owner_totp(db, &owner, (&auth, id, &code, ROUTE), now).await;
        assert_eq!(done, Ok(()));
    }
    let codes = made.recovery_codes.iter();
    codes.map(|c| c.expose_secret().to_owned()).collect()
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
    let old = owner(&mut db, true).await.swap_remove(0);
    let (before, counts) = stored(&pool).await;
    assert_eq!((before.len(), counts), (10, [1, 0, 0, 0]));
    let ran = run(&pool, PASSWORD, Stdio::piped());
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
        let signing = (PASSWORD, SecondFactor::RecoveryCode(code));
        let now = Timestamp::now();
        let jar = owner_sign_in(&mut db, CookieJar::new(), signing, &auth(), now).await;
        assert_eq!(jar.is_ok(), works);
    }
}

/// SEC-007, SEC-048, L-1493, D-7686: no owner, a wrong password, and codes that could not be shown
/// each fail with the reason and change nothing; with one method the codes come with a warning.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_run_leaves_the_old_codes(pool: PgPool) {
    let said = |out: &Output| String::from_utf8_lossy(&out.stderr).into_owned();
    let none = run(&pool, PASSWORD, Stdio::piped());
    assert!(!none.status.success() && said(&none).contains("there is no owner yet"));
    let mut db = pool.acquire().await.expect("db");
    owner(&mut db, false).await;
    let (codes, counts) = stored(&pool).await;
    assert_eq!(counts, [1, 0, 0, 0]);
    let wrong = run(&pool, "fake wrong pass phrase", Stdio::piped());
    assert!(!wrong.status.success() && said(&wrong).contains("the password is wrong"));
    assert!(printed(&wrong).is_empty());
    let full = File::options().write(true).open("/dev/full");
    for lost in [full.expect("/dev/full").into(), Stdio::null()] {
        let failed = run(&pool, PASSWORD, lost);
        assert!(!failed.status.success(), "the write failed");
        assert!(said(&failed).contains("the codes could not be shown"));
    }
    let kept = (codes, [1, 0, 0, 1]);
    assert_eq!(stored(&pool).await, kept, "one event, nothing changed");
    let ran = run(&pool, PASSWORD, Stdio::piped());
    assert!(ran.status.success());
    let text = String::from_utf8_lossy(&ran.stdout);
    assert!(text.contains("will not work until you add a second sign-in method"));
}

/// SEC-007, D-7680, D-7686: a method added with paper codes keeps waiting, and the run says so.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_waiting_method_is_kept_and_named(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let codes = owner(&mut db, true).await;
    let now = Timestamp::now();
    let signing = (PASSWORD, SecondFactor::RecoveryCode(&codes[0]));
    let auth = auth();
    let jar = owner_sign_in(&mut db, CookieJar::new(), signing, &auth, now).await;
    let paper = owner_principal(&mut db, &jar.expect("signed in"), now).await;
    let paper = paper.expect("read").expect("owner");
    let (id, code) = started(&mut db, &paper, now).await;
    let proof = (
        &auth,
        id,
        NewMethod::Authenticator(&code),
        codes[1].as_str(),
        ROUTE,
    );
    let added = recover_with_method(&mut db, &paper, proof, now).await;
    assert!(matches!(added, Ok(FactorNote::Waiting)), "{added:?}");
    let methods = "SELECT id AS v FROM portals.owner_factor ORDER BY id";
    let before = values(&pool, methods).await;
    assert_eq!(before.len(), 3, "two methods and the waiting one");
    let ran = run(&pool, PASSWORD, Stdio::piped());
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
    let mut child = command(&url, Stdio::piped()).spawn().expect("server");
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
