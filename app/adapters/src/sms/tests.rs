//! Tests for sms.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laftly_core::api::{Settings, TEST_CONTROL_COMPILED};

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
        // Its own listener, not its port: another test may have been given that port.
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
        ("LAFTLY_APP_ENV", env),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_TWILIO_ACCOUNT_SID", AC),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_NUMBERS", &pool.join(",")),
        ("LAFTLY_ADAPTER_MODE_TWILIO", mode),
        ("LAFTLY_TWILIO_BASE_URL", base),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", base),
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
    let path = format!("get /twilio/2010-04-01/accounts/{AC}/messages/{MM}/media/{ME} http/1.1");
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

/// TXT-020: both readers reject the first extra byte. The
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
