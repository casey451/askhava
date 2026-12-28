//! Checks charge, dispute and refund reconciliation against a local scripted vendor.
//! FEE-026, FEE-027, FEE-029, FEE-050, FEE-051. All identifiers are fake.

use super::super::{RawCharge, RawMetadata};
use super::{AdapterError, PaymentsAdapter, key, scripted};

/// FEE-027: an inquiry can precede the actual chargeback on a disputed charge.
#[tokio::test]
async fn a_disputed_charge_keeps_the_first_chargeback_after_inquiries() {
    let (stripe, received, _hold) = scripted(
        r#"{"has_more":true,"data":[
            {"id":"dp_open","status":"warning_needs_response","amount":7500},
            {"id":"dp_review","status":"warning_under_review","amount":7500},
            {"id":"dp_closed","status":"warning_closed","amount":7500},
            {"id":"dp_chargeback","status":"needs_response","amount":2500},
            {"id":"dp_later","status":"lost","amount":5000}]}"#,
    );
    let charge = RawCharge {
        id: "ch_fake1".to_owned(),
        status: "succeeded".to_owned(),
        payment_intent: Some("pi_fake1".to_owned()),
        amount: 7500,
        amount_refunded: 0,
        disputed: true,
        metadata: RawMetadata::default(),
        balance_transaction: None,
    };
    let listed = stripe.listed(charge).await.expect("charge with dispute");
    assert_eq!(listed.dispute, Some(("dp_chargeback".to_owned(), 2500)));
    let request = received.recv().expect("dispute lookup");
    assert!(request.starts_with("GET /stripe/v1/disputes?charge=ch_fake1&limit=100 "));
}

/// FEE-027: only a complete list can establish that there was no chargeback.
#[tokio::test]
async fn an_inquiry_only_page_is_inconclusive_when_there_are_more_results() {
    let complete = r#"{"has_more":false,"data":[
        {"id":"dp_fake1","status":"warning_closed","amount":7500}]}"#;
    let partial = r#"{"has_more":true,"data":[
        {"id":"dp_fake1","status":"warning_closed","amount":7500}]}"#;
    for (page, expected) in [(complete, Ok(None)), (partial, Err(AdapterError::Decode))] {
        let (stripe, _received, _hold) = scripted(page);
        assert_eq!(stripe.dispute_of("ch_fake1").await, expected);
    }
}

/// FEE-029: reconcile a partial refund on the single-charge read as well as on list pages.
#[tokio::test]
async fn a_succeeded_charge_keeps_the_refunded_amount() {
    let (stripe, _received, _hold) = scripted(
        r#"{"id":"ch_fake1","status":"succeeded","amount":7500,"amount_refunded":2000,
            "payment_intent":"pi_fake1","metadata":{"pick_id":"pick-fake-1"}}"#,
    );
    let charge = stripe
        .fetch_charge("ch_fake1")
        .await
        .expect("read")
        .expect("succeeded");
    assert_eq!((charge.amount, charge.amount_refunded), (7500, 2000));
    assert_eq!(charge.pick_id.as_deref(), Some("pick-fake-1"));
    assert_eq!(charge.dispute, None);
}

/// FEE-026, FEE-050: a charge, payment intent and dispute cannot stand in for one another.
#[tokio::test]
async fn wrong_record_types_are_rejected_before_reconciliation() {
    let (stripe, received, _hold) = scripted("{}");
    let retry = key("pick-fake-1-refund");
    for (dispute, intent) in [("ch_fake1", "pi_fake1"), ("dp_fake1", "ch_fake1")] {
        assert_eq!(
            stripe.dispute_evidence_state(dispute, intent).await,
            Err(AdapterError::InvalidId)
        );
    }
    assert_eq!(
        stripe.create_refund(&retry, "ch_fake1").await,
        Err(AdapterError::InvalidId)
    );
    assert!(matches!(
        stripe.fetch_payment_intent("ch_fake1").await,
        Err(AdapterError::InvalidId)
    ));
    assert_eq!(
        stripe
            .submit_dispute_evidence(&retry, "pi_fake1", &[])
            .await,
        Err(AdapterError::InvalidId)
    );
    assert!(received.try_recv().is_err());
}
