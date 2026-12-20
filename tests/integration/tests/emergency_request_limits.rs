//! SEC-015's all-numbers limit counts 911-list first texts through the served inbound text route,
//! and never refuses one (SEC-015, SEC-014, INT-002, INT-004; D-1951, D-3083, D-3581, D-3613;
//! T449).
//!
//! The route under test is `app/server/src/inbound_text.rs`, compiled into this crate with
//! `#[path]` (a test crate may not depend on `server`), driven through `tower::ServiceExt` with
//! deliveries signed by a fake Twilio token over the fake `ASKHAVA_PUBLIC_BASE_URL`, set up as
//! T317's `inbound_text_guards.rs`. Proves: 101 emergency first texts from fake numbers in one
//! hour each open their request and queue their 911 text, and raise one High
//! `intake.requests_all` alert with no subject; with the counter failing (a fake trigger on its
//! table), an emergency first text still opens its request and queues its 911 text, and the
//! failure is logged with no phone or body; a second emergency text inside her open request and
//! a resubscribing START with emergency words count nothing. All data is fake.

use std::sync::Arc;

use askhava_core::api::{Clock, Environment, ManualClock};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_intake::api::{REQUESTS_ALL, REQUESTS_PER_PHONE};
use askhava_integration::log_capture;
use askhava_privacy::api::Vault;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::Timestamp;
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550142";
const ASK_HAVA: &str = "+19285550100";
const GAS: &str = "I smell gas in the kitchen";
const SAFETY: &str = "SELECT count(*) FROM messaging.outbox WHERE template_id = 'emergency_911'";
const REQUESTS: &str = "SELECT count(*) FROM intake.conversation";

fn at() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at())),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from("test-only-id-secret-not-a-real-key".to_owned()),
        vault: Vault::new(&key(0x53), &key(0x63), &url).expect("vault"),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Text `words` from `from` as MessageSid number `sid`, signed; the route's status.
async fn text(hooks: &Arc<Webhooks>, sid: u32, from: &str, words: &str) -> StatusCode {
    text_with(hooks, (sid, from, words), &[]).await
}

/// [`text`] with `extra` webhook fields, such as `OptOutType`.
async fn text_with(
    hooks: &Arc<Webhooks>,
    (sid, from, words): (u32, &str, &str),
    extra: &[(&'static str, &str)],
) -> StatusCode {
    let sid = format!("SM{sid:032}");
    let mut fields = vec![
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", ASK_HAVA),
        ("Body", words),
    ];
    fields.extend_from_slice(extra);
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let request = Request::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = routes(Arc::clone(hooks)).oneshot(request).await;
    answer.expect("answer").status()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// The all-numbers limit's hits this hour (0 with no row).
async fn all_hits(pool: &PgPool) -> i64 {
    let sql = "SELECT COALESCE(SUM(hits), 0)::bigint FROM core.rate_limit WHERE bucket = $1";
    sqlx::query_scalar(sql)
        .bind(format!("{}:all", REQUESTS_ALL.scope))
        .fetch_one(pool)
        .await
        .expect("hits")
}

/// The all-numbers alerts: severity and subject.
async fn burst_alerts(pool: &PgPool) -> Vec<(String, Option<Uuid>)> {
    sqlx::query_as("SELECT severity, subject_id FROM ops.alert WHERE kind = $1")
        .bind(REQUESTS_ALL.scope)
        .fetch_all(pool)
        .await
        .expect("alerts")
}

/// Fake number `n` (0 to 199): `+1928555` or `+1602555` with `0100` to `0199`.
fn fake_phone(n: u32) -> String {
    let area = if n < 100 { 928 } else { 602 };
    format!("+1{area}5550{}", 100 + n % 100)
}

/// SEC-015, INT-002, INT-004, D-3613: 101 emergency first texts from fake numbers in one hour
/// each open their request and queue their 911 text, never refused, and the all-numbers limit
/// passed raises one High alert with no subject.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn sec_015_a_burst_of_emergency_first_texts_is_alerted_never_refused(pool: PgPool) {
    let h = hooks(&pool);
    for n in 0..101 {
        assert_eq!(text(&h, n + 1, &fake_phone(n), GAS).await, StatusCode::OK);
    }
    assert_eq!(
        count(&pool, REQUESTS).await,
        101,
        "every one opens its request"
    );
    assert_eq!(
        count(&pool, SAFETY).await,
        101,
        "every one gets the 911 text"
    );
    assert_eq!(all_hits(&pool).await, 101, "each one is counted");
    let per_phone: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.rate_limit WHERE bucket LIKE $1")
            .bind(format!("{}%", REQUESTS_PER_PHONE.scope))
            .fetch_one(&pool)
            .await
            .expect("per-phone buckets");
    assert_eq!(per_phone, 0, "no phone's own bucket is touched");
    assert_eq!(burst_alerts(&pool).await, vec![("high".to_owned(), None)]);
}

/// SEC-015, D-3613: a second emergency text from the same phone lands in her open request and
/// counts nothing more: only the text that opened the request is counted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn sec_015_an_emergency_inside_her_open_request_counts_nothing(pool: PgPool) {
    let h = hooks(&pool);
    assert_eq!(text(&h, 1, HOME, GAS).await, StatusCode::OK);
    assert_eq!(text(&h, 2, HOME, GAS).await, StatusCode::OK);
    assert_eq!(count(&pool, REQUESTS).await, 1, "one request");
    assert_eq!(all_hits(&pool).await, 1, "only the first is counted");
}

/// SEC-015, CON-015, D-3613: a START that takes her number off the opt-out list and carries
/// emergency words opens her request and counts nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn sec_015_a_resubscribing_emergency_start_counts_nothing(pool: PgPool) {
    let h = hooks(&pool);
    let stop = text_with(&h, (1, HOME, "STOP"), &[("OptOutType", "STOP")]).await;
    assert_eq!(stop, StatusCode::OK);
    let words = format!("START {GAS}");
    let start = text_with(&h, (2, HOME, &words), &[("OptOutType", "START")]).await;
    assert_eq!(start, StatusCode::OK);
    assert_eq!(
        count(&pool, REQUESTS).await,
        1,
        "the START opens her request"
    );
    assert_eq!(
        all_hits(&pool).await,
        0,
        "a resubscribing START counts nothing"
    );
}

/// INT-002, INT-004, D-3613: with the all-numbers counter failing (a fake trigger on its table),
/// an emergency first text still opens its request and queues its 911 text, the route answers
/// 200, and the failure is logged once, with no phone or body.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn int_002_a_failing_counter_never_changes_the_emergency(pool: PgPool) {
    let fail = "CREATE FUNCTION public.t449_fail() RETURNS trigger LANGUAGE plpgsql AS \
                $$ BEGIN RAISE EXCEPTION 'fake failure'; END $$";
    let trigger = "CREATE TRIGGER t449_fail BEFORE INSERT OR UPDATE ON core.rate_limit \
                   FOR EACH ROW WHEN (NEW.bucket LIKE 'intake.requests_all%') \
                   EXECUTE FUNCTION public.t449_fail()";
    for sql in [fail, trigger] {
        sqlx::query(sql).execute(&pool).await.expect("trigger");
    }
    let h = hooks(&pool);
    let lines = log_capture::start_skipping("sqlx");
    let status = text(&h, 1, HOME, GAS).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(count(&pool, REQUESTS).await, 1, "the request opens");
    assert_eq!(count(&pool, SAFETY).await, 1, "the 911 text is queued");
    assert!(burst_alerts(&pool).await.is_empty());
    let logged = lines.all();
    let failed = "emergency request count failed";
    assert_eq!(logged.matches(failed).count(), 1, "logged once: {logged}");
    assert!(logged.contains("error=\"Counter\""), "{logged}");
    assert!(
        !logged.contains("5550142") && !logged.contains("gas"),
        "{logged}"
    );
}

/// Business time is two hours ahead of the admission clock (D-5836).
struct AdvancedClock;

impl Clock for AdvancedClock {
    fn now(&self) -> Timestamp {
        at() + jiff::SignedDuration::from_hours(2)
    }

    fn real_now(&self) -> Timestamp {
        at()
    }
}

/// L-0146: both kinds of first text hit the same real hour even when the
/// business clock has advanced. The safety reply still goes out.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn emergency_and_ordinary_requests_share_the_real_hour(pool: PgPool) {
    let mut h = hooks(&pool);
    Arc::get_mut(&mut h).expect("new hooks").clock = Arc::new(AdvancedClock);
    let ordinary = text(&h, 1, HOME, "My kitchen faucet drips").await;
    assert_eq!(ordinary, StatusCode::OK);
    assert_eq!(text(&h, 2, &fake_phone(1), GAS).await, StatusCode::OK);
    assert_eq!(count(&pool, REQUESTS).await, 2);
    assert_eq!(count(&pool, SAFETY).await, 1);
    let rows: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT extract(epoch FROM window_start)::bigint, hits FROM core.rate_limit WHERE bucket = $1",
    )
    .bind(format!("{}:all", REQUESTS_ALL.scope))
    .fetch_all(&pool)
    .await
    .expect("hourly counts");
    assert_eq!(rows, [(at().as_second(), 2)]);
}
