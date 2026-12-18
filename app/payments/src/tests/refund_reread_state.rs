//! FEE-026, FEE-028, FEE-053 (D-2303, D-2971, D-3018, D-7409): a re-read of a refund is read by
//! its state first. On the request path a `succeeded` answer with no amount is re-read once; a
//! re-read that names the same PaymentIntent and reports the refund `failed` or `canceled` is
//! Stripe's present state, so the try takes the failure path (no ledger refund entry, the row
//! `failed` or `canceled`) and is never booked as refunded. `refund_in_full` answers `true` only
//! for a re-read that still says `succeeded`: a stored success Stripe now reports in any other
//! state is not announced as refunded in full, whatever amount it reports.
//!
//! Stripe is a scripted fake; every ID is fake.

use std::collections::VecDeque;
use std::sync::Mutex;

use askhava_adapters::api::{AdapterError, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::api::{RefundOutcome, RefundTrigger, StripeRefund, refund_in_full, request_refund};

const BUSINESS: Uuid = Uuid::from_u128(0xb741_0001);
const PICK: Uuid = Uuid::from_u128(0x741_0042);
const JOB: Uuid = Uuid::from_u128(0x741_0142);
const INTENT: &str = "pi_FakeL741";
const REFUND: &str = "re_FakeL741";
const NOW: i64 = 1_794_300_000;

/// Stripe answers each refund request from `sent` and each re-read from `reads` (none left:
/// `NotSent`, as the provided `read_refund`).
struct FakeStripe {
    sent: Mutex<VecDeque<StripeRefund>>,
    reads: Mutex<VecDeque<StripeRefund>>,
}

fn fake(sent: &[StripeRefund], reads: &[StripeRefund]) -> FakeStripe {
    FakeStripe {
        sent: Mutex::new(sent.iter().cloned().collect()),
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
        next.ok_or(AdapterError::Vendor {
            status: 400,
            code: None,
        })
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
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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
    let unread = fake(&[], &[]);
    assert_eq!(
        refund_in_full(&pool, &unread, PICK).await,
        Ok(true),
        "NotSent (D-3018)"
    );
}
