//! Checks that a refund is judged by its state when Stripe is asked a second time.
//!
//! If the second answer says failed or canceled, the refund is never booked as done, whatever
//! amount it names. `refund_in_full` is true only while Stripe still says it succeeded. Stripe is a
//! scripted fake; every ID is fake.
//! Requirements: FEE-026, FEE-028, FEE-053.

use std::collections::VecDeque;
use std::sync::Mutex;

use jiff::Timestamp;
use laftly_adapters::api::{AdapterError, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::api::{
    MoneyEventError, RefundOutcome, RefundTrigger, StripeRefund, refund_in_full, request_refund,
};

const BUSINESS: Uuid = Uuid::from_u128(0xb741_0001);
const PICK: Uuid = Uuid::from_u128(0x741_0042);
const JOB: Uuid = Uuid::from_u128(0x741_0142);
const INTENT: &str = "pi_FakeL741";
const REFUND: &str = "re_FakeL741";
const NOW: i64 = 1_794_300_000;

/// Stripe answers each refund request from `sent` and each re-read from `reads` (none left:
/// `NotSent`, as the provided `read_refund`).
struct FakeStripe {
    sent: Mutex<VecDeque<Result<StripeRefund, AdapterError>>>,
    reads: Mutex<VecDeque<StripeRefund>>,
}

fn fake(sent: &[StripeRefund], reads: &[StripeRefund]) -> FakeStripe {
    FakeStripe {
        sent: Mutex::new(sent.iter().cloned().map(Ok).collect()),
        reads: Mutex::new(reads.iter().cloned().collect()),
    }
}

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("nothing is charged here")
    }
    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        panic!("no intent is read here")
    }
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("the typed refund is used")
    }
    async fn send_refund(&self, _: &IdempotencyKey, _: &str) -> Result<StripeRefund, AdapterError> {
        let next = self.sent.lock().expect("lock").pop_front();
        next.unwrap_or(Err(AdapterError::Vendor {
            status: 400,
            code: None,
        }))
    }
    async fn read_refund(&self, _: &str) -> Result<StripeRefund, AdapterError> {
        let next = self.reads.lock().expect("lock").pop_front();
        next.ok_or(AdapterError::NotSent)
    }
}

/// The pick's refund `re_FakeL741` in Stripe's state `state`, reporting `amount` cents in `usd`
/// (or nothing).
fn refund(state: &str, amount: Option<i64>) -> StripeRefund {
    StripeRefund {
        id: REFUND.to_owned(),
        status: state.to_owned(),
        amount,
        currency: amount.map(|_| "usd".to_owned()),
        payment_intent: Some(INTENT.to_owned()),
    }
}

fn now() -> Timestamp {
    Timestamp::from_second(NOW).expect("time")
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-l741".to_owned())
}

/// One $75 pick charged through [`INTENT`]: intent, a succeeded attempt and its evidence.
async fn charged(pool: &PgPool) {
    sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, \
         stripe_intent_id, emergency, created_at) VALUES ($1, $2, $3, 7500, $4, false, now())",
        PICK,
        BUSINESS,
        JOB,
        INTENT
    )
    .execute(pool)
    .await
    .expect("intent");
    sqlx::query!(
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at, \
         decided_at) VALUES ($1, 1, $2, 'succeeded', now(), now())",
        PICK,
        BUSINESS
    )
    .execute(pool)
    .await
    .expect("attempt");
    sqlx::query!(
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no, \
         idempotency_label, stripe_customer_id, stripe_intent_id, amount_cents, pressed_at, \
         charged_at) VALUES ($1, $2, $3, $2, 1, 'pick-' || $1::uuid::text || '-try1', \
         'cus_FakeL741', $4, 7500, now(), now())",
        PICK,
        BUSINESS,
        JOB,
        INTENT
    )
    .execute(pool)
    .await
    .expect("evidence");
}

/// The pick's refund row status and the ledger's refund entries.
async fn booked(pool: &PgPool) -> (String, i64) {
    let row = sqlx::query!(
        r#"SELECT (SELECT status FROM payments.refund WHERE pick_id = $1) AS "status!",
                  (SELECT count(*) FROM payments.ledger_entry
                    WHERE kind = 'refund' AND job_id = $2) AS "refunds!""#,
        PICK,
        JOB
    )
    .fetch_one(pool)
    .await
    .expect("state");
    (row.status, row.refunds)
}

/// L-0741 (D-7409): a `succeeded` answer with no amount whose re-read reports the same refund
/// `failed` is not booked: the try fails, no ledger refund entry is written.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_reread_reporting_failed_is_not_booked_as_refunded(pool: PgPool) {
    charged(&pool).await;
    let stripe = fake(
        &[refund("succeeded", None)],
        &[refund("failed", Some(7500))],
    );
    let outcome = request_refund(
        &pool,
        &stripe,
        &secret(),
        (PICK, RefundTrigger::Owner),
        now(),
    )
    .await
    .expect("an answer");
    assert_eq!(outcome, RefundOutcome::Failed);
    assert_eq!(booked(&pool).await, ("failed".to_owned(), 0));
}

/// L-0741 (D-7409): the same with a re-read reporting `canceled`: the row is `canceled`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_reread_reporting_canceled_is_not_booked_as_refunded(pool: PgPool) {
    charged(&pool).await;
    let stripe = fake(&[refund("succeeded", None)], &[refund("canceled", None)]);
    let outcome = request_refund(
        &pool,
        &stripe,
        &secret(),
        (PICK, RefundTrigger::Owner),
        now(),
    )
    .await
    .expect("an answer");
    assert_eq!(outcome, RefundOutcome::Failed);
    assert_eq!(booked(&pool).await, ("canceled".to_owned(), 0));
}

/// Control (D-2303): a re-read that still says `succeeded` with the amount books the refund.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_reread_still_succeeded_is_booked(pool: PgPool) {
    charged(&pool).await;
    let stripe = fake(
        &[refund("succeeded", None)],
        &[refund("succeeded", Some(7500))],
    );
    let outcome = request_refund(
        &pool,
        &stripe,
        &secret(),
        (PICK, RefundTrigger::Owner),
        now(),
    )
    .await
    .expect("an answer");
    assert_eq!(outcome, RefundOutcome::Refunded(REFUND.to_owned()));
    assert_eq!(booked(&pool).await, ("succeeded".to_owned(), 1));
}

/// L-0742 (D-7409) and its class guard: with the pick's refund stored `succeeded`, a re-read in
/// every state Stripe can report, for the full charge in `usd`, answers `true` only while it
/// still says `succeeded`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refund_in_full_reads_the_state_before_the_amount(pool: PgPool) {
    charged(&pool).await;
    sqlx::query!(
        "INSERT INTO payments.refund (pick_id, trigger, status, tries, stripe_refund_id, \
         requested_at) VALUES ($1, 'owner', 'succeeded', 1, $2, now())",
        PICK,
        REFUND
    )
    .execute(&pool)
    .await
    .expect("refund");
    let states = [
        ("succeeded", true),
        ("failed", false),
        ("canceled", false),
        ("pending", false),
        ("requires_action", false),
    ];
    for (status, want) in states {
        let stripe = fake(&[], &[refund(status, Some(7500))]);
        let in_full = refund_in_full(&pool, &stripe, PICK).await;
        assert_eq!(in_full, Ok(want), "{status}");
    }
    let mut other = refund("succeeded", Some(7500));
    other.payment_intent = Some("pi_FakeOther".to_owned());
    let stripe = fake(&[], &[other]);
    assert_eq!(
        refund_in_full(&pool, &stripe, PICK).await,
        Err(MoneyEventError::Stripe),
        "the refund ID and amount match but the charged intent does not"
    );
    let unread = fake(&[], &[]);
    assert_eq!(
        refund_in_full(&pool, &unread, PICK).await,
        Ok(true),
        "NotSent (D-3018)"
    );
}

/// FEE-026: after a lost answer each ambiguous recovery attempt makes one call.
/// Only the later confirmed recovery books the refund.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ambiguous_refund_recovery_stops_after_one_call_per_attempt(pool: PgPool) {
    charged(&pool).await;
    let stripe = fake(&[], &[]);
    stripe.sent.lock().expect("script").extend([
        Err(AdapterError::OutcomeUnknown),
        Err(AdapterError::Decode),
        Err(AdapterError::InvalidId),
        Ok(refund("succeeded", Some(7500))),
    ]);
    let key = secret();
    let trigger = || request_refund(&pool, &stripe, &key, (PICK, RefundTrigger::Owner), now());
    for left in [3, 2, 1] {
        assert_eq!(trigger().await.expect("request"), RefundOutcome::Failed);
        assert_eq!(stripe.sent.lock().expect("script").len(), left);
        assert_eq!(booked(&pool).await, ("failed".to_owned(), 0));
    }
    trigger().await.expect("recovered");
    assert_eq!(booked(&pool).await, ("succeeded".to_owned(), 1));
    assert_eq!(trigger().await.expect("replay"), RefundOutcome::Unchanged);
    assert_eq!(booked(&pool).await, ("succeeded".to_owned(), 1));
}

/// BIZ-032, FEE-023: a specifically requested receipt never falls back to
/// another job, and the cancellation clock uses the receipt's actual charge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn receipt_queries_are_scoped_to_the_requested_job_and_business(pool: PgPool) {
    use crate::{charge_time::charged_at, receipts::latest_receipt};
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(charged_at(&mut db, PICK).await.expect("before"), None);
    charged(&pool).await;
    for (business, job) in [(BUSINESS, Some(Uuid::nil())), (Uuid::nil(), Some(JOB))] {
        assert!(
            latest_receipt(&mut db, business, job)
                .await
                .expect("receipt")
                .is_none()
        );
    }
    for job in [Some(JOB), None] {
        let receipt = latest_receipt(&mut db, BUSINESS, job)
            .await
            .expect("receipt")
            .expect("paid");
        assert_eq!(
            (receipt.pick, receipt.job, receipt.fee_cents),
            (PICK, JOB, 7500)
        );
        assert_eq!(
            charged_at(&mut db, PICK).await.expect("after"),
            Some(receipt.charged_at)
        );
    }
}

/// The charge list lost a previously booked refund. The per-refund read
/// must corroborate that change before the ledger can reverse it.
impl crate::reconcile::ReconcileStripe for FakeStripe {
    async fn list_charges(
        &self,
        _: Timestamp,
    ) -> Result<Vec<crate::api::StripeCharge>, AdapterError> {
        Ok(vec![crate::api::StripeCharge {
            id: "ch_FakeL741".to_owned(),
            payment_intent: INTENT.to_owned(),
            pick: Some(PICK),
            amount_cents: 7500,
            refunded_cents: 0,
            dispute: None,
            balance_transaction: "txn_FakeL741".to_owned(),
            fee_cents: 0,
        }])
    }
}

/// FEE-029, FEE-030: a different refund or a different charge must leave
/// the discrepancy open. A confirmed cancellation reverses exactly once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reconciliation_requires_the_same_refund_and_payment(pool: PgPool) {
    charged(&pool).await;
    let paid = refund("succeeded", Some(7500));
    let stripe = fake(std::slice::from_ref(&paid), &[]);
    let requested = request_refund(
        &pool,
        &stripe,
        &secret(),
        (PICK, RefundTrigger::Owner),
        now(),
    )
    .await;
    assert_eq!(
        requested.expect("request"),
        RefundOutcome::Refunded(REFUND.to_owned())
    );
    let canceled = refund("canceled", Some(7500));
    let wrong_payment = StripeRefund {
        payment_intent: Some("pi_Other".to_owned()),
        ..canceled.clone()
    };
    let wrong_refund = StripeRefund {
        id: "re_Other".to_owned(),
        ..canceled.clone()
    };
    for (day, answer) in [wrong_refund, wrong_payment, paid, canceled]
        .into_iter()
        .enumerate()
    {
        stripe.reads.lock().expect("read").push_back(answer);
        let at = now() + jiff::SignedDuration::from_hours(24 * i64::try_from(day).expect("day"));
        let report = crate::reconcile::reconcile(&pool, &stripe, &secret(), at)
            .await
            .expect("reconcile");
        assert_eq!(report.failed, 0);
        if day < 3 {
            assert_eq!(report.open, 1);
            assert_eq!(booked(&pool).await, ("succeeded".to_owned(), 1));
            assert_eq!(report.ledger.refunded, 7500);
        } else {
            assert_eq!(report.open, 0);
            assert!(report.matched());
            assert_eq!(booked(&pool).await, ("canceled".to_owned(), 1));
            assert_eq!(report.ledger.refunded, 0);
        }
    }
}
