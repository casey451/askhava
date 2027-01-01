//! The job-text wiring: `job_text_keys` per environment and per half-set pair,
//! and `register_handlers` registering the sender under `jobs::api::TEXT_KIND` only with keys;
//! the webhook wiring: `webhooks` per environment and per missing key. Fake keys
//! are built at run time; the pool is lazy, so nothing here touches a database.

use std::sync::Arc;

use laftly_core::api::{Settings, SystemClock};
use laftly_jobs::api::TEXT_KIND;
use laftly_picks::api::ConfirmSettings;
use secrecy::SecretString;

use crate::offdb_stream::OffDbStream;
use crate::{job_text_keys, pick_code_keys, register_handlers, webhooks};

const TEST_LIST: &str =
    "twilio:ACtestfake01,stripe:acct_testfake,resend:test.example.com,bucket:laftly-test";
const LIVE_LIST: &str =
    "twilio:AClivefake01,stripe:acct_livefake,resend:mail.example.com,bucket:laftly-live";

fn pairs(env: &str, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let base = [
        ("LAFTLY_APP_ENV", env),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_STORAGE_BASE_URL", "file:///nonexistent/laftly-fake"),
    ];
    base.iter()
        .chain(extra)
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn settings(env: &str) -> Settings {
    let extra: &[(&str, &str)] = match env {
        "test" => &[("LAFTLY_ALLOW_LIST_TEST", TEST_LIST)],
        "live" => &[
            ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
            ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
            ("LAFTLY_TWILIO_ACCOUNT_SID", "AClivefake01"),
            ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_livefake"),
            ("LAFTLY_RESEND_DOMAIN", "mail.example.com"),
            ("LAFTLY_STORAGE_BUCKET", "laftly-live"),
        ],
        _ => &[],
    };
    Settings::from_pairs(pairs(env, extra)).expect("settings")
}

fn id_secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-000".to_owned())
}

/// Two distinct fake 32-byte keys, version 1: all 0x00 and all 0x04.
fn vault_pairs(seal: bool, index: bool) -> Vec<(String, String)> {
    let keys = [
        ("VAULT_KEY", format!("1:{}=", "A".repeat(43)), seal),
        (
            "VAULT_INDEX_KEY",
            format!("1:{}BAQ=", "BAQE".repeat(10)),
            index,
        ),
    ];
    keys.into_iter()
        .filter(|(_, _, on)| *on)
        .map(|(k, v, _)| (k.to_owned(), v))
        .collect()
}

fn keys(env: &str, seal: bool, index: bool) -> std::io::Result<bool> {
    job_text_keys(&settings(env), &id_secret(), vault_pairs(seal, index)).map(|k| k.is_some())
}

fn error(env: &str, seal: bool, index: bool) -> String {
    keys(env, seal, index).expect_err("refused").to_string()
}

#[test]
fn no_vault_keys_is_no_sender_in_dev_and_ci_and_an_error_in_test_and_live() {
    for env in ["dev", "ci"] {
        assert!(!keys(env, false, false).expect("no sender"), "{env}");
    }
    for env in ["test", "live"] {
        assert_eq!(
            error(env, false, false),
            "missing VAULT_KEY and VAULT_INDEX_KEY"
        );
    }
}

#[test]
fn a_half_set_pair_names_the_missing_key_in_every_environment() {
    for env in ["dev", "ci", "test", "live"] {
        assert_eq!(
            error(env, true, false),
            "VAULT_KEY set without VAULT_INDEX_KEY"
        );
        assert_eq!(
            error(env, false, true),
            "VAULT_INDEX_KEY set without VAULT_KEY"
        );
    }
    let blank = [("VAULT_KEY".to_owned(), " ".to_owned())];
    let index = vault_pairs(false, true).into_iter().chain(blank);
    let err = job_text_keys(&settings("dev"), &id_secret(), index).map(|k| k.is_some());
    assert_eq!(
        err.expect_err("refused").to_string(),
        "VAULT_INDEX_KEY set without VAULT_KEY"
    );
}

#[test]
fn both_vault_keys_build_the_sender_keys() {
    for env in ["dev", "ci", "test", "live"] {
        assert!(keys(env, true, true).expect("keys"), "{env}");
    }
    let weak = SecretString::from("short".to_owned());
    assert!(job_text_keys(&settings("dev"), &weak, vault_pairs(true, true)).is_err());
}

#[test]
fn the_sender_is_registered_under_text_kind_only_with_keys() {
    let dev = settings("dev");
    let stream = || {
        let clock = Arc::new(SystemClock);
        let all = pairs(
            "dev",
            &[("LAFTLY_ID_SECRET", "test-only-id-secret-not-a-real-key-000")],
        );
        Arc::new(OffDbStream::from_settings(&dev, all, clock).expect("stream"))
    };
    let texts = job_text_keys(&dev, &id_secret(), vault_pairs(true, true))
        .expect("keys")
        .map(Arc::new);
    let with = format!(
        "{:?}",
        register_handlers(stream(), texts, ConfirmSettings::default())
    );
    let without = format!(
        "{:?}",
        register_handlers(stream(), None, ConfirmSettings::default())
    );
    assert!(with.contains(&format!("{TEXT_KIND:?}")), "{with}");
    assert!(!without.contains(&format!("{TEXT_KIND:?}")), "{without}");
}

const BASE: (&str, &str) = ("LAFTLY_PUBLIC_BASE_URL", "https://hooks.example.test");
const ID: (&str, &str) = ("LAFTLY_ID_SECRET", "test-only-id-secret-not-a-real-key-000");
const TOKEN: (&str, &str) = ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token");
/// Ten distinct fake numbers in the 555-01xx fiction range (CALL-017's pool size).
const NUMBERS: &str = "+19285550101,+19285550102,+19285550103,+19285550104,+19285550105,\
    +19285550106,+19285550107,+19285550108,+19285550109,+19285550110";
/// The Twilio keys `TwilioConfig::from_settings` needs in dev, but the auth token.
const TWILIO: [(&str, &str); 3] = [
    ("LAFTLY_TWILIO_ACCOUNT_SID", "ACtestfake01"),
    (
        "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
        "VA00000000000000000000000000000001",
    ),
    ("LAFTLY_MASKED_NUMBERS", NUMBERS),
];

/// `webhooks` over `env`'s fake pairs plus `extra` and the vault keys chosen: `Some` or not.
fn hooks(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> std::io::Result<bool> {
    let lists = settings_pairs(env);
    let all: Vec<(String, String)> = pairs(env, &[lists.as_slice(), extra].concat())
        .into_iter()
        .chain(vault_pairs(vault.0, vault.1))
        .collect();
    let settings = Settings::from_pairs(all.clone()).expect("settings");
    let pool = sqlx::PgPool::connect_lazy("postgres://fake@localhost/fake").expect("pool");
    webhooks(&settings, pool, all).map(|h| h.is_some())
}

/// The allow lists and accounts `settings(env)` adds, as pairs.
fn settings_pairs(env: &str) -> Vec<(&'static str, &'static str)> {
    match env {
        "test" => vec![("LAFTLY_ALLOW_LIST_TEST", TEST_LIST)],
        "live" => vec![
            ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
            ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
            ("LAFTLY_TWILIO_ACCOUNT_SID", "AClivefake01"),
            ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_livefake"),
            ("LAFTLY_RESEND_DOMAIN", "mail.example.com"),
            ("LAFTLY_STORAGE_BUCKET", "laftly-live"),
        ],
        _ => Vec::new(),
    }
}

fn hooks_error(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> String {
    hooks(env, extra, vault).expect_err("refused").to_string()
}

/// With no public base URL, dev and CI build no webhook routes, whatever else
/// is set; the test and live projects, which Twilio must reach, refuse to start.
#[tokio::test]
async fn no_public_base_url_is_no_routes_in_dev_and_ci_and_an_error_in_test_and_live() {
    for env in ["dev", "ci"] {
        assert!(!hooks(env, &[], (true, true)).expect("no routes"), "{env}");
    }
    for env in ["test", "live"] {
        assert_eq!(
            hooks_error(env, &[], (true, true)),
            "missing LAFTLY_PUBLIC_BASE_URL"
        );
    }
}

/// With the base URL set the Twilio auth token, a strong `ID_SECRET` and both vault keys are
/// required, each error naming the key (SEC-016, SEC-018).
#[tokio::test]
async fn with_a_public_base_url_every_key_is_required_and_named() {
    let twilio = [TWILIO.as_slice(), &[TOKEN]].concat();
    let full = [&[BASE, ID], twilio.as_slice()].concat();
    assert!(hooks("dev", &full, (true, true)).expect("routes"));
    let no_token = hooks_error(
        "dev",
        &[&[BASE, ID], TWILIO.as_slice()].concat(),
        (true, true),
    );
    assert!(no_token.contains("LAFTLY_TWILIO_AUTH_TOKEN"), "{no_token}");
    let no_id = [&[BASE], twilio.as_slice()].concat();
    assert_eq!(
        hooks_error("dev", &no_id, (true, true)),
        "missing LAFTLY_ID_SECRET"
    );
    let weak = [&[BASE, ("LAFTLY_ID_SECRET", "short")], twilio.as_slice()].concat();
    assert_eq!(
        hooks_error("dev", &weak, (true, true)),
        "the ID secret is too short or has no version"
    );
    let cases = [
        ((false, false), "missing VAULT_KEY and VAULT_INDEX_KEY"),
        ((true, false), "VAULT_KEY set without VAULT_INDEX_KEY"),
        ((false, true), "VAULT_INDEX_KEY set without VAULT_KEY"),
    ];
    for (vault, message) in cases {
        assert_eq!(hooks_error("dev", &full, vault), message);
    }
}

/// `pick_code_keys` over `env`'s fake pairs plus `extra` and the vault keys chosen.
fn picks(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> std::io::Result<bool> {
    let lists = settings_pairs(env);
    let all: Vec<(String, String)> = pairs(env, &[lists.as_slice(), extra].concat())
        .into_iter()
        .chain(vault_pairs(vault.0, vault.1))
        .collect();
    let settings = Settings::from_pairs(all.clone()).expect("settings");
    pick_code_keys(&settings, all).map(|k| k.is_some())
}

/// Without vault keys dev and CI build no page-pick keys (the page keeps
/// its "Nothing was picked" lines) and the test and live projects refuse to start; with them
/// the Twilio keys and a strong `ID_SECRET` are required, each error naming the key; the
/// compiled-in Terms name their version.
#[test]
fn page_pick_keys_need_the_vault_the_id_secret_and_twilio() {
    let twilio = [TWILIO.as_slice(), &[TOKEN]].concat();
    let full = [&[ID], twilio.as_slice()].concat();
    for env in ["dev", "ci"] {
        assert!(
            !picks(env, &full, (false, false)).expect("no keys"),
            "{env}"
        );
    }
    for env in ["test", "live"] {
        let refused = picks(env, &[ID], (false, false)).expect_err("refused");
        assert_eq!(refused.to_string(), "missing VAULT_KEY and VAULT_INDEX_KEY");
    }
    assert!(picks("dev", &full, (true, true)).expect("keys"));
    let no_id = picks("dev", &twilio, (true, true)).expect_err("refused");
    assert_eq!(no_id.to_string(), "missing LAFTLY_ID_SECRET");
    let no_token = picks("dev", &[&[ID], TWILIO.as_slice()].concat(), (true, true));
    let message = no_token.expect_err("refused").to_string();
    assert!(message.contains("LAFTLY_TWILIO_AUTH_TOKEN"), "{message}");
    let half = picks("dev", &full, (true, false)).expect_err("refused");
    assert_eq!(half.to_string(), "VAULT_KEY set without VAULT_INDEX_KEY");
    assert_ne!(super::super::startup_parts::terms_version(), "unversioned");
}

/// `notice_senders` over `env`'s fake pairs plus `LAFTLY_POSTAL_ADDRESS` when given.
fn senders(env: &str, postal: Option<&str>) -> std::io::Result<bool> {
    let lists = settings_pairs(env);
    let extra: Vec<(&str, &str)> = postal
        .map(|p| ("LAFTLY_POSTAL_ADDRESS", p))
        .into_iter()
        .collect();
    let all = pairs(env, &[lists.as_slice(), extra.as_slice()].concat());
    let settings = Settings::from_pairs(all).expect("settings");
    super::super::registry_notices::notice_senders(&settings, &id_secret()).map(|s| s.is_some())
}

/// Without `LAFTLY_HOMEOWNER_NUMBER` dev and CI have no homeowner sender and
/// the test and live projects refuse to start naming the key; a `+1` ten-digit number is
/// taken in every project, and any other value is refused naming the key.
#[test]
fn the_homeowner_number_is_required_in_test_and_live() {
    let number = |env: &str, value: Option<&str>| {
        let lists = settings_pairs(env);
        let settings = Settings::from_pairs(pairs(env, &lists)).expect("settings");
        let extra: Vec<(String, String)> = value
            .map(|v| {
                (
                    super::super::registry_texts::HOMEOWNER_NUMBER.to_owned(),
                    v.to_owned(),
                )
            })
            .into_iter()
            .collect();
        super::super::homeowner_number(&settings, &extra).map(|n| n.is_some())
    };
    for env in ["dev", "ci"] {
        assert!(!number(env, None).expect("no number"), "{env}");
    }
    for env in ["test", "live"] {
        let refused = number(env, None).expect_err("refused").to_string();
        assert_eq!(
            refused, "missing required setting LAFTLY_HOMEOWNER_NUMBER",
            "{env}"
        );
    }
    for env in ["dev", "ci", "test", "live"] {
        assert!(number(env, Some("+19285550100")).expect("number"), "{env}");
        let bad = number(env, Some("555-0100")).expect_err("bad").to_string();
        assert_eq!(
            bad, "setting LAFTLY_HOMEOWNER_NUMBER has an invalid value",
            "{env}"
        );
    }
}

/// Without the postal setting dev and CI build no business-notice
/// or receipt sender and the test and live projects refuse to start naming the key; a P.O.
/// box or private mailbox line builds both; any other line is refused naming the key.
#[test]
fn the_notice_senders_need_the_postal_setting_in_test_and_live() {
    for env in ["dev", "ci"] {
        assert!(!senders(env, None).expect("no sender"), "{env}");
    }
    for env in ["test", "live"] {
        let refused = senders(env, None).expect_err("refused").to_string();
        assert_eq!(
            refused, "missing required setting LAFTLY_POSTAL_ADDRESS",
            "{env}"
        );
    }
    assert!(senders("test", Some("PO Box 0000, Faketown, AZ 86400")).expect("box"));
    assert!(senders("ci", Some("100 Fake Rd PMB 7, Faketown, AZ 86400")).expect("pmb"));
    let home = senders("dev", Some("100 Fake Rd, Faketown, AZ 86400"));
    let message = home.expect_err("refused").to_string();
    assert_eq!(
        message,
        "setting LAFTLY_POSTAL_ADDRESS has an invalid value"
    );
}

/// Exercise the worker's owner-call registration with fake credentials.
fn owner_calls(env: &str, omit: &str, main_only: bool) -> std::io::Result<()> {
    let main = "+19285550101";
    let mut entries = settings_pairs(env);
    if env != "live" {
        entries.push(TWILIO[0]);
    }
    entries.extend([
        TWILIO[1],
        TOKEN,
        BASE,
        ("LAFTLY_OWNER_PHONE", "+19285550150"),
        ("LAFTLY_MAIN_NUMBER", main),
        (
            "LAFTLY_MASKED_POOL_SIZE",
            if main_only { "1" } else { "10" },
        ),
        (
            "LAFTLY_MASKED_NUMBERS",
            if main_only { main } else { NUMBERS },
        ),
    ]);
    entries.retain(|(key, _)| *key != omit);
    let all = pairs(env, &entries);
    let settings = Settings::from_pairs(all.clone()).expect("settings");
    let config = laftly_adapters::api::TwilioConfig::from_settings(&settings, all).expect("Twilio");
    super::super::registry_calls::register_owner_calls(
        &mut laftly_core::api::Registry::new(),
        &settings,
        (&config, &id_secret()),
        vault_pairs(true, true),
    )
}

/// Incomplete dialers cannot start a deployed worker (OPS-028, OPS-035).
#[test]
fn owner_calls_require_a_callback_and_a_non_main_caller() {
    for env in ["test", "live"] {
        for key in [
            "LAFTLY_OWNER_PHONE",
            "LAFTLY_PUBLIC_BASE_URL",
            "LAFTLY_MAIN_NUMBER",
        ] {
            let err = owner_calls(env, key, false).expect_err("missing key");
            assert_eq!(err.to_string(), format!("missing setting {key}"));
        }
        let err = owner_calls(env, "", true).expect_err("main alone");
        assert_eq!(
            err.to_string(),
            "LAFTLY_MASKED_NUMBERS needs a number other than LAFTLY_MAIN_NUMBER"
        );
        owner_calls(env, "", false).expect("complete dialer");
    }
    for env in ["dev", "ci"] {
        owner_calls(env, "LAFTLY_MAIN_NUMBER", false).expect("optional main");
        owner_calls(env, "LAFTLY_PUBLIC_BASE_URL", false).expect("optional callback");
        owner_calls(env, "", true).expect("optional alternate");
    }
}

/// With a public base URL the texting client asks for status callbacks at it plus the status
/// route's path; without one it asks for none (TXT-013, SEC-016).
#[test]
fn the_texting_client_asks_for_status_callbacks_only_with_a_public_base_url() {
    let client = |extra: &[(&str, &str)]| {
        let all = pairs("dev", &[TWILIO.as_slice(), &[TOKEN], extra].concat());
        let settings = Settings::from_pairs(all.clone()).expect("settings");
        let twilio = laftly_adapters::api::TwilioConfig::from_settings(&settings, all);
        let (sms, _, _) =
            laftly_adapters::api::twilio_clients(&twilio.expect("config")).expect("clients");
        format!(
            "{:?}",
            super::super::registry_texts::with_status_url(&settings, sms)
        )
    };
    let with = client(&[BASE]);
    assert!(
        with.contains("Some(\"https://hooks.example.test/webhooks/twilio/status\")"),
        "{with}"
    );
    assert!(client(&[]).contains("status_callback: None"));
}

/// OPS-013: `server replay` takes exactly a plain dump file, an object name and
/// an RFC 3339 backup time, and refuses anything else before it reads a setting or a vendor.
#[tokio::test]
async fn server_replay_refuses_wrong_arguments() {
    let lists = settings_pairs("ci");
    let settings = Settings::from_pairs(pairs("ci", &lists)).expect("settings");
    let arg = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    for args in [arg(&[]), arg(&["fake.dump", "exports/1.age", "yesterday"])] {
        let refused = super::super::replay_drill(&settings, Vec::new(), &args).await;
        let said = refused.expect_err("refused").to_string();
        assert!(said.starts_with("usage: server replay"), "{said}");
    }
}

/// Isolated Unix child so a crafted process environment cannot leak into other tests.
const L0156_CASE: &str = "L0156_STARTUP_CASE";
const L0156_BAD_VALUE: &str = "nope-SECRETVALUE";

fn l0156_output(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The child test's full name, read from this module's own path so that moving the file keeps it.
#[cfg(unix)]
fn l0156_child() -> String {
    let module = module_path!().split_once("::").map_or("", |(_, rest)| rest);
    format!("{module}::l0156_startup_child")
}

#[cfg(unix)]
fn l0156_spawn(case: &str, extra: impl FnOnce(&mut std::process::Command)) -> std::process::Output {
    let mut cmd = std::process::Command::new(std::env::current_exe().expect("test binary"));
    cmd.env(L0156_CASE, case)
        .env("LAFTLY_APP_ENV", "ci")
        .env("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none")
        .args(["--exact", &l0156_child(), "--nocapture"]);
    extra(&mut cmd);
    cmd.output().expect("spawn isolated startup child")
}

/// `lib.rs` is also compiled into integration crates with `#[path]`, where `crate::Hooks`
/// is a different type. These spawn tests run only in this crate's unit-test binary.
fn l0156_in_server_unit_tests() -> bool {
    module_path!().starts_with("laftly_server::")
}

fn l0156_router() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://fake@127.0.0.1:1/none")
            .expect("lazy pool");
        let _ = super::super::owner_portal::routes(pool.clone(), None, None, 4);
        let hooks: super::super::Hooks = (None, None, None, None);
        let _ = super::super::build_router(pool, axum::Router::new(), hooks);
    });
}

/// Child entry: runs only when the parent sets [`L0156_CASE`].
#[cfg(unix)]
#[test]
fn l0156_startup_child() {
    let Ok(case) = std::env::var(L0156_CASE) else {
        return;
    };
    match case.as_str() {
        "unrelated" => {
            let (_settings, _guard) =
                super::super::start_up().expect("unrelated non-Unicode must not abort start-up");
            l0156_router();
            println!("l0156-ok");
        }
        "invalid-unicode" | "invalid-number" => match super::super::start_up() {
            Ok(_) => {
                eprintln!("recognized setting must fail start-up");
                std::process::exit(3);
            }
            Err(err) => {
                println!("{err}");
                std::process::exit(2);
            }
        },
        other => panic!("unknown L-0156 case {other}"),
    }
}

/// Unrelated non-Unicode names and values must not panic start-up or router construction.
#[cfg(unix)]
#[test]
fn l0156_unrelated_non_unicode_env_does_not_abort_startup() {
    if !l0156_in_server_unit_tests() {
        return;
    }
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let out = l0156_spawn("unrelated", |cmd| {
        cmd.env(
            OsString::from_vec(b"ZZ_UNRELATED_\xff".to_vec()),
            OsString::from_vec(b"value_\xfeSECRET".to_vec()),
        );
    });
    let text = l0156_output(&out);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("l0156-ok"), "{text}");
    assert!(!text.contains("SECRET"), "{text}");
    assert!(!text.contains('\u{fffd}'), "{text}");
}

/// A recognized sign-up key with a non-Unicode value names the key, never the value.
#[cfg(unix)]
#[test]
fn l0156_non_unicode_recognized_setting_names_the_key() {
    if !l0156_in_server_unit_tests() {
        return;
    }
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let raw = vec![0xff, 0xfe, b'S', b'E', b'C'];
    let out = l0156_spawn("invalid-unicode", |cmd| {
        cmd.env(
            "LAFTLY_BIZ_REVIEW_TARGET_DAYS",
            OsString::from_vec(raw.clone()),
        );
    });
    let text = l0156_output(&out);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("LAFTLY_BIZ_REVIEW_TARGET_DAYS"), "{text}");
    assert!(!text.contains("SEC"), "{text}");
    assert!(!text.contains('\u{fffd}'), "{text}");
}

/// A recognized sign-up key with an invalid number names the key, never the value.
#[cfg(unix)]
#[test]
fn l0156_invalid_recognized_setting_names_the_key() {
    if !l0156_in_server_unit_tests() {
        return;
    }
    let out = l0156_spawn("invalid-number", |cmd| {
        cmd.env("LAFTLY_BIZ_REVIEW_TARGET_DAYS", L0156_BAD_VALUE);
    });
    let text = l0156_output(&out);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("LAFTLY_BIZ_REVIEW_TARGET_DAYS"), "{text}");
    assert!(!text.contains(L0156_BAD_VALUE), "{text}");
}

/// PRIV-024: a start-up whose database cannot be reached is refused in this app's
/// own words; the driver's error, which can hold the connection's details, is not passed on.
#[tokio::test]
async fn an_unreachable_database_is_refused_in_fixed_words() {
    let settings = settings("dev");
    let vault = crate::vault_from(&settings, vault_pairs(true, true)).expect("vault");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://fake@127.0.0.1:1/none")
        .expect("a lazy pool");
    pool.close().await;
    let refused = crate::check_index_keys(&pool, vault.as_ref()).await;
    assert_eq!(
        refused.expect_err("refused").to_string(),
        "the database could not be reached"
    );
}

#[test]
fn restore_startup_names_the_missing_setting_without_printing_the_other_url() {
    let settings = Settings::from_pairs(pairs(
        "test",
        &[
            ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
            (
                "LAFTLY_BACKUP_DATABASE_URL",
                "postgres://fake@localhost/backup",
            ),
        ],
    ))
    .expect("settings");
    let failure = super::super::registry_recovery::restore_start_error(
        &settings,
        laftly_recovery::api::RestoreError::Settings,
    );
    for message in [failure.to_string(), format!("{failure:?}")] {
        assert!(message.contains("LAFTLY_RESTORE_ADMIN_URL"));
        assert!(!message.contains("postgres://"));
    }
}
