//! AI-028's per-step budgets and backstops on the reservations, and the 1,600-character cut
//! (TD-AI-18; AI-021, AI-028, D-1154, D-7244). Steps with no AI call yet (reword, follow-up,
//! EDIT card, concept prompt, photo screening) are proven on [`admit`]: the last reservation is
//! admitted, the next refused with a `budget` row; their AI-off paths are their builders' (T394).
//! Fake data only.

use std::sync::Mutex;

use jiff::Timestamp;
use laftly_core::api::Environment;
use laftly_privacy::api::ScrubbedText;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::schemas::{open, reply_fields, scrubbed};
use crate::budget::{Admission, CallScope, Step, admit, read_scoped};
use crate::budget_purge::purge_budgets;
use crate::models::{AiConfig, DAILY_CAP_KEY, Endpoint, Fault, Reply, Transport, calls_today};
use crate::service::{AiOff, Intake, IntakeCall, Origin};

const REQUEST: Uuid = Uuid::from_u128(0x7e57_0236_0000_0000_0000_0000_0000_0001);
const OTHER_REQUEST: Uuid = Uuid::from_u128(0x7e57_0236_0000_0000_0000_0000_0000_0002);
const JOB: Uuid = Uuid::from_u128(0x7e57_0236_0000_0000_0000_0000_0000_0003);
const HER: Uuid = Uuid::from_u128(0x7e57_0236_0000_0000_0000_0000_0000_0004);
const BUSINESS: Uuid = Uuid::from_u128(0x7e57_0236_0000_0000_0000_0000_0000_0005);

fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x7e57_0236_0001_0000_0000_0000_0000_0000 + n)
}

fn scope(step: Step<'_>) -> CallScope<'_> {
    CallScope {
        conversation: REQUEST,
        job: Some(JOB),
        contact: Some(HER),
        step,
    }
}

fn reading(n: u128) -> Step<'static> {
    Step::Reading { message: id(n) }
}

/// Admits `scope` `n` times, then sees the next refused as `budget`.
async fn last_then_refused(pool: &PgPool, config: &AiConfig, scope: &CallScope<'_>, n: usize) {
    for _ in 0..n {
        assert_eq!(
            admit(pool, config, scope).await.unwrap(),
            Admission::Admitted
        );
    }
    assert_eq!(admit(pool, config, scope).await.unwrap(), Admission::Budget);
}

async fn admits(pool: &PgPool, config: &AiConfig, scope: &CallScope<'_>) -> Admission {
    admit(pool, config, scope).await.unwrap()
}

async fn budget_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM ai.call_stat WHERE outcome = 'budget'
           AND attempts = 0 AND conversation_id IS NOT NULL AND step IS NOT NULL"#
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn today(pool: &PgPool) -> i64 {
    calls_today(&mut pool.acquire().await.unwrap())
        .await
        .unwrap()
}

/// TD-AI-18 (AI-028): for each step its last budgeted call is admitted and the next is refused
/// with a `budget` row: a 3rd reading of one message, a 2nd reword of one question and a 9th
/// reword, a 2nd follow-up, a 4th EDIT's card call, a 5th concept prompt, a 7th photo-screening
/// call and a 4th photo; refused calls take no daily-cap slot.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_each_step_admits_its_last_call_and_refuses_the_next(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    last_then_refused(&pool, &config, &scope(reading(1)), 2).await;
    let questions = [
        "q.leak", "q.when", "q.where", "q.size", "q.age", "q.kind", "q.access",
    ];
    let first = scope(Step::Reword {
        question: "q.first",
    });
    last_then_refused(&pool, &config, &first, 1).await;
    for question in questions {
        let reword = scope(Step::Reword { question });
        assert_eq!(admits(&pool, &config, &reword).await, Admission::Admitted);
    }
    let ninth = scope(Step::Reword {
        question: "q.ninth",
    });
    assert_eq!(admits(&pool, &config, &ninth).await, Admission::Budget);
    last_then_refused(&pool, &config, &scope(Step::FollowUp), 1).await;
    last_then_refused(&pool, &config, &scope(Step::Card), 4).await;
    last_then_refused(&pool, &config, &scope(Step::ConceptPrompt), 4).await;
    for photo in 10..13 {
        let screen = scope(Step::PhotoScreen { photo: id(photo) });
        last_then_refused(&pool, &config, &screen, 2).await;
    }
    let fourth = scope(Step::PhotoScreen { photo: id(13) });
    assert_eq!(admits(&pool, &config, &fourth).await, Admission::Budget);
    assert_eq!(budget_rows(&pool).await, 10);
    assert_eq!(today(&pool).await, 2 + 8 + 1 + 4 + 4 + 6);
}

/// TD-AI-18 (AI-028): at 40 calls in her Arizona day the next non-card call is refused, while
/// the card and an EDIT's card call are still admitted; a new day resets hers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_the_day_backstop_spares_the_card_and_resets_next_day(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    for n in 0..40 {
        assert_eq!(
            admits(&pool, &config, &scope(reading(n))).await,
            Admission::Admitted
        );
    }
    let next = scope(reading(40));
    assert_eq!(admits(&pool, &config, &next).await, Admission::Budget);
    last_then_refused(&pool, &config, &scope(Step::Card), 4).await;
    let moved = sqlx::query!(
        "UPDATE ai.call_budget SET key = 'day:' || $1 || ':' || \
         ((now() AT TIME ZONE 'America/Phoenix')::date - 1)::text \
         WHERE key = 'day:' || $1 || ':' || (now() AT TIME ZONE 'America/Phoenix')::date::text",
        HER.to_string(),
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(moved.rows_affected(), 1);
    assert_eq!(admits(&pool, &config, &next).await, Admission::Admitted);
}

/// TD-AI-18 (AI-028, AI-021): a verified web chat and her texts share one contact's budget; an
/// unverified session makes zero calls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_a_verified_web_chat_shares_her_budget(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    for n in 0..40 {
        let conversation = if n % 2 == 0 { REQUEST } else { OTHER_REQUEST };
        let shared = CallScope {
            conversation,
            ..scope(reading(n))
        };
        assert_eq!(admits(&pool, &config, &shared).await, Admission::Admitted);
    }
    let chat = CallScope {
        conversation: OTHER_REQUEST,
        ..scope(reading(99))
    };
    assert_eq!(admits(&pool, &config, &chat).await, Admission::Budget);
    let transport = Recording::default();
    let text = scrubbed("water leak under the kitchen sink");
    let unverified = Origin::WebChat {
        code_verified: false,
    };
    let outcome = read(&pool, &transport, &config, (&text, unverified)).await;
    assert_eq!(outcome, Intake::AiOff(AiOff::NotVerified));
    assert_eq!(transport.bodies().len(), 0);
}

/// Makes every budget row `days` days older, as if its last use were that long ago.
async fn age(pool: &PgPool, days: i32) {
    sqlx::query!(
        "UPDATE ai.call_budget SET last_used_at = last_used_at - make_interval(days => $1)",
        days
    )
    .execute(pool)
    .await
    .unwrap();
}

/// PRIV-010, AI-028 (D-7658; Hermes L-3301): a budget used again within the week keeps its count
/// through the daily purge, however long ago it was first used; one no call used for 7 days goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_budget_in_use_is_never_purged(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    let edit = scope(Step::Card);
    for _ in 0..3 {
        assert_eq!(admits(&pool, &config, &edit).await, Admission::Admitted);
        age(&pool, 6).await;
        assert_eq!(purge_budgets(&pool, Timestamp::now(), 10).await.unwrap(), 0);
    }
    last_then_refused(&pool, &config, &edit, 1).await;
    age(&pool, 8).await;
    let gone = purge_budgets(&pool, Timestamp::now(), 1).await.unwrap();
    assert_eq!(gone, 2, "the card's budget and that day's cap");
    assert_eq!(admits(&pool, &config, &edit).await, Admission::Admitted);
}

/// The request's follow-up and job budgets: key, count and the time of the last use noted.
async fn follow_up_and_job(pool: &PgPool) -> Vec<(String, i32, String)> {
    let rows = sqlx::query!(
        r#"SELECT key, used, last_used_at::text AS "at!" FROM ai.call_budget
           WHERE key LIKE 'follow_up:%' OR key LIKE 'job:%' ORDER BY key"#
    )
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter().map(|r| (r.key, r.used, r.at)).collect()
}

/// PRIV-010, AI-028 (D-7658; Hermes L-3301): a refused call counts as a use. A spent budget asked
/// for every 6 days stays spent through every purge, with the other budgets the call asked for; more
/// refusals the same day write nothing; once nothing asks for 7 days it goes and starts again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_spent_budget_still_asked_for_is_never_purged(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    let follow_up = scope(Step::FollowUp);
    last_then_refused(&pool, &config, &follow_up, 1).await;
    for week in 0..3 {
        age(&pool, 6).await;
        assert_eq!(admits(&pool, &config, &follow_up).await, Admission::Budget);
        let noted = follow_up_and_job(&pool).await;
        assert_eq!(admits(&pool, &config, &follow_up).await, Admission::Budget);
        assert_eq!(follow_up_and_job(&pool).await, noted, "one write a day");
        purge_budgets(&pool, Timestamp::now(), 10).await.unwrap();
        assert_eq!(noted.len(), 2);
        assert_eq!(follow_up_and_job(&pool).await, noted, "round {week}");
    }
    age(&pool, 8).await;
    purge_budgets(&pool, Timestamp::now(), 10).await.unwrap();
    assert_eq!(follow_up_and_job(&pool).await, []);
    assert_eq!(
        admits(&pool, &config, &follow_up).await,
        Admission::Admitted
    );
}

/// TD-AI-18 (AI-028, PICK-006): a homeowner who spent the job's 60 calls does not stop a
/// business's quote being read; its 4th read in that job is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_the_job_backstop_spares_quote_reads(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    for n in 0..60 {
        let other_day = CallScope {
            contact: Some(id(1000 + n % 2)),
            ..scope(reading(n))
        };
        assert_eq!(
            admits(&pool, &config, &other_day).await,
            Admission::Admitted
        );
    }
    let more = CallScope {
        contact: Some(id(2000)),
        ..scope(reading(60))
    };
    assert_eq!(admits(&pool, &config, &more).await, Admission::Budget);
    let quote = scope(Step::QuoteRead { business: BUSINESS });
    last_then_refused(&pool, &config, &quote, 3).await;
    assert_eq!(
        admits(&pool, &config, &scope(Step::Card)).await,
        Admission::Admitted
    );
}

/// TD-AI-18 (AI-021, AI-028): `budget` rows never count toward the daily cap, which still stops
/// calls first when it is lower.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_budget_rows_never_count_toward_the_daily_cap(pool: PgPool) {
    let config = AiConfig::from_pairs([(DAILY_CAP_KEY.to_owned(), "3".to_owned())]).unwrap();
    last_then_refused(&pool, &config, &scope(reading(1)), 2).await;
    assert_eq!(today(&pool).await, 2);
    assert_eq!(
        admits(&pool, &config, &scope(reading(2))).await,
        Admission::Admitted
    );
    assert_eq!(
        admits(&pool, &config, &scope(reading(3))).await,
        Admission::DailyCap
    );
    assert_eq!(today(&pool).await, 3);
    assert_eq!(budget_rows(&pool).await, 1);
}

/// TD-AI-18 (AI-028): a 1,601-character scrubbed message is sent as its first 1,600, while the
/// scrubbed words the AI-off card is built from keep all 1,601.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ai_18_only_the_first_1600_characters_are_sent(pool: PgPool) {
    let config = AiConfig::from_pairs([]).unwrap();
    let text = scrubbed(&format!("{}Q", "w".repeat(1600)));
    assert_eq!(text.as_str().chars().count(), 1601);
    let transport = Recording::default();
    let outcome = read(&pool, &transport, &config, (&text, Origin::Text)).await;
    assert!(matches!(outcome, Intake::Reading(_)));
    let bodies = transport.bodies();
    let sent = bodies[0]["messages"][0]["content"].as_str().unwrap();
    assert!(sent.contains(&"w".repeat(1600)));
    assert!(!sent.contains('Q'));
}

/// One reading of `text` through the pool entry, scoped to message 500.
async fn read(
    pool: &PgPool,
    transport: &Recording,
    config: &AiConfig,
    (text, origin): (&ScrubbedText, Origin),
) -> Intake {
    let open = open();
    let call = IntakeCall {
        subject: id(500),
        origin,
        text,
        open: &open,
    };
    let ai = (transport, config, Environment::Dev);
    read_scoped(pool, ai, &call, &scope(reading(500)))
        .await
        .unwrap()
}

/// A transport that answers every call with one valid reading and keeps each request body.
#[derive(Default)]
struct Recording(Mutex<Vec<Value>>);

impl Recording {
    fn bodies(&self) -> Vec<Value> {
        self.0.lock().unwrap().clone()
    }
}

impl Transport for Recording {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.0.lock().unwrap().push(body.clone());
        let text = Value::Object(reply_fields()).to_string();
        Ok(Reply {
            body: json!({"id": "msg_fake36", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": text}]}),
            request_id: Some("req_fake36".to_owned()),
        })
    }
}
