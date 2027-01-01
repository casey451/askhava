//! What a press of the Confirm button answers, as the JSON the page's script shows.
//!
//! After a decline the reply carries a new press ID, so the next press is a new attempt.
//! Never break: "Payment sent" is the most this can say. The homeowner's details follow from
//! Stripe's verified webhook.
//! Requirements: FEE-010, FEE-011, FEE-014, FEE-016, FEE-018, FEE-020, FEE-041, PICK-022, SEC-038.

use laftly_payments::api::ChargeOutcome;
use sqlx::types::Uuid;

/// Where the business changes its monthly fee limit: its portal (FEE-041).
pub const PORTAL_LINK: &str = "/b";

/// What one press answers to the page script (FEE-016, FEE-018, FEE-020, FEE-041, PICK-022).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PressReply {
    /// `waiting`, `declined`, `approve`, `try_later`, `ended` or `paid`.
    pub state: &'static str,
    /// The words shown in the page's live region.
    pub message: &'static str,
    /// The press ID the next press must use: new after a decline, so it is the next attempt.
    pub next_press: Option<Uuid>,
    /// The PaymentIntent's client secret for Stripe's in-page 3-D Secure step, only on `approve`
    /// (FEE-014); it is Stripe's browser-side handle, not an API key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
    /// The portal link shown with an over-limit answer (FEE-041).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<&'static str>,
    /// SEC-038: the link's own words; none is "Go to your portal".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_label: Option<&'static str>,
}

/// The state, words and whether a new press ID goes back, for `outcome` (FEE-016, FEE-041).
fn words(outcome: &ChargeOutcome) -> (&'static str, &'static str, bool) {
    match outcome {
        ChargeOutcome::Succeeded(_) | ChargeOutcome::Pending => (
            "waiting",
            "Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.",
            false,
        ),
        ChargeOutcome::Declined(_) => (
            "declined",
            "Your card was declined. Nothing was charged. Try again or use another card.",
            true,
        ),
        ChargeOutcome::NeedsApproval(_) => (
            "approve",
            "Your bank wants to check this payment. Follow the steps in the window it opens.",
            false,
        ),
        ChargeOutcome::StripeDown | ChargeOutcome::Paused => (
            "try_later",
            "We can't take payments right now. Nothing was charged. Try again in a few minutes.",
            true,
        ),
        ChargeOutcome::OverLimit => (
            "ended",
            "This would go over your monthly fee limit, so nothing was charged and the pick has ended. You can change the limit in your portal.",
            false,
        ),
        ChargeOutcome::MovedOn => (
            "ended",
            "This pick can't be confirmed anymore. Nothing was charged.",
            false,
        ),
        ChargeOutcome::AlreadyPaid => ("paid", "This pick is already paid.", false),
    }
}

/// The page's answer to `outcome`; `fresh` is a new press ID for the next attempt (FEE-016);
/// `client_secret` is the pick's PaymentIntent's, passed on only for a bank approval (FEE-014);
/// an over-limit answer carries [`PORTAL_LINK`] (FEE-041).
#[must_use]
pub fn press_reply(
    outcome: &ChargeOutcome,
    fresh: Uuid,
    client_secret: Option<String>,
) -> PressReply {
    let (state, message, next) = words(outcome);
    PressReply {
        state,
        message,
        next_press: next.then_some(fresh),
        client_secret: client_secret.filter(|_| matches!(outcome, ChargeOutcome::NeedsApproval(_))),
        link: matches!(outcome, ChargeOutcome::OverLimit).then_some(PORTAL_LINK),
        link_label: None,
    }
}

/// A reply with no new press ID and no client secret.
pub(super) const fn said(
    state: &'static str,
    message: &'static str,
    link: Option<&'static str>,
) -> PressReply {
    PressReply {
        state,
        message,
        next_press: None,
        client_secret: None,
        link,
        link_label: None,
    }
}

/// The reply when the page offered $0 but a fee is now due: nothing was charged, look at the fee
/// again (FEE-010, FEE-011).
pub(super) fn review_fee() -> PressReply {
    let message = "Nothing was charged. Check the introduction fee again before confirming.";
    PressReply {
        next_press: Some(Uuid::new_v4()),
        link_label: Some("Review the fee"),
        ..said("try_later", message, Some("./confirm"))
    }
}
