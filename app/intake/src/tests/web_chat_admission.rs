//! Checks browser binding, per-address limits and pre-code turns with fake data.
//! Requirements: SEC-014, SEC-040, SEC-042.

use super::*;
use sqlx::PgPool;

const A: &str = "fake-proof-browser-a";
const B: &str = "fake-proof-browser-b";

fn key(n: u8) -> SecretString {
    SecretString::from(format!("{:032x}", 0xfe00 + u32::from(n)))
}

fn at(minutes: i64) -> Timestamp {
    "2026-06-01T15:00:00Z".parse::<Timestamp>().expect("time")
        + jiff::SignedDuration::from_mins(minutes)
}

fn browser(proof: &str, ip: u8, live: bool) -> ChatBrowser<'_> {
    let ip = (ip > 0).then(|| IpAddr::from([198, 51, 100, ip]));
    ChatBrowser { proof, ip, live }
}

async fn admit(
    pool: &PgPool,
    n: u8,
    (b, post): (ChatBrowser<'_>, ChatPost),
    now: i64,
) -> ChatAdmit {
    let mut db = pool.acquire().await.expect("db");
    admit_chat(&mut db, &key(n), b, (post, None, at(now)))
        .await
        .expect("admit")
}

async fn rows(pool: &PgPool) -> i64 {
    let n = sqlx::query_scalar!("SELECT count(*) AS \"n!\" FROM intake.web_chat_session");
    n.fetch_one(pool).await.expect("rows")
}

fn message() -> ChatPost {
    ChatPost::Message(Uuid::new_v4())
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn binding_is_this_browser_and_ends_without_renewal(pool: PgPool) {
    assert_eq!(
        admit(&pool, 1, (browser(A, 1, false), message()), 0).await,
        ChatAdmit::Go
    );
    assert_eq!(
        admit(&pool, 1, (browser("", 1, false), ChatPost::Step), 1).await,
        ChatAdmit::Refused
    );
    assert_eq!(
        admit(&pool, 1, (browser(B, 1, false), ChatPost::Step), 1).await,
        ChatAdmit::Fresh
    );
    assert_eq!(
        admit(&pool, 1, (browser(B, 1, false), message()), 1).await,
        ChatAdmit::Fresh
    );
    assert_eq!(
        admit(&pool, 1, (browser(A, 2, false), ChatPost::Step), 59).await,
        ChatAdmit::Go
    );
    assert_eq!(
        admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), 60).await,
        ChatAdmit::Fresh
    );
    assert_eq!(
        admit(&pool, 2, (browser(A, 1, false), ChatPost::Step), 0).await,
        ChatAdmit::Busy
    );
    assert_eq!(rows(&pool).await, 1, "a step never creates a session");
    let verified = sqlx::query!(
        "UPDATE intake.web_chat_session SET contact_id = gen_random_uuid(), \
         code_sent_at = $1, verified_at = $1",
        at(50).to_sqlx() as _
    );
    verified.execute(&pool).await.expect("verify");
    let day = 50 + 24 * 60;
    assert_eq!(
        admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), day - 1).await,
        ChatAdmit::Go
    );
    assert_eq!(
        admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), day).await,
        ChatAdmit::Fresh
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ten_sessions_per_ip_per_clock_hour(pool: PgPool) {
    for n in 1..=10 {
        assert_eq!(
            admit(&pool, n, (browser(A, 1, true), message()), 5).await,
            ChatAdmit::Go
        );
    }
    assert_eq!(
        admit(&pool, 11, (browser(A, 1, true), message()), 59).await,
        ChatAdmit::Busy
    );
    assert_eq!(rows(&pool).await, 10);
    assert_eq!(
        admit(&pool, 12, (browser(A, 2, true), message()), 59).await,
        ChatAdmit::Go
    );
    assert_eq!(
        admit(&pool, 11, (browser(A, 1, true), message()), 60).await,
        ChatAdmit::Go
    );
    assert_eq!(rows(&pool).await, 12);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn missing_ip_is_refused_live_and_shared_elsewhere(pool: PgPool) {
    assert_eq!(
        admit(&pool, 1, (browser(A, 0, true), message()), 0).await,
        ChatAdmit::Busy
    );
    assert_eq!(rows(&pool).await, 0);
    for n in 1..=10 {
        let proof = if n % 2 == 0 { A } else { B };
        assert_eq!(
            admit(&pool, n, (browser(proof, 0, false), message()), 0).await,
            ChatAdmit::Go
        );
    }
    assert_eq!(
        admit(&pool, 11, (browser(B, 0, false), message()), 0).await,
        ChatAdmit::Busy
    );
    assert_eq!(
        admit(&pool, 12, (browser(B, 3, false), message()), 0).await,
        ChatAdmit::Go
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ten_pre_code_turns_and_a_resent_turn_counts_once(pool: PgPool) {
    let first = Uuid::new_v4();
    let a = browser(A, 1, false);
    assert_eq!(
        admit(&pool, 1, (a, ChatPost::Message(first)), 0).await,
        ChatAdmit::Go
    );
    assert_eq!(
        admit(&pool, 1, (a, ChatPost::Message(first)), 0).await,
        ChatAdmit::Go
    );
    for _ in 2..=10 {
        assert_eq!(
            admit(&pool, 1, (a, ChatPost::Screen(Uuid::new_v4())), 1).await,
            ChatAdmit::Go
        );
    }
    assert_eq!(admit(&pool, 1, (a, message()), 2).await, ChatAdmit::Spent);
    assert_eq!(admit(&pool, 1, (a, ChatPost::Step), 2).await, ChatAdmit::Go);
    assert_eq!(
        admit(&pool, 2, (a, ChatPost::Screen(Uuid::new_v4())), 2).await,
        ChatAdmit::Go
    );
    assert_eq!(
        rows(&pool).await,
        1,
        "a live-texting screen creates no session"
    );
}

/// SEC-042: retries of the first turn share one slot. Different turns cannot both
/// spend the last slot, even when they arrive through separate connections.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn simultaneous_first_and_last_turns(pool: PgPool) {
    let mut left = pool.acquire().await.expect("left");
    let mut right = pool.acquire().await.expect("right");
    let (key, browser) = (key(1), browser(A, 1, true));
    let first = (message(), None, at(0));
    let (a, b) = tokio::join!(
        admit_chat(&mut left, &key, browser, first),
        admit_chat(&mut right, &key, browser, first)
    );
    assert_eq!(a.expect("first"), ChatAdmit::Go);
    assert_eq!(b.expect("retry"), ChatAdmit::Go);
    assert_eq!(rows(&pool).await, 1);
    for _ in 1..PRE_CODE_TURNS - 1 {
        let result = admit_chat(&mut left, &key, browser, (message(), None, at(1))).await;
        assert_eq!(result.expect("next turn"), ChatAdmit::Go);
    }
    let (a, b) = tokio::join!(
        admit_chat(&mut left, &key, browser, (message(), None, at(2))),
        admit_chat(&mut right, &key, browser, (message(), None, at(2)))
    );
    let results = [a.expect("left turn"), b.expect("right turn")];
    assert!(results.contains(&ChatAdmit::Go));
    assert!(results.contains(&ChatAdmit::Spent));
    let next = admit_chat(&mut left, &key, browser, (message(), None, at(3))).await;
    assert_eq!(next.expect("after limit"), ChatAdmit::Spent);
}
