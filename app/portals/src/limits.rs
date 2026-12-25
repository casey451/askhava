//! The portals' rate limits: sign-in links, code sends and code tries, owner password tries,
//! business sign-ups and quote submissions, per client IP, per business and for everyone
//! (SEC-014, SEC-015, SEC-020, SEC-040, PICK-055, D-491, D-1837, T089).
//!
//! Every limit runs through `intake::api::admit` (one atomic counter per bucket, narrowest
//! first, except that a sign-in link request counts its IP first (SEC-004); one High alert per
//! scope and window on the first refusal). The client IP is the one
//! `core::api::ClientIpPolicy::client_ip` reads: the edge header `LAFTLY_CLIENT_IP_HEADER` names,
//! `CF-Connecting-IP` only on a proxied hostname from Cloudflare's ranges, never
//! `X-Forwarded-For` (SEC-040). These limits sit in front of T272's per-member link cap and
//! per-link code-try cap in `business_auth.rs` and count requests, never links or tries (D-1837).
//! Owner sign-in (D-4294): every `POST` admits [`admit_owner_ip`] first; a passkey answer is
//! checked before the password and only an unverified one is counted in [`OWNER_TRIES_ALL`]
//! ([`admit_owner_account`]), so junk passwords never lock the passkey path (SEC-040, D-492);
//! every other `POST` admits [`admit_owner_account`] before any argon2. Every per-address
//! owner limit (sign-in included) keys an IPv6 client by its /64 (`ip_prefix`).
//! Each portal route calls its `admit_*` first and, on a refusal, answers as for any failure.

use std::net::{IpAddr, Ipv6Addr};

use jiff::Timestamp;
use laftly_intake::api::{Admission, Key, Limit, LimitError, admit, admit_with};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// Sign-in link requests per client IP per hour (SEC-014, SEC-020).
pub const LINKS_PER_IP: Limit = Limit::hourly("portals.signin_links_per_ip", 10);
/// Sign-in link requests one client IP may make for one business per hour: under the member's own
/// 5 in 15 minutes and [`LINKS_PER_BUSINESS`], so one address can't use up either (SEC-014, L-3189).
pub const LINKS_PER_IP_AND_BUSINESS: Limit =
    Limit::hourly("portals.signin_links_per_ip_and_business", 4).quiet();
/// Sign-in link requests per business per hour, all its members together (SEC-014, D-1837).
pub const LINKS_PER_BUSINESS: Limit = Limit::hourly("portals.signin_links_per_business", 10);
/// Code tries (pick, sign-in and data codes) per client IP per hour (SEC-020).
pub const CODE_TRIES_PER_IP: Limit = Limit::hourly("portals.code_tries_per_ip", 20);
/// Code tries per business per hour, all its links together (SEC-020, D-1837).
pub const CODE_TRIES_PER_BUSINESS: Limit = Limit::hourly("portals.code_tries_per_business", 20);
/// Code-send requests per client IP per hour, numbers on file or not (SEC-014, PICK-055).
pub const CODE_SENDS_PER_IP: Limit = Limit::hourly("portals.code_sends_per_ip", 10);
/// Portal Verify sends per destination (her vault contact) per Arizona day (PICK-055).
pub const CODE_SENDS_PER_NUMBER: Limit = Limit::daily("portals.code_sends_per_number", 5);
/// Web-chat code sends per destination (her vault contact) per Arizona day (PICK-055): the portals'
/// ceiling on a counter of its own. The chat shows a refusal and the sign-in counts only numbers on
/// file, so one shared counter would tell a stranger which numbers are on file (SEC-008, D-7638).
pub const CHAT_CODE_SENDS_PER_NUMBER: Limit = Limit::daily(
    "portals.chat_code_sends_per_number",
    CODE_SENDS_PER_NUMBER.max,
);
/// Web-chat code sends one client IP may ask for one destination per Arizona day: under
/// [`CHAT_CODE_SENDS_PER_NUMBER`], so one address can't use up her codes (SEC-014, D-7638).
pub const CHAT_CODE_SENDS_PER_IP_AND_NUMBER: Limit =
    Limit::daily("portals.chat_code_sends_per_ip_and_number", 4).quiet();
/// Web-chat code sends for everyone per Arizona day: well under the shared [`verify_all`], so
/// numbers typed in the chat can't stop the portals' and Confirm's codes (PICK-055, D-7638).
pub const CHAT_CODE_SENDS_ALL: Limit = Limit::daily("portals.chat_code_sends_all", 200);
/// New-device sign-in code sends per member per Arizona day, apart from [`CODE_SENDS_PER_NUMBER`]
/// so they never use up the member's Confirm and step-up codes (SEC-014, PICK-055, D-7640).
pub const SIGNIN_CODE_SENDS_PER_MEMBER: Limit =
    Limit::daily("portals.signin_code_sends_per_member", 5);
/// New backup choices and share ticks the final Pick stores per client IP per hour (SEC-014,
/// PICK-047, L-3104): twice [`CODE_SENDS_PER_IP`], since a changed mind also needs a code.
pub const PICK_CHOICES_PER_IP: Limit =
    Limit::hourly("portals.pick_choices_per_ip", 2 * CODE_SENDS_PER_IP.max).quiet();
/// Owner password tries per client IP per hour (SEC-020, SEC-040).
pub const OWNER_TRIES_PER_IP: Limit = Limit::hourly("portals.owner_tries_per_ip", 5);
/// Owner password tries on the one owner account per hour, from any IP (SEC-040).
pub const OWNER_TRIES_ALL: Limit = Limit::hourly("portals.owner_tries_all", 20);
/// Owner step-up tries per owner session per hour (SEC-020, SEC-043, D-4294).
pub const OWNER_STEP_UPS_PER_SESSION: Limit =
    Limit::hourly("portals.owner_step_ups_per_session", 5);
/// Owner step-up tries per client address (an IPv6 /64) per hour (SEC-020, SEC-040, D-4294).
pub const OWNER_STEP_UPS_PER_IP: Limit = Limit::hourly("portals.owner_step_ups_per_ip", 10);
/// Owner passkey sign-in challenges per client address (an IPv6 /64) per hour (SEC-014, D-4294).
pub const OWNER_CHALLENGES_PER_IP: Limit =
    Limit::hourly("portals.owner_passkey_challenges_per_ip", 10);
/// Business sign-ups per client IP per Arizona day (SEC-014).
pub const SIGNUPS_PER_IP: Limit = Limit::daily("portals.signups_per_ip", 5);
/// Business sign-ups for everyone per Arizona day (SEC-014).
pub const SIGNUPS_ALL: Limit = Limit::daily("portals.signups_all", 50);
/// Quote submissions per business per hour (SEC-014).
pub const QUOTES_PER_BUSINESS: Limit = Limit::hourly("portals.quotes_per_business", 30);
/// Quote submissions per client IP per hour (SEC-014).
pub const QUOTES_PER_IP: Limit = Limit::hourly("portals.quotes_per_ip", 60);

/// The portal Verify sends for everyone per Arizona day; past `threshold` sends stop and a High
/// alert is raised (PICK-055); a threshold below one counts as one so valid sends are not all refused.
#[must_use]
pub const fn verify_all(threshold: i32) -> Limit {
    Limit::daily("portals.verify_daily_cap", at_least_one(threshold))
}

fn with_business(
    ip: IpAddr,
    ip_limit: Limit,
    business: Option<(Limit, Uuid)>,
) -> Vec<(Limit, Key)> {
    let mut checks = vec![(ip_limit, Key::Ip(ip))];
    checks.extend(business.map(|(limit, id)| (limit, Key::Record(id))));
    checks
}

/// SEC-014, SEC-004, L-3189: a sign-in link request's checks: the address first and once, on file
/// or not and for however many `businesses`, so what is left of its own limit never tells whether
/// an email is on file; then, per business, this address for this business and the business, so
/// one address can't use up a business's links.
fn link_checks(ip: IpAddr, businesses: &[Uuid]) -> Vec<(Limit, Key)> {
    let per_business = businesses.iter().flat_map(|&id| {
        [
            (LINKS_PER_IP_AND_BUSINESS, Key::IpRecord(ip, id)),
            (LINKS_PER_BUSINESS, Key::Record(id)),
        ]
    });
    std::iter::once((LINKS_PER_IP, Key::Ip(ip)))
        .chain(per_business)
        .collect()
}

/// SEC-014, SEC-020: a business sign-in link request from `ip` for `business` (when the email
/// is on file); T272's per-member link cap still applies after it (D-1837).
///
/// # Errors
///
/// [`LimitError`]: refuse the request.
pub async fn admit_sign_in_link(
    pool: &PgPool,
    (ip, business): (IpAddr, Option<Uuid>),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit(pool, &link_checks(ip, business.as_slice()), now).await
}

/// [`admit_sign_in_link`] for every one of `businesses` the email is on file for (none when it is
/// on file for no one), counted on the request's own connection `conn`, which the link request
/// already holds for its lookups, so it never waits on a second (SEC-014, D-3041; L-0049).
///
/// # Errors
///
/// [`LimitError`]: refuse the request.
pub async fn admit_sign_in_link_on(
    conn: &mut PgConnection,
    (ip, businesses): (IpAddr, &[Uuid]),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit_with(conn, &link_checks(ip, businesses), now).await
}

/// SEC-020: one code try (a pick code, a sign-in code or a data-request code) from `ip`, and for
/// `business` on a business link; T272's per-link try cap still applies after it (D-1837).
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_code_try(
    pool: &PgPool,
    (ip, business): (IpAddr, Option<Uuid>),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let business = business.map(|id| (CODE_TRIES_PER_BUSINESS, id));
    admit(pool, &with_business(ip, CODE_TRIES_PER_IP, business), now).await
}

/// [`admit_code_try`] counted on the caller's own connection `conn`, for a step that already
/// holds one, so it never waits on a second (SEC-020, D-3041; L-0049).
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_code_try_on(
    conn: &mut PgConnection,
    (ip, business): (IpAddr, Option<Uuid>),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let business = business.map(|id| (CODE_TRIES_PER_BUSINESS, id));
    admit_with(conn, &with_business(ip, CODE_TRIES_PER_IP, business), now).await
}

/// The two counters an unknown number's code send spends in place of the per-number and global
/// counts, so both answers do the same database work (SEC-008, PICK-055, D-1954). Its ceiling is
/// never reached, so it never refuses or alerts.
pub const CODE_SENDS_UNKNOWN: Limit = Limit::daily("portals.code_sends_unknown", i32::MAX);

/// SEC-014, PICK-055, SEC-008: a homeowner-portal code send. Every request counts against `ip`
/// first, on file or not; a number on file (`contact`) then counts 5 a day and the global
/// `threshold`, whose first refusal raises the High alert. An unknown number spends two
/// [`CODE_SENDS_UNKNOWN`] counters instead, the same three upserts as a known one, and sends
/// nothing (identical work and timing, TD-PICK-36).
///
/// # Errors
///
/// [`LimitError`]: send nothing and answer as always.
pub async fn admit_code_send(
    pool: &PgPool,
    (ip, contact): (IpAddr, Option<Uuid>),
    (now, threshold): (Timestamp, i32),
) -> Result<Admission, LimitError> {
    let ip_check = (CODE_SENDS_PER_IP, Key::Ip(ip));
    let checks = match contact {
        Some(contact) => [
            ip_check,
            (CODE_SENDS_PER_NUMBER, Key::Record(contact)),
            (verify_all(threshold), Key::All),
        ],
        None => [
            ip_check,
            (CODE_SENDS_UNKNOWN, Key::Record(Uuid::nil())),
            (CODE_SENDS_UNKNOWN, Key::All),
        ],
    };
    admit(pool, &checks, now).await
}

/// SEC-014, PICK-047, L-3104: one final Pick from `ip` that would store a new backup choice or share
/// tick, counted on the caller's own connection `conn` (D-3041). A repeated press is not counted.
///
/// # Errors
///
/// [`LimitError`]: store nothing.
pub async fn admit_pick_choice_on(
    conn: &mut PgConnection,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit_with(conn, &[(PICK_CHOICES_PER_IP, Key::Ip(ip))], now).await
}

/// SEC-014, D-7638: the first check of a web-chat code send: the portals' per-IP counter alone,
/// before the typed number is looked up or stored. Counted on the caller's own connection `conn`
/// (D-3041).
///
/// # Errors
///
/// [`LimitError`]: send nothing.
pub async fn admit_chat_code_ip_on(
    conn: &mut PgConnection,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit_with(conn, &[(CODE_SENDS_PER_IP, Key::Ip(ip))], now).await
}

/// SEC-014, PICK-055, D-7638: the rest of a web-chat code send's checks, after
/// [`admit_chat_code_ip_on`]: this address for this `contact`, the contact, the chat's own total,
/// then the portals' global `threshold`.
///
/// # Errors
///
/// [`LimitError`]: send nothing.
pub async fn admit_chat_code_send_on(
    conn: &mut PgConnection,
    (ip, contact): (IpAddr, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<Admission, LimitError> {
    let checks = [
        (
            CHAT_CODE_SENDS_PER_IP_AND_NUMBER,
            Key::IpRecord(ip, contact),
        ),
        (CHAT_CODE_SENDS_PER_NUMBER, Key::Record(contact)),
        (CHAT_CODE_SENDS_ALL, Key::All),
        (verify_all(threshold), Key::All),
    ];
    admit_with(conn, &checks, now).await
}

/// SEC-014, PICK-055, D-7640: a new-device sign-in code send to `member` from `ip`: the address,
/// then the member's own [`SIGNIN_CODE_SENDS_PER_MEMBER`], then the global `threshold` that
/// [`admit_code_send`] counts too.
///
/// # Errors
///
/// [`LimitError`]: send nothing.
pub async fn admit_signin_code_send(
    pool: &PgPool,
    (ip, member): (IpAddr, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<Admission, LimitError> {
    let checks = [
        (CODE_SENDS_PER_IP, Key::Ip(ip)),
        (SIGNIN_CODE_SENDS_PER_MEMBER, Key::Record(member)),
        (verify_all(threshold), Key::All),
    ];
    admit(pool, &checks, now).await
}

/// SEC-020, SEC-040: one owner password try from `ip`, by IP then for the account: the same
/// two counts as [`admit_owner_ip`] and then [`admit_owner_account`].
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_owner_password(
    pool: &PgPool,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let checks = [
        (OWNER_TRIES_PER_IP, Key::Ip(ip_prefix(ip))),
        (OWNER_TRIES_ALL, Key::All),
    ];
    admit(pool, &checks, now).await
}

/// SEC-020, SEC-040, D-4294: one owner sign-in `POST` from `ip`, a passkey answer included;
/// the first check of every one.
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_owner_ip(
    pool: &PgPool,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit(pool, &[(OWNER_TRIES_PER_IP, Key::Ip(ip_prefix(ip)))], now).await
}

/// SEC-020, SEC-040, D-4294: one owner try counted for the account, from any address: every
/// sign-in `POST` without a passkey answer before its argon2, and an unverified passkey answer.
/// A verified passkey answer never calls it, so the passkey path is never hard-locked (D-492).
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_owner_account(pool: &PgPool, now: Timestamp) -> Result<Admission, LimitError> {
    admit(pool, &[(OWNER_TRIES_ALL, Key::All)], now).await
}

/// The address a per-address owner limit counts (D-4294): an IPv4 address whole, an IPv6
/// address by its /64, so one host cannot spread its tries across its own prefix. An
/// IPv4-mapped IPv6 address (`::ffff:a.b.c.d`) counts as its IPv4 address whole, so an
/// IPv4 client cannot land in the one shared bucket of the /64 `::`.
fn ip_prefix(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return IpAddr::V4(v4);
            }
            let bits = u128::from(v6) & !u128::from(u64::MAX);
            IpAddr::V6(Ipv6Addr::from(bits))
        }
    }
}

/// SEC-020, SEC-043, D-4294: one owner step-up try on `session` from `ip`: 5 per session and 10
/// per address (an IPv6 /64) an hour, before any TOTP check.
///
/// # Errors
///
/// [`LimitError`]: refuse the try.
pub async fn admit_owner_step_up(
    pool: &PgPool,
    (session, ip): (Uuid, IpAddr),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let checks = [
        (OWNER_STEP_UPS_PER_SESSION, Key::Record(session)),
        (OWNER_STEP_UPS_PER_IP, Key::Ip(ip_prefix(ip))),
    ];
    admit(pool, &checks, now).await
}

/// SEC-014, SEC-040, D-4294: one passkey sign-in challenge issued to `ip`: 10 per address (an
/// IPv6 /64) an hour, so no one address fills the challenge table.
///
/// # Errors
///
/// [`LimitError`]: issue nothing.
pub async fn admit_owner_passkey_challenge(
    pool: &PgPool,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    admit(
        pool,
        &[(OWNER_CHALLENGES_PER_IP, Key::Ip(ip_prefix(ip)))],
        now,
    )
    .await
}

/// SEC-014: one business sign-up from `ip`: 5 per IP and 50 for everyone per Arizona day.
///
/// # Errors
///
/// [`LimitError`]: refuse the sign-up.
pub async fn admit_sign_up(
    pool: &PgPool,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let checks = [(SIGNUPS_PER_IP, Key::Ip(ip)), (SIGNUPS_ALL, Key::All)];
    admit(pool, &checks, now).await
}

/// SEC-014: one quote submission by `business`, from `ip` when it came by the web.
///
/// # Errors
///
/// [`LimitError`]: refuse the submission.
pub async fn admit_quote(
    pool: &PgPool,
    (business, ip): (Uuid, Option<IpAddr>),
    now: Timestamp,
) -> Result<Admission, LimitError> {
    let mut checks = vec![(QUOTES_PER_BUSINESS, Key::Record(business))];
    checks.extend(ip.map(|ip| (QUOTES_PER_IP, Key::Ip(ip))));
    admit(pool, &checks, now).await
}

/// L-0383: a configured Verify threshold below one is one, never zero or negative.
const fn at_least_one(threshold: i32) -> i32 {
    if threshold < 1 { 1 } else { threshold }
}

#[cfg(test)]
mod tests {
    //! The address a per-address owner limit counts (D-4294, TD-SEC-75).

    use std::net::IpAddr;

    use super::ip_prefix;

    fn key(text: &str) -> IpAddr {
        ip_prefix(text.parse().expect("a fake test address"))
    }

    /// An IPv4 address counts whole, an IPv6 address by its /64, and an IPv4-mapped IPv6
    /// address as its own IPv4 address, never as the shared /64 `::` (D-4294).
    #[test]
    fn owner_limits_key_each_client_by_its_own_address() {
        assert_eq!(key("192.0.2.7"), key("192.0.2.7"));
        assert_ne!(key("192.0.2.7"), key("192.0.2.8"));
        assert_eq!(key("2001:db8::1"), key("2001:db8::ffff:2"));
        assert_ne!(key("2001:db8::1"), key("2001:db8:0:1::1"));
        assert_eq!(key("::ffff:192.0.2.7"), key("192.0.2.7"));
        assert_ne!(key("::ffff:192.0.2.7"), key("::ffff:198.51.100.9"));
    }
}
