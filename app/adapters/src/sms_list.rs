//! Lists the texts Twilio has already sent, for the replay after a restore.
//!
//! Twilio keeps no key of ours on a message, and its list filters only by number and whole UTC day.
//! So this lists every message in a window, page by page, and keeps those sent inside it. Received
//! texts are in the same log; they are addressed to one of the account's own numbers. Numbers and
//! bodies come back as secrets, and only `messaging` compares them with its own records.
//! Requirements: OPS-015, OPS-017.

use std::future::Future;

use jiff::Timestamp;
use jiff::fmt::rfc2822::DateTimeParser;
use secrecy::SecretString;

use crate::base::{AdapterError, is_sid};
use crate::sms::{SmsAdapter, TwilioSms};

/// The most pages one listing follows (each up to [`SENT_LOG_PAGE_SIZE`] messages); a longer
/// chain is refused as [`AdapterError::Decode`] rather than followed for ever.
pub const SENT_LOG_MAX_PAGES: usize = 200;
/// Twilio's largest Messages page.
pub const SENT_LOG_PAGE_SIZE: &str = "1000";

/// One message in Twilio's sent log: its SID, `To`, `From`, body (`None` once redacted) and send
/// time. `To` and the body are secrets, so `Debug` prints neither (PRIV-016).
#[derive(Debug)]
pub struct SentMessage {
    /// The message SID (`SM…` or `MM…`).
    pub sid: String,
    /// The recipient's number; never logged or stored outside `messaging`.
    pub to: SecretString,
    /// The sending number; empty when Twilio names none.
    pub from: String,
    /// The text, `None` when Twilio holds none (redacted).
    pub body: Option<SecretString>,
    /// Twilio's `date_sent`.
    pub sent_at: Timestamp,
}

/// Listing the texts already sent (OPS-017).
pub trait SmsSentLog: SmsAdapter {
    /// Every message sent from `from`, or from any number with `None` (Laftly's number may have
    /// changed since), with a send time from `window.0` through `window.1`, all pages; a message
    /// with no send time yet is left out.
    fn list_sent(
        &self,
        from: Option<&str>,
        window: (Timestamp, Timestamp),
    ) -> impl Future<Output = Result<Vec<SentMessage>, AdapterError>> + Send;
}

/// One page of Twilio's Messages list; never logged.
#[derive(serde::Deserialize)]
struct MessagePage {
    messages: Vec<RawMessage>,
    next_page_uri: Option<String>,
}

/// The Message fields the replay needs; never logged.
#[derive(serde::Deserialize)]
struct RawMessage {
    sid: String,
    to: String,
    from: Option<String>,
    body: Option<String>,
    date_sent: Option<String>,
}

impl RawMessage {
    /// The message as listed; `None` before Twilio sent it. A malformed SID or date is `Decode`.
    fn sent(self) -> Result<Option<SentMessage>, AdapterError> {
        let Some(date) = self.date_sent else {
            return Ok(None);
        };
        if !(is_sid(&self.sid, "SM") || is_sid(&self.sid, "MM")) {
            return Err(AdapterError::Decode);
        }
        let sent_at = DateTimeParser::new()
            .parse_timestamp(&date)
            .map_err(|_| AdapterError::Decode)?;
        Ok(Some(SentMessage {
            sid: self.sid,
            to: SecretString::from(self.to),
            from: self.from.unwrap_or_default(),
            body: self.body.filter(|b| !b.is_empty()).map(SecretString::from),
            sent_at,
        }))
    }
}

impl SmsSentLog for TwilioSms {
    /// GET `Messages.json` with `From` (when given), `DateSent>` and `DateSent<` (the window's UTC
    /// days) and `PageSize`, then each `next_page_uri` on the same host (SEC-032).
    async fn list_sent(
        &self,
        from: Option<&str>,
        (start, end): (Timestamp, Timestamp),
    ) -> Result<Vec<SentMessage>, AdapterError> {
        let (after, before) = (day(start), day(end));
        let first = format!("{}/Messages.json", self.http.account_url());
        let mut query = vec![
            ("DateSent>", after.as_str()),
            ("DateSent<", before.as_str()),
            ("PageSize", SENT_LOG_PAGE_SIZE),
        ];
        query.extend(from.map(|number| ("From", number)));
        let mut page: MessagePage = self.http.get_json(&first, &query).await?;
        let mut out = Vec::new();
        for _ in 0..SENT_LOG_MAX_PAGES {
            for raw in page.messages {
                out.extend(
                    raw.sent()?
                        .filter(|m| start <= m.sent_at && m.sent_at <= end),
                );
            }
            let Some(next) = page.next_page_uri else {
                return Ok(out);
            };
            page = self.http.get_json(&self.http.page_url(&next)?, &[]).await?;
        }
        Err(AdapterError::Decode)
    }
}

/// A timestamp's UTC day, `YYYY-MM-DD`, as Twilio's `DateSent` filters take it.
fn day(at: Timestamp) -> String {
    at.strftime("%Y-%m-%d").to_string()
}

/// SEC-032, OPS-017: `next_page_uri` is followed only under this account's root, every
/// page is read, and the chain stops at [`SENT_LOG_MAX_PAGES`]. A local fake Twilio serves the
/// pages. Fake numbers only.
#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    use laftly_core::api::Settings;

    use super::*;
    use crate::api::{TwilioConfig, twilio_clients};

    const SID: &str = "AC00000000000000000000000000000000";
    const FROM: &str = "+15005550006";
    const ROOT: &str = "/2010-04-01/Accounts/AC00000000000000000000000000000000/";

    /// Twilio's clients with `base` as the API's base URL.
    fn sms(base: &str) -> TwilioSms {
        let pool: Vec<String> = (0..10).map(|i| format!("+1500555{:04}", 100 + i)).collect();
        let pairs: Vec<(String, String)> = [
            ("LAFTLY_APP_ENV", "ci"),
            ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
            ("LAFTLY_TWILIO_ACCOUNT_SID", SID),
            ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
            (
                "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
                "VA00000000000000000000000000000001",
            ),
            ("LAFTLY_MASKED_NUMBERS", &pool.join(",")),
            ("LAFTLY_TWILIO_BASE_URL", base),
            ("LAFTLY_TWILIO_VERIFY_BASE_URL", base),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
        let settings = Settings::from_pairs(pairs.clone()).expect("settings");
        let config = TwilioConfig::from_settings(&settings, pairs).expect("config");
        twilio_clients(&config).expect("clients").0
    }

    /// Owns the test listener until the last page has been read.
    struct Fake {
        base: String,
        stop: std::sync::mpsc::Sender<()>,
        worker: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = self.stop.send(());
            if let Some(worker) = self.worker.take()
                && let Err(error) = worker.join()
                && !std::thread::panicking()
            {
                std::panic::resume_unwind(error);
            }
        }
    }

    /// The idle worker waits on the stop signal between connection attempts.
    fn fake(page: fn(&str) -> String, asked: Arc<Mutex<Vec<String>>>) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let port = listener.local_addr().expect("addr").port();
        let (stop, signal) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || serve(listener, signal, page, asked));

        Fake {
            base: format!("http://127.0.0.1:{port}/twilio"),
            stop,
            worker: Some(worker),
        }
    }

    /// Even with no requests, the worker must release its recording
    /// before the test ends. A port number could already belong to another test.
    #[test]
    fn dropping_an_idle_fake_releases_its_worker() {
        let asked = Arc::default();
        let server = fake(two_pages, Arc::clone(&asked));
        drop(server);
        assert_eq!(Arc::strong_count(&asked), 1);
    }

    fn serve(
        listener: TcpListener,
        signal: std::sync::mpsc::Receiver<()>,
        page: fn(&str) -> String,
        asked: Arc<Mutex<Vec<String>>>,
    ) {
        use std::sync::mpsc::RecvTimeoutError;
        use std::time::Duration;

        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    let timeout = Some(Duration::from_secs(3));
                    stream.set_read_timeout(timeout).expect("read timeout");
                    stream.set_write_timeout(timeout).expect("write timeout");
                    answer(stream, page, &asked);
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        && signal.recv_timeout(Duration::from_millis(2))
                            == Err(RecvTimeoutError::Timeout) =>
                {
                    continue;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => panic!("accept failed: {e}"),
            }
        }
    }

    /// Reads one request's head and answers it with `page(path)`, closing the connection.
    fn answer(mut stream: TcpStream, page: fn(&str) -> String, asked: &Mutex<Vec<String>>) {
        let mut head = Vec::new();
        let mut byte = [0_u8; 1];
        while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).expect("read") == 1 {
            head.push(byte[0]);
        }
        let line = String::from_utf8_lossy(&head);
        let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
        let body = page(&path);
        asked.lock().expect("asked").push(path);
        let length = body.len();
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        );
        stream.write_all(reply.as_bytes()).expect("write");
    }

    /// One page holding fake message `n`, pointing to `next`.
    fn page_of(n: u32, next: Option<&str>) -> String {
        let next = next.map_or("null".to_owned(), |n| format!("\"{n}\""));
        format!(
            r#"{{"messages":[{{"sid":"SM{n:032}","to":"+15005550142","from":"{FROM}","body":"Fake","date_sent":"Thu, 19 Nov 2026 10:00:00 +0000"}}],"next_page_uri":{next}}}"#
        )
    }

    /// Page one points to page two, which ends the list.
    fn two_pages(path: &str) -> String {
        let next = format!("{ROOT}Messages.json?Page=1&PageToken=PAtwo");
        let last = path.contains("PageToken=PAtwo");
        page_of(if last { 2 } else { 1 }, (!last).then_some(next.as_str()))
    }

    fn window() -> (Timestamp, Timestamp) {
        let at = |s: &str| s.parse::<Timestamp>().expect("time");
        (at("2026-11-19T00:00:00Z"), at("2026-11-20T00:00:00Z"))
    }

    /// SEC-032: only a path under this account's root, without `..`, `\`, `#`, `@` or whitespace,
    /// becomes a URL, always on the configured host.
    #[test]
    fn page_url_takes_only_a_path_under_the_account() {
        let sms = sms("http://127.0.0.1:9/twilio");
        let good = format!("{ROOT}Messages.json?PageSize=1000&Page=1&PageToken=PAfake");
        let url = sms.http.page_url(&good).expect("good");
        assert_eq!(url, format!("http://127.0.0.1:9/twilio{good}"));
        let other = format!("AC{}", "1".repeat(32));
        let bad = [
            format!("https://evil.example{ROOT}Messages.json"),
            format!("//evil.example{ROOT}Messages.json"),
            format!("/2010-04-01/Accounts/{other}/Messages.json"),
            format!("{}extra/Messages.json", ROOT.trim_end_matches('/')),
            format!("{ROOT}../{other}/Messages.json"),
            format!("{ROOT}Messages.json?x=@evil.example"),
            format!("{ROOT}Messages.json#frag"),
            format!("{ROOT}Messages.json\\..\\x"),
            format!("{ROOT}Messages.json?x= y"),
            "Messages.json".to_owned(),
        ];
        for uri in bad {
            assert_eq!(sms.http.page_url(&uri), Err(AdapterError::Decode), "{uri}");
        }
    }

    /// SEC-032: a dot segment in any spelling the HTTP client reads (encoded, mixed, single)
    /// and any other escape in the path is refused; an escape in the query still pages.
    #[test]
    fn page_url_refuses_an_encoded_climb_out_of_the_account() {
        for base in ["http://127.0.0.1:9/twilio", "http://127.0.0.1:9"] {
            let sms = sms(base);
            for climb in [
                "%2e%2e/%2e%2e/x",
                "%2E%2E/x",
                ".%2e/x",
                "%2e./x",
                "%2E%2e/.%2E/x.json?Page=1",
                "%2e%2e",
                "%2e/x",
                "./x",
                "%2e%2e%2fx",
                "%252e%252e/x",
                "Messages%2ejson",
                "Messages.json/%2e%2e/%2e%2e/x",
                "%09/x",
                "<x>",
            ] {
                let uri = format!("{ROOT}{climb}");
                assert_eq!(sms.http.page_url(&uri), Err(AdapterError::Decode), "{uri}");
            }
            let good = format!("{ROOT}Messages.json?DateSent%3E=2026-11-19&From=%2B15005550006");
            assert_eq!(sms.http.page_url(&good), Ok(format!("{base}{good}")));
        }
    }

    /// OPS-017: every page is read through `next_page_uri`, on the configured host.
    #[tokio::test]
    async fn every_page_of_the_sent_log_is_listed() {
        let asked = Arc::default();
        let server = fake(two_pages, Arc::clone(&asked));
        let sms = sms(&server.base);
        let listed = sms.list_sent(Some(FROM), window()).await.expect("listed");
        let sids: Vec<&str> = listed.iter().map(|m| m.sid.as_str()).collect();
        assert_eq!(sids, [format!("SM{:032}", 1), format!("SM{:032}", 2)]);
        let asked = asked.lock().expect("asked").clone();
        assert_eq!(asked.len(), 2);
        // The first page asks for this number and these days.
        for part in [
            "From=%2B1",
            "DateSent%3E=2026-11-19",
            "DateSent%3C=2026-11-2",
            "PageSize=",
        ] {
            assert!(asked[0].contains(part), "{part}: {}", asked[0]);
        }
        assert_eq!(
            asked[1],
            format!("/twilio{ROOT}Messages.json?Page=1&PageToken=PAtwo")
        );
    }

    /// OPS-017: with no number the whole account's log is asked for, and a message Twilio
    /// names no sender for is listed with an empty one, not refused.
    #[tokio::test]
    async fn without_a_number_every_sender_is_listed() {
        fn page(_: &str) -> String {
            page_of(1, None).replace(&format!("\"{FROM}\""), "null")
        }
        let asked = Arc::default();
        let server = fake(page, Arc::clone(&asked));
        let sms = sms(&server.base);
        let listed = sms.list_sent(None, window()).await.expect("listed");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].from, "");
        let asked = asked.lock().expect("asked").clone();
        assert!(!asked[0].contains("From="), "{}", asked[0]);
        assert!(asked[0].contains("DateSent%3E=2026-11-19"), "{}", asked[0]);
    }

    /// SEC-032: a `next_page_uri` off the account is refused and never fetched.
    #[tokio::test]
    async fn an_off_account_next_page_is_refused() {
        fn page(_: &str) -> String {
            page_of(
                1,
                Some(
                    "http://evil.example/2010-04-01/Accounts/AC00000000000000000000000000000000/Messages.json",
                ),
            )
        }
        let asked = Arc::default();
        let server = fake(page, Arc::clone(&asked));
        let sms = sms(&server.base);
        let listed = sms.list_sent(Some(FROM), window()).await;
        assert_eq!(listed.err(), Some(AdapterError::Decode));
        assert_eq!(asked.lock().expect("asked").len(), 1);
    }

    /// SEC-032: an endless chain stops after [`SENT_LOG_MAX_PAGES`] followed pages.
    #[tokio::test]
    async fn an_endless_page_chain_stops_at_the_cap() {
        fn page(_: &str) -> String {
            page_of(
                1,
                Some(&format!("{ROOT}Messages.json?Page=1&PageToken=PAagain")),
            )
        }
        let asked = Arc::default();
        let server = fake(page, Arc::clone(&asked));
        let sms = sms(&server.base);
        let listed = sms.list_sent(Some(FROM), window()).await;
        assert_eq!(listed.err(), Some(AdapterError::Decode));
        let fetched = asked.lock().expect("asked").len();
        assert_eq!(
            fetched,
            SENT_LOG_MAX_PAGES + 1,
            "the first page and every followed one"
        );
    }
}
