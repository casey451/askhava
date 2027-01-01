//! Tests that a program refuses to start on bad settings.
//!
//! Settings are passed as pairs, never through the environment. Fake keys are built at run time, so
//! nothing shaped like a key sits in the source.
//! Test design: TD-SEC-15, TD-SEC-13.
//! Requirements: SEC-001, SEC-002, SEC-003, SEC-036.

use secrecy::ExposeSecret;

use crate::settings::{Environment, Settings, SettingsError, Vendor, check_base_url};

const TEST_LIST: &str =
    "twilio:ACtestfake01,stripe:acct_testfake,resend:test.example.com,bucket:laftly-test";
const LIVE_LIST: &str =
    "twilio:AClivefake01,stripe:acct_livefake,resend:mail.example.com,bucket:laftly-live";

fn pairs(extra: &[(&str, &str)], env: &str) -> Vec<(String, String)> {
    let mut all = vec![
        ("LAFTLY_APP_ENV".to_owned(), env.to_owned()),
        (
            "LAFTLY_DATABASE_URL".to_owned(),
            "postgres://fake@localhost/fake".to_owned(),
        ),
        ("PATH".to_owned(), "/usr/bin".to_owned()),
    ];
    all.extend(
        extra
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
    );
    all
}

fn live_pairs(overrides: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut extra = vec![
        ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
        ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
        ("LAFTLY_TWILIO_ACCOUNT_SID", "AClivefake01"),
        ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_livefake"),
        ("LAFTLY_RESEND_DOMAIN", "mail.example.com"),
        ("LAFTLY_STORAGE_BUCKET", "laftly-live"),
    ];
    for (key, value) in overrides {
        extra.retain(|(k, _)| k != key);
        extra.push((key, value));
    }
    pairs(&extra, "live")
}

fn stripe_key(mode: &str) -> String {
    format!("sk_{mode}_FAKE0")
}

/// SEC-002: a minimal dev configuration parses, with defaults and other variables ignored.
#[test]
fn minimal_dev_settings_parse_with_defaults() {
    let settings = Settings::from_pairs(pairs(&[], "dev")).unwrap();
    assert_eq!(settings.environment(), Environment::Dev);
    assert_eq!(settings.db_pool_max(), 10);
    assert_eq!(settings.log_level(), tracing::Level::INFO);
    assert!(settings.sentry_dsn().is_none());
    assert_eq!(
        settings.database_url().expose_secret(),
        "postgres://fake@localhost/fake"
    );
}

/// SEC-002: a missing required value stops startup and names the key.
#[test]
fn missing_database_url_stops_startup() {
    let only_env = vec![("LAFTLY_APP_ENV".to_owned(), "ci".to_owned())];
    let err = Settings::from_pairs(only_env).unwrap_err();
    assert_eq!(err, SettingsError::Missing("LAFTLY_DATABASE_URL"));
    assert_eq!(
        Settings::from_pairs(Vec::new()).unwrap_err(),
        SettingsError::Missing("LAFTLY_APP_ENV")
    );
}

/// D-493: an unknown `LAFTLY_*` key stops startup.
#[test]
fn unknown_laftly_key_stops_startup() {
    let err = Settings::from_pairs(pairs(&[("LAFTLY_DB_POOL_MAXX", "5")], "dev")).unwrap_err();
    assert_eq!(
        err,
        SettingsError::Unknown("LAFTLY_DB_POOL_MAXX".to_owned())
    );
}

/// SEC-001, SEC-002: invalid values are refused and no error message echoes the value.
#[test]
fn invalid_values_are_refused_without_echoing_them() {
    let cases = [
        ("LAFTLY_DB_POOL_MAX", "FAKE-not-a-number"),
        ("LAFTLY_DB_POOL_MAX", "0"),
        ("LAFTLY_LOG_LEVEL", "FAKE-loud"),
        ("LAFTLY_ALLOW_LIST_TEST", "FAKE-no-colon"),
    ];
    for (key, value) in cases {
        let err = Settings::from_pairs(pairs(&[(key, value)], "dev")).unwrap_err();
        assert!(!err.to_string().contains(value), "{key} echoed its value");
    }
    let err = Settings::from_pairs(pairs(&[], "FAKE-staging")).unwrap_err();
    assert_eq!(err, SettingsError::Invalid("LAFTLY_APP_ENV"));
}

/// SEC-001: `Debug` of the settings shows no secret.
#[test]
fn debug_shows_no_secret() {
    let key = stripe_key("test");
    let settings =
        Settings::from_pairs(pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &key)], "dev")).unwrap();
    let shown = format!("{settings:?}");
    assert!(!shown.contains(&key));
    assert!(!shown.contains("postgres://fake"));
}

/// SEC-002: a live key in a non-live environment stops startup, in any key.
#[test]
fn live_key_outside_live_stops_startup() {
    let key = stripe_key("live");
    for env in ["dev", "ci", "test"] {
        let extra = [
            ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
            ("LAFTLY_STRIPE_SECRET_KEY", key.as_str()),
        ];
        let err = Settings::from_pairs(pairs(&extra, env)).unwrap_err();
        assert_eq!(
            err,
            SettingsError::LiveKeyOutsideLive("LAFTLY_STRIPE_SECRET_KEY")
        );
        assert!(!err.to_string().contains(&key));
    }
    let in_dsn = format!("https://{key}@example.com/1");
    let err = Settings::from_pairs(pairs(&[("LAFTLY_SENTRY_DSN", &in_dsn)], "dev")).unwrap_err();
    assert_eq!(err, SettingsError::LiveKeyOutsideLive("LAFTLY_SENTRY_DSN"));
}

/// SEC-002: a test key, or any non-live Stripe key, in live stops startup.
#[test]
fn test_key_in_live_stops_startup() {
    let key = stripe_key("test");
    let err = Settings::from_pairs(live_pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &key)])).unwrap_err();
    assert_eq!(
        err,
        SettingsError::TestKeyInLive("LAFTLY_STRIPE_SECRET_KEY")
    );
    let err =
        Settings::from_pairs(live_pairs(&[("LAFTLY_STRIPE_SECRET_KEY", "FAKE0")])).unwrap_err();
    assert_eq!(
        err,
        SettingsError::TestKeyInLive("LAFTLY_STRIPE_SECRET_KEY")
    );
    let live_key = stripe_key("live");
    let ok = Settings::from_pairs(live_pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &live_key)])).unwrap();
    assert_eq!(ok.account(Vendor::Twilio), Some("AClivefake01"));
}

/// SEC-002 (L-2645): a Stripe secret key pasted with white space around it is stored without it,
/// and one no request header can carry, or that was cut by a space, stops startup by name only.
#[test]
fn a_pasted_stripe_key_is_trimmed_or_refused() {
    let (test, live) = (stripe_key("test"), stripe_key("live"));
    let stored = |settings: Result<Settings, SettingsError>| {
        let settings = settings.expect("starts");
        settings
            .stripe_secret_key()
            .expect("a key")
            .expose_secret()
            .to_owned()
    };
    for (before, after) in [("", ""), ("", "\n"), (" ", ""), ("\t", " \r\n")] {
        let pasted = format!("{before}{test}{after}");
        let dev = pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &pasted)], "dev");
        assert!(stored(Settings::from_pairs(dev)) == test, "dev, trimmed");
        let pasted = format!("{before}{live}{after}");
        let in_live = live_pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &pasted)]);
        assert!(
            stored(Settings::from_pairs(in_live)) == live,
            "live, trimmed"
        );
    }
    let restricted = live.replacen("sk", "rk", 1);
    let in_live = live_pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &restricted)]);
    assert!(
        stored(Settings::from_pairs(in_live)) == restricted,
        "a restricted live key"
    );
    for inside in [" ", "\n", "\u{7}", "\u{a0}", "\u{200b}"] {
        let broken = format!("{test}{inside}FAKE1");
        let dev = pairs(&[("LAFTLY_STRIPE_SECRET_KEY", &broken)], "dev");
        let err = Settings::from_pairs(dev).expect_err("refused");
        assert_eq!(err, SettingsError::Invalid("LAFTLY_STRIPE_SECRET_KEY"));
        assert!(!err.to_string().contains("FAKE"), "the key is not echoed");
    }
}

/// TD-SEC-15; SEC-036, SEC-003: a Twilio SID from the test allow-list with `APP_ENV=live` stops startup.
#[test]
fn test_twilio_sid_in_live_stops_startup() {
    let err = Settings::from_pairs(live_pairs(&[("LAFTLY_TWILIO_ACCOUNT_SID", "ACtestfake01")]))
        .unwrap_err();
    assert_eq!(
        err,
        SettingsError::ForeignAccount("LAFTLY_TWILIO_ACCOUNT_SID")
    );
}

/// TD-SEC-15; SEC-036, SEC-003: a bucket name from the other environment stops startup, both ways.
#[test]
fn bucket_from_other_environment_stops_startup() {
    let err =
        Settings::from_pairs(live_pairs(&[("LAFTLY_STORAGE_BUCKET", "laftly-test")])).unwrap_err();
    assert_eq!(err, SettingsError::ForeignAccount("LAFTLY_STORAGE_BUCKET"));
    let extra = [
        ("LAFTLY_ALLOW_LIST_TEST", TEST_LIST),
        ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
        ("LAFTLY_STORAGE_BUCKET", "laftly-live"),
    ];
    let err = Settings::from_pairs(pairs(&extra, "test")).unwrap_err();
    assert_eq!(err, SettingsError::ForeignAccount("LAFTLY_STORAGE_BUCKET"));
    let dev_extra = [
        ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
        ("LAFTLY_STORAGE_BUCKET", "laftly-live"),
    ];
    let err = Settings::from_pairs(pairs(&dev_extra, "ci")).unwrap_err();
    assert_eq!(err, SettingsError::ForeignAccount("LAFTLY_STORAGE_BUCKET"));
}

/// SEC-036: an identifier on neither list, a missing identifier in live and a missing own list stop startup.
#[test]
fn identifier_off_the_allow_list_stops_startup() {
    let err = Settings::from_pairs(live_pairs(&[("LAFTLY_RESEND_DOMAIN", "other.example.com")]))
        .unwrap_err();
    assert_eq!(err, SettingsError::NotAllowed("LAFTLY_RESEND_DOMAIN"));
    let mut missing = live_pairs(&[]);
    missing.retain(|(k, _)| k != "LAFTLY_STRIPE_ACCOUNT_ID");
    assert_eq!(
        Settings::from_pairs(missing).unwrap_err(),
        SettingsError::Missing("LAFTLY_STRIPE_ACCOUNT_ID")
    );
    let mut no_list = live_pairs(&[]);
    no_list.retain(|(k, _)| k != "LAFTLY_ALLOW_LIST_LIVE");
    assert_eq!(
        Settings::from_pairs(no_list).unwrap_err(),
        SettingsError::Missing("LAFTLY_ALLOW_LIST_LIVE")
    );
    let err = Settings::from_pairs(pairs(&[], "test")).unwrap_err();
    assert_eq!(err, SettingsError::Missing("LAFTLY_ALLOW_LIST_TEST"));
}

/// SEC-036, D-688: live without the test list stops startup, so the foreign-account check always runs.
#[test]
fn live_without_test_list_stops_startup() {
    let mut no_test_list = live_pairs(&[("LAFTLY_STORAGE_BUCKET", "laftly-test")]);
    no_test_list.retain(|(k, _)| k != "LAFTLY_ALLOW_LIST_TEST");
    assert_eq!(
        Settings::from_pairs(no_test_list).unwrap_err(),
        SettingsError::Missing("LAFTLY_ALLOW_LIST_TEST")
    );
}

/// SEC-036, D-690: spacing or case cannot carry a live identifier past the live list in dev or CI.
#[test]
fn identifier_compare_ignores_spacing_and_case() {
    for id in [" laftly-live ", "LAFTLY-LIVE", "\tlaftly-Live"] {
        let extra = [
            ("LAFTLY_ALLOW_LIST_LIVE", LIVE_LIST),
            ("LAFTLY_STORAGE_BUCKET", id),
        ];
        for env in ["dev", "ci"] {
            let err = Settings::from_pairs(pairs(&extra, env)).unwrap_err();
            assert_eq!(err, SettingsError::ForeignAccount("LAFTLY_STORAGE_BUCKET"));
        }
    }
    let ok = Settings::from_pairs(live_pairs(&[(
        "LAFTLY_RESEND_DOMAIN",
        " Mail.Example.com ",
    )]))
    .unwrap();
    assert_eq!(ok.account(Vendor::Resend), Some("Mail.Example.com"));
}

/// TD-SEC-13; SEC-032, SEC-002: a stand-in URL with `APP_ENV=live` stops startup.
#[test]
fn stand_in_url_in_live_stops_startup() {
    let key = "LAFTLY_FAKE_BASE_URL";
    for url in [
        "http://127.0.0.1:4010",
        "https://localhost:4010/v1",
        "file:///tmp/stand_in",
        "http://api.example.com",
    ] {
        assert_eq!(
            check_base_url(Environment::Live, key, url),
            Err(SettingsError::StandInInLive(key))
        );
    }
    assert_eq!(
        check_base_url(Environment::Live, key, "https://api.example.com"),
        Ok(())
    );
    assert_eq!(
        check_base_url(Environment::Ci, key, "http://127.0.0.1:4010"),
        Ok(())
    );
    assert_eq!(
        check_base_url(Environment::Dev, key, "file:///tmp/stand_in"),
        Ok(())
    );
    assert_eq!(
        check_base_url(Environment::Ci, key, "ftp://example.com"),
        Err(SettingsError::Invalid(key))
    );
}

/// L-0032: a remote cleartext base URL is refused outside live; loopback stand-ins and HTTPS
/// stay allowed.
#[test]
fn remote_http_base_url_is_refused_outside_live() {
    let key = "LAFTLY_FAKE_BASE_URL";
    for environment in [Environment::Dev, Environment::Ci, Environment::Test] {
        assert_eq!(
            check_base_url(environment, key, "http://evil.example/v1"),
            Err(SettingsError::Invalid(key))
        );
        assert_eq!(
            check_base_url(environment, key, "http://127.0.0.1:4010"),
            Ok(())
        );
        assert_eq!(
            check_base_url(environment, key, "https://api.example.com"),
            Ok(())
        );
    }
    assert_eq!(
        check_base_url(Environment::Test, key, "file:///tmp/stand_in"),
        Ok(())
    );
}

/// TD-SEC-13; SEC-032, D-690: case, userinfo and other loopback spellings are still refused in live.
#[test]
fn disguised_local_url_in_live_stops_startup() {
    let key = "LAFTLY_FAKE_BASE_URL";
    for url in [
        "https://LOCALHOST:4010",
        "https://fake:fake@localhost/v1",
        "https://user@127.0.0.1",
        "https://[::1]:4010",
        "https://[0:0:0:0:0:0:0:1]/v1",
        "https://[::ffff:127.0.0.1]",
        "https://[::]",
        "https://0.0.0.0",
        "https://stand-in.localhost",
        "https://localhost.",
    ] {
        assert_eq!(
            check_base_url(Environment::Live, key, url),
            Err(SettingsError::StandInInLive(key)),
            "{url}"
        );
    }
    for url in [
        "https://localhost.example.com",
        "https://fake@api.example.com/v1",
        "https://[2001:db8::1]:443",
    ] {
        assert_eq!(check_base_url(Environment::Live, key, url), Ok(()), "{url}");
    }
}

/// SEC-032 (L-2651): the license base URL is judged and kept without the spaces around it, so a
/// local host behind one never starts a live app.
#[test]
fn l2651_the_license_url_is_trimmed_before_it_is_judged() {
    let key = "LAFTLY_LICENSE_BASE_URL";
    let set = |url| Settings::from_pairs(live_pairs(&[(key, url)]));
    for url in ["https://localhost ", " https://127.0.0.1\n"] {
        assert_eq!(
            set(url).unwrap_err(),
            SettingsError::StandInInLive(key),
            "{url:?}"
        );
    }
    let kept = set(" https://lists.example.com/v1 ").unwrap();
    assert_eq!(
        kept.license_base_url(),
        Some("https://lists.example.com/v1")
    );
}

/// SEC-016, D-1309 (L-2652): the public base URL is an origin, so one with user info is refused,
/// by key only.
#[test]
fn l2652_a_public_url_with_user_info_stops_startup() {
    let key = "LAFTLY_PUBLIC_BASE_URL";
    for url in [
        "https://fake:fake@www.example.com",
        "https://fake@www.example.com/",
        "https://@www.example.com",
    ] {
        let err = Settings::from_pairs(live_pairs(&[(key, url)])).unwrap_err();
        assert_eq!(err, SettingsError::Invalid(key), "{url}");
        assert!(!err.to_string().contains("fake"));
    }
    let plain = Settings::from_pairs(live_pairs(&[(key, "https://www.example.com/")])).unwrap();
    assert_eq!(plain.public_base_url(), Some("https://www.example.com"));
}

/// OPS-039, D-4448 (L-2654): a scorecard line in percent is at most 100; 0, 100 and the lines in
/// dollars, hours, minutes and counts stay free.
#[test]
fn l2654_a_scorecard_percent_over_100_stops_startup() {
    let set = |key: &str, value| Settings::from_pairs(pairs(&[(key, value)], "dev"));
    for stem in [
        "QUOTED_24H",
        "TWO_QUOTES_24H",
        "PICKS_PER_QUOTED",
        "PICKS_CONFIRMED",
        "FREE_SHARE",
        "INTAKE_CARD_STEP",
        "SIGNUPS_ACTIVE_15MIN",
        "REFUNDS",
        "BANK_DISPUTES",
        "PAYING_AGAIN_60D",
    ] {
        for line in ["GO", "STOP"] {
            let key = format!("LAFTLY_SCORECARD_{stem}_{line}");
            let err = set(&key, "101").unwrap_err().to_string();
            assert!(err.contains(&key) && !err.contains("101"), "{err}");
            assert!(set(&key, "100").is_ok() && set(&key, "0").is_ok(), "{key}");
        }
    }
    for free in [
        "AVERAGE_FEE_DOLLARS_GO",
        "REQUESTS_PER_WEEK_GO",
        "LADDER_50K",
    ] {
        assert!(set(&format!("LAFTLY_SCORECARD_{free}"), "101").is_ok());
    }
}

#[test]
fn fee_review_limits_are_bounded() {
    let parse = |p, n| {
        Settings::from_pairs(pairs(
            &[
                ("LAFTLY_FLAG_EDGE_PERCENT", p),
                ("LAFTLY_FLAG_EDGE_COUNT", n),
            ],
            "dev",
        ))
    };
    let limits = parse("50", "10").unwrap().owner_flag_limits();
    assert_eq!((limits.edge_percent, limits.edge_count), (50, 10));
    for (p, n) in [
        ("0", "3"),
        ("51", "3"),
        ("5", "0"),
        ("5", "11"),
        ("300", "1"),
    ] {
        assert!(parse(p, n).is_err());
    }
}
