//! The process's one AI client, built at start-up from the settings (AI-001, AI-009, AI-021,
//! AI-023, AI-024, SEC-001; T299, D-2065).
//!
//! [`ai_from_settings`] reads T298's endpoint settings (`adapters::api::AiEndpointConfig`) and the
//! `ai::api::AiConfig` (the AI-023 reply budget, the AI-024 model, the AI-021 cap) once, and
//! builds one `ai::api::AdapterTransport` over one reused HTTP client ([`Wire`]: the stand-in in
//! dev, ci and test unless `api` mode is chosen, the real Claude client in `api` mode) inside an
//! `intake::api::TurnClient`, shared by reference (`intake::api::SharedAi`) through the router's
//! `Extension`. A settings error stops start-up naming the key, never a value. In live with no
//! `LAFTLY_AI_API_KEY` (T298's `AiEndpoint::Off`) start-up goes on with no client, so every step
//! takes the AI-off path with no request made, and one High [`KEY_MISSING_ALERT`] (once an
//! Arizona day) and one log line name the missing setting; so does a client with no
//! `LAFTLY_ID_SECRET` (D-7289). Start-up makes no AI call. The worker
//! builds none: its `intake.ai_turn` backstop always runs the AI-off path.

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

/// The High owner alert raised when live runs with no AI key (D-2065); its kind names the setting.
pub const KEY_MISSING_ALERT: &str = "ai.api_key_missing";
/// The longest start-up waits for that alert's write, once it has a connection (L-3413).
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

/// AI-001, AI-009, AI-021, AI-023, AI-024, SEC-001, D-2065: the process's AI client from
/// `settings` and `pairs` (the environment's settings), as the module comment says; `None`, after
/// the alert and the log line, when live has no key or no `LAFTLY_ID_SECRET` is set (D-7289).
/// Makes no AI call.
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
    // L-3419: AI-only settings wait until a credential enables the client.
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

/// D-2065, D-7289, SEC-001: one log line and one High alert naming the missing `setting` (the AI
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
