//! The owner, the binary and the stored rows for the tests of the owner's server commands
//! (`new_recovery_codes_command.rs`, `reset_owner_password_command.rs`; D-7686, D-7687). Everything is
//! fake; no code the binary prints is printed.

use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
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
pub const PASSWORD: &str = "fake paper code owner pass phrase";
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
pub fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// `server <name>` over the database at `url`, with piped input and errors and standard output to `out`.
pub fn command(name: &str, url: &str, out: Stdio) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_server"));
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("LAFTLY_APP_ENV", "ci")
        .env("LAFTLY_DATABASE_URL", url)
        .env("LAFTLY_MIGRATION_DATABASE_URL", url)
        .arg(name)
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(Stdio::piped());
    command
}

/// Runs `command` with `lines` on its input;
/// killed after 30 seconds.
pub fn run(mut command: Command, lines: &[&str]) -> Output {
    let mut child = command.spawn().expect("server binary");
    let mut stdin = child.stdin.take().expect("stdin");
    for line in lines {
        // A run that already refused has closed its input.
        let _ = writeln!(stdin, "{line}");
    }
    drop(stdin);
    let began = Instant::now();
    while child.try_wait().expect("wait").is_none() {
        if began.elapsed() > Duration::from_secs(30) {
            child.kill().expect("kill");
            panic!("the command did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().expect("output")
}

/// Column `v` of every row of `sql`, through `query_to_xml` as `bootstrap_owner_command.rs` does
/// (SEC-029).
pub async fn values(pool: &PgPool, sql: &str) -> Vec<String> {
    let read = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/table/row/v/text()', query_to_xml($1::text, false, false, '')))::text[], '{}') AS "v!""#,
        sql
    );
    read.fetch_one(pool).await.expect("rows")
}

/// A new authenticator started for `owner`: its challenge, its key and its code at `now`.
async fn started(
    db: &mut PgConnection,
    owner: &OwnerPrincipal,
    now: Timestamp,
) -> (Uuid, Vec<u8>, String) {
    let new = start_owner_totp(db, owner, (&auth(), ROUTE), now).await;
    let page = new_authenticator_page("fake-csrf", &new.expect("key"), false).expect("page");
    let part = |start: &str, end: &str| {
        let rest = page.split_once(start).expect("start").1;
        rest.split_once(end).expect("end").0.replace(' ', "")
    };
    let key = Secret::try_from_base32(part("<p id=\"new-key\">", "</p>")).expect("base32");
    let id = part("name=\"challenge\" value=\"", "\"");
    let key = key.as_bytes().to_vec();
    let code = totp_code(&key, now);
    (id.parse().expect("ID"), key, code)
}

/// The owner made at `now`, signed in; with a second authenticator when `second`. His paper codes and
/// the first authenticator's key.
pub async fn owner(db: &mut PgConnection, second: bool) -> (Vec<String>, Vec<u8>) {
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
        let (id, _, code) = started(db, &owner, now).await;
        let done = confirm_owner_totp(db, &owner, (&auth, id, &code, ROUTE), now).await;
        assert_eq!(done, Ok(()));
    }
    let codes = made.recovery_codes.iter();
    let codes = codes.map(|c| c.expose_secret().to_owned()).collect();
    (codes, first.as_bytes().to_vec())
}

/// A method added with the first two of `codes`, which waits a day; its key.
pub async fn waiting(db: &mut PgConnection, codes: &[String]) -> Vec<u8> {
    let now = Timestamp::now();
    let signing = (PASSWORD, SecondFactor::RecoveryCode(&codes[0]));
    let auth = auth();
    let jar = owner_sign_in(db, CookieJar::new(), signing, &auth, now).await;
    let paper = owner_principal(db, &jar.expect("signed in"), now).await;
    let paper = paper.expect("read").expect("owner");
    let (id, key, code) = started(db, &paper, now).await;
    let proof = (
        &auth,
        id,
        NewMethod::Authenticator(&code),
        codes[1].as_str(),
        ROUTE,
    );
    let added = recover_with_method(db, &paper, proof, now).await;
    assert!(matches!(added, Ok(FactorNote::Waiting)), "{added:?}");
    key
}

/// Whether `password` and `factor` sign the owner in at `at`.
pub async fn signs_in(
    db: &mut PgConnection,
    password: &str,
    factor: SecondFactor<'_>,
    at: Timestamp,
) -> bool {
    let jar = owner_sign_in(db, CookieJar::new(), (password, factor), &auth(), at).await;
    jar.is_ok()
}

/// `server <name>` over `pool`'s database, its output kept.
pub fn on(name: &str, pool: &PgPool) -> Command {
    command(name, &url(pool), Stdio::piped())
}

/// The URL of `pool`'s database.
pub fn url(pool: &PgPool) -> String {
    pool.connect_options().to_url_lossy().to_string()
}
