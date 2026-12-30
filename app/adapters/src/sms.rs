//! The texting adapter: sends one finished text through Twilio.
//!
//! Consent, quiet hours, the opt-out list and the wording are `messaging`'s work before it calls
//! here. Every text carries a `StatusCallback` address when one is set, because Twilio reports
//! delivery no other way. The derived key travels in a header that only the stand-in reads. It can
//! also blank an old text's body at Twilio, read an incoming body back for a retry, and delete a
//! picture once the photo is stored.
//!
//! Requirements: CARD-019, INT-044, OPS-017, PRIV-027, SEC-016, SEC-018, SEC-032, TXT-012, TXT-013,
//! TXT-014, TXT-020.

use std::future::Future;
use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};

use crate::base::{AdapterError, FetchError, FetchPolicy, IdempotencyKey, TwilioHttp, is_sid};
use crate::config::{AdapterMode, TwilioConfig};

/// What Twilio said about an accepted text.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct SentText {
    /// The message SID (`SM…`).
    pub sid: String,
    /// Twilio's status, `queued` on acceptance.
    pub status: String,
}

/// Sending texts (SEC-018: every send takes its derived key).
pub trait SmsAdapter {
    /// Sends `body` from `from` to `to` under `idempotency` (SEC-018).
    fn send_text(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        from: &str,
        body: &str,
    ) -> impl Future<Output = Result<SentText, AdapterError>> + Send;
}

/// Removing a text's body at Twilio, sent or received (PRIV-027, TXT-020).
/// A separate trait so no existing [`SmsAdapter`] fake
/// changes. Twilio documents body redaction as updating the Message
/// with an empty `Body`; it keeps the message record (numbers, status, dates)
/// and removes the text, and a repeat answers the same way, so a retried
/// purge is safe (SEC-018).
pub trait SmsBodyDelete: SmsAdapter {
    /// Redacts the body of message `sid` (`SM…` or `MM…`); `Ok` only when
    /// Twilio answered with an empty body. A message Twilio no longer has is
    /// `Vendor { status: 404, code: Some(20404) }`, which leaves no body there.
    fn delete_message_body(
        &self,
        idempotency: &IdempotencyKey,
        sid: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;
}

/// The body field of Twilio's answer to a redaction; never logged.
#[derive(serde::Deserialize)]
struct RedactedText {
    body: String,
}

/// The one HTTP texting client; stand-in, sandbox or live by its base URL.
#[derive(Debug, Clone)]
pub struct TwilioSms {
    pub(crate) http: TwilioHttp,
    /// The `StatusCallback` URL each create carries; `None` sends none.
    pub(crate) status_callback: Option<String>,
}

impl TwilioSms {
    /// The same client with every create asking Twilio to post the message's status to `url`
    /// (TXT-013, TXT-014, CARD-019). The composition passes `LAFTLY_PUBLIC_BASE_URL`
    /// plus the status route's path, exactly the URL that route rebuilds to check Twilio's
    /// signature (SEC-016); without a public base URL it is never called and no callback is
    /// asked for.
    #[must_use]
    pub fn with_status_callback(mut self, url: String) -> Self {
        self.status_callback = Some(url);
        self
    }

    /// INT-044, SEC-041: a picture's bytes from the stand-in. `None` unless the client is
    /// in stand-in mode, so sandbox and live keep the guarded `fetch_twilio_media`; in stand-in
    /// mode always `Some`: a refusal when the gate is shut (`AddressRefused`) or `url` is not
    /// exactly this account's canonical media URL (`BadUrl`), with nothing sent, else the bytes
    /// from the configured loopback root (10 MiB, 20 seconds), never from `url`'s host.
    pub async fn fetch_stand_in_media(&self, url: &str) -> Option<Result<Vec<u8>, FetchError>> {
        if self.http.mode != AdapterMode::StandIn {
            return None;
        }
        if !self.http.stand_in_fetch_allowed() {
            return Some(Err(FetchError::AddressRefused));
        }
        let Some((message, media)) = canonical_media_sids(url, &self.http.account_sid) else {
            return Some(Err(FetchError::BadUrl));
        };
        let policy = FetchPolicy::twilio_media();
        Some(self.http.get_media(&message, &media, &policy).await)
    }
}

/// SEC-041: the SIDs of exactly
/// `https://api.twilio.com/2010-04-01/Accounts/{account_sid}/Messages/{MM|SM}/Media/{ME}`, each
/// SID its prefix and 32 hex digits; any other host, port, credentials, path, query or fragment is
/// `None`. Stricter than [`media_sids`], which only finds a delete's target.
fn canonical_media_sids(url: &str, account_sid: &str) -> Option<(String, String)> {
    let prefix = format!("https://api.twilio.com/2010-04-01/Accounts/{account_sid}/Messages/");
    let (message, media) = url.strip_prefix(&prefix)?.split_once("/Media/")?;
    let hex = |id: &str, kind: &str| {
        id.strip_prefix(kind)
            .is_some_and(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    let message_ok = hex(message, "MM") || hex(message, "SM");
    (message_ok && hex(media, "ME")).then(|| (message.to_owned(), media.to_owned()))
}

impl SmsAdapter for TwilioSms {
    /// POST `Messages.json` with `To`, `From`, `Body` and, when set, `StatusCallback`
    /// (TXT-013); the derived key rides as the sent-log marker (SEC-018).
    async fn send_text(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        from: &str,
        body: &str,
    ) -> Result<SentText, AdapterError> {
        let url = format!("{}/Messages.json", self.http.account_url());
        let mut form = vec![("To", to), ("From", from), ("Body", body)];
        if let Some(callback) = &self.status_callback {
            form.push(("StatusCallback", callback));
        }
        self.http.post_form(&url, &form, Some(idempotency)).await
    }
}

impl SmsBodyDelete for TwilioSms {
    /// POST `Messages/{sid}.json` with `Body=` empty (PRIV-027, TXT-020, SEC-032:
    /// the SID is checked before it reaches the path).
    async fn delete_message_body(
        &self,
        idempotency: &IdempotencyKey,
        sid: &str,
    ) -> Result<(), AdapterError> {
        if !(is_sid(sid, "SM") || is_sid(sid, "MM")) {
            return Err(AdapterError::InvalidId);
        }
        let url = format!("{}/Messages/{sid}.json", self.http.account_url());
        let answer: RedactedText = self
            .http
            .post_form(&url, &[("Body", "")], Some(idempotency))
            .await?;
        if answer.body.is_empty() {
            Ok(())
        } else {
            Err(AdapterError::Decode)
        }
    }
}

/// Deleting a picture text's media at Twilio once its photo is stored (INT-044, PRIV-014,
/// SEC-018, SEC-032). A separate trait so no existing [`SmsAdapter`] fake changes. The
/// DELETE always goes to the configured account root, never to the host a media URL names, so
/// the credentials reach only Twilio (or its stand-in); 204 and 404 (already gone) are `Ok`.
pub trait SmsMediaDelete {
    /// Deletes media `media_sid` (`ME…`) of message `message_sid` (`MM…` or `SM…`); a SID of
    /// another form is `InvalidId` and nothing is sent.
    fn delete_message_media(
        &self,
        idempotency: &IdempotencyKey,
        message_sid: &str,
        media_sid: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;

    /// Deletes the media at `url`, a Twilio media URL ending in
    /// `/2010-04-01/Accounts/{AC}/Messages/{MM}/Media/{ME}` under this client's account; any
    /// other shape is `InvalidId` and nothing is sent.
    fn delete_media_at(
        &self,
        idempotency: &IdempotencyKey,
        url: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;
}

impl SmsMediaDelete for TwilioSms {
    /// DELETE `Messages/{message_sid}/Media/{media_sid}.json` (INT-044; SEC-032: both SIDs are
    /// checked before they reach the path; SEC-018: the key rides in `Idempotency-Key`).
    async fn delete_message_media(
        &self,
        idempotency: &IdempotencyKey,
        message_sid: &str,
        media_sid: &str,
    ) -> Result<(), AdapterError> {
        let message_ok = is_sid(message_sid, "MM") || is_sid(message_sid, "SM");
        if !message_ok || !is_sid(media_sid, "ME") {
            return Err(AdapterError::InvalidId);
        }
        let account = self.http.account_url();
        let url = format!("{account}/Messages/{message_sid}/Media/{media_sid}.json");
        self.http.delete(&url, idempotency).await
    }

    /// Parses the two SIDs out of `url` against this client's account SID (SEC-032), then
    /// [`SmsMediaDelete::delete_message_media`] (INT-044).
    async fn delete_media_at(
        &self,
        idempotency: &IdempotencyKey,
        url: &str,
    ) -> Result<(), AdapterError> {
        let (message_sid, media_sid) =
            media_sids(url, &self.http.account_sid).ok_or(AdapterError::InvalidId)?;
        self.delete_message_media(idempotency, &message_sid, &media_sid)
            .await
    }
}

/// The message and media SIDs of an `http(s)` media URL whose path ends in
/// `/2010-04-01/Accounts/{account_sid}/Messages/{message}/Media/{media}` with no query or
/// fragment; `None` for any other shape or account (SEC-032). A path prefix before it
/// (the stand-in's `/twilio`) is allowed: the URL's host and prefix are never contacted.
fn media_sids(url: &str, account_sid: &str) -> Option<(String, String)> {
    let url = reqwest::Url::parse(url).ok()?;
    let web = matches!(url.scheme(), "https" | "http");
    if !web || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let segments: Vec<&str> = url.path_segments()?.collect();
    let tail = &segments[segments.len().checked_sub(7)?..];
    match tail {
        [
            "2010-04-01",
            "Accounts",
            account,
            "Messages",
            message,
            "Media",
            media,
        ] if *account == account_sid => Some(((*message).to_owned(), (*media).to_owned())),
        _ => None,
    }
}

/// One message as Twilio still holds it (TXT-012): its `From`, its `To` and its body. The
/// body is a [`SecretString`] and `Debug` prints neither number nor body (PRIV-016).
pub struct ReadMessage {
    /// The sender's number, as Twilio stored it.
    pub from: String,
    /// The number the text was sent to.
    pub to: String,
    /// The text; never stored or logged.
    pub body: SecretString,
}

impl std::fmt::Debug for ReadMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadMessage").finish_non_exhaustive()
    }
}

/// What [`SmsBodyRead::fetch_message_body`] answers (TXT-020).
#[derive(Debug)]
pub enum MessageBody {
    /// Twilio still holds the body.
    Body(ReadMessage),
    /// Redacted (day 31, or `Delete my data`) or unknown (404, code 20404): no body to read.
    Gone,
}

/// Reading an inbound text's body back from Twilio's copy (TXT-012, TXT-020). A
/// read only (`fetch_`), so it takes no idempotency key.
pub trait SmsBodyRead {
    /// GET `Messages/{sid}.json` (`SM…` or `MM…`): the body with its numbers, or
    /// [`MessageBody::Gone`] when the body is empty (redacted) or Twilio answers 404 with code
    /// 20404. A malformed SID is `InvalidId` before any request.
    fn fetch_message_body(
        &self,
        sid: &str,
    ) -> impl Future<Output = Result<MessageBody, AdapterError>> + Send;

    /// The same GET, keeping only the message's `From` (the body is never parsed into a value, so
    /// another person's text never becomes one); `None` for a 404 with code 20404. For
    /// the retry's "did she write again" check.
    fn fetch_message_from(
        &self,
        sid: &str,
    ) -> impl Future<Output = Result<Option<String>, AdapterError>> + Send;
}

/// The Message resource's fields the read needs; never logged.
#[derive(serde::Deserialize)]
struct MessageResource {
    from: Option<String>,
    to: Option<String>,
    body: Option<String>,
}

/// The Message resource's `From` only: no `body` field, so the body is skipped unparsed.
#[derive(serde::Deserialize)]
struct MessageSender {
    from: Option<String>,
}

/// Twilio's error body, for its code.
#[derive(serde::Deserialize)]
struct ErrorCode {
    code: Option<i64>,
}

/// One Message JSON resource, including metadata and escaped text.
/// Allow 64 KiB for the envelope even with a fully escaped 1,600-character SMS.
const MESSAGE_BYTES: usize = 64 * 1024;

/// The Twilio Messages reader: its own client with the shared client's limits (15-second
/// timeout, no redirects, no environment proxy, SEC-032) and Basic auth from [`TwilioConfig`];
/// stand-in, sandbox or live by the config's base URL.
#[derive(Clone)]
pub struct TwilioMessageReader {
    client: reqwest::Client,
    account_url: String,
    account_sid: String,
    auth_token: SecretString,
}

impl std::fmt::Debug for TwilioMessageReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwilioMessageReader")
            .finish_non_exhaustive()
    }
}

impl TwilioMessageReader {
    /// The reader over `config`'s base URL, account and auth token (SEC-032).
    ///
    /// # Errors
    ///
    /// [`AdapterError::NotSent`] when the HTTP client cannot be built.
    pub fn new(config: &TwilioConfig) -> Result<Self, AdapterError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|_| AdapterError::NotSent)?;
        Ok(Self {
            client,
            account_url: format!(
                "{}/2010-04-01/Accounts/{}",
                config.api_base(),
                config.account_sid()
            ),
            account_sid: config.account_sid().to_owned(),
            auth_token: config.auth_token().clone(),
        })
    }
}

impl SmsBodyRead for TwilioMessageReader {
    /// TXT-020, SEC-032: the SID is checked before it reaches the path; the answer's body
    /// goes only into [`ReadMessage::body`].
    async fn fetch_message_body(&self, sid: &str) -> Result<MessageBody, AdapterError> {
        let (status, bytes) = self.get_message(sid).await?;
        read_answer(status, &bytes)
    }

    /// The `From` alone; a 404 with 20404 is `None`, any other error `Vendor`.
    async fn fetch_message_from(&self, sid: &str) -> Result<Option<String>, AdapterError> {
        let (status, bytes) = self.get_message(sid).await?;
        if let Some(gone) = error_answer(status, &bytes) {
            return gone.map(|_| None);
        }
        let found: MessageSender =
            serde_json::from_slice(&bytes).map_err(|_| AdapterError::Decode)?;
        found.from.map(Some).ok_or(AdapterError::Decode)
    }
}

impl TwilioMessageReader {
    /// GET `Messages/{sid}.json` (SID checked first, `InvalidId`): the status and the raw answer,
    /// which the caller parses and drops (SEC-032).
    async fn get_message(&self, sid: &str) -> Result<(u16, Vec<u8>), AdapterError> {
        if !(is_sid(sid, "SM") || is_sid(sid, "MM")) {
            return Err(AdapterError::InvalidId);
        }
        let url = format!("{}/Messages/{sid}.json", self.account_url);
        let request = self
            .client
            .get(url)
            .basic_auth(&self.account_sid, Some(self.auth_token.expose_secret()));
        let response = request.send().await.map_err(|e| {
            if e.is_builder() || e.is_connect() {
                AdapterError::NotSent
            } else {
                AdapterError::OutcomeUnknown
            }
        })?;
        let status = response.status().as_u16();
        Ok((status, message_bytes(response).await?))
    }
}

/// Check both the advertised and actual bytes before buffering a chunk.
/// An oversized error response keeps its status, never a partial error code.
async fn message_bytes(mut response: reqwest::Response) -> Result<Vec<u8>, AdapterError> {
    let status = response.status();
    let oversized = || {
        if status.is_success() {
            AdapterError::Decode
        } else {
            AdapterError::Vendor {
                status: status.as_u16(),
                code: None,
            }
        }
    };
    if response
        .content_length()
        .is_some_and(|n| n > MESSAGE_BYTES as u64)
    {
        return Err(oversized());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AdapterError::OutcomeUnknown)?
    {
        if chunk.len() > MESSAGE_BYTES - bytes.len() {
            return Err(oversized());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// An error status: `Ok(())` for 404 with 20404 (an unknown message), else `Vendor`; `None` for
/// a success status.
fn error_answer(status: u16, bytes: &[u8]) -> Option<Result<(), AdapterError>> {
    if (200..300).contains(&status) {
        return None;
    }
    let code = serde_json::from_slice::<ErrorCode>(bytes)
        .ok()
        .and_then(|e| e.code);
    Some(match (status, code) {
        (404, Some(20404)) => Ok(()),
        _ => Err(AdapterError::Vendor { status, code }),
    })
}

/// Sorts Twilio's answer to the read: 404 with 20404 is `Gone`, any other error status is
/// `Vendor`, an empty body is `Gone` (also a photo-only MMS, which has no words to retry),
/// and a resource without its numbers is `Decode`.
fn read_answer(status: u16, bytes: &[u8]) -> Result<MessageBody, AdapterError> {
    if let Some(gone) = error_answer(status, bytes) {
        return gone.map(|()| MessageBody::Gone);
    }
    let found: MessageResource = serde_json::from_slice(bytes).map_err(|_| AdapterError::Decode)?;
    let body = found.body.unwrap_or_default();
    if body.is_empty() {
        return Ok(MessageBody::Gone);
    }
    match (found.from, found.to) {
        (Some(from), Some(to)) => Ok(MessageBody::Body(ReadMessage {
            from,
            to,
            body: SecretString::from(body),
        })),
        _ => Err(AdapterError::Decode),
    }
}

/// INT-044, SEC-041: the stand-in media read against a recording local Twilio, so each
/// test sees every request that left, or that none did. Fake SIDs only.
#[cfg(test)]
mod tests;
