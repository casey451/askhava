//! The AI adapter: sends one request to the Claude Messages API behind a single trait.
//!
//! The build only ever reaches the stand-in. The stand-in and the real service share one API shape,
//! and the endpoint settings limit which host, environment and credential may be used. The `ai`
//! crate builds the body from scrubbed text only; this file passes it through unchanged.
//! Requirements: AI-001, AI-004, AI-009, SEC-001, SEC-002, SEC-018, SEC-032.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use laftly_core::api::{Environment, Settings, SettingsError};
use reqwest::{Method, header::HeaderValue};
use secrecy::{ExposeSecret, SecretString};

use crate::base::{AdapterError, Auth, IdempotencyKey, VendorHttp};

/// The Messages API version header value.
const API_VERSION: &str = "2023-06-01";
/// What the stand-in client sends as `x-api-key`: not a key (AI-009).
const STAND_IN_KEY: &str = "stand-in";

/// Asking the model (AI-009; SEC-018 on every call).
pub trait AiAdapter {
    /// POSTs a Messages API `request` (built by `ai`) and returns the reply JSON.
    fn create_message(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
    ) -> impl Future<Output = Result<serde_json::Value, AdapterError>> + Send;

    /// AI-024: capture the provider request ID even on an error. Adapters with no
    /// response headers leave it absent. The JSON message ID has a different purpose.
    fn create_message_with_id(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
        request_id: &mut Option<String>,
    ) -> impl Future<Output = Result<serde_json::Value, AdapterError>> + Send {
        *request_id = None;
        self.create_message(idempotency, request)
    }
}

/// The AI client of the build: the deterministic stand-in only (AI-009).
#[derive(Debug, Clone)]
pub struct StandInAi {
    http: VendorHttp,
}

impl StandInAi {
    /// A client for the stand-in at `base_url` (AI-009).
    ///
    /// # Errors
    ///
    /// [`AdapterError::BadConfig`] unless `base_url` is `http` on a loopback
    /// IP literal (`127.0.0.0/8` or `[::1]`, never a name such as `localhost`
    /// that DNS or a hosts file could point elsewhere), so the vendor's real
    /// API can never be reached with it.
    pub fn new(base_url: &str) -> Result<Self, AdapterError> {
        let url = reqwest::Url::parse(base_url).map_err(|_| AdapterError::BadConfig)?;
        let host = url.host_str().unwrap_or_default();
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let loopback = host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
        if url.scheme() != "http" || !loopback {
            return Err(AdapterError::BadConfig);
        }
        let key = Arc::new(SecretString::from(STAND_IN_KEY));
        let http = VendorHttp::new(base_url, Auth::Header("x-api-key", key))?;
        Ok(Self { http })
    }
}

impl AiAdapter for StandInAi {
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
        let call = self
            .http
            .request(Method::POST, &["v1", "messages"], Some(idempotency));
        let call = call.header("anthropic-version", API_VERSION).json(request);
        self.http.json_with_request_id(call, request_id).await
    }
}

pub(crate) const MODE: &str = "LAFTLY_ADAPTER_MODE_AI";
pub(crate) const BASE: &str = "LAFTLY_AI_BASE_URL";
pub(crate) const API_KEY: &str = "LAFTLY_AI_API_KEY";
const STAND_IN_BASE: &str = "http://127.0.0.1:4010/anthropic";
const API_BASE: &str = "https://api.anthropic.com";

/// The selected destination class (AI-009, SEC-002, SEC-032).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiMode {
    /// The local deterministic stand-in.
    StandIn,
    /// The real Messages API, only in test or live.
    Api,
}

/// Validated AI endpoint settings; the credential is never formatted (SEC-001).
#[derive(Debug)]
pub struct AiEndpointConfig {
    mode: AiMode,
    base: String,
    key: Option<SecretString>,
}

impl AiEndpointConfig {
    /// Reads the same pairs as `Settings::from_pairs` (AI-001, AI-009, SEC-002, SEC-032).
    ///
    /// # Errors
    ///
    /// Refused mode, base or key; names the setting only. Missing live key allows AI-off.
    pub fn from_settings<I>(settings: &Settings, pairs: I) -> Result<Self, SettingsError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let (mut mode, mut base, mut key) = (None, None, None);
        for (name, value) in pairs {
            if value.trim().is_empty() {
                continue;
            }
            match name.as_str() {
                MODE => mode = Some(value),
                BASE => base = Some(value),
                API_KEY => key = Some(SecretString::from(value)),
                _ => {}
            }
        }
        let environment = settings.environment();
        let mode = ai_mode(environment, mode.as_deref().map(str::trim))?;
        let base = checked_base(mode, base.as_deref().map(str::trim))?;
        check_key(environment, mode, key.as_ref())?;
        Ok(Self { mode, base, key })
    }

    /// The validated mode (AI-009).
    #[must_use]
    pub fn mode(&self) -> AiMode {
        self.mode
    }

    /// The validated base URL (AI-001, SEC-032).
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base
    }

    /// Builds a client or explicitly reports the missing live key.
    ///
    /// # Errors
    /// If the HTTP client cannot be built, names the base setting only.
    pub fn endpoint(&self) -> Result<AiEndpoint, SettingsError> {
        let client = match (self.mode, self.key.as_ref()) {
            (AiMode::StandIn, _) => StandInAi::new(&self.base).map(AiEndpoint::StandIn),
            (AiMode::Api, Some(key)) => ClaudeAi::new(key.clone()).map(AiEndpoint::Api),
            (AiMode::Api, None) => return Ok(AiEndpoint::Off(API_KEY)),
        };
        client.map_err(|_| SettingsError::Invalid(BASE))
    }
}

/// AI-009, SEC-002, SEC-032: API only in test/live, stand-in never in live.
fn ai_mode(environment: Environment, raw: Option<&str>) -> Result<AiMode, SettingsError> {
    let mode = match raw {
        None if environment == Environment::Live => AiMode::Api,
        None | Some("stand_in") => AiMode::StandIn,
        Some("api") => AiMode::Api,
        _ => return Err(SettingsError::Invalid(MODE)),
    };
    match (environment, mode) {
        (Environment::Live, AiMode::StandIn) => Err(SettingsError::StandInInLive(MODE)),
        (Environment::Dev | Environment::Ci, AiMode::Api) => Err(SettingsError::Invalid(MODE)),
        _ => Ok(mode),
    }
}

/// AI-001, SEC-032: do not permit URL normalization to hide extra path, userinfo or query.
fn checked_base(mode: AiMode, raw: Option<&str>) -> Result<String, SettingsError> {
    match mode {
        AiMode::Api => match raw.unwrap_or(API_BASE) {
            API_BASE
            | "https://api.anthropic.com/"
            | "https://api.anthropic.com:443"
            | "https://api.anthropic.com:443/" => Ok(API_BASE.to_owned()),
            _ => Err(SettingsError::Invalid(BASE)),
        },
        AiMode::StandIn => {
            let base = raw.unwrap_or(STAND_IN_BASE);
            if loopback_base(base) {
                Ok(base.trim_end_matches('/').to_owned())
            } else {
                Err(SettingsError::Invalid(BASE))
            }
        }
    }
}

/// AI-009: an HTTP loopback IP literal, not a DNS name or a shortened numeric spelling.
fn loopback_base(base: &str) -> bool {
    let Some(rest) = base.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let ip = authority
        .parse::<SocketAddr>()
        .map(|addr| addr.ip())
        .or_else(|_| authority.trim_matches(['[', ']']).parse::<IpAddr>());
    ip.is_ok_and(|ip| ip.is_loopback())
        && reqwest::Url::parse(base).is_ok_and(|url| {
            url.query().is_none() && url.fragment().is_none() && url.host_str().is_some()
        })
}

/// SEC-001, SEC-002: never send a real credential to a stand-in; only live may omit it.
fn check_key(
    environment: Environment,
    mode: AiMode,
    key: Option<&SecretString>,
) -> Result<(), SettingsError> {
    match (mode, key) {
        (AiMode::StandIn, Some(_)) => Err(SettingsError::Invalid(API_KEY)),
        (AiMode::Api, None) if environment != Environment::Live => {
            Err(SettingsError::Missing(API_KEY))
        }
        (AiMode::Api, Some(key)) => sensitive_header(key)
            .map(|_| ())
            .map_err(|_| SettingsError::Invalid(API_KEY)),
        _ => Ok(()),
    }
}

/// Either checked HTTP client or a missing live key (AI-001, AI-009).
#[derive(Debug)]
pub enum AiEndpoint {
    /// The deterministic stand-in over HTTP.
    StandIn(StandInAi),
    /// The real Messages API over HTTPS.
    Api(ClaudeAi),
    /// The live key is missing; no HTTP client exists.
    Off(&'static str),
}

/// The real Claude client; constructed only through validated endpoint settings (AI-001, SEC-001).
#[derive(Debug, Clone)]
pub struct ClaudeAi {
    http: VendorHttp,
    key: SecretString,
}

impl ClaudeAi {
    /// AI-001: construction fixes the destination, regardless of the caller.
    pub(crate) fn new(key: SecretString) -> Result<Self, AdapterError> {
        let http = VendorHttp::new(API_BASE, Auth::None)?;
        Ok(Self { http, key })
    }

    /// AI-001, SEC-001, SEC-018: the sole request path, with a sensitive header for redaction.
    pub(crate) fn message_request(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
    ) -> Result<reqwest::RequestBuilder, AdapterError> {
        let call = self
            .http
            .request(Method::POST, &["v1", "messages"], Some(idempotency));
        Ok(call
            .header("x-api-key", sensitive_header(&self.key)?)
            .header("anthropic-version", API_VERSION)
            .json(request))
    }
}

/// SEC-001: never include the credential in a header's Debug or an error.
fn sensitive_header(key: &SecretString) -> Result<HeaderValue, AdapterError> {
    let mut header =
        HeaderValue::from_str(key.expose_secret()).map_err(|_| AdapterError::BadConfig)?;
    header.set_sensitive(true);
    Ok(header)
}

impl AiAdapter for ClaudeAi {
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
        *request_id = None;
        self.http
            .json_with_request_id(self.message_request(idempotency, request)?, request_id)
            .await
    }
}
