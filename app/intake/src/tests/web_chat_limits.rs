//! The web chat's own limits: sessions per client address (SEC-014, SEC-040, D-6342, L-3407) and
//! code tries per number across chats (SEC-020, SEC-055, D-7638, L-1935). Fake data only.

use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::Language;
use laftly_privacy::api::{Vault, find_by_phone};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, chat_message, check_code, send_code,
    start_chat,
};
use crate::limits::{Admission, CODE_TRIES_PER_NUMBER, WEB_CHATS_PER_IP, admit_web_chat};
use crate::rules::Settings;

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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// L-3406, SEC-015, D-1953: the first chat refused to one address raises one High alert, and the next
/// refusals in the hour raise none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3406_a_full_web_chat_limit_alerts_high_once(pool: PgPool) {
    for _ in 0..WEB_CHATS_PER_IP.max + 2 {
        start(&pool, "192.0.2.7").await;
    }
    let mut db = pool.acquire().await.expect("connection");
    let alerts = laftly_ops::api::waiting_alerts(&mut db)
        .await
        .expect("alerts");
    let raised: Vec<_> = alerts
        .iter()
        .map(|a| (a.subject.kind.as_str(), a.subject.severity.as_str()))
        .collect();
    assert_eq!(raised, [(WEB_CHATS_PER_IP.scope, "high")]);
}

/// The one right code, and a wrong one.
const RIGHT: &str = "246810";
const WRONG: &str = "135790";

/// A Verify step that counts its checks; only [`RIGHT`] is right.
#[derive(Default)]
struct Counting(AtomicUsize);

impl CodeStep for Counting {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, crate::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }

    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(code == RIGHT)
    }
}

/// [`NOW`], the start of a ten-minute window, and `minutes`.
fn at(minutes: i64) -> Timestamp {
    let now: Timestamp = NOW.parse().expect("instant");
    now + SignedDuration::from_mins(minutes)
}

/// Fake test-only vault keys (base64 of 32 repeated bytes).
fn vault() -> Vault {
    let seal = SecretString::from("1:MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE=".to_owned());
    let index = SecretString::from("1:MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjI=".to_owned());
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&seal, &index, &url).expect("vault")
}

fn chat_key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// A new chat `n` with a code sent to `number` at `minute`.
async fn code_sent(db: &mut PgConnection, code: &Counting, n: u8, (number, minute): (&str, i64)) {
    let key = chat_key(n);
    start_chat(db, &key, None, at(minute)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(n)),
        words: "my front door is sticking badly",
        received_at: at(minute),
    };
    let said = chat_message(db, &secret(), &key, &first, Settings::default()).await;
    said.expect("message");
    let number = SecretString::from(number.to_owned());
    let sent = send_code(db, (&vault(), code), &key, &number, at(minute)).await;
    assert_eq!(sent, Ok(true));
}

/// Types `typed` in chat `n` for `number` at `minute`.
async fn typed(
    db: &mut PgConnection,
    code: &Counting,
    (n, number): (u8, &str),
    (typed, minute): (&str, i64),
) -> Checked {
    let chat = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let number = SecretString::from(number.to_owned());
    let parts = (&secret(), &vault(), code);
    let answer = check_code(
        db,
        parts,
        &chat_key(n),
        (&number, typed),
        (chat, at(minute)),
    )
    .await;
    answer.expect("check")
}

/// L-1935, SEC-020, SEC-055, D-2348, D-7638: every chat on one number shares one code life's tries,
/// so past them a new chat's right code calls no Verify, while another number still opens; once the
/// ten minutes are over the same chat and its code open her request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_new_chats_buy_one_number_no_more_guesses(pool: PgPool) {
    const HERS: &str = "928-555-0143";
    let mut conn = pool.acquire().await.expect("connection");
    let db = &mut *conn;
    let code = Counting::default();
    for n in 1..=3 {
        code_sent(db, &code, n, (HERS, 2)).await;
    }
    for n in [1, 1, 1, 2, 2] {
        assert_eq!(
            typed(db, &code, (n, HERS), (WRONG, 3)).await,
            Checked::Wrong
        );
    }
    let most = usize::try_from(CODE_TRIES_PER_NUMBER.max).expect("cap");
    assert_eq!(code.0.load(Ordering::SeqCst), most);
    for n in [2, 3] {
        let refused = typed(db, &code, (n, HERS), (RIGHT, 9)).await;
        assert_eq!(refused, Checked::TooManyTries, "chat {n}");
    }
    assert_eq!(code.0.load(Ordering::SeqCst), most, "no Verify call");
    let other = "928-555-0144";
    code_sent(db, &code, 4, (other, 9)).await;
    let opened = typed(db, &code, (4, other), (RIGHT, 9)).await;
    assert!(matches!(opened, Checked::Verified(..)), "another number");
    let opened = typed(db, &code, (3, HERS), (RIGHT, 10)).await;
    assert!(matches!(opened, Checked::Verified(..)), "ten minutes on");
}

/// SEC-055, D-7638: tries in a chat whose code is no longer live spend nothing of the number's, so
/// a stranger can't hold her tries down with one old code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_an_expired_code_spends_none_of_the_numbers_tries(pool: PgPool) {
    const HERS: &str = "928-555-0145";
    let mut conn = pool.acquire().await.expect("connection");
    let db = &mut *conn;
    let code = Counting::default();
    code_sent(db, &code, 1, (HERS, 0)).await;
    code_sent(db, &code, 2, (HERS, 11)).await;
    for _ in 0..=CODE_TRIES_PER_NUMBER.max {
        assert_eq!(
            typed(db, &code, (1, HERS), (WRONG, 11)).await,
            Checked::Wrong
        );
    }
    assert_eq!(code.0.load(Ordering::SeqCst), 0);
    let opened = typed(db, &code, (2, HERS), (RIGHT, 12)).await;
    assert!(matches!(opened, Checked::Verified(..)));
}

/// A code step whose client's address has no send left.
struct NoRoom;

impl CodeStep for NoRoom {
    async fn admit_send(
        &self,
        _: &mut PgConnection,
        contact: Option<Uuid>,
        _: Timestamp,
    ) -> Result<bool, ChatError> {
        Ok(contact.is_some())
    }

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }

    async fn check(&self, _number: &SecretString, _code: &str) -> Result<bool, ChatError> {
        Ok(false)
    }
}

/// L-1935, SEC-014, D-7638: past its address's sends a chat stores no contact and answers an
/// opted-out number like any other, and a number whose last code in this chat still works is told
/// apart only for that chat, so its code box can stay.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1935_a_full_address_stores_and_tells_nothing(pool: PgPool) {
    const HERS: &str = "928-555-0146";
    const STOPPED: &str = "+19285550147";
    const NEW: &str = "+19285550148";
    let mut conn = pool.acquire().await.expect("connection");
    let db = &mut *conn;
    code_sent(db, &Counting::default(), 1, (HERS, 0)).await;
    let how = (
        laftly_messaging::api::RevokeChannel::Portal,
        "portal:switch",
    );
    laftly_messaging::api::suppress(db, &vault(), STOPPED, how, at(0))
        .await
        .expect("listed");
    for (number, minute, want) in [
        (NEW, 1, ChatError::SendLimit),
        (STOPPED, 1, ChatError::SendLimit),
        (HERS, 9, ChatError::SendLimitLive),
        (HERS, 10, ChatError::SendLimit),
    ] {
        let typed = SecretString::from(number.to_owned());
        let sent = send_code(db, (&vault(), &NoRoom), &chat_key(1), &typed, at(minute)).await;
        assert_eq!(sent, Err(want), "{number} at {minute}");
    }
    let stored = find_by_phone(db, &vault(), NEW).await.expect("vault read");
    assert_eq!(stored, None, "no contact is stored");
}
