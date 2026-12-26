//! The sentences the Confirm page and a press can answer.
//!
//! Never break: every "Nothing was charged" is a promise about money. Show one only where no charge
//! can still go through.
//! Requirements: CON-029, FEE-012, FEE-014, FEE-016, FEE-048, PICK-022, SEC-027, SEC-038.

/// Shown in place of the card form when the route has no settings part (dev and CI
/// without the keys, the door tests); a press then charges nothing.
pub const CARD_OFF_LINE: &str = "Card payments can't be taken right now.";

/// Shown in place of the card form when the fee mode in force differs from the
/// one the pick's fee was fixed under; no PaymentIntent is opened.
pub const FEE_TERMS_LINE: &str = "The fee terms changed after the homeowner picked you, so you \
can't confirm this one. Nothing was charged.";

/// Said for a job the homeowner paused, only when no earlier charge can still go through (CON-029).
pub(super) const PAUSED_LINE: &str =
    "The homeowner has paused this job, so it can't be confirmed now. Nothing was charged.";

/// The press reply when the fee terms changed: the pick ended with no fee.
pub(super) const FEE_TERMS_ENDED: &str = "The fee terms changed after the homeowner picked you, so you \
can't confirm this one. Nothing was charged and this pick is now closed.";

/// The press reply without the settings part.
pub(super) const CARD_OFF_REPLY: &str =
    "Card payments can't be taken right now. Nothing was charged. Try again later.";

/// Said when a shared inbox needs a code and the route was built without a way to send one
/// (SEC-027).
pub(super) const CODE_LINE: &str = "This inbox is shared, so you need a code sent to your own phone to \
confirm. This page can't send that code. Nothing was charged.";

/// FEE-014: a paid press that carried no card.
pub(super) const NO_CARD_LINE: &str =
    "Enter a card, then press \"Confirm and pay\" again. Nothing was charged.";

/// FEE-016: the attempt's state when nothing is charging and the pick still waits.
pub(super) const NOT_CHARGED_LINE: &str = "Nothing was charged. Check your card and try again.";

/// FEE-012, PICK-022: a $0 Confirm, released through the production sink.
pub(super) const CONFIRMED_LINE: &str =
    "Confirmed. No fee is due. The homeowner's details are in your portal.";

/// SEC-038: the label of the step-up link a card change without a fresh code gets.
pub const SAVE_CODE_LABEL: &str = "Enter a code to save this card";

/// FEE-014: a paid press whose card could not be stored.
pub(super) const PAID_NOT_SAVED_LINE: &str = "Payment sent, but we couldn't save your card. You'll get the \
homeowner's details as soon as Stripe confirms the payment.";

/// SEC-038: a paid press changing the saved card without a fresh code.
pub(super) const PAID_CODE_LINE: &str = "Payment sent. You already have a saved card, so we kept it. \
Changing it needs a code we sent to your phone or email in the last 5 minutes. You'll get the \
homeowner's details as soon as Stripe confirms the payment.";

/// FEE-014: a press with the save box ticked that needs the bank's approval.
pub(super) const APPROVE_NOT_SAVED_LINE: &str = "Your bank wants to check this payment. Follow the steps in \
the window your bank opens. We don't save a card that needs a bank check.";

/// FEE-048: a $0 Confirm whose card was set up and stored.
pub(super) const CONFIRMED_SAVED_LINE: &str = "Confirmed. No fee is due. Your card is saved for next time. \
The homeowner's details are in your portal.";

/// FEE-048: a $0 Confirm whose card could not be set up or stored.
pub(super) const CONFIRMED_NOT_SAVED_LINE: &str = "Confirmed. No fee is due, but we couldn't save your \
card. The homeowner's details are in your portal.";

/// SEC-038: a $0 Confirm changing the saved card without a fresh code.
pub(super) const CONFIRMED_CODE_LINE: &str = "Confirmed. No fee is due. You already have a saved card, so \
we kept it. Changing it needs a code we sent to your phone or email in the last 5 minutes. The \
homeowner's details are in your portal.";
