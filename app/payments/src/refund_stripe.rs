//! Reads a refund as Stripe reports it, and never treats a plain 200 as done.
//!
//! [`RefundStripe`] works for every [`PaymentsAdapter`]. An unknown status,
//! an ID that is not `re_…` or a refund of another PaymentIntent is an
//! error, never a success.
//!
//! [`Refund::amount_against`] compares the refund's amount and currency
//! with the charge. Every path that books or announces a refund must use
//! it.
//!
//! Requirements: FEE-026, FEE-028.

use std::future::Future;

use laftly_adapters::api::{
    AdapterError, IdempotencyKey, PaymentsAdapter, StripePayments, StripeRefund,
};
use secrecy::SecretString;

/// Stripe's status of a refund (FEE-026).
///
/// An unknown word from Stripe is an error, so a new status can't pass for a
/// success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundState {
    /// Stripe has not finished the refund yet.
    Pending,
    /// The refund waits for an action (some payment methods); not refunded yet.
    RequiresAction,
    /// The money went back: the only state that is refunded.
    Succeeded,
    /// Stripe could not refund (it may fail after first answering `succeeded`).
    Failed,
    /// The refund was canceled.
    Canceled,
}

impl RefundState {
    /// The state of Stripe's status string; `None` for any other text (never a success).
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        match code {
            "pending" => Some(Self::Pending),
            "requires_action" => Some(Self::RequiresAction),
            "succeeded" => Some(Self::Succeeded),
            "failed" => Some(Self::Failed),
            "canceled" => Some(Self::Canceled),
            _ => None,
        }
    }
}

/// One checked Stripe refund (FEE-026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refund {
    /// `re_…`.
    pub id: String,
    /// Stripe's status.
    pub state: RefundState,
    /// The refunded amount in cents, when the adapter reported it.
    pub amount_cents: Option<i64>,
    /// The currency, when the adapter reported it.
    pub currency: Option<String>,
    /// The refunded PaymentIntent (`pi_…`).
    pub payment_intent: String,
}

impl Refund {
    /// Parses Stripe's object; `asked` is the PaymentIntent the caller refunded, when it
    /// knows it, and the refund must name it.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for an ID that is not `re_…`; [`AdapterError::Decode`] for an
    /// unknown status, a missing PaymentIntent, one that is not `pi_…`, or one other than `asked`.
    pub fn checked(raw: StripeRefund, asked: Option<&str>) -> Result<Self, AdapterError> {
        if !has_id_prefix(&raw.id, "re_") {
            return Err(AdapterError::InvalidId);
        }
        let state = RefundState::parse(&raw.status).ok_or(AdapterError::Decode)?;
        let payment_intent = raw.payment_intent.ok_or(AdapterError::Decode)?;
        if !has_id_prefix(&payment_intent, "pi_") || asked.is_some_and(|a| a != payment_intent) {
            return Err(AdapterError::Decode);
        }
        Ok(Self {
            id: raw.id,
            state,
            amount_cents: raw.amount,
            currency: raw.currency,
            payment_intent,
        })
    }
}

/// The one currency Laftly charges and refunds in.
pub const REFUND_CURRENCY: &str = "usd";

/// What a refund's reported amount and currency say against the charge it refunds (FEE-026,
/// FEE-028). The app only ever asks for full refunds, so anything but `Full` is the owner's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundAmount {
    /// `usd` and exactly the charged amount.
    Full,
    /// `usd` but another amount: the ledger records this one, the money Stripe moved.
    Differs(i64),
    /// Another currency: never booked at the foreign figure.
    Foreign,
    /// No amount (or not above zero), or an amount with no currency: unconfirmed.
    Missing,
}

impl Refund {
    /// FEE-026, FEE-028: reads this refund's amount against `charged` cents. A currency
    /// other than `usd` is `Foreign` whatever the amount; a missing currency or amount is `Missing`.
    /// The request path, the webhook, the check, `refund_in_full` and `reconcile` share it.
    #[must_use]
    pub fn amount_against(&self, charged: i64) -> RefundAmount {
        match (self.currency.as_deref(), self.amount_cents) {
            (Some(c), _) if !c.eq_ignore_ascii_case(REFUND_CURRENCY) => RefundAmount::Foreign,
            (Some(_), Some(a)) if a == charged => RefundAmount::Full,
            (Some(_), Some(a)) if a > 0 => RefundAmount::Differs(a),
            _ => RefundAmount::Missing,
        }
    }

    /// FEE-026, FEE-053: [`Refund::amount_against`] for a refund Stripe reports
    /// `succeeded`, and `None` in any other state whatever amount it reports, so no caller reads a
    /// failed, canceled or unfinished refund's figure as money returned. Every path that
    /// announces a refund from a re-read reads it through here.
    #[must_use]
    pub fn succeeded_against(&self, charged: i64) -> Option<RefundAmount> {
        (self.state == RefundState::Succeeded).then(|| self.amount_against(charged))
    }
}

/// Only for refund integration tests. Keep the concrete payments adapter inside
/// this crate (FEE-032). The fixture supplies only its local listening port.
///
/// # Errors
///
/// [`AdapterError::BadConfig`] if the loopback client cannot be built.
#[doc(hidden)]
pub fn loopback_refund_client(port: u16) -> Result<impl RefundStripe, AdapterError> {
    let base = format!("http://127.0.0.1:{port}/stripe");
    StripePayments::new(&base, SecretString::from("sk_test_fake"))
}

/// The typed refund calls `refunds`, `late` and `reconcile` take (FEE-026, FEE-029).
pub trait RefundStripe: PaymentsAdapter {
    /// Refunds `payment_intent` in full under `idempotency` and returns Stripe's checked answer.
    fn refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<Refund, AdapterError>> + Send;

    /// Re-reads the refund `id` as Stripe holds it now.
    fn fetch_refund(&self, id: &str) -> impl Future<Output = Result<Refund, AdapterError>> + Send;
}

impl<T: PaymentsAdapter> RefundStripe for T {
    fn refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<Refund, AdapterError>> + Send {
        let sent = self.send_refund(idempotency, payment_intent);
        let asked = payment_intent.to_owned();
        async move { Refund::checked(sent.await?, Some(&asked)) }
    }

    fn fetch_refund(&self, id: &str) -> impl Future<Output = Result<Refund, AdapterError>> + Send {
        let read = self.read_refund(id);
        let asked = id.to_owned();
        async move {
            let refund = Refund::checked(read.await?, None)?;
            if refund.id == asked {
                Ok(refund)
            } else {
                Err(AdapterError::Decode)
            }
        }
    }
}

/// A refund and its PaymentIntent must each name an object after the prefix (FEE-026).
fn has_id_prefix(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix).is_some_and(|tail| !tail.is_empty())
}
