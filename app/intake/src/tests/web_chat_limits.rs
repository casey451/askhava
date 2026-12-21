//! The web-chat session limit per client address (SEC-014, SEC-040, D-6342, L-3407).

use std::net::IpAddr;

use jiff::Timestamp;
use sqlx::PgPool;

use crate::limits::{Admission, WEB_CHATS_PER_IP, admit_web_chat};

const NOW: &str = "2026-11-03T18:00:00Z";

/// Counts one new session from `ip`.
async fn start(pool: &PgPool, ip: &str) -> Admission {
    let ip: IpAddr = ip.parse().expect("a fake test address");
    let now: Timestamp = NOW.parse().expect("instant");
    let mut db = pool.acquire().await.expect("connection");
    admit_web_chat(&mut db, Some(ip), now)
        .await
        .expect("counted")
}

/// L-3407: changing address inside one IPv6 /64 starts no more chats than one address may; another
/// /64 keeps its own count, and IPv4 clients count apart, an IPv4-mapped one as its IPv4 address.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3407_web_chats_count_an_ipv6_client_by_its_prefix(pool: PgPool) {
    let full = Admission::Refused(WEB_CHATS_PER_IP);
    for n in 1..=WEB_CHATS_PER_IP.max {
        let ip = format!("2001:db8::{n:x}");
        assert_eq!(start(&pool, &ip).await, Admission::Admitted, "chat {n}");
        let mapped = "::ffff:192.0.2.7";
        assert_eq!(start(&pool, mapped).await, Admission::Admitted, "IPv4 {n}");
    }
    assert_eq!(start(&pool, "2001:db8::ffff:99").await, full, "same /64");
    assert_eq!(start(&pool, "192.0.2.7").await, full, "same IPv4 address");
    for other in ["2001:db8:0:1::1", "192.0.2.8", "::ffff:198.51.100.9"] {
        assert_eq!(start(&pool, other).await, Admission::Admitted, "{other}");
    }
}
