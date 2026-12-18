//! The Verify adapter: Twilio Verify behind one trait (SEC-018, SEC-032).
//!
//! Sends a one-time code by text, email or, only for a homeowner's tap, a call
//! (D-366; that rule is the caller's), and checks it. Sending acts outside and
//! takes a derived key; `check_` is a read-only prefix for the architecture
//! test (D-596). A `To` Verify cannot take (a phone not in E.164, as typed with
//! spaces, brackets or dashes) is refused before any request (L-0107, D-7402).

use std::future::Future;

use crate::base::{AdapterError, IdempotencyKey, TwilioHttp};

/// How the code reaches the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeChannel {
    /// A text.
    Sms,
    /// An email.
    Email,
    /// A voice call, only when a homeowner taps "Call me with the code instead" (D-366).
    Call,
}

impl CodeChannel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Sms => "sms",
            Self::Email => "email",
            Self::Call => "call",
        }
    }
}

#[derive(serde::Deserialize)]
struct Verification {
    sid: String,
    valid: bool,
}

/// L-0107, D-7402: whether `to` is a `To` Verify takes for `channel` (`None` for a check, whose
/// channel is the send's): a phone in E.164 (`+`, a digit 1 to 9, then 7 to 14 digits) for a text
/// or a call, an address with an `@` for an email. The caller reads a typed number into E.164
/// once and uses that reading for its own lookup too; this refuses one that skipped that step.
fn takes(to: &str, channel: Option<CodeChannel>) -> bool {
    let digits = to.strip_prefix('+').unwrap_or_default();
    let e164 = (8..=15).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0');
    let email = to.contains('@');
    match channel {
        Some(CodeChannel::Sms | CodeChannel::Call) => e164,
        Some(CodeChannel::Email) => email,
        None => e164 || email,
    }
}

/// Sending and checking codes.
pub trait VerifyAdapter {
    /// Sends a code to `to` by `channel`; returns the verification SID (SEC-018).
    fn send_code(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send;

    /// Whether `code` is the one sent to `to`.
    fn check_code(
        &self,
        to: &str,
        code: &str,
    ) -> impl Future<Output = Result<bool, AdapterError>> + Send;
}

/// The one HTTP Verify client; stand-in, sandbox or live by its base URL (D-453).
#[derive(Debug, Clone)]
pub struct TwilioVerify {
    pub(crate) http: TwilioHttp,
}

impl TwilioVerify {
    fn url(&self, step: &str) -> String {
        let http = &self.http;
        format!(
            "{}/v2/Services/{}/{step}",
            http.verify_base, http.verify_service
        )
    }
}

impl VerifyAdapter for TwilioVerify {
    async fn send_code(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        if !takes(to, Some(channel)) {
            return Err(AdapterError::NotSent);
        }
        let form = [("To", to), ("Channel", channel.as_str())];
        let url = self.url("Verifications");
        let started: Verification = self.http.post_form(&url, &form, Some(idempotency)).await?;
        Ok(started.sid)
    }

    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        if !takes(to, None) {
            return Err(AdapterError::NotSent);
        }
        let form = [("To", to), ("Code", code)];
        let url = self.url("VerificationCheck");
        let checked: Verification = self.http.post_form(&url, &form, None).await?;
        Ok(checked.valid)
    }
}

#[cfg(test)]
mod tests {
    use super::{CodeChannel, takes};

    /// L-0107: E.164 phones for a text, call or check; typed forms never; email only by email.
    #[test]
    fn verify_takes_only_e164_phones_and_email_addresses() {
        let phone = [CodeChannel::Sms, CodeChannel::Call];
        for to in ["+19285550142", "+447700900123", "+12345678"] {
            assert!(
                phone.iter().all(|&c| takes(to, Some(c))) && takes(to, None),
                "{to}"
            );
            assert!(!takes(to, Some(CodeChannel::Email)), "{to}");
        }
        let typed = [
            "(928) 555-0142",
            "928-555-0142",
            "928.555.0142",
            "9285550142",
            "+1 928 555 0142",
            "+0285550142",
            "+1234567",
            "+1234567890123456",
            "",
        ];
        for to in typed {
            assert!(
                !phone.iter().any(|&c| takes(to, Some(c))) && !takes(to, None),
                "{to}"
            );
        }
        assert!(takes("owner@example.com", Some(CodeChannel::Email)));
        assert!(takes("owner@example.com", None));
        assert!(!takes("owner@example.com", Some(CodeChannel::Sms)));
    }
}
