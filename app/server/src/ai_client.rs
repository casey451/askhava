//! Builds the web process's one AI client at start-up, from the settings.
//!
//! One client per process keeps one connection pool and one set of limits. A bad setting stops the
//! start and names the key, never its value. In live, a missing `LAFTLY_AI_API_KEY` or
//! `LAFTLY_ID_SECRET` does not stop it: every step then runs without AI, and one High alert a day
//! says so. The worker builds no client, because its `intake.ai_turn` backstop always runs without
//! AI.
//! Requirements: AI-001, AI-009, AI-021, AI-023, AI-024, SEC-001.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use laftly_adapters::api::{
    AdapterError, AiAdapter, AiEndpoint, AiEndpointConfig, ClaudeAi, IdempotencyKey, StandInAi,
};
use laftly_ai::api::{AdapterTransport, AiConfig};
use laftly_core::api::Settings;
use laftly_intake::api::{SharedAi, TurnClient};
use laftly_ops::api::{Severity, raise_alert_once_a_day};
use secrecy::SecretString;
use sqlx::PgPool;

/// The High owner alert raised when live runs with no AI key; its kind names the setting.
pub const KEY_MISSING_ALERT: &str = "ai.api_key_missing";
/// The longest start-up waits for that alert's write, once it has a connection.
const ALERT_TIMEOUT: Duration = Duration::from_secs(5);
/// The ID secret every outbound key derives from (SEC-018).
const ID_SECRET: &str = "LAFTLY_ID_SECRET";

/// The one HTTP client of the AI endpoint the settings chose (AI-001, AI-009).
#[derive(Debug)]
pub enum Wire {
    /// The deterministic stand-in on a loopback address.
    StandIn(StandInAi),
    /// The real Messages API.
    Api(ClaudeAi),
}

impl AiAdapter for Wire {
    async fn create_message(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
    ) -> Result<serde_json::Value, AdapterError> {
        self.create_message_with_id(idempotency, request, &mut None)
            .await
    }

    async fn create_message_with_id(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
        request_id: &mut Option<String>,
    ) -> Result<serde_json::Value, AdapterError> {
        match self {
            Self::StandIn(client) => {
                client
                    .create_message_with_id(idempotency, request, request_id)
                    .await
            }
            Self::Api(client) => {
                client
                    .create_message_with_id(idempotency, request, request_id)
                    .await
            }
        }
    }
}

/// The process's AI client from `settings` and `pairs` (the environment's settings), as the module
/// comment says; `None`, after the alert and the log line, when live has no key or no
/// `LAFTLY_ID_SECRET` is set. Makes no AI call (AI-001, AI-009, AI-021, AI-023, AI-024, SEC-001).
///
/// # Errors
///
/// A settings error naming the key, never its value.
pub async fn ai_from_settings(
    settings: &Settings,
    pool: &PgPool,
    pairs: &[(String, String)],
) -> io::Result<Option<SharedAi>> {
    let endpoint = AiEndpointConfig::from_settings(settings, pairs.iter().cloned())
        .map_err(io::Error::other)?;
    // AI-only settings wait until a credential enables the client.
    let wire = match endpoint.endpoint().map_err(io::Error::other)? {
        AiEndpoint::StandIn(client) => Wire::StandIn(client),
        AiEndpoint::Api(client) => Wire::Api(client),
        AiEndpoint::Off(key) => {
            key_missing(pool, key).await;
            return Ok(None);
        }
    };
    let Some(secret) = pairs
        .iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.clone()))
    else {
        key_missing(pool, ID_SECRET).await;
        return Ok(None);
    };
    let config = AiConfig::from_pairs(pairs.iter().cloned()).map_err(io::Error::other)?;
    let transport = AdapterTransport::new(wire, secret);
    Ok(Some(
        Arc::new(TurnClient::new(transport, config)) as SharedAi
    ))
}

/// SEC-001: one log line and one High alert naming the missing `setting` (the AI
/// key, or the ID secret the AI's idempotency keys derive from), never a value; an alert that
/// cannot be written, or not within [`ALERT_TIMEOUT`], is logged and start-up goes on (AI-off needs no
/// database).
async fn key_missing(pool: &PgPool, setting: &'static str) {
    tracing::error!(
        setting,
        "an AI setting is not set; every step runs on the AI-off path"
    );
    if !alert_raised(pool).await {
        tracing::warn!(alert = KEY_MISSING_ALERT, "the AI key alert was not raised");
    }
}

/// Whether [`KEY_MISSING_ALERT`] was written in time, or had been today. A write cut off closes its
/// connection, which still waits for the database, so the pool never hands it out.
async fn alert_raised(pool: &PgPool) -> bool {
    let Ok(mut db) = pool.acquire().await else {
        return false;
    };
    let write = raise_alert_once_a_day(&mut db, KEY_MISSING_ALERT, Severity::High);
    if let Ok(raised) = tokio::time::timeout(ALERT_TIMEOUT, write).await {
        return raised.is_ok();
    }
    // Not `close_on_drop`: over TLS that waits for the stalled server to say goodbye, up to 5 seconds,
    // and the pool's place is taken meanwhile.
    drop(db.detach());
    false
}
