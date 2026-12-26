//! Tests that the time allowed for a reply covers every try and the waits between them.
//! Test design: TD-AI-22.
//! Requirements: AI-023.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tokio::time::Instant;

use super::schemas::{open, scrubbed};
use crate::models::{AiConfig, Endpoint, Fault, Reply, TIMEOUT_KEY, Transport};
use crate::service::{AiOff, CallEnd, Intake, IntakeCall, Origin, read_intake, send};

struct Delayed {
    delay: Duration,
    fail: bool,
    calls: AtomicUsize,
}

impl Transport for Delayed {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, _: &Value) -> Result<Reply, Fault> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        tokio::time::sleep(self.delay).await;
        if self.fail {
            Err(Fault::Status {
                status: 529,
                retry_after: None,
                spend_limit: false,
            })
        } else {
            Ok(Reply {
                body: json!({}),
                request_id: None,
            })
        }
    }
}

struct Never;

impl Transport for Never {
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, _: &Value) -> Result<Reply, Fault> {
        std::future::pending().await
    }
}

/// TD-AI-22 (AI-023): the default and both accepted and refused boundaries.
#[test]
fn configuration_bounds() {
    assert_eq!(
        AiConfig::from_pairs([]).unwrap().timeout(),
        Duration::from_secs(3)
    );
    for seconds in [1, 5] {
        let config = AiConfig::from_pairs([(TIMEOUT_KEY.to_owned(), seconds.to_string())]);
        assert_eq!(config.unwrap().timeout(), Duration::from_secs(seconds));
    }
    for seconds in [0, 6] {
        let error =
            AiConfig::from_pairs([(TIMEOUT_KEY.to_owned(), seconds.to_string())]).unwrap_err();
        assert!(error.to_string().contains(TIMEOUT_KEY));
    }
}

/// TD-AI-22 (AI-023): a late success and a late 529 both end at the same deadline.
#[tokio::test(start_paused = true)]
async fn late_answer_and_retry_are_cut_off() {
    let config = AiConfig::from_pairs([]).unwrap();
    for (milliseconds, fail) in [(3500, false), (2500, true)] {
        let transport = Delayed {
            delay: Duration::from_millis(milliseconds),
            fail,
            calls: AtomicUsize::new(0),
        };
        let started = Instant::now();
        let (result, attempts, _) = send(
            &transport,
            &config,
            "intake_reading",
            Uuid::nil(),
            &json!({}),
        )
        .await;
        assert_eq!(result, Err(CallEnd::TimedOut));
        assert_eq!(started.elapsed(), Duration::from_secs(3));
        assert_eq!(attempts, 1);
        assert_eq!(transport.calls.load(Ordering::Relaxed), 1);
    }
}

/// TD-AI-22 (AI-023): real time, fallback and exactly one durable timeout record.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn timeout_returns_ai_off_and_records_once(pool: PgPool) {
    let config = AiConfig::from_pairs([(TIMEOUT_KEY.to_owned(), "1".to_owned())]).unwrap();
    let mut db = pool.acquire().await.unwrap();
    let text = scrubbed("water leak under the sink");
    let trades = open();
    let call = IntakeCall {
        subject: Uuid::nil(),
        origin: Origin::Text,
        text: &text,
        open: &trades,
    };
    let outcome = tokio::time::timeout(
        Duration::from_secs(2),
        read_intake(&mut db, &Never, &config, &call),
    )
    .await
    .expect("AI-off must return within two seconds")
    .unwrap();
    assert_eq!(outcome, Intake::AiOff(AiOff::CallEnded));
    let outcomes = sqlx::query_scalar!("SELECT outcome FROM ai.call_stat ORDER BY at, outcome")
        .fetch_all(&mut *db)
        .await
        .unwrap();
    assert_eq!(outcomes, ["timed_out"]);
}
