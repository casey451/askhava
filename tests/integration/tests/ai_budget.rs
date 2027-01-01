//! The AI-021 atomic daily admission, AI-028's budgets at intake and AI-029's free connection
//! during a provider call (TD-AI-18, TD-AI-20, TD-AI-21; AI-021, AI-028, AI-029, D-1154, D-1757,
//! D-2038, D-7244).
//!
//! Every reading goes through `intake::api::read_message`, the entry the app's intake calls,
//! against PostgreSQL and a test transport that counts calls and, when asked, holds each call
//! until the test releases it (no sleep). The AI-008 gate is open outside live, so `Dev` runs
//! with the switch's effect on. Fake data only.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use laftly_ai::api::{
    AiConfig, AiOff, DAILY_CAP_KEY, DAY_CALLS_KEY, Endpoint, Fault, OpenTrades, Reply, Transport,
    calls_today,
};
use laftly_core::api::{Environment, MIGRATOR};
use laftly_intake::api::{MessageCall, MessageReading, read_message};
use laftly_privacy::api::{CommonWords, Known, NameMemory, ScrubbedText, scrub};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgPool, Row};
use tokio::sync::{Semaphore, mpsc};

/// A transport that counts calls, may fail its first attempt with a 429 carrying
/// `retry-after: 0`, and, when `hold` is set, waits on `gate` until the test releases it.
struct Held {
    calls: AtomicUsize,
    fail_first: AtomicBool,
    hold: bool,
    gate: Semaphore,
    entered: Mutex<Option<mpsc::UnboundedSender<()>>>,
}

impl Held {
    fn new(hold: bool, fail_first: bool) -> (Self, mpsc::UnboundedReceiver<()>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let held = Self {
            calls: AtomicUsize::new(0),
            fail_first: AtomicBool::new(fail_first),
            hold,
            gate: Semaphore::new(0),
            entered: Mutex::new(Some(tx)),
        };
        (held, rx)
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Transport for Held {
    async fn post(
        &self,
        _: Endpoint,
        _: &str,
        _: Uuid,
        _: &serde_json::Value,
    ) -> Result<Reply, Fault> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_first.swap(false, Ordering::SeqCst) {
            return Err(Fault::Status {
                status: 429,
                retry_after: Some(0),
                spend_limit: false,
            });
        }
        if let Some(tx) = self.entered.lock().unwrap().as_ref() {
            let _ = tx.send(());
        }
        if self.hold {
            self.gate.acquire().await.expect("gate").forget();
        }
        let fields = json!({"trade": "plumbing_repair", "trade_confidence": 0.9,
            "job_type": "leak repair", "job_type_confidence": 0.8, "emergency": false,
            "urgent": false, "language": "en", "major": false, "missing_info": []});
        Ok(Reply {
            body: json!({"id": "msg_fake36", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": fields.to_string()}]}),
            request_id: Some("req_fake36".to_owned()),
        })
    }
}

fn words() -> ScrubbedText {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(
        "water leak under the kitchen sink",
        &known,
        &mut NameMemory::default(),
    )
}

fn open() -> OpenTrades {
    OpenTrades::new([("plumbing_repair".to_owned(), vec!["Leak repair".to_owned()])])
}

fn config(pairs: &[(&str, &str)]) -> AiConfig {
    AiConfig::from_pairs(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
    )
    .unwrap()
}

/// A request of a new homeowner's vault contact, with the consent text gone and the area check passed when
/// asked; answers (homeowner, request).
async fn request(pool: &PgPool, consent: bool, area: bool) -> (Uuid, Uuid) {
    let contact = Uuid::new_v4();
    let homeowner: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now())
         RETURNING id",
    )
    .bind(contact)
    .fetch_one(pool)
    .await
    .unwrap();
    let conversation: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id,
           consent_template, consent_sent_at, opened_at)
         VALUES ($1, 'en', gen_random_uuid(), 'consent_first', now(), now()) RETURNING id",
    )
    .bind(homeowner)
    .fetch_one(pool)
    .await
    .unwrap();
    if consent {
        sqlx::query(
            "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id,
               consent_version, consented_at) VALUES ($1, $2, 'sms', gen_random_uuid(), 'v1', now())",
        )
        .bind(homeowner)
        .bind(conversation)
        .execute(pool)
        .await
        .unwrap();
    }
    if area {
        sqlx::query(
            "INSERT INTO intake.property (homeowner_id, contact_id, town, zip, created_at)
             VALUES ($1, $2, 'lake_havasu_city', '86403', now())",
        )
        .bind(homeowner)
        .bind(contact)
        .execute(pool)
        .await
        .unwrap();
    }
    (homeowner, conversation)
}

/// A web-chat session on `conversation` for her contact, verified or not, with its `web_chat`
/// consent record made at code check.
async fn web_chat(pool: &PgPool, (homeowner, conversation): (Uuid, Uuid), verified: bool) -> Uuid {
    let session: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.web_chat_session (key_digest, request_source, contact_id, code_sent_at,
           verified_at, conversation_id, started_at)
         VALUES (sha256(gen_random_uuid()::text::bytea), 'web',
           (SELECT contact_id FROM intake.homeowner WHERE id = $1), now(),
           CASE WHEN $2 THEN now() END, $3, now()) RETURNING id",
    )
    .bind(homeowner)
    .bind(verified)
    .bind(conversation)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel,
           web_chat_session, consent_version, consented_at) VALUES ($1, $2, 'web_chat', $3, 'v1', now())",
    )
    .bind(homeowner)
    .bind(conversation)
    .bind(session)
    .execute(pool)
    .await
    .unwrap();
    session
}

/// Closes her texted request and opens her next one (one open request per homeowner), so a
/// budget shared across the two can only be her contact's.
async fn second_conversation(pool: &PgPool, (homeowner, first): (Uuid, Uuid)) -> Uuid {
    sqlx::query("UPDATE intake.conversation SET closed_at = now() WHERE id = $1")
        .bind(first)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id,
           consent_template, consent_sent_at, opened_at)
         VALUES ($1, 'en', gen_random_uuid(), 'consent_first', now(), now()) RETURNING id",
    )
    .bind(homeowner)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Reads message `message` of `conversation` (from web chat `session`, if any).
async fn read(
    pool: &PgPool,
    (transport, config): (&Held, &AiConfig),
    (conversation, message, session): (Uuid, Uuid, Option<Uuid>),
) -> MessageReading {
    let (text, open) = (words(), open());
    let msg = MessageCall {
        conversation,
        message,
        received_at: Timestamp::now() - SignedDuration::from_mins(1),
        web_chat: session,
        text: &text,
        open: &open,
    };
    read_message(pool, (transport, config, Environment::Dev), &msg)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query(sql).fetch_one(pool).await.unwrap().get(0)
}

#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

async fn today(pool: &PgPool) -> i64 {
    calls_today(&mut pool.acquire().await.unwrap())
        .await
        .unwrap()
}

/// TD-AI-20 (AI-021, D-1757): with one admission left in the Arizona day, 20 readings on separate
/// connections at once let exactly one reach the transport, the rest fall back as at the cap,
/// and the day's `ai.daily_cap` alert is raised once.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_20_twenty_requests_with_one_admission_left_make_one_call(pool: PgPool) {
    clear_of_the_hour().await;
    let cap = config(&[(DAILY_CAP_KEY, "5")]);
    sqlx::query(
        "INSERT INTO ai.call_budget (key, used)
         VALUES ('cap:' || (now() AT TIME ZONE 'America/Phoenix')::date::text, 4)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (_, conversation) = request(&pool, true, true).await;
    let (transport, _rx) = Held::new(false, false);
    let shared = std::sync::Arc::new((transport, cap));
    let mut tasks = Vec::new();
    for _ in 0..20 {
        let (pool, shared) = (pool.clone(), shared.clone());
        tasks.push(tokio::spawn(async move {
            let ai = (&shared.0, &shared.1);
            read(&pool, ai, (conversation, Uuid::new_v4(), None)).await
        }));
    }
    let mut capped = 0;
    for task in tasks {
        if task.await.unwrap() == MessageReading::AiOff(AiOff::DailyCap) {
            capped += 1;
        }
    }
    assert_eq!((shared.0.calls(), capped), (1, 19));
    let alerts = "SELECT count(alert_id) FROM ai.call_stat WHERE alert = 'ai.daily_cap'";
    assert_eq!(count(&pool, alerts).await, 1);
    assert_eq!(today(&pool).await, 5);
}

/// TD-AI-20 (AI-021, D-1757): a retried call uses its own reservation and takes no second; at
/// Arizona midnight the count starts again (yesterday's full row holds no slot of today).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_20_a_retry_keeps_its_reservation_and_a_new_day_starts_again(pool: PgPool) {
    clear_of_the_hour().await;
    let cap = config(&[(DAILY_CAP_KEY, "1")]);
    sqlx::query(
        "INSERT INTO ai.call_budget (key, used)
         VALUES ('cap:' || ((now() AT TIME ZONE 'America/Phoenix')::date - 1)::text, 1)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (_, conversation) = request(&pool, true, true).await;
    let (transport, _rx) = Held::new(false, true);
    let reading = read(
        &pool,
        (&transport, &cap),
        (conversation, Uuid::new_v4(), None),
    )
    .await;
    assert!(matches!(reading, MessageReading::Current(_)));
    assert_eq!((transport.calls(), today(&pool).await), (2, 1));
    let attempts = "SELECT attempts::bigint FROM ai.call_stat WHERE outcome = 'ok'";
    assert_eq!(count(&pool, attempts).await, 2);
}

/// Spawns one held reading of a new message and waits until it is in the transport.
async fn in_flight(
    pool: &PgPool,
    conversation: Uuid,
    fail_first: bool,
) -> (
    std::sync::Arc<(Held, AiConfig)>,
    tokio::task::JoinHandle<MessageReading>,
) {
    let (transport, mut rx) = Held::new(true, fail_first);
    let shared = std::sync::Arc::new((transport, config(&[])));
    let (task_pool, task_shared) = (pool.clone(), shared.clone());
    let task = tokio::spawn(async move {
        let ai = (&task_shared.0, &task_shared.1);
        read(&task_pool, ai, (conversation, Uuid::new_v4(), None)).await
    });
    tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("the call reaches the transport");
    (shared, task)
}

/// Takes the pool's one connection within 1 second and commits a write.
async fn write_meanwhile(pool: &PgPool, key: &str) {
    let mut tx = tokio::time::timeout(Duration::from_secs(1), pool.begin())
        .await
        .expect("the connection is free within 1 second")
        .unwrap();
    sqlx::query("INSERT INTO ai.call_budget (key, used) VALUES ($1, 1)")
        .bind(key)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// TD-AI-21 (AI-029, D-2038): with a pool of exactly one connection, a reading in flight, and
/// one in an AI-023 retry (a 429 with `retry-after: 0`, then a success), leave the connection
/// free; after release each call is recorded once.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_21_a_call_in_flight_holds_no_connection(pool: PgPool) {
    let (_, conversation) = request(&pool, true, true).await;
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    for (n, fail_first) in [(1, false), (2, true)] {
        let (shared, task) = in_flight(&one, conversation, fail_first).await;
        write_meanwhile(&one, &format!("test:free{n}")).await;
        shared.0.gate.add_permits(1);
        assert!(matches!(task.await.unwrap(), MessageReading::Current(_)));
        let recorded = count(
            &pool,
            "SELECT count(*) FROM ai.call_stat WHERE outcome = 'ok'",
        );
        assert_eq!(recorded.await, n);
    }
}

/// TD-AI-21 (AI-029): a reading whose step the test moves on while the call is held is recorded
/// and not applied, and the step's state is unchanged.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_21_a_reading_after_its_step_moved_on_is_discarded(pool: PgPool) {
    let (_, conversation) = request(&pool, true, true).await;
    let (shared, task) = in_flight(&pool, conversation, false).await;
    sqlx::query(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at)
         VALUES ($1, 'q.next', 'yes', now())",
    )
    .bind(conversation)
    .execute(&pool)
    .await
    .unwrap();
    shared.0.gate.add_permits(1);
    assert_eq!(task.await.unwrap(), MessageReading::Discarded);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM ai.call_stat WHERE outcome = 'ok'"
        )
        .await,
        1
    );
    let answers = "SELECT count(*) FROM intake.intake_answer";
    assert_eq!(count(&pool, answers).await, 1);
}

/// TD-AI-21 (AI-028, AI-029): 20 concurrent readings of one inbound message on separate tasks
/// let exactly 2 reach the transport; the other 18 are recorded with outcome `budget`.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_21_twenty_readings_of_one_message_make_two_calls(pool: PgPool) {
    let (_, conversation) = request(&pool, true, true).await;
    let (transport, _rx) = Held::new(false, false);
    let shared = std::sync::Arc::new((transport, config(&[])));
    let message = Uuid::new_v4();
    let mut tasks = Vec::new();
    for _ in 0..20 {
        let (pool, shared) = (pool.clone(), shared.clone());
        tasks.push(tokio::spawn(async move {
            read(&pool, (&shared.0, &shared.1), (conversation, message, None)).await
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(shared.0.calls(), 2);
    let refused = "SELECT count(*) FROM ai.call_stat WHERE outcome = 'budget' AND step = 'reading'";
    assert_eq!(count(&pool, refused).await, 18);
}

/// TD-AI-18 (AI-028, AI-021): before the consent text went, or before the ZIP and area check
/// passed, a message makes zero calls; her text on one request and a verified web chat on her
/// next request share one contact budget; an unverified session makes zero calls.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_18_no_call_before_consent_and_area_and_web_chat_shares(pool: PgPool) {
    let two = config(&[(DAY_CALLS_KEY, "2")]);
    let (transport, _rx) = Held::new(false, false);
    let ai = (&transport, &two);
    for (consent, area) in [(false, true), (true, false)] {
        let (_, early) = request(&pool, consent, area).await;
        let reading = read(&pool, ai, (early, Uuid::new_v4(), None)).await;
        assert_eq!(reading, MessageReading::NotYet);
    }
    assert_eq!(transport.calls(), 0);
    let texted = request(&pool, true, true).await;
    let first = read(&pool, ai, (texted.1, Uuid::new_v4(), None)).await;
    assert!(matches!(first, MessageReading::Current(_)));
    let chatted = (texted.0, second_conversation(&pool, texted).await);
    let chat = web_chat(&pool, chatted, true).await;
    let unverified = web_chat(&pool, chatted, false).await;
    let off = read(&pool, ai, (chatted.1, Uuid::new_v4(), Some(unverified))).await;
    assert_eq!(off, MessageReading::AiOff(AiOff::NotVerified));
    assert_eq!(transport.calls(), 1);
    let second = read(&pool, ai, (chatted.1, Uuid::new_v4(), Some(chat))).await;
    assert!(matches!(second, MessageReading::Current(_)));
    let third = read(&pool, ai, (chatted.1, Uuid::new_v4(), Some(chat))).await;
    assert_eq!(third, MessageReading::AiOff(AiOff::Budget));
    assert_eq!(transport.calls(), 2);
}

/// AI-029, D-7244: no app code calls a `read_intake` form that takes a held connection; only
/// tests and the `ai` crate's own wrapper name it.
#[test]
fn no_app_code_calls_the_held_connection_read_intake() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let (mut found, mut dirs) = (Vec::new(), vec![root]);
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.to_string_lossy().into_owned();
            let app_code = name.ends_with(".rs") && !name.contains("/app/ai/src/");
            if path.is_dir() && !name.ends_with("/tests") {
                dirs.push(path);
            } else if app_code
                && std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("read_intake(")
            {
                found.push(name);
            }
        }
    }
    assert!(
        found.is_empty(),
        "held-connection read_intake called in {found:?}"
    );
}
