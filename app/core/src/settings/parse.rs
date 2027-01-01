//! Reads and checks each setting's value; an error names the setting and never shows the value.
//! `Settings::from_pairs` calls these once at startup.
//! Requirements: SEC-001, SEC-002, SEC-003, SEC-032, SEC-036.

use std::collections::HashMap;

use secrecy::SecretString;

use crate::web_host::web_host;

use super::keys::{
    ALLOW_LIST_LIVE, ALLOW_LIST_TEST, BACKUP_DATABASE_URL, DB_POOL_MAX, DB_VOLUME_BYTES,
    DEFAULT_GOLDEN_TARGET_PERCENT, DEFAULT_POOL_MAX, DEFAULT_REQUEST_TIMEOUT_SECS,
    DEFAULT_SET_ASIDE_BASIS_POINTS, DEFAULT_SPOT_CHECK_EVERY_DAYS, EXPORT_RECIPIENT, GOLDEN_TARGET,
    KEYS, LAUNCH_DATE, LICENSE_BASE_URL, LIVE_MARKERS, LOG_LEVEL, MAIN_NUMBER, PREFIX,
    PUBLIC_BASE_URL, REQUEST_TIMEOUT_SECS, SCORECARD_DEFAULTS, SCORECARD_PERCENTS,
    SECURITY_EVENTS_PER_MINUTE, SET_ASIDE, SPOT_CHECK_EVERY_DAYS, STRIPE_PUBLISHABLE_KEY,
    STRIPE_SECRET_KEY, TEST_MARKERS,
};
use super::{AllowList, Environment, OwnerFlagLimits, SettingsError, Vendor};

/// Checks a vendor base URL for its environment (SEC-002, SEC-032; TD-SEC-13):
/// live accepts only `https://` to a non-local host; all environments refuse an
/// `http://` URL to a non-local host. Elsewhere `https://`, a loopback
/// `http://` stand-in and a `file://` stand-in directory are allowed. The
/// host is read as the HTTP client's WHATWG parser reads it (`web_host`), so a
/// local host in any spelling counts as local. White space or a
/// control character anywhere is refused, since the client drops some of them;
/// only the path of a stand-in directory may hold a space.
///
/// # Errors
///
/// [`SettingsError::StandInInLive`] for a stand-in or local URL in live, and
/// [`SettingsError::Invalid`] for any other scheme, a remote `http://` elsewhere,
/// a space or control character, or a host no client reads.
pub fn check_base_url(
    environment: Environment,
    key: &'static str,
    url: &str,
) -> Result<(), SettingsError> {
    let (scheme, rest) = url.split_once("://").ok_or(SettingsError::Invalid(key))?;
    if !matches!(scheme, "https" | "http" | "file") {
        return Err(SettingsError::Invalid(key));
    }
    if environment != Environment::Live && scheme == "file" {
        return Ok(());
    }
    if url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(SettingsError::Invalid(key));
    }
    if environment != Environment::Live {
        let host = web_host(rest).ok_or(SettingsError::Invalid(key))?;
        if scheme == "http" && !host.is_local() {
            return Err(SettingsError::Invalid(key));
        }
        return Ok(());
    }
    let host = web_host(rest).ok_or(SettingsError::Invalid(key))?;
    if scheme != "https" || host.is_local() {
        return Err(SettingsError::StandInInLive(key));
    }
    Ok(())
}

/// Whether `url` is an `http` or `https` URL whose host the HTTP client reads as this machine, in
/// any spelling (SEC-002, SEC-032): the only place a stand-in with no sandbox may be.
#[must_use]
pub fn is_local_base_url(url: &str) -> bool {
    let read = url
        .split_once("://")
        .filter(|(scheme, _)| matches!(*scheme, "https" | "http"));
    read.and_then(|(_, rest)| web_host(rest))
        .is_some_and(|host| host.is_local())
}

/// The lower-cased host of a URL's remainder after `://`, with any userinfo,
/// port, path, query and fragment removed; an IPv6 host keeps no brackets.
fn url_host(rest: &str) -> String {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => host_port.split(':').next().unwrap_or_default(),
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// The license-lookup base URL, when set, trimmed, passes [`check_base_url`].
pub(super) fn license_base_url(
    environment: Environment,
    raw: Option<String>,
) -> Result<Option<String>, SettingsError> {
    let url = raw.map(|u| u.trim().to_owned());
    if let Some(url) = &url {
        check_base_url(environment, LICENSE_BASE_URL, url)?;
    }
    Ok(url)
}

/// `LAFTLY_PUBLIC_BASE_URL`, if set: an `http` or `https` origin passing [`check_base_url`]
/// (`https` to a non-local host in live), with no user info, path, query or fragment; a
/// trailing slash is dropped. The routes are served at the root and Twilio signs this base plus the route path, so a
/// path here would break every signature check (SEC-016).
pub(super) fn public_base_url(
    environment: Environment,
    raw: Option<String>,
) -> Result<Option<String>, SettingsError> {
    let Some(url) = raw.map(|u| u.trim().trim_end_matches('/').to_owned()) else {
        return Ok(None);
    };
    let host = match url.split_once("://") {
        Some(("https" | "http", rest)) if !rest.contains(['/', '@']) => url_host(rest),
        _ => String::new(),
    };
    if host.is_empty() || url.contains(['?', '#']) {
        return Err(SettingsError::Invalid(PUBLIC_BASE_URL));
    }
    check_base_url(environment, PUBLIC_BASE_URL, &url)?;
    Ok(Some(url))
}

/// PRIV-024: the export recipient and the backup role's URL; the recipient is refused at
/// load unless it is an X25519 `age1` key, so an `ssh-` recipient or a passphrase never reaches
/// the export.
pub(super) fn export_keys(
    raw: &mut HashMap<&'static str, String>,
) -> Result<(Option<String>, Option<SecretString>), SettingsError> {
    let url = raw.remove(BACKUP_DATABASE_URL).map(SecretString::from);
    let Some(key) = raw.remove(EXPORT_RECIPIENT).map(|k| k.trim().to_owned()) else {
        return Ok((None, url));
    };
    let valid = key.len() == 62
        && key.starts_with("age1")
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    valid
        .then_some((Some(key), url))
        .ok_or(SettingsError::Invalid(EXPORT_RECIPIENT))
}

pub(super) fn collect<I>(pairs: I) -> Result<HashMap<&'static str, String>, SettingsError>
where
    I: IntoIterator<Item = (String, String)>,
{
    let mut raw = HashMap::new();
    for (name, value) in pairs {
        if !name.starts_with(PREFIX) {
            continue;
        }
        let key = KEYS
            .iter()
            .find(|known| **known == name)
            .ok_or(SettingsError::Unknown(name))?;
        if !value.trim().is_empty() {
            raw.insert(*key, value);
        }
    }
    Ok(raw)
}

pub(super) fn required(
    raw: &mut HashMap<&'static str, String>,
    key: &'static str,
) -> Result<String, SettingsError> {
    raw.remove(key).ok_or(SettingsError::Missing(key))
}

/// SEC-002: every value is scanned, so a setting added later is covered too.
pub(super) fn check_key_markers(
    environment: Environment,
    raw: &HashMap<&'static str, String>,
) -> Result<(), SettingsError> {
    let has = |value: &str, markers: &[&str]| markers.iter().any(|marker| value.contains(marker));
    for (key, value) in raw {
        if environment != Environment::Live && has(value, LIVE_MARKERS) {
            return Err(SettingsError::LiveKeyOutsideLive(key));
        }
        if environment == Environment::Live && has(value, TEST_MARKERS) {
            return Err(SettingsError::TestKeyInLive(key));
        }
    }
    Ok(())
}

/// SEC-036, SEC-003: live needs every identifier and both lists, so the
/// foreign-account check always runs there; test needs its own list; dev and
/// CI only refuse a live identifier.
pub(super) fn check_accounts(
    environment: Environment,
    raw: &mut HashMap<&'static str, String>,
) -> Result<HashMap<Vendor, String>, SettingsError> {
    let test = optional_list(raw, ALLOW_LIST_TEST)?;
    let live = optional_list(raw, ALLOW_LIST_LIVE)?;
    let (own, other) = match environment {
        Environment::Live => (
            Some(require_list(live, ALLOW_LIST_LIVE)?),
            Some(require_list(test, ALLOW_LIST_TEST)?),
        ),
        Environment::Test => (Some(require_list(test, ALLOW_LIST_TEST)?), live),
        Environment::Dev | Environment::Ci => (None, live),
    };
    let mut accounts = HashMap::new();
    for vendor in Vendor::ALL {
        let Some(id) = raw.remove(vendor.key()) else {
            if environment == Environment::Live {
                return Err(SettingsError::Missing(vendor.key()));
            }
            continue;
        };
        if other
            .as_ref()
            .is_some_and(|list| list.contains(vendor, &id))
        {
            return Err(SettingsError::ForeignAccount(vendor.key()));
        }
        if own.as_ref().is_some_and(|list| !list.contains(vendor, &id)) {
            return Err(SettingsError::NotAllowed(vendor.key()));
        }
        accounts.insert(vendor, id.trim().to_owned());
    }
    Ok(accounts)
}

/// Comma-separated code names, each trimmed, empty ones dropped (OPS-047).
pub(super) fn code_names(raw: Option<String>) -> Vec<String> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn optional_list(
    raw: &mut HashMap<&'static str, String>,
    key: &'static str,
) -> Result<Option<AllowList>, SettingsError> {
    raw.remove(key)
        .map(|list| AllowList::parse(key, &list))
        .transpose()
}

fn require_list(list: Option<AllowList>, key: &'static str) -> Result<AllowList, SettingsError> {
    list.ok_or(SettingsError::Missing(key))
}

pub(super) fn pool_max(raw: Option<String>) -> Result<u32, SettingsError> {
    let Some(raw) = raw else {
        return Ok(DEFAULT_POOL_MAX);
    };
    match raw.trim().parse::<u32>() {
        Ok(max @ 1..=100) => Ok(max),
        _ => Err(SettingsError::Invalid(DB_POOL_MAX)),
    }
}

pub(super) fn request_timeout_secs(raw: Option<String>) -> Result<u64, SettingsError> {
    let Some(raw) = raw else {
        return Ok(DEFAULT_REQUEST_TIMEOUT_SECS);
    };
    match raw.trim().parse::<u64>() {
        Ok(secs @ 10..=300) => Ok(secs),
        _ => Err(SettingsError::Invalid(REQUEST_TIMEOUT_SECS)),
    }
}

/// OPS-052: the volume size is a whole number of bytes above 0, `None` when unset; a bad value
/// names only the key.
pub(super) fn volume_bytes(raw: Option<String>) -> Result<Option<u64>, SettingsError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    match raw.trim().parse::<u64>() {
        Ok(n) if n > 0 => Ok(Some(n)),
        _ => Err(SettingsError::Invalid(DB_VOLUME_BYTES)),
    }
}

pub(super) fn per_minute(raw: Option<String>) -> Result<Option<u32>, SettingsError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    match raw.trim().parse::<u32>() {
        Ok(n) if n > 0 => Ok(Some(n)),
        _ => Err(SettingsError::Invalid(SECURITY_EVENTS_PER_MINUTE)),
    }
}

/// CALL-022: `LAFTLY_MAIN_NUMBER`, if set, is `+` and 8 to 15 digits, the first not 0 (E.164);
/// a bad value is refused by key only.
pub(super) fn main_number(raw: Option<String>) -> Result<Option<String>, SettingsError> {
    e164(raw, MAIN_NUMBER)
}

/// The phone setting `key`, if set, as E.164 (`+` and 8 to 15 digits, the first not 0, trimmed);
/// a bad value is refused by key only (CALL-022, OPS-035).
pub(super) fn e164(
    raw: Option<String>,
    key: &'static str,
) -> Result<Option<String>, SettingsError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let number = raw.trim();
    let digits = number.strip_prefix('+').unwrap_or_default();
    let e164 = (8..=15).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0');
    if e164 {
        Ok(Some(number.to_owned()))
    } else {
        Err(SettingsError::Invalid(key))
    }
}

pub(super) fn log_level(raw: Option<String>) -> Result<tracing::Level, SettingsError> {
    raw.map_or(Ok(tracing::Level::INFO), |level| {
        level
            .trim()
            .parse()
            .map_err(|_| SettingsError::Invalid(LOG_LEVEL))
    })
}

/// SEC-002: the Stripe secret key without the white space a paste leaves around it; only a live
/// key in live. A key with anything but printable ASCII inside fits no request header, so it
/// stops startup here instead of failing every Stripe call.
pub(super) fn stripe_key(
    environment: Environment,
    raw: Option<String>,
) -> Result<Option<SecretString>, SettingsError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let key = raw.trim();
    if !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(SettingsError::Invalid(STRIPE_SECRET_KEY));
    }
    let live = key.starts_with("sk_live_") || key.starts_with("rk_live_");
    if environment == Environment::Live && !live {
        return Err(SettingsError::TestKeyInLive(STRIPE_SECRET_KEY));
    }
    Ok(Some(SecretString::from(key)))
}

/// SEC-002: a publishable key is a `pk_test_` or `pk_live_` value; which one fits the environment
/// is [`check_key_markers`]' rule.
pub(super) fn publishable_key(raw: Option<String>) -> Result<Option<String>, SettingsError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let key = raw.trim();
    let body = key
        .strip_prefix("pk_test_")
        .or_else(|| key.strip_prefix("pk_live_"))
        .unwrap_or_default();
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(SettingsError::Invalid(STRIPE_PUBLISHABLE_KEY));
    }
    Ok(Some(key.to_owned()))
}

/// The launch is one RFC 3339 instant with its offset; a bad value names only the key.
pub(super) fn launch_date(raw: Option<String>) -> Result<Option<jiff::Timestamp>, SettingsError> {
    raw.map(|raw| {
        raw.trim()
            .parse::<jiff::Timestamp>()
            .map_err(|_| SettingsError::Invalid(LAUNCH_DATE))
    })
    .transpose()
}

/// FEE-046: the set-aside is a whole number of basis points from 0 to 10,000, 860 when
/// unset; a bad value names only the key.
pub(super) fn set_aside(raw: Option<String>) -> Result<u16, SettingsError> {
    let Some(raw) = raw else {
        return Ok(DEFAULT_SET_ASIDE_BASIS_POINTS);
    };
    match raw.trim().parse::<u16>() {
        Ok(points @ 0..=10_000) => Ok(points),
        _ => Err(SettingsError::Invalid(SET_ASIDE)),
    }
}

/// OPS-009: days from PostgreSQL's earliest timestamp (Julian day 0)
/// to the Unix epoch (Julian day 2,440,588). Any later report date supports
/// this full lookback in both PostgreSQL and Jiff.
pub const MAX_SPOT_CHECK_EVERY_DAYS: u32 = 2_440_588;

/// OPS-009's spot-check cadence (days above 0) and OPS-040's golden-set target (a whole percent
/// from 1 to 100), each its default when unset.
pub(super) fn owner_reports(
    raw: &mut HashMap<&'static str, String>,
) -> Result<(u32, u32), SettingsError> {
    let days = above_zero(raw, SPOT_CHECK_EVERY_DAYS, DEFAULT_SPOT_CHECK_EVERY_DAYS)?;
    if days > MAX_SPOT_CHECK_EVERY_DAYS {
        return Err(SettingsError::Invalid(SPOT_CHECK_EVERY_DAYS));
    }
    match above_zero(raw, GOLDEN_TARGET, DEFAULT_GOLDEN_TARGET_PERCENT)? {
        n @ 1..=100 => Ok((days, n)),
        _ => Err(SettingsError::Invalid(GOLDEN_TARGET)),
    }
}

/// OPS-027, OPS-031, OPS-034: each flag number above 0, its default when unset; the
/// percent is at most 100.
pub(super) fn owner_flags(
    raw: &mut HashMap<&'static str, String>,
) -> Result<OwnerFlagLimits, SettingsError> {
    let d = OwnerFlagLimits::default();
    let mut bounded = |name, default: u8, max| {
        let value = above_zero(raw, name, default.into())?;
        u8::try_from(value)
            .ok()
            .filter(|n| *n <= max)
            .ok_or(SettingsError::Invalid(name))
    };
    let edge_percent = bounded("LAFTLY_FLAG_EDGE_PERCENT", d.edge_percent, 50)?;
    let edge_count = bounded("LAFTLY_FLAG_EDGE_COUNT", d.edge_count, 10)?;
    let mut key = |k: &'static str, default: u32| above_zero(raw, k, default);
    let limits = OwnerFlagLimits {
        edge_percent,
        edge_count,
        crowded_businesses: key("LAFTLY_FLAG_CROWDED_BUSINESSES", d.crowded_businesses)?,
        crowded_median_quotes: key("LAFTLY_FLAG_CROWDED_MEDIAN_QUOTES", d.crowded_median_quotes)?,
        no_or_other_percent: key("LAFTLY_FLAG_NO_OR_OTHER_PERCENT", d.no_or_other_percent)?,
        no_or_other_months: key("LAFTLY_FLAG_NO_OR_OTHER_MONTHS", d.no_or_other_months)?,
        lapsed_picks: key("LAFTLY_FLAG_LAPSED_PICKS", d.lapsed_picks)?,
        repeat_requests: key("LAFTLY_FLAG_REPEAT_REQUESTS", d.repeat_requests)?,
        window_days: key("LAFTLY_FLAG_WINDOW_DAYS", d.window_days)?,
    };
    if limits.no_or_other_percent > 100 {
        return Err(SettingsError::Invalid("LAFTLY_FLAG_NO_OR_OTHER_PERCENT"));
    }
    Ok(limits)
}

/// Reads a whole number above 0, or `default` when unset; a bad value names only the key. It serves
/// the home page's threshold (WEB-028) and how often cards are spot-checked (OPS-009).
pub(super) fn above_zero(
    raw: &mut HashMap<&'static str, String>,
    key: &'static str,
    default: u32,
) -> Result<u32, SettingsError> {
    let Some(value) = raw.remove(key) else {
        return Ok(default);
    };
    match value.trim().parse::<u32>() {
        Ok(n @ 1..) => Ok(n),
        _ => Err(SettingsError::Invalid(key)),
    }
}

/// OPS-039: each scorecard line is a whole number, its default when unset, and at most 100
/// for a [`SCORECARD_PERCENTS`] measure; a bad value names only the key.
pub(super) fn scorecard(
    raw: &mut HashMap<&'static str, String>,
) -> Result<[u32; SCORECARD_DEFAULTS.len()], SettingsError> {
    let mut lines = [0; SCORECARD_DEFAULTS.len()];
    for (line, (key, default)) in lines.iter_mut().zip(SCORECARD_DEFAULTS) {
        let most = if is_percent(key) { 100 } else { u32::MAX };
        *line = match raw.remove(key).map(|value| value.trim().parse()) {
            None => default,
            Some(Ok(n)) if n <= most => n,
            Some(_) => return Err(SettingsError::Invalid(key)),
        };
    }
    Ok(lines)
}

/// Whether scorecard line `key` is a go or stop line of a [`SCORECARD_PERCENTS`] measure.
fn is_percent(key: &str) -> bool {
    let line = key.trim_start_matches("LAFTLY_SCORECARD_");
    let measure = line.strip_suffix("_GO").or(line.strip_suffix("_STOP"));
    measure.is_some_and(|m| SCORECARD_PERCENTS.contains(&m))
}
