//! Which adapter errors prove that a send never went (SEC-018, TXT-011, TXT-014; D-558, D-4052,
//! D-7683): one copy for every sender that must not send twice.

use crate::base::AdapterError;

/// Twilio's "too many requests" error code, a rate limit whatever the HTTP status (D-4052).
const TWILIO_RATE_LIMIT: i64 = 20429;

impl AdapterError {
    /// TXT-011, SEC-018, D-558, D-7683: whether the error proves a send never went: the request
    /// never left, the vendor answered with a 4xx refusal, or with Twilio's rate-limit code. A
    /// timeout, a lost or unreadable answer and any other 5xx may hide an accepted send, so they
    /// are an unknown outcome.
    #[must_use]
    pub fn refused(&self) -> bool {
        match self {
            Self::NotSent | Self::InvalidId | Self::BadConfig => true,
            Self::Vendor { status, code } => {
                (400..500).contains(status) || *code == Some(TWILIO_RATE_LIMIT)
            }
            _ => false,
        }
    }

    /// TXT-014, D-4052: whether a refusal is the vendor's rate limit (HTTP 429 or Twilio 20429),
    /// which a sender holds without counting a failure; no `Retry-After` is surfaced.
    #[must_use]
    pub fn rate_limited(&self) -> bool {
        matches!(
            self,
            Self::Vendor { status: 429, .. }
                | Self::Vendor {
                    code: Some(TWILIO_RATE_LIMIT),
                    ..
                }
        )
    }
}
