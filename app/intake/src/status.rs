//! Every place intake reads another module's status, so a new status can't slip by unread.
//! Requirements: SEC-031.
#![deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]

use laftly_messaging::api::DeliveryStatus;

/// What a watching card timer does on the card text's delivery status (INT-041):
/// `Some(true)` looks again (not yet sent), `Some(false)` starts the wait (sent), `None` stops
/// (the text failed or was not delivered).
pub(crate) fn card_text_watch(status: DeliveryStatus) -> Option<bool> {
    match status {
        DeliveryStatus::Queued | DeliveryStatus::Sending => Some(true),
        DeliveryStatus::Sent | DeliveryStatus::Delivered => Some(false),
        DeliveryStatus::Failed | DeliveryStatus::Undelivered => None,
    }
}
