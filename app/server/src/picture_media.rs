//! The production picture-text media at Twilio (INT-044, SEC-018, SEC-032, SEC-041, PRIV-014;
//! T794, D-5251): [`TwilioPictureMedia`] is the `privacy::api::PictureTextMedia` the composition
//! hands to `take_picture_text` (registered by T675). The fetch is `privacy`'s guarded
//! `fetch_twilio_media` (Twilio's hosts only), except that a stand-in-mode client reads the
//! stand-in's copy through `TwilioSms::fetch_stand_in_media` or refuses (T915); the delete only delegates to the adapter's
//! `SmsMediaDelete::delete_media_at`, so the URL parse and its tests live in `adapters`.

use askhava_adapters::api::{AdapterError, FetchError, IdempotencyKey, SmsMediaDelete, TwilioSms};
use askhava_privacy::api::{PictureTextMedia, fetch_twilio_media};

/// A picture text's media at Twilio, reached through the one texting client (D-453, SEC-032).
#[derive(Debug, Clone)]
pub struct TwilioPictureMedia {
    sms: TwilioSms,
}

impl TwilioPictureMedia {
    /// The media of picture texts sent to the account `sms` talks to.
    #[must_use]
    pub fn new(sms: TwilioSms) -> Self {
        Self { sms }
    }
}

impl PictureTextMedia for TwilioPictureMedia {
    /// SEC-041: the guarded fetch from Twilio's hosts only, with its size cap and timeout; a
    /// stand-in client instead reads the stand-in's copy or refuses, never the real guard (T915).
    async fn fetch_media(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        match self.sms.fetch_stand_in_media(url).await {
            Some(result) => result,
            None => fetch_twilio_media(url).await,
        }
    }

    /// INT-044, PRIV-014, SEC-018, SEC-032: deletes the media at Twilio once stored; a URL of
    /// another shape or account is `InvalidId` and nothing is sent.
    async fn delete_media(
        &self,
        idempotency: &IdempotencyKey,
        url: &str,
    ) -> Result<(), AdapterError> {
        self.sms.delete_media_at(idempotency, url).await
    }
}

/// INT-044, SEC-041 (T915): the actual composition media against a recording loopback Twilio:
/// with test control built in, a stand-in client reads the picture from the configured root and
/// deletes it there; without it, the fetch is refused and nothing is sent. Fake SIDs only.
#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    use askhava_adapters::api::{TwilioConfig, twilio_clients};
    use askhava_core::api::{Settings, TEST_CONTROL_COMPILED};
    use secrecy::SecretString;

    use super::*;

    const AC: &str = "AC00000000000000000000000000000000";
    const MM: &str = "MM0123456789abcdef0123456789abcdef";
    const ME: &str = "ME00000000000000000000000000000001";
    const BYTES: &[u8] = b"\x89PNG fake picture bytes";

    /// A loopback Twilio: GET answers [`BYTES`], DELETE 204; each request head is kept.
    fn fake() -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &record);
            }
        });
        (format!("http://127.0.0.1:{port}/twilio"), seen)
    }

    /// Records one request head; a GET gets [`BYTES`], anything else 204.
    fn answer(mut stream: TcpStream, record: &Mutex<Vec<String>>) {
        let mut head = String::new();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        while reader.read_line(&mut head).is_ok_and(|n| n > 2) {}
        let (status, body) = if head.starts_with("GET") {
            ("200 OK", BYTES)
        } else {
            ("204 No Content", &b""[..])
        };
        record.lock().unwrap().push(head);
        let top = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(&[top.as_bytes(), body].concat());
    }

    /// The composition's picture media over the stand-in texting client at `base`.
    fn media(base: &str) -> TwilioPictureMedia {
        let pool: Vec<String> = (100..110).map(|n| format!("+1500555{n:04}")).collect();
        let pairs: Vec<(String, String)> = [
            ("ASKHAVA_APP_ENV", "ci"),
            ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
            ("ASKHAVA_TWILIO_ACCOUNT_SID", AC),
            ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake-auth-token"),
            (
                "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
                "VA00000000000000000000000000000001",
            ),
            ("ASKHAVA_MASKED_NUMBERS", &pool.join(",")),
            ("ASKHAVA_TWILIO_BASE_URL", base),
            ("ASKHAVA_TWILIO_VERIFY_BASE_URL", base),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
        let settings = Settings::from_pairs(pairs.clone()).unwrap();
        let config = TwilioConfig::from_settings(&settings, pairs).unwrap();
        TwilioPictureMedia::new(twilio_clients(&config).unwrap().0)
    }

    /// SEC-041 (L-1537): the `Authorization` header name and `Basic` scheme compare without
    /// case, but the opaque synthetic credential keeps its exact case.
    fn has_basic_auth(head: &str, fixture: &str) -> bool {
        let Some((name, rest)) = fixture.split_once(':') else {
            return false;
        };
        let Some((scheme, value)) = rest.trim_start().split_once(' ') else {
            return false;
        };
        head.lines().any(|line| {
            let Some((header, rest)) = line.split_once(':') else {
                return false;
            };
            let Some((got_scheme, got_value)) = rest.trim_start().split_once(' ') else {
                return false;
            };
            header.eq_ignore_ascii_case(name)
                && got_scheme.eq_ignore_ascii_case(scheme)
                && got_value == value
        })
    }

    /// SEC-041 (L-1537): a scheme case change passes, while changing only the case of the
    /// opaque fixture value fails.
    #[test]
    fn basic_auth_helper_keeps_fixture_value_case() {
        let fixture = "authorization: Basic QUMwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDpmYWtlLWF1dGgtdG9rZW4=";
        let head = |line: &str| format!("GET / HTTP/1.1\r\nHost: fake\r\n{line}\r\n\r\n");
        assert!(has_basic_auth(&head(fixture), fixture));
        let scheme_changed = fixture.replace("Basic", "bAsIc");
        assert!(has_basic_auth(&head(&scheme_changed), fixture));
        assert!(has_basic_auth(&head(fixture), &scheme_changed));
        let value_changed = fixture.replace("QUMw", "qUmW");
        assert!(!has_basic_auth(&head(&value_changed), fixture));
        assert!(!has_basic_auth(&head(fixture), &value_changed));
    }

    #[tokio::test]
    async fn picture_media_fetches_and_deletes_at_the_stand_in() {
        let (base, seen) = fake();
        let media = media(&base);
        let url =
            format!("https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages/{MM}/Media/{ME}");
        let got = media.fetch_media(&url).await;
        if !TEST_CONTROL_COMPILED {
            assert_eq!(got, Err(FetchError::AddressRefused));
            assert!(seen.lock().unwrap().is_empty());
            return;
        }
        assert_eq!(got.unwrap(), BYTES);
        let other = url.replace(AC, &format!("AC{}", "1".repeat(32)));
        assert_eq!(media.fetch_media(&other).await, Err(FetchError::BadUrl));
        let key = IdempotencyKey::derive(&SecretString::from("fake-secret"), "media.delete", &[ME]);
        media.delete_media(&key, &url).await.unwrap();
        let seen = seen.lock().unwrap();
        let path = format!("/twilio/2010-04-01/Accounts/{AC}/Messages/{MM}/Media/{ME}");
        assert!(
            seen[0].starts_with(&format!("GET {path} HTTP/1.1")),
            "{}",
            seen[0]
        );
        assert!(
            seen[1].starts_with(&format!("DELETE {path}.json HTTP/1.1")),
            "{}",
            seen[1]
        );
        let auth = "authorization: Basic QUMwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDpmYWtlLWF1dGgtdG9rZW4=";
        assert!(seen.iter().all(|head| has_basic_auth(head, auth)));
        assert_eq!(seen.len(), 2);
    }
}
