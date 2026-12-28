//! Regression test: a refund read back from Stripe must name a `pi_…` PaymentIntent.
//!
//! Requirements: FEE-026, FEE-028. Finding: L-0734.

use laftly_adapters::api::AdapterError;
use laftly_payments::api::{Refund, StripeRefund};

/// Stripe's refund object `re_FakeL0734`, `succeeded` for $75 in `usd`, naming `intent`.
fn stripe_refund(intent: &str) -> StripeRefund {
    StripeRefund {
        id: "re_FakeL0734".to_owned(),
        status: "succeeded".to_owned(),
        amount: Some(7500),
        currency: Some("usd".to_owned()),
        payment_intent: Some(intent.to_owned()),
    }
}

#[test]
fn checked_refuses_a_payment_intent_that_is_not_pi() {
    // The re-read path passes no expected PaymentIntent; the form check must still hold.
    for bad in ["ch_x", "pi_", "", "re_FakeL0734"] {
        assert_eq!(
            Refund::checked(stripe_refund(bad), None).err(),
            Some(AdapterError::Decode),
            "{bad:?}"
        );
        assert_eq!(
            Refund::checked(stripe_refund(bad), Some(bad)).err(),
            Some(AdapterError::Decode),
            "{bad:?} asked"
        );
    }

    // Controls: a well-formed PaymentIntent is still accepted, with or without `asked`.
    let read = Refund::checked(stripe_refund("pi_FakeL0734"), None).expect("refund");
    assert_eq!(read.payment_intent, "pi_FakeL0734");
    let own = Refund::checked(stripe_refund("pi_FakeL0734"), Some("pi_FakeL0734"));
    assert_eq!(own.expect("refund").amount_cents, Some(7500));
    let other = Refund::checked(stripe_refund("pi_FakeL0734other"), Some("pi_FakeL0734"));
    assert_eq!(other.err(), Some(AdapterError::Decode));
}
