//! `server reset-owner-password` as the operator runs it: the binary itself and what it stores.
//! Requirements: SEC-005, SEC-007, SEC-043, SEC-048. Decisions: D-7680, D-7687.
//!
//! Proves that an authenticator code or an unused paper code sets a new password once, ends every
//! session and leaves one audit row and one alert, and that every refusal changes nothing. Fake data.

use std::process::Stdio;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::MIGRATOR;
use laftly_portals::api::SecondFactor;
use sqlx::PgPool;

#[path = "support/owner_command.rs"]
mod owner_command;
use owner_command::{PASSWORD, command, on, owner, run, signs_in, totp_code, url, values, waiting};

const NAME: &str = "reset-owner-password";
const NEW: &str = "another fake owner pass phrase";

/// The exit, output and errors of a run with `lines`, with the vault keys when `keys`.
fn reset(pool: &PgPool, lines: &[&str], keys: bool) -> (bool, String, String) {
    let mut command = on(NAME, pool);
    if keys {
        command
            .env("VAULT_KEY", format!("1:{}", STANDARD.encode([1; 32])))
            .env("VAULT_INDEX_KEY", format!("1:{}", STANDARD.encode([2; 32])));
    }
    let out = run(command, lines);
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.success(), text(&out.stdout), text(&out.stderr))
}

/// What a reset may change: the hash, the used codes and the methods, and how many sessions, audit
/// rows, alerts and failed sign-in events there are.
async fn stored(pool: &PgPool) -> (Vec<String>, [usize; 4]) {
    let mut kept = values(pool, "SELECT password_hash AS v FROM portals.owner").await;
    for sql in [
        "SELECT id AS v FROM portals.owner_factor ORDER BY id",
        "SELECT encode(code_sha256, 'hex') AS v FROM portals.owner_recovery_code WHERE used_at IS NOT NULL ORDER BY 1",
    ] {
        kept.extend(values(pool, sql).await);
    }
    let mut counts = [0; 4];
    for (count, sql) in counts.iter_mut().zip([
        "SELECT session_id AS v FROM portals.owner_session",
        "SELECT id AS v FROM ops.audit_log WHERE action = 'portals.owner_password_reset'",
        "SELECT id AS v FROM ops.alert WHERE kind = 'portals.owner_password_reset' AND severity = 'high'",
        "SELECT id AS v FROM portals.security_event WHERE kind = 'auth_failed'",
    ]) {
        *count = values(pool, sql).await.len();
    }
    (kept, counts)
}

/// SEC-005, SEC-043: with an authenticator code the old password stops, the new one works, every
/// session ends, and that code is used up for the sign-in too; one method is enough.
#[sqlx::test(migrator = "MIGRATOR")]
async fn an_authenticator_code_resets_the_password(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, key) = owner(&mut db, false).await;
    assert_eq!(stored(&pool).await.1, [1, 0, 0, 0]);
    let now = Timestamp::now();
    let code = totp_code(&key, now);
    let (ok, out, _) = reset(&pool, &[NEW, NEW, &code], true);
    assert!(ok);
    assert!(out.starts_with("Owner password reset. You were signed out everywhere.\n"));
    assert!(out.contains("next code"), "{out}");
    assert_eq!(stored(&pool).await.1, [0, 1, 1, 0]);
    assert!(
        !signs_in(&mut db, NEW, SecondFactor::Totp(&code), now).await,
        "used up"
    );
    let later = now + SignedDuration::from_secs(60);
    let next = totp_code(&key, later);
    assert!(!signs_in(&mut db, PASSWORD, SecondFactor::Totp(&next), later).await);
    let last = now + SignedDuration::from_secs(120);
    let next = totp_code(&key, last);
    assert!(signs_in(&mut db, NEW, SecondFactor::Totp(&next), last).await);
}

/// SEC-007: a paper code works without the vault keys, once, and only while two methods are
/// registered.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_paper_code_resets_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (codes, _) = owner(&mut db, true).await;
    let (ok, out, _) = reset(&pool, &[NEW, NEW, &codes[0].to_uppercase()], false);
    assert!(
        ok && out.contains("That recovery code is used up."),
        "{out}"
    );
    let after = stored(&pool).await;
    assert_eq!(after.1, [0, 1, 1, 0]);
    let (ok, _, said) = reset(&pool, &[PASSWORD, PASSWORD, &codes[0]], false);
    assert!(
        !ok && said.contains("the code is wrong or already used"),
        "{said}"
    );
    assert_eq!(stored(&pool).await, (after.0, [0, 1, 1, 1]));
    let factor = SecondFactor::RecoveryCode(&codes[1]);
    assert!(signs_in(&mut db, NEW, factor, Timestamp::now()).await);
}

/// SEC-007, SEC-048: with one method, each refusal gives its reason and changes nothing; only a wrong
/// code is an `auth_failed` event.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_refused_reset_changes_nothing(pool: PgPool) {
    let zeros = "0".repeat(20);
    let (ok, _, said) = reset(&pool, &[NEW, NEW, &zeros], false);
    assert!(!ok && said.contains("there is no owner yet"), "{said}");
    let mut db = pool.acquire().await.expect("db");
    let (codes, key) = owner(&mut db, false).await;
    let (kept, _) = stored(&pool).await;
    let code = totp_code(&key, Timestamp::now());
    let long = "12345678901234567890";
    let cases: [(&[&str], &str); 8] = [
        (
            &[NEW, "another fake owner pass phrasE", &code],
            "don't match",
        ),
        (&["fourteen chars", "fourteen chars", &code], "at least 15"),
        (&[long, long, &code], "leaked passwords"),
        (&[NEW, NEW, "12345"], "neither"),
        (&[], "input ended early"),
        (&[NEW, NEW], "input ended early"),
        (&[NEW, NEW, &code], "needs VAULT_KEY"),
        (&[NEW, NEW, &codes[0]], "only with two sign-in methods"),
    ];
    for (lines, why) in cases {
        let (ok, out, said) = reset(&pool, lines, false);
        assert!(!ok && out.is_empty() && said.contains(why), "{why}: {said}");
        assert!(said.contains("nothing was changed"), "{said}");
        assert_eq!(stored(&pool).await, (kept.clone(), [1, 0, 0, 0]), "{why}");
    }
    let mut half = on(NAME, &pool);
    half.env("VAULT_KEY", format!("1:{}", STANDARD.encode([1; 32])));
    let half = run(half, &[NEW, NEW, &code]);
    let said = String::from_utf8_lossy(&half.stderr);
    assert!(
        !half.status.success() && said.contains("the vault keys can't be used"),
        "{said}"
    );
    assert_eq!(stored(&pool).await, (kept.clone(), [1, 0, 0, 0]));
    let old = totp_code(&key, Timestamp::now() - SignedDuration::from_mins(10));
    let (ok, _, said) = reset(&pool, &[NEW, NEW, &old], true);
    assert!(
        !ok && said.contains("the code is wrong or already used"),
        "{said}"
    );
    assert_eq!(stored(&pool).await, (kept, [1, 0, 0, 1]));
}

/// SEC-007, D-7680: a method that still waits proves no reset; the reset keeps it and names it.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_waiting_method_proves_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (codes, key) = owner(&mut db, true).await;
    let new = waiting(&mut db, &codes).await;
    let methods = "SELECT id AS v FROM portals.owner_factor ORDER BY id";
    let before = values(&pool, methods).await;
    assert_eq!(before.len(), 3);
    let later = Timestamp::now() + SignedDuration::from_secs(30);
    let (ok, _, said) = reset(&pool, &[NEW, NEW, &totp_code(&new, later)], true);
    assert!(
        !ok && said.contains("the code is wrong or already used"),
        "{said}"
    );
    let code = totp_code(&key, Timestamp::now());
    let (ok, out, _) = reset(&pool, &[NEW, NEW, &code], true);
    assert!(
        ok && out.contains("added with recovery codes is still waiting"),
        "{out}"
    );
    assert_eq!(values(&pool, methods).await, before);
}

/// SEC-044: a lost last line is no failure: the password is already stored.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_lost_last_line_is_no_failure(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (codes, _) = owner(&mut db, true).await;
    let quiet = command(NAME, &url(&pool), Stdio::null());
    assert!(run(quiet, &[NEW, NEW, &codes[0]]).status.success());
    assert_eq!(stored(&pool).await.1, [0, 1, 1, 0]);
}
