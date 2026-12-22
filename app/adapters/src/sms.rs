//! The texting adapter: Twilio Messaging behind one trait (SEC-018, SEC-032).
//!
//! Sends one rendered text; consent, quiet hours, the suppression list and the
//! template choice are `messaging`'s work before it calls here. The derived key
//! rides in `X-Askhava-Message-Key`, a stand-in-only marker Twilio ignores
//! (OPS-017; recovery matches Twilio's list by `To`, `From` and `DateSent`,
//! D-2764). With a status URL set ([`TwilioSms::with_status_callback`]) every
//! create carries `StatusCallback`, the only way Twilio posts a message's
//! delivery status (TXT-013, TXT-014, CARD-019, SEC-016, D-2761). [`SmsBodyDelete`] redacts a text's body at Twilio for
//! the day-31 purge (PRIV-027, TXT-020, D-1841). [`SmsBodyRead`] reads an
//! inbound text's body back from Twilio's copy for the bounded retry of a text
//! a module error stopped, which never stores it (TXT-012, TXT-020, D-801,
//! D-2307). [`SmsMediaDelete`] deletes a picture text's media at Twilio once its photo is stored
//! (INT-044, D-5251).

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

/// Removing a text's body at Twilio, sent or received (PRIV-027, TXT-020,
/// D-1803, D-1841). A separate trait so no existing [`SmsAdapter`] fake
/// changes (D-1753). Twilio documents body redaction as updating the Message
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

/// The one HTTP texting client; stand-in, sandbox or live by its base URL (D-453).
#[derive(Debug, Clone)]
pub struct TwilioSms {
    pub(crate) http: TwilioHttp,
    /// The `StatusCallback` URL each create carries; `None` sends none (D-2761).
    pub(crate) status_callback: Option<String>,
}

impl TwilioSms {
    /// The same client with every create asking Twilio to post the message's status to `url`
    /// (TXT-013, TXT-014, CARD-019, D-2761). The composition passes `ASKHAVA_PUBLIC_BASE_URL`
    /// plus the status route's path, exactly the URL that route rebuilds to check Twilio's
    /// signature (SEC-016); without a public base URL it is never called and no callback is
    /// asked for.
    #[must_use]
    pub fn with_status_callback(mut self, url: String) -> Self {
        self.status_callback = Some(url);
        self
    }

    /// INT-044, SEC-041 (T915): a picture's bytes from the stand-in. `None` unless the client is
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

/// SEC-041 (T915): the SIDs of exactly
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
    /// (TXT-013, D-2761); the derived key rides as the sent-log marker (SEC-018).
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
/// SEC-018, SEC-032, D-5251). A separate trait so no existing [`SmsAdapter`] fake changes. The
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
/// fragment; `None` for any other shape or account (SEC-032, D-5251). A path prefix before it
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

/// One message as Twilio still holds it (TXT-012, D-2307): its `From`, its `To` and its body. The
/// body is a [`SecretString`] and `Debug` prints neither number nor body (PRIV-016, D-801).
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

/// What [`SmsBodyRead::fetch_message_body`] answers (TXT-020, D-2307).
#[derive(Debug)]
pub enum MessageBody {
    /// Twilio still holds the body.
    Body(ReadMessage),
    /// Redacted (day 31, or `Delete my data`) or unknown (404, code 20404): no body to read.
    Gone,
}

/// Reading an inbound text's body back from Twilio's copy (TXT-012, TXT-020, D-801, D-2307). A
/// read only (`fetch_`, D-596), so it takes no idempotency key.
pub trait SmsBodyRead {
    /// GET `Messages/{sid}.json` (`SM…` or `MM…`): the body with its numbers, or
    /// [`MessageBody::Gone`] when the body is empty (redacted) or Twilio answers 404 with code
    /// 20404. A malformed SID is `InvalidId` before any request.
    fn fetch_message_body(
        &self,
        sid: &str,
    ) -> impl Future<Output = Result<MessageBody, AdapterError>> + Send;

    /// The same GET, keeping only the message's `From` (the body is never parsed into a value, so
    /// another person's text never becomes one, D-3173); `None` for a 404 with code 20404. For
    /// the retry's "did she write again" check (D-2307).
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

/// The Message resource's `From` only: no `body` field, so the body is skipped unparsed (D-3173).
#[derive(serde::Deserialize)]
struct MessageSender {
    from: Option<String>,
}

/// Twilio's error body, for its code.
#[derive(serde::Deserialize)]
struct ErrorCode {
    code: Option<i64>,
}

/// L-0963: one Message JSON resource, including metadata and escaped text.
/// Allow 64 KiB for the envelope even with a fully escaped 1,600-character SMS.
const MESSAGE_BYTES: usize = 64 * 1024;

/// The Twilio Messages reader (D-2307): its own client with the shared client's limits (15-second
/// timeout, no redirects, no environment proxy, SEC-032) and Basic auth from [`TwilioConfig`];
/// stand-in, sandbox or live by the config's base URL (D-453).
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
    /// TXT-020, D-2307, SEC-032: the SID is checked before it reaches the path; the answer's body
    /// goes only into [`ReadMessage::body`].
    async fn fetch_message_body(&self, sid: &str) -> Result<MessageBody, AdapterError> {
        let (status, bytes) = self.get_message(sid).await?;
        read_answer(status, &bytes)
    }

    /// D-2307, D-3173: the `From` alone; a 404 with 20404 is `None`, any other error `Vendor`.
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
/// `Vendor`, an empty body is `Gone` (also a photo-only MMS, which has no words to retry, D-3173),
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

/// INT-044, SEC-041 (T915): the stand-in media read against a recording local Twilio, so each
/// test sees every request that left, or that none did. Fake SIDs only.
#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, Weak};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use askhava_core::api::{Settings, TEST_CONTROL_COMPILED};

    use super::*;
    use crate::api::twilio_clients;

    const AC: &str = "AC00000000000000000000000000000000";
    const MM: &str = "MM0123456789abcdef0123456789abcdef";
    const ME: &str = "ME00000000000000000000000000000001";
    type Seen = Arc<Mutex<Vec<String>>>;

    /// A recording fake Twilio that releases its socket, worker and hang delay on drop.
    struct FakeTwilio {
        base: String,
        seen: Seen,
        listener: Weak<TcpListener>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl FakeTwilio {
        /// Stops the worker, joins it, and checks teardown finished without the hang delay.
        fn teardown(mut self) {
            let started = Instant::now();
            self.stop_worker();
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "teardown waited for the hang delay"
            );
            // Its own listener, not its port: another test may have been given that port (D-7607).
            assert!(
                self.listener.upgrade().is_none(),
                "listener still open after teardown"
            );
        }

        fn stop_worker(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }

    impl Drop for FakeTwilio {
        fn drop(&mut self) {
            self.stop_worker();
        }
    }

    /// A recording fake Twilio answering `status` and `body`, or nothing for 5 s when `hang`.
    fn fake(status: &'static str, body: Vec<u8>, hang: bool) -> FakeTwilio {
        let listener = Arc::new(TcpListener::bind("127.0.0.1:0").unwrap());
        let port = listener.local_addr().unwrap().port();
        let open = Arc::downgrade(&listener);
        let seen = Seen::default();
        let stop = Arc::new(AtomicBool::new(false));
        let worker = std::thread::spawn({
            let record = Arc::clone(&seen);
            let stop = Arc::clone(&stop);
            move || serve(&listener, &stop, record, status, body, hang)
        });
        FakeTwilio {
            base: format!("http://127.0.0.1:{port}/twilio"),
            seen,
            listener: open,
            stop,
            worker: Some(worker),
        }
    }

    /// Accepts until `stop`, polling so teardown can interrupt a wait with no request.
    fn serve(
        listener: &TcpListener,
        stop: &AtomicBool,
        record: Seen,
        status: &'static str,
        body: Vec<u8>,
        hang: bool,
    ) {
        listener.set_nonblocking(true).unwrap();
        while !stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    answer(stream, &record, status, &body, hang, Some(stop));
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    }

    /// Records one request head, then answers `status` and `body` (after 5 s when `hang`).
    fn answer(
        mut stream: TcpStream,
        record: &Seen,
        status: &str,
        body: &[u8],
        hang: bool,
        stop: Option<&AtomicBool>,
    ) {
        let mut head = String::new();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        while reader.read_line(&mut head).is_ok_and(|n| n > 2) {}
        record.lock().unwrap().push(head);
        if hang {
            wait_hang(stop);
        }
        let head = format!(
            "HTTP/1.1 {status}\r\nlocation: http://127.0.0.1:9/x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(&[head.as_bytes(), body].concat());
    }

    /// Sleeps up to 5 s, returning early when `stop` is set so teardown need not wait.
    fn wait_hang(stop: Option<&AtomicBool>) {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if stop.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The texting client for `env`, `mode` and API base `base`; `None` if config refuses.
    fn sms(env: &str, mode: &str, base: &str) -> Option<TwilioSms> {
        Some(twilio_clients(&config(env, mode, base)?).ok()?.0)
    }

    fn config(env: &str, mode: &str, base: &str) -> Option<TwilioConfig> {
        let pool: Vec<String> = (100..110).map(|n| format!("+1500555{n:04}")).collect();
        let pairs: Vec<(String, String)> = [
            ("ASKHAVA_APP_ENV", env),
            ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
            ("ASKHAVA_TWILIO_ACCOUNT_SID", AC),
            ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake-auth-token"),
            (
                "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
                "VA00000000000000000000000000000001",
            ),
            ("ASKHAVA_MASKED_NUMBERS", &pool.join(",")),
            ("ASKHAVA_ADAPTER_MODE_TWILIO", mode),
            ("ASKHAVA_TWILIO_BASE_URL", base),
            ("ASKHAVA_TWILIO_VERIFY_BASE_URL", base),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
        let settings = Settings::from_pairs(pairs.clone()).ok()?;
        TwilioConfig::from_settings(&settings, pairs).ok()
    }

    fn canonical(message: &str, media: &str) -> String {
        format!("https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages/{message}/Media/{media}")
    }

    /// SEC-041: only the exact canonical URL with hex MM/SM and ME SIDs passes.
    #[test]
    fn canonical_media_sids_is_exact() {
        let sm = "SM0123456789ABCDEF0123456789abcdef";
        assert_eq!(
            canonical_media_sids(&canonical(MM, ME), AC),
            Some((MM.into(), ME.into()))
        );
        assert!(canonical_media_sids(&canonical(sm, ME), AC).is_some());
        let other = format!("AC{}", "1".repeat(32));
        let bad = [
            canonical(MM, ME).replace("https://", "http://"),
            canonical(MM, ME).replace("api.twilio.com", "api.twilio.com:443"),
            canonical(MM, ME).replace("api.twilio.com", "evil.example"),
            canonical(MM, ME).replace("https://", "https://u:p@"),
            canonical(MM, ME).replace(AC, &other),
            canonical(MM, &format!("{ME}.json")),
            format!("{}?x=1", canonical(MM, ME)),
            format!("{}#f", canonical(MM, ME)),
            canonical("MG0123456789abcdef0123456789abcdef", ME),
            canonical(MM, "ME0000000000000000000000000000000g"),
            canonical(MM, "ME000000000000000000000000000000001"),
            canonical(&format!("{MM}/Media/{ME}"), ME),
            canonical(MM, ME).replace("/Messages/", "/Messages/%2e%2e/"),
        ];
        for url in bad {
            assert_eq!(canonical_media_sids(&url, AC), None, "{url}");
        }
    }

    /// The fetch is `None` for sandbox (the real guard runs); in stand-in mode a shut gate (a base
    /// that is not the literal loopback root; Test and Live in `base::tests`) or a URL that is not
    /// canonical is a refusal; none of these sends a request.
    #[tokio::test]
    async fn stand_in_selector_refuses_without_a_request() {
        let fake = fake("200 OK", b"x".to_vec(), false);
        let base = fake.base.clone();
        let seen = Arc::clone(&fake.seen);
        let url = canonical(MM, ME);
        let sandbox = sms("ci", "sandbox", &base).unwrap();
        assert!(sandbox.fetch_stand_in_media(&url).await.is_none());
        let localhost = base.replace("127.0.0.1", "localhost");
        for (env, base) in [("ci", localhost.as_str()), ("dev", &format!("{base}/x"))] {
            let client = sms(env, "stand_in", base).expect(env);
            let got = client.fetch_stand_in_media(&url).await;
            assert!(
                matches!(got, Some(Err(FetchError::AddressRefused))),
                "{env} {base}"
            );
        }
        let ci = sms("ci", "stand_in", &base).unwrap();
        let wrong = canonical(MM, ME).replace("api.twilio.com", "127.0.0.1");
        assert!(matches!(
            ci.fetch_stand_in_media(&wrong).await,
            Some(Err(_))
        ));
        let got = ci.fetch_stand_in_media(&url).await.unwrap();
        if !TEST_CONTROL_COMPILED {
            assert_eq!(got, Err(FetchError::AddressRefused));
        }
        assert_eq!(
            seen.lock().unwrap().len(),
            usize::from(TEST_CONTROL_COMPILED)
        );
    }

    /// With test control built in, the bytes come from the configured root with Basic auth.
    #[tokio::test]
    async fn stand_in_media_reads_the_configured_root() {
        fake("200 OK", b"unused".to_vec(), false).teardown();
        let fake = fake("200 OK", b"fake-png".to_vec(), false);
        let got = sms("ci", "stand_in", &fake.base)
            .unwrap()
            .fetch_stand_in_media(&canonical(MM, ME))
            .await;
        if !TEST_CONTROL_COMPILED {
            assert_eq!(got, Some(Err(FetchError::AddressRefused)));
            fake.teardown();
            return;
        }
        assert_eq!(got, Some(Ok(b"fake-png".to_vec())));
        let head = fake.seen.lock().unwrap()[0].to_ascii_lowercase();
        let path =
            format!("get /twilio/2010-04-01/accounts/{AC}/messages/{MM}/media/{ME} http/1.1");
        assert!(head.starts_with(&path.to_ascii_lowercase()), "{head}");
        assert!(head.contains("authorization: basic "));
        fake.teardown();
    }

    /// Status, redirect (never followed), the size cap and the timeout are typed refusals.
    #[tokio::test]
    async fn get_media_is_bounded() {
        let small = FetchPolicy::new(&[], 4, std::time::Duration::from_millis(300));
        let cases = [
            (
                "500 Internal Server Error",
                b"x".to_vec(),
                false,
                FetchError::Status(500),
            ),
            ("302 Found", Vec::new(), false, FetchError::Status(302)),
            ("200 OK", b"12345".to_vec(), false, FetchError::TooLarge),
            ("200 OK", b"1234".to_vec(), true, FetchError::TimedOut),
        ];
        for (status, body, hang, want) in cases {
            let fake = fake(status, body, hang);
            let client = sms("ci", "stand_in", &fake.base).unwrap();
            assert_eq!(client.http.get_media(MM, ME, &small).await, Err(want));
            assert_eq!(fake.seen.lock().unwrap().len(), 1);
            fake.teardown();
        }
        let fake = fake("200 OK", b"1234".to_vec(), false);
        let client = sms("ci", "stand_in", &fake.base).unwrap();
        assert_eq!(
            client.http.get_media(MM, ME, &small).await,
            Ok(b"1234".to_vec())
        );
        fake.teardown();
    }

    fn answer_message(mut stream: TcpStream, status: &str, body: &[u8], chunked: bool) {
        if !chunked {
            answer(stream, &Seen::default(), status, body, false, None);
            return;
        }
        let mut head = String::new();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        while reader.read_line(&mut head).is_ok_and(|n| n > 2) {}
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
        );
        for chunk in body.chunks(4096) {
            let _ = write!(stream, "{:x}\r\n", chunk.len());
            let _ = stream.write_all(chunk);
            let _ = stream.write_all(b"\r\n");
        }
        let _ = stream.write_all(b"0\r\n\r\n");
    }

    /// Two reads, one through each API. With chunked encoding the reader
    /// must count the chunks itself, including JSON whitespace after the object.
    fn message_reader(status: &'static str, body: Vec<u8>, chunked: bool) -> TwilioMessageReader {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/twilio", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten().take(2) {
                answer_message(stream, status, &body, chunked);
            }
        });
        TwilioMessageReader::new(&config("ci", "stand_in", &base).unwrap()).unwrap()
    }

    async fn assert_message_limit(chunked: bool) {
        let mut json = br#"{"from":"fake","to":"test","body":"sample"}"#.to_vec();
        json.resize(MESSAGE_BYTES, b' ');
        let reader = message_reader("200 OK", json.clone(), chunked);
        let Ok(MessageBody::Body(msg)) = reader.fetch_message_body(MM).await else {
            panic!("expected message at the limit");
        };
        assert_eq!(msg.body.expose_secret(), "sample");
        assert_eq!(reader.fetch_message_from(MM).await, Ok(Some("fake".into())));
        json.push(b' ');
        let reader = message_reader("200 OK", json, chunked);
        assert_eq!(
            reader.fetch_message_body(MM).await.unwrap_err(),
            AdapterError::Decode
        );
        assert_eq!(
            reader.fetch_message_from(MM).await,
            Err(AdapterError::Decode)
        );
    }

    /// TXT-020, D-3173: both readers reject the first extra byte. The
    /// sender-only read cannot ignore excess bytes after a usable sender.
    #[tokio::test]
    async fn message_reads_are_bounded_with_or_without_content_length() {
        for chunked in [false, true] {
            assert_message_limit(chunked).await;
        }
    }

    /// TXT-020: only a complete 404/20404 means the missing message is gone.
    #[tokio::test]
    async fn oversized_error_is_not_a_missing_message() {
        let mut json = br#"{"code":20404}"#.to_vec();
        let reader = message_reader("404 Not Found", json.clone(), false);
        assert!(matches!(
            reader.fetch_message_body(MM).await,
            Ok(MessageBody::Gone)
        ));
        assert_eq!(reader.fetch_message_from(MM).await, Ok(None));
        json.resize(MESSAGE_BYTES + 1, b' ');
        let reader = message_reader("404 Not Found", json, true);
        let vendor = AdapterError::Vendor {
            status: 404,
            code: None,
        };
        assert_eq!(reader.fetch_message_body(MM).await.unwrap_err(), vendor);
        assert_eq!(reader.fetch_message_from(MM).await, Err(vendor));
    }
}
