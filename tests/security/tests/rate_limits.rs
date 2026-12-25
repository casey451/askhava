//! Rate limits and brute-force stops (T089; TD-SEC-02, TD-SEC-19, TD-PICK-36 portal cases;
//! SEC-014, SEC-015, SEC-020, SEC-040, PICK-055): 5 new requests per phone per hour, a burst of
//! 100 fake requests blocked and alerted, code, link and owner-password brute force stopped,
//! exact counts across two pools, the client IP only from the edge header the setting names, and
//! the portal Verify caps. Every IP, ID and number is fake (documentation ranges).

use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue};
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::ClientIpPolicy;
use laftly_intake::api::{
    ALERT_TRIES, Admission, Key, Limit, LimitError, REQUESTS_ALL, REQUESTS_PER_IP,
    REQUESTS_PER_PHONE, admit, admit_new_request,
};
use laftly_portals::api::{
    CODE_SENDS_PER_IP, CODE_SENDS_PER_NUMBER, CODE_SENDS_UNKNOWN, CODE_TRIES_PER_BUSINESS,
    CODE_TRIES_PER_IP, LINKS_PER_BUSINESS, LINKS_PER_IP_AND_BUSINESS, OWNER_TRIES_ALL,
    OWNER_TRIES_PER_IP, OwnerAuth, QUOTES_PER_BUSINESS, SIGNUPS_ALL, admit_code_send,
    admit_code_try, admit_owner_password, admit_quote, admit_sign_in_link, admit_sign_up,
    passkey_sign_in_options, verify_all,
};
use sqlx::PgPool;
use sqlx::postgres::{PgPoolOptions, PgSslMode};
use sqlx::types::Uuid;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// 2026-09-22 12:00 UTC (5 a.m. in Arizona), the start of an hour.
fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_078_400).expect("time") + SignedDuration::from_secs(secs)
}

fn ip(n: u32) -> IpAddr {
    IpAddr::from([198, 51, (n / 250) as u8, (n % 250) as u8 + 1])
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x7e57_0000_0000_0000_0000_0000_0000_0000 + n)
}

/// How many of `outcomes` were admitted.
fn admitted(outcomes: &[Admission]) -> usize {
    outcomes
        .iter()
        .filter(|a| **a == Admission::Admitted)
        .count()
}

/// Every counter hit stored so far, all buckets together.
async fn counter_hits(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(SUM(hits), 0)::bigint FROM core.rate_limit")
        .fetch_one(pool)
        .await
        .expect("hits")
}

async fn alerts(pool: &PgPool, kind: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT severity FROM ops.alert WHERE kind = $1")
        .bind(kind)
        .fetch_all(pool)
        .await
        .expect("alerts")
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_02_five_new_requests_per_phone_per_hour_and_the_sixth_is_refused(pool: PgPool) {
    let mut outcomes = Vec::new();
    for n in 0..6 {
        let ask = admit_new_request(&pool, (id(1), Some(ip(n))), at(i64::from(n))).await;
        outcomes.push(ask.expect("counted"));
    }
    assert_eq!(admitted(&outcomes), 5);
    assert_eq!(outcomes[5], Admission::Refused(REQUESTS_PER_PHONE));
    assert_eq!(
        alerts(&pool, REQUESTS_PER_PHONE.scope).await,
        ["normal"],
        "one homeowner's limit is a digest line, not a High alert (D-1953)"
    );
    let next_hour = admit_new_request(&pool, (id(1), None), at(3_600)).await;
    assert_eq!(next_hour.expect("counted"), Admission::Admitted);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_02_a_burst_of_100_fake_requests_in_an_hour_is_blocked_and_alerted(pool: PgPool) {
    let mut spread = Vec::new();
    for n in 0..100 {
        let who = (id(u128::from(n)), Some(ip(n)));
        spread.push(
            admit_new_request(&pool, who, at(i64::from(n) * 30))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&spread), REQUESTS_ALL.max as usize);
    assert!(
        spread[40..]
            .iter()
            .all(|a| *a == Admission::Refused(REQUESTS_ALL))
    );
    assert_eq!(
        alerts(&pool, REQUESTS_ALL.scope).await,
        ["high"],
        "one alert, not 60"
    );
    let mut one_ip = Vec::new();
    for n in 0..100_u32 {
        let who = (id(1_000 + u128::from(n)), Some(ip(900)));
        one_ip.push(
            admit_new_request(&pool, who, at(7_200))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&one_ip), REQUESTS_PER_IP.max as usize);
    assert_eq!(alerts(&pool, REQUESTS_PER_IP.scope).await.len(), 1);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_02_brute_force_on_codes_links_and_owner_sign_in_stops_at_the_limits(pool: PgPool) {
    let mut tries = Vec::new();
    for _ in 0..25 {
        tries.push(
            admit_code_try(&pool, (ip(1), None), at(0))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&tries), CODE_TRIES_PER_IP.max as usize);
    let mut spread = Vec::new();
    for n in 0..25 {
        let ask = admit_code_try(&pool, (ip(10 + n), Some(id(7))), at(0)).await;
        spread.push(ask.expect("counted"));
    }
    assert_eq!(
        admitted(&spread),
        CODE_TRIES_PER_BUSINESS.max as usize,
        "IP hopping"
    );
    let mut links = Vec::new();
    for n in 0..15 {
        let ask = admit_sign_in_link(&pool, (ip(100 + n), Some(id(8))), at(0)).await;
        links.push(ask.expect("counted"));
    }
    assert_eq!(admitted(&links), LINKS_PER_BUSINESS.max as usize);
    let mut owner = Vec::new();
    for _ in 0..8 {
        owner.push(
            admit_owner_password(&pool, ip(200), at(0))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&owner), OWNER_TRIES_PER_IP.max as usize);
    let mut hopping = Vec::new();
    for n in 0..30 {
        hopping.push(
            admit_owner_password(&pool, ip(300 + n), at(0))
                .await
                .expect("counted"),
        );
    }
    let left = (OWNER_TRIES_ALL.max - OWNER_TRIES_PER_IP.max) as usize;
    assert_eq!(
        admitted(&hopping),
        left,
        "the account limit holds across IPs"
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_19_twenty_concurrent_requests_on_two_processes_admit_exactly_five(pool: PgPool) {
    let other = PgPoolOptions::new()
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("second process pool");
    let mut running = Vec::new();
    for n in 0..20 {
        let pool = if n % 2 == 0 {
            pool.clone()
        } else {
            other.clone()
        };
        running.push(tokio::spawn(async move {
            admit_new_request(&pool, (id(42), None), at(0))
                .await
                .expect("counted")
        }));
    }
    let mut outcomes = Vec::new();
    for task in running {
        outcomes.push(task.await.expect("joined"));
    }
    assert_eq!(admitted(&outcomes), 5);
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.insert(*name, HeaderValue::from_str(value).expect("header"));
    }
    map
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_19_the_client_ip_comes_only_from_the_header_the_setting_names(pool: PgPool) {
    let settings = [
        ("LAFTLY_CLIENT_IP_HEADER", "x-edge-client"),
        ("LAFTLY_PROXIED_HOSTS", "proxied.laftly.test"),
    ];
    let policy = ClientIpPolicy::from_pairs(settings.map(|(k, v)| (k.to_owned(), v.to_owned())))
        .expect("policy");
    let peer: IpAddr = [10, 0, 0, 1].into();
    let mut outcomes = Vec::new();
    for n in 0..12 {
        let spoof = format!("203.0.113.{n}");
        let sent = headers(&[
            ("x-edge-client", "198.51.100.9"),
            ("x-forwarded-for", &spoof),
        ]);
        let client = policy.client_ip(&sent, peer);
        assert_eq!(client, IpAddr::from([198, 51, 100, 9]));
        outcomes.push(
            admit_code_send(&pool, (client, None), (at(0), 500))
                .await
                .expect("ok"),
        );
    }
    assert_eq!(
        admitted(&outcomes),
        CODE_SENDS_PER_IP.max as usize,
        "spoofed XFF"
    );
    let cf = ("cf-connecting-ip", "192.0.2.77");
    let dns_only = headers(&[
        ("host", "laftly.test"),
        ("x-edge-client", "173.245.48.5"),
        cf,
    ]);
    assert_eq!(
        policy.client_ip(&dns_only, peer),
        IpAddr::from([173, 245, 48, 5])
    );
    let from_cf = headers(&[
        ("host", "proxied.laftly.test"),
        ("x-edge-client", "173.245.48.5"),
        cf,
    ]);
    assert_eq!(
        policy.client_ip(&from_cf, peer),
        IpAddr::from([192, 0, 2, 77])
    );
    let not_cf = headers(&[
        ("host", "proxied.laftly.test"),
        ("x-edge-client", "198.51.100.9"),
        cf,
    ]);
    assert_eq!(
        policy.client_ip(&not_cf, peer),
        IpAddr::from([198, 51, 100, 9])
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_19_the_passkey_path_is_never_hard_locked_by_password_throttling(pool: PgPool) {
    for n in 0..25 {
        admit_owner_password(&pool, ip(n), at(0))
            .await
            .expect("counted");
    }
    let refused = admit_owner_password(&pool, ip(30), at(0))
        .await
        .expect("counted");
    assert_eq!(refused, Admission::Refused(OWNER_TRIES_ALL));
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test").expect("relying party");
    let mut db = pool.acquire().await.expect("connection");
    let options = passkey_sign_in_options(&mut db, &auth, at(1)).await;
    assert!(
        options.is_ok(),
        "the passkey path answers while passwords are throttled"
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_36_portal_code_sends_are_capped_per_number_and_globally(pool: PgPool) {
    let mut sends = Vec::new();
    for n in 0..6 {
        let ask = admit_code_send(&pool, (ip(n), Some(id(5))), (at(i64::from(n)), 500)).await;
        sends.push(ask.expect("counted"));
    }
    assert_eq!(admitted(&sends), 5);
    assert_eq!(sends[5], Admission::Refused(CODE_SENDS_PER_NUMBER));
    let next_arizona_day = at(19 * 3_600);
    let next_day = admit_code_send(&pool, (ip(9), Some(id(5))), (next_arizona_day, 500)).await;
    assert_eq!(
        next_day.expect("counted"),
        Admission::Admitted,
        "a new Arizona day"
    );
    let mut global = Vec::new();
    for n in 0..5 {
        let who = (ip(50 + n), Some(id(100 + u128::from(n))));
        global.push(
            admit_code_send(&pool, who, (at(2 * 86_400), 3))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&global), 3);
    assert_eq!(global[3], Admission::Refused(verify_all(3)));
    assert_eq!(alerts(&pool, verify_all(3).scope).await, ["high"]);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_02_fifty_sign_ups_a_day_and_quotes_per_business(pool: PgPool) {
    let mut signups = Vec::new();
    for n in 0..55 {
        signups.push(
            admit_sign_up(&pool, ip(n), at(i64::from(n)))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&signups), SIGNUPS_ALL.max as usize);
    let mut quotes = Vec::new();
    for n in 0..35 {
        quotes.push(
            admit_quote(&pool, (id(9), Some(ip(n))), at(0))
                .await
                .expect("counted"),
        );
    }
    assert_eq!(admitted(&quotes), QUOTES_PER_BUSINESS.max as usize);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_36_unknown_and_known_numbers_spend_the_same_counter_writes(pool: PgPool) {
    let known = admit_code_send(&pool, (ip(1), Some(id(7))), (at(0), 500)).await;
    assert_eq!(known.expect("counted"), Admission::Admitted);
    let after_known = counter_hits(&pool).await;
    let unknown = admit_code_send(&pool, (ip(2), None), (at(0), 500)).await;
    assert_eq!(unknown.expect("counted"), Admission::Admitted);
    let after_unknown = counter_hits(&pool).await;
    assert_eq!(after_known, 3, "a known number: IP, number and global");
    assert_eq!(
        after_unknown - after_known,
        after_known,
        "an unknown number does the same number of upserts (SEC-008, D-1954)"
    );
    assert!(alerts(&pool, CODE_SENDS_UNKNOWN.scope).await.is_empty());
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_02_an_alert_that_cannot_be_written_is_an_error_not_a_silent_refusal(pool: PgPool) {
    let broken = Limit::hourly("intake.Not-A-Code-Name", 1);
    let checks = [(broken, Key::All)];
    let first = admit(&pool, &checks, at(0)).await;
    assert_eq!(first.expect("counted"), Admission::Admitted);
    assert_eq!(
        admit(&pool, &checks, at(1)).await,
        Err(LimitError::Alert),
        "every one of the tries failed, so the caller hears of it"
    );
    assert_eq!(ALERT_TRIES, 3, "a passing database fault gets more tries");
}

/// L-0384, SEC-020, SEC-040: owner per-address limits key an IPv6 client by its /64, so one
/// host cannot spread its tries across its own prefix; a different /64 keeps its own bucket.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0384_owner_ip_limits_group_ipv6_by_prefix(pool: PgPool) {
    use std::net::Ipv6Addr;

    use laftly_portals::api::admit_owner_ip;

    let in_prefix = |n: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, n));
    let max = u16::try_from(OWNER_TRIES_PER_IP.max).expect("cap");
    let mut outcomes = Vec::new();
    for n in 1..=max {
        let ask = admit_owner_ip(&pool, in_prefix(n), at(0)).await;
        outcomes.push(ask.expect("counted"));
    }
    assert_eq!(admitted(&outcomes), OWNER_TRIES_PER_IP.max as usize);
    let refused = admit_owner_ip(&pool, in_prefix(99), at(0)).await;
    assert_eq!(
        refused.expect("counted"),
        Admission::Refused(OWNER_TRIES_PER_IP),
        "a new address in the same /64 shares the bucket"
    );
    let other = IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 1, 0, 0, 0, 1));
    assert_eq!(
        admit_owner_ip(&pool, other, at(0)).await.expect("counted"),
        Admission::Admitted,
        "a different /64 has its own bucket"
    );
    let blocked = admit_owner_password(&pool, in_prefix(100), at(0)).await;
    assert_eq!(
        blocked.expect("counted"),
        Admission::Refused(OWNER_TRIES_PER_IP),
        "the password path keys the same /64 bucket"
    );
}

/// L-0383 (PICK-055, SEC-014): a non-positive configured Verify threshold clamps to one send a
/// day, so it never refuses every valid code send.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0383_non_positive_verify_threshold_keeps_a_send(pool: PgPool) {
    for threshold in [0, -9] {
        let limit = verify_all(threshold);
        assert_eq!(limit.scope, "portals.verify_daily_cap");
        assert_eq!(limit.max, 1, "a non-positive threshold allows one send");
    }
    let first = admit_code_send(&pool, (ip(70), Some(id(300))), (at(3 * 86_400), 0)).await;
    assert_eq!(first.expect("counted"), Admission::Admitted);
    let second = admit_code_send(&pool, (ip(71), Some(id(301))), (at(3 * 86_400), 0)).await;
    assert_eq!(
        second.expect("counted"),
        Admission::Refused(verify_all(1)),
        "the clamped cap still stops the next send"
    );
}

/// L-3189 (SEC-014, SEC-004): one address that knows an owner's email can't use up the business's
/// sign-in links: it is refused after its own few, whatever addresses it takes inside its IPv6
/// /64, and the owner at another address is still sent one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3189_one_address_cannot_use_up_a_business_sign_in_links(pool: PgPool) {
    use laftly_portals::api::LINKS_PER_LIFE;
    use std::net::Ipv6Addr;

    let host = |n: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 7, 0, 0, 0, n));
    let business = id(3189);
    let mut asked = Vec::new();
    let max = LINKS_PER_IP_AND_BUSINESS.max;
    for n in 0..=u16::try_from(max).expect("cap") {
        let ask = admit_sign_in_link(&pool, (host(n), Some(business)), at(0)).await;
        asked.push(ask.expect("counted"));
    }
    assert_eq!(admitted(&asked), max as usize);
    assert_eq!(
        asked.last(),
        Some(&Admission::Refused(LINKS_PER_IP_AND_BUSINESS))
    );
    assert!(i64::from(max) < LINKS_PER_LIFE && max < LINKS_PER_BUSINESS.max);
    let owner = admit_sign_in_link(&pool, (ip(31), Some(business)), at(0)).await;
    assert_eq!(owner.expect("counted"), Admission::Admitted);
    let other = admit_sign_in_link(&pool, (host(0), Some(id(3190))), at(0)).await;
    assert_eq!(
        other.expect("counted"),
        Admission::Admitted,
        "another business"
    );
}

/// SEC-014, SEC-040: every per-IP limit counts an IPv6 client by its /64, an IPv4-mapped address
/// as its IPv4 one, and another /64 apart; sign-ups stand for the limits that don't narrow the
/// address themselves.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_ip_limit_groups_ipv6_by_prefix(pool: PgPool) {
    use laftly_portals::api::SIGNUPS_PER_IP;

    let max = usize::try_from(SIGNUPS_PER_IP.max).expect("cap");
    let ask = async |client: String| {
        let client = client.parse().expect("ip");
        admit_sign_up(&pool, client, at(0)).await.expect("counted")
    };
    for host in 1..=max {
        assert_eq!(ask(format!("2001:db8::{host}")).await, Admission::Admitted);
        assert_eq!(ask("198.51.100.77".to_owned()).await, Admission::Admitted);
    }
    for full in ["2001:db8::ffff:9", "::ffff:198.51.100.77"] {
        let refused = ask(full.to_owned()).await;
        assert_eq!(refused, Admission::Refused(SIGNUPS_PER_IP), "{full}");
    }
    for open in ["2001:db8:0:1::1", "198.51.100.78"] {
        assert_eq!(ask(open.to_owned()).await, Admission::Admitted, "{open}");
    }
}

/// SEC-004, SEC-014: what is left of an address's own link limit is the same after asking for an
/// email on file for no one, one business or two, so it never tells whether an email is on file.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_address_link_limit_never_tells_what_is_on_file(pool: PgPool) {
    use laftly_portals::api::{LINKS_PER_IP, admit_sign_in_link_on};

    let mut db = pool.acquire().await.expect("db");
    let on_file = [vec![], vec![id(71)], vec![id(72), id(73)]];
    for (client, businesses) in (400..).zip(&on_file) {
        for _ in 1..LINKS_PER_IP.max {
            let ask = admit_sign_in_link_on(&mut db, (ip(client), businesses), at(0)).await;
            ask.expect("counted");
        }
        let mut own = Vec::new();
        for _ in 0..2 {
            let ask = admit_sign_in_link_on(&mut db, (ip(client), &[id(74)]), at(0)).await;
            own.push(ask.expect("counted"));
        }
        let left = [Admission::Admitted, Admission::Refused(LINKS_PER_IP)];
        assert_eq!(own, left, "{} on file", businesses.len());
    }
}

/// L-1935 (SEC-014, SEC-008, PICK-055, D-7638): the chat's code sends count the client and the day's
/// total with the sign-in's, and the number apart: a number whose sign-in sends are spent, which
/// only a number on file can be, answers the chat like any other, so the chat tells nobody that it
/// is on file, and a stranger in the chat uses up none of her sign-in's sends.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_chat_code_sends_share_the_client_and_total_but_not_the_number(pool: PgPool) {
    use laftly_portals::api::{
        CHAT_CODE_SENDS_PER_NUMBER, admit_chat_code_ip_on, admit_chat_code_send_on,
    };

    let mut db = pool.acquire().await.expect("connection");
    let cap = u32::try_from(CODE_SENDS_PER_NUMBER.max).expect("cap");
    for n in 0..=cap {
        let signed_in = admit_code_send(&pool, (ip(n), Some(id(5))), (at(0), 500)).await;
        assert_eq!(admitted(&[signed_in.expect("counted")]) == 1, n < cap);
    }
    for n in 0..=cap {
        let chat = admit_chat_code_send_on(&mut db, (ip(20 + n), id(5)), (at(0), 500)).await;
        let want = if n < cap {
            Admission::Admitted
        } else {
            Admission::Refused(CHAT_CODE_SENDS_PER_NUMBER)
        };
        assert_eq!(chat.expect("counted"), want, "chat send {n}");
    }
    for n in 0..CODE_SENDS_PER_IP.max {
        let who = (ip(40), Some(id(100 + u128::from(n.unsigned_abs()))));
        let asked = admit_code_send(&pool, who, (at(0), 500)).await;
        assert_eq!(asked.expect("counted"), Admission::Admitted);
    }
    let same_client = admit_chat_code_ip_on(&mut db, ip(40), at(0)).await;
    let want = Admission::Refused(CODE_SENDS_PER_IP);
    assert_eq!(same_client.expect("counted"), want);
    let total = 2 * CODE_SENDS_PER_NUMBER.max + CODE_SENDS_PER_IP.max;
    let full = admit_chat_code_send_on(&mut db, (ip(41), id(7)), (at(0), total)).await;
    let want = Admission::Refused(verify_all(total));
    assert_eq!(full.expect("counted"), want);
}

/// L-1935 (SEC-014, SEC-015, PICK-055, D-7638): numbers typed in the chat fill only the chat's own
/// daily total, with one High alert, so the sign-in, data requests, step-up and Confirm still send.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_a_full_chat_total_leaves_the_portals_their_codes(pool: PgPool) {
    use laftly_portals::api::{CHAT_CODE_SENDS_ALL, admit_chat_code_send_on};

    let mut db = pool.acquire().await.expect("connection");
    let most = u32::try_from(CHAT_CODE_SENDS_ALL.max).expect("cap");
    for n in 0..most + 100 {
        let who = (ip(n / 10), id(1_000 + u128::from(n)));
        let chat = admit_chat_code_send_on(&mut db, who, (at(0), 250)).await;
        let want = if n < most {
            Admission::Admitted
        } else {
            Admission::Refused(CHAT_CODE_SENDS_ALL)
        };
        assert_eq!(chat.expect("counted"), want, "chat send {n}");
    }
    assert_eq!(alerts(&pool, CHAT_CODE_SENDS_ALL.scope).await, ["high"]);
    let sign_in = admit_code_send(&pool, (ip(200), Some(id(5))), (at(0), 250)).await;
    assert_eq!(sign_in.expect("counted"), Admission::Admitted);
}

/// L-1935 (SEC-014, D-7638): one address can't use up the day's chat codes of a number: it is
/// refused with one left, and she gets that one at another address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_one_address_cannot_use_up_a_numbers_chat_codes(pool: PgPool) {
    use laftly_portals::api::{CHAT_CODE_SENDS_PER_IP_AND_NUMBER, admit_chat_code_send_on};

    let mut db = pool.acquire().await.expect("connection");
    let full = Admission::Refused(CHAT_CODE_SENDS_PER_IP_AND_NUMBER);
    for n in 0..8 {
        let same = admit_chat_code_send_on(&mut db, (ip(1), id(5)), (at(n), 500)).await;
        let room = n < i64::from(CHAT_CODE_SENDS_PER_IP_AND_NUMBER.max);
        let want = if room { Admission::Admitted } else { full };
        assert_eq!(same.expect("counted"), want, "send {n}");
    }
    let hers = admit_chat_code_send_on(&mut db, (ip(2), id(5)), (at(9), 500)).await;
    assert_eq!(hers.expect("counted"), Admission::Admitted);
}

/// Carries one database connection. The first alert written over any of them is stored, then its answer
/// is dropped with the connection, as when the network fails right after the commit.
async fn carry(mut app: TcpStream, mut db: TcpStream, lost: Arc<AtomicBool>) -> Option<()> {
    let (mut up, mut down) = (vec![0; 65_536], vec![0; 65_536]);
    let mut writing = false;
    loop {
        tokio::select! {
            n = app.read(&mut up) => {
                let sent = up.get(..n.ok().filter(|n| *n > 0)?)?;
                db.write_all(sent).await.ok()?;
                if writing && !lost.swap(true, Ordering::SeqCst) {
                    db.read(&mut down).await.ok().filter(|n| *n > 0)?;
                    return None;
                }
                let alert = b"INSERT INTO ops.alert";
                writing = sent.windows(alert.len()).any(|w| w == alert);
            }
            n = db.read(&mut down) => {
                let got = down.get(..n.ok().filter(|n| *n > 0)?)?;
                app.write_all(got).await.ok()?;
            }
        }
    }
}

/// L-1741 (SEC-015, D-1953, D-7666): an alert that was stored though its answer was lost is tried
/// again and stays one alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1741_an_alert_whose_answer_was_lost_is_stored_once(pool: PgPool) {
    let to = (*pool.connect_options()).clone();
    let database = (to.get_host().to_owned(), to.get_port());
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let port = listener.local_addr().expect("address").port();
    let lost = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&lost);
    let proxy = tokio::spawn(async move {
        while let Ok((app, _)) = listener.accept().await {
            let db = TcpStream::connect(database.clone())
                .await
                .expect("database");
            tokio::spawn(carry(app, db, Arc::clone(&seen)));
        }
    });
    let through = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(to.host("127.0.0.1").port(port).ssl_mode(PgSslMode::Disable))
        .await
        .expect("pool");
    let checks = [(Limit::hourly("intake.test_lost_answer", 1), Key::All)];
    let run = async {
        admit(&through, &checks, at(0)).await.expect("counted");
        admit(&through, &checks, at(1)).await
    };
    let refused = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("no hang");
    proxy.abort();
    assert_eq!(refused, Ok(Admission::Refused(checks[0].0)));
    assert!(lost.load(Ordering::SeqCst), "an answer was lost");
    assert_eq!(alerts(&pool, "intake.test_lost_answer").await, ["high"]);
}
