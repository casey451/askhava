//! TD-AI-23: AI endpoint selection, destination and credential redaction.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use askhava_core::api::{Settings, SettingsError};
use secrecy::SecretString;
use serde_json::json;

use crate::ai::{API_KEY, BASE, MODE};
use crate::api::{
    AdapterError, AiAdapter, AiEndpoint, AiEndpointConfig, AiMode, ClaudeAi, IdempotencyKey,
};

const SENTINEL: &str = "fixture-ai-credential-sentinel";

fn config(env: &str, extra: &[(&str, &str)]) -> Result<AiEndpointConfig, SettingsError> {
    let mut pairs = vec![
        ("ASKHAVA_APP_ENV", env),
        (
            "ASKHAVA_DATABASE_URL",
            "postgres://fake@db.example.com/fake",
        ),
        (
            "ASKHAVA_ALLOW_LIST_TEST",
            "twilio:ACtestfake,stripe:acct_testfake,resend:testfake.example.com,bucket:testfake",
        ),
        (
            "ASKHAVA_ALLOW_LIST_LIVE",
            "twilio:AClivefake,stripe:acct_livefake,resend:livefake.example.com,bucket:livefake",
        ),
    ];
    if env == "live" {
        pairs.extend([
            ("ASKHAVA_TWILIO_ACCOUNT_SID", "AClivefake"),
            ("ASKHAVA_STRIPE_ACCOUNT_ID", "acct_livefake"),
            ("ASKHAVA_RESEND_DOMAIN", "livefake.example.com"),
            ("ASKHAVA_STORAGE_BUCKET", "livefake"),
        ]);
    }
    pairs.extend_from_slice(extra);
    let pairs: Vec<_> = pairs
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let settings = Settings::from_pairs(pairs.clone())?;
    AiEndpointConfig::from_settings(&settings, pairs)
}

fn refused(env: &str, extra: &[(&str, &str)], key: &str) {
    let error = config(env, extra).unwrap_err();
    assert!(error.to_string().contains(key));
    assert!(!error.to_string().contains(SENTINEL));
}

/// TD-AI-23 (AI-009, SEC-002, SEC-032): defaults, missing-key launch and mode fences.
#[test]
fn defaults_and_mode_fences() {
    for env in ["dev", "ci", "test"] {
        let cfg = config(env, &[]).unwrap();
        assert_eq!(cfg.mode(), AiMode::StandIn);
        assert_eq!(cfg.base_url(), "http://127.0.0.1:4010/anthropic");
        assert!(matches!(cfg.endpoint().unwrap(), AiEndpoint::StandIn(_)));
        refused(env, &[(API_KEY, SENTINEL)], API_KEY);
    }
    let cfg = config("live", &[]).unwrap();
    assert_eq!(cfg.mode(), AiMode::Api);
    assert_eq!(cfg.base_url(), "https://api.anthropic.com");
    assert!(matches!(cfg.endpoint().unwrap(), AiEndpoint::Off(API_KEY)));
    refused("test", &[(MODE, "api")], API_KEY);
    refused("live", &[(MODE, "stand_in")], MODE);
    for env in ["dev", "ci"] {
        refused(env, &[(MODE, "api"), (API_KEY, SENTINEL)], MODE);
    }
    refused("test", &[(MODE, "other")], MODE);
}

/// TD-AI-23 (AI-001, AI-009, SEC-032): only the configured destination class passes.
#[test]
fn destinations_are_fenced() {
    for base in [
        "http://127.0.0.1:4099/anthropic",
        "http://[::1]:4010/anthropic",
    ] {
        assert!(config("dev", &[(BASE, base)]).unwrap().endpoint().is_ok());
    }
    for base in [
        "http://localhost:4010/anthropic",
        "https://127.0.0.1:4010/anthropic",
        "http://10.0.0.5/anthropic",
        "http://127.1/anthropic",
    ] {
        refused("dev", &[(BASE, base)], BASE);
    }
    for base in [
        "https://api.anthropic.com",
        "https://api.anthropic.com/",
        "https://api.anthropic.com:443",
    ] {
        let cfg = config("test", &[(MODE, "api"), (API_KEY, SENTINEL), (BASE, base)]).unwrap();
        assert!(matches!(cfg.endpoint().unwrap(), AiEndpoint::Api(_)));
    }
    for base in [
        "http://api.anthropic.com",
        "https://api.anthropic.com.example.net",
        "https://example.net",
        "https://api.anthropic.com@example.com",
        "https://@api.anthropic.com",
        "https://api.anthropic.com:8443",
        "https://api.anthropic.com/v2",
        "https://api.anthropic.com/?q=1",
        "https://api.anthropic.com/#f",
        "https://api.anthropic.com/a/..",
    ] {
        refused(
            "test",
            &[(MODE, "api"), (API_KEY, SENTINEL), (BASE, base)],
            BASE,
        );
    }
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// TD-AI-23 (AI-001, SEC-001, SEC-002, SEC-018): inspect a request offline and refuse an invalid
/// header before any send. Capture debug logs without exposing even the fake credential.
#[tokio::test]
async fn offline_request_and_redaction() {
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let cfg = config("test", &[(MODE, "api"), (API_KEY, SENTINEL)]).unwrap();
    let AiEndpoint::Api(client) = cfg.endpoint().unwrap() else {
        panic!("expected API client");
    };
    let id = IdempotencyKey::derive(&SecretString::from("fixture-id"), "ai.read", &["01"]);
    let body = json!({"model": "claude-fixture", "messages": []});
    let request = client.message_request(&id, &body).unwrap().build().unwrap();
    assert_eq!(request.method(), reqwest::Method::POST);
    assert_eq!(
        request.url().as_str(),
        "https://api.anthropic.com/v1/messages"
    );
    assert!(request.headers()["x-api-key"] == SENTINEL);
    assert_eq!(request.headers().get_all("x-api-key").iter().count(), 1);
    assert!(request.headers()["x-api-key"].is_sensitive());
    assert_eq!(request.headers()["anthropic-version"], "2023-06-01");
    assert_eq!(request.headers()["idempotency-key"], id.as_str());
    assert!(request.headers().iter().all(|(name, value)| {
        name.as_str() == "x-api-key" || value.as_bytes() != SENTINEL.as_bytes()
    }));
    let bytes = request.body().and_then(reqwest::Body::as_bytes).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(bytes).unwrap(),
        body
    );
    assert!(!String::from_utf8_lossy(bytes).contains(SENTINEL));
    assert!(!format!("{cfg:?} {client:?} {request:?}").contains(SENTINEL));
    tracing::debug!(?cfg, ?client, ?request, "offline request inspection");
    let invalid = format!("{SENTINEL}\ninvalid");
    refused("test", &[(MODE, "api"), (API_KEY, &invalid)], API_KEY);
    let bad = ClaudeAi::new(SecretString::from(invalid)).unwrap();
    let error = bad.create_message(&id, &body).await.unwrap_err();
    assert_eq!(error, AdapterError::BadConfig);
    assert!(!error.to_string().contains(SENTINEL));
    tracing::debug!(?error, "refused call");
    let logs = capture.0.lock().unwrap();
    let logs = String::from_utf8_lossy(&logs);
    assert!(logs.contains("offline request inspection") && logs.contains("refused call"));
    assert!(!logs.contains(SENTINEL));
}
