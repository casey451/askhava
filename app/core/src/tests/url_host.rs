//! SEC-032, D-690 (Hermes L-2649): a live base URL is judged by the host the HTTP client's own
//! WHATWG parser reads, so no spelling of a local address (numeric, octal, hex, short, percent
//! or fullwidth) gets past [`check_base_url`]. Fake hosts only.

use std::net::{Ipv4Addr, Ipv6Addr};

use proptest::prelude::*;

use crate::settings::{Environment, SettingsError, check_base_url, is_local_base_url};

const KEY: &str = "LAFTLY_FAKE_BASE_URL";

/// Whether the client's parser (`reqwest::Url`, the WHATWG URL standard) reads a local host
/// from `url`; `None` where it refuses the URL or reads no host.
fn client_reads_local(url: &str) -> Option<bool> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        let ip: Ipv6Addr = inner.parse().ok()?;
        let v4 = ip.to_ipv4_mapped();
        return Some(
            ip.is_loopback()
                || ip.is_unspecified()
                || v4.is_some_and(|v| v.is_loopback() || v.is_unspecified()),
        );
    }
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Some(ip.is_loopback() || ip.is_unspecified());
    }
    let domain = host.trim_end_matches('.');
    Some(domain == "localhost" || domain.ends_with(".localhost"))
}

fn live(url: &str) -> Result<(), SettingsError> {
    check_base_url(Environment::Live, KEY, url)
}

/// L-2649: the spellings the client reads as `127.0.0.1`, `0.0.0.0` or `localhost` stop a live
/// startup; a real host that only looks alike still starts.
#[test]
fn a_local_host_in_any_spelling_the_client_reads_stops_live() {
    for url in [
        "https://0x7f.1/",
        "https://0177.0.0.1/",
        "https://0/",
        "https://%6Cocalhost/",
        "https://127.1/v1",
        "https://0x7F000001",
        "https://%31%32%37.0.0.1/",
        "https://LocalHost%2E/",
        "https://\u{ff4c}\u{ff4f}\u{ff43}\u{ff41}\u{ff4c}\u{ff48}\u{ff4f}\u{ff53}\u{ff54}/",
        "https://127\u{3002}0\u{3002}0\u{3002}1/",
        "https:///localhost/v1",
        "https://fake@0x7f.0.0.1:4010/v1",
        "https://[::ffff:7f00:1]/",
    ] {
        assert_eq!(
            client_reads_local(url),
            Some(true),
            "the client reads {url} as local"
        );
        assert_eq!(live(url), Err(SettingsError::StandInInLive(KEY)), "{url}");
    }
    for url in [
        "https://api.example.com/v1",
        "https://localhost.example.com",
        "https://0x7f.example.com",
        "https://127.example.com",
        "https://[2001:db8::1]:443",
    ] {
        assert_eq!(client_reads_local(url), Some(false), "{url}");
        assert_eq!(live(url), Ok(()), "{url}");
    }
}

/// SEC-032 (L-2651, D-7651): a URL with white space or a control character anywhere is refused by
/// its key alone, in every environment, since the client drops some of them and a check may not.
#[test]
fn a_url_with_white_space_or_a_control_character_is_refused() {
    for url in [
        "https://localhost ",
        "https://127.0.0.1 ",
        "https://127.0.0.1\u{a0}",
        "https://local\thost",
        "https://localhost\n",
        "https://api.example.com ",
        "https://api.example.com/v1 x",
        "https://api.example.com\u{0}",
    ] {
        for environment in [Environment::Live, Environment::Test, Environment::Ci] {
            assert_eq!(
                check_base_url(environment, KEY, url),
                Err(SettingsError::Invalid(KEY)),
                "{url:?}"
            );
        }
    }
    let folder = "file:///tmp/stand in";
    assert_eq!(check_base_url(Environment::Ci, KEY, folder), Ok(()));
}

/// Class guard: for any host text the client parses, a live startup is refused exactly when the
/// client would reach a local host.
fn host_text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("0".to_owned()),
        Just("0x".to_owned()),
        Just("0X7f".to_owned()),
        Just("127".to_owned()),
        Just("1".to_owned()),
        Just("00".to_owned()),
        Just("08".to_owned()),
        Just("255".to_owned()),
        Just(u32::MAX.to_string()),
        Just(u32::from(Ipv4Addr::LOCALHOST).to_string()),
        Just("localhost".to_owned()),
        Just("LOCALHOST".to_owned()),
        Just("example".to_owned()),
        Just("%6c".to_owned()),
        Just("%2e".to_owned()),
        Just("%30".to_owned()),
        Just("\u{ff10}".to_owned()),
        Just("\u{3002}".to_owned()),
        Just("a".to_owned()),
        Just("ff".to_owned()),
    ];
    let sep = prop_oneof![Just(""), Just("."), Just(".")];
    prop::collection::vec((piece, sep), 1..6)
        .prop_map(|parts| parts.into_iter().map(|(p, s)| format!("{p}{s}")).collect())
}

proptest! {
    #[test]
    fn live_refuses_exactly_what_the_client_reads_as_local(host in host_text()) {
        let url = format!("https://{host}/v1");
        if let Some(local) = client_reads_local(&url) {
            prop_assert_eq!(is_local_base_url(&url), local, "{}", url);
            let refused = live(&url) == Err(SettingsError::StandInInLive(KEY));
            prop_assert_eq!(refused, local, "{}", url);
        }
    }
}
