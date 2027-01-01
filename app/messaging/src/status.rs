//! Defines a text's delivery statuses, and how Twilio's names map to them.
//!
//! Every `match` on [`DeliveryStatus`] lives here and names every variant (`docs/architecture.md`
//! section 4), so a new status can't be missed.
//! Requirements: SEC-031, TXT-013.
#![deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]

/// A text's delivery status (TXT-013): the outbox's own `queued` and `sending` until the carrier
/// took it, then `sent` and whatever Twilio's status callbacks reported after that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryStatus {
    /// Waiting to be sent, or accepted or scheduled by Twilio.
    Queued,
    /// Being handed to the carrier, or Twilio is sending it.
    Sending,
    /// The carrier passed it on; no final word yet.
    Sent,
    /// The handset confirmed it (Twilio `delivered` or `read`).
    Delivered,
    /// The carrier could not deliver it.
    Undelivered,
    /// Twilio could not send it (`failed` or `canceled`).
    Failed,
}

impl DeliveryStatus {
    /// The carrier has accepted this prompt and has not reported a failure.
    #[must_use]
    pub const fn can_answer(self) -> bool {
        matches!(self, Self::Sent | Self::Delivered)
    }

    /// Folds a Twilio `MessageStatus` to a status; `None` for one that is not an outbound text's
    /// (such as `received`), which is ignored (TXT-013).
    #[must_use]
    pub fn from_twilio(name: &str) -> Option<Self> {
        Some(match name {
            "accepted" | "scheduled" | "queued" => Self::Queued,
            "sending" => Self::Sending,
            "sent" => Self::Sent,
            "delivered" | "read" => Self::Delivered,
            "undelivered" => Self::Undelivered,
            "failed" | "canceled" => Self::Failed,
            _ => return None,
        })
    }

    /// Whether this is a final status (delivered, undelivered or failed) that counts toward the
    /// OPS-004 delivery rate.
    #[must_use]
    pub const fn is_final(self) -> bool {
        match self {
            Self::Delivered | Self::Undelivered | Self::Failed => true,
            Self::Queued | Self::Sending | Self::Sent => false,
        }
    }

    /// The stored name, one of `messaging.delivery_event.status`'s values.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Undelivered => "undelivered",
            Self::Failed => "failed",
        }
    }

    /// How far along a text is: a callback that arrives late with a lower rank never moves the
    /// status back (TXT-013).
    pub(crate) fn rank(self) -> u8 {
        match self {
            Self::Queued => 0,
            Self::Sending => 1,
            Self::Sent => 2,
            Self::Delivered | Self::Undelivered | Self::Failed => 3,
        }
    }
}
