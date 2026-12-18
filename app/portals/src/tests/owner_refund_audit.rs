//! FEE-026, SEC-006 (L-0472): the owner's refund press moves money first and writes its owner
//! audit row after. When that row cannot be written, the refund Stripe took and the ledger booked
//! is still answered as refunded, never as a database failure, and one High
//! [`OWNER_REFUND_AUDIT_ALERT`] about the pick tells Casey the row is missing; a later press
//! writes it (`audit_once`).
//!
//! PostgreSQL through `#[sqlx::test]`; the audit write is made to fail by a test trigger on
//! `ops.audit_log`. Stripe is a fake; all IDs are fake.

use std::sync::atomic::{AtomicU32, Ordering};

use askhava_adapters::api::{AdapterError, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use askhava_payments::api::{RefundOutcome, StripeRefund};
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::owner_auth::OwnerPrincipal;
use crate::owner_portal::{OWNER_REFUND_ACTION, OWNER_REFUND_AUDIT_ALERT, owner_refund};

const PICK: Uuid = Uuid::from_u128(0x472_0042);
const BUSINESS: Uuid = Uuid::from_u128(0xb472_0001);
const OWNER: Uuid = Uuid::from_u128(0x0472_0007);
const INTENT: &str = "pi_FakeL472";
const NOW: i64 = 1_794_600_000;

/// A Stripe that refunds every request in full and counts them.
#[derive(Default)]
struct FakeStripe {
    refunds: AtomicU32,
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
        self.refunds.fetch_add(1, Ordering::SeqCst);
        Ok(StripeRefund {
            id: "re_FakeL472".to_owned(),
            status: "succeeded".to_owned(),
            amount: Some(7500),
            currency: Some("usd".to_owned()),
            payment_intent: Some(INTENT.to_owned()),
        })
    }
}

fn at(offset: i64) -> Timestamp {
    Timestamp::from_second(NOW + offset).expect("time")
}

/// A fake paid $75 pick with its FEE-042 evidence record.
async fn charged(pool: &PgPool) {
    let seed = [
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, \
         stripe_intent_id, emergency, created_at) VALUES ($1, $2, $2, 7500, $3, false, now())",
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at, \
         decided_at) VALUES ($1, 1, $2, 'succeeded', now(), now())",
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no, \
         idempotency_label, stripe_customer_id, stripe_intent_id, amount_cents, pressed_at, \
         charged_at) VALUES ($1, $2, $2, $2, 1, 'pick-' || $1::text || '-try1', \
         'cus_FakeL472', $3, 7500, now(), now())",
    ];
    for sql in seed {
        sqlx::query(sql)
            .bind(PICK)
            .bind(BUSINESS)
            .bind(INTENT)
            .execute(pool)
            .await
            .expect("seed");
    }
}

/// Makes every owner refund audit insert fail, as a dropped connection or a full disk would.
async fn break_refund_audit(pool: &PgPool) {
    sqlx::query(
        "CREATE FUNCTION public.fail_owner_refund_audit() RETURNS trigger LANGUAGE plpgsql AS
           $$ BEGIN RAISE EXCEPTION 'test: audit write fails'; END $$",
    )
    .execute(pool)
    .await
    .expect("function");
    sqlx::query(
        "CREATE TRIGGER fail_owner_refund_audit BEFORE INSERT ON ops.audit_log FOR EACH ROW
           WHEN (NEW.action = 'portals.owner_refund')
           EXECUTE FUNCTION public.fail_owner_refund_audit()",
    )
    .execute(pool)
    .await
    .expect("trigger");
}

/// (ledger refund entries, owner refund audit rows, open audit-missing alerts on the pick).
async fn written(pool: &PgPool) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM payments.ledger_entry WHERE kind = 'refund'),
                (SELECT count(*) FROM ops.audit_log WHERE action = $1 AND subject_id = $3),
                (SELECT count(*) FROM ops.alert WHERE kind = $2 AND subject_id = $3
                   AND resolved_at IS NULL)",
    )
    .bind(OWNER_REFUND_ACTION)
    .bind(OWNER_REFUND_AUDIT_ALERT)
    .bind(PICK)
    .fetch_one(pool)
    .await
    .expect("written")
}

/// L-0472: a failed audit write after the refund went through answers the refund, with one
/// alert; once the audit write works again a second press writes the row and refunds nothing more.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_lost_audit_row_never_hides_a_refund_that_went_through(pool: PgPool) {
    charged(&pool).await;
    break_refund_audit(&pool).await;
    let stripe = FakeStripe::default();
    let secret = SecretString::from("fake-id-secret-l472".to_owned());
    let principal = OwnerPrincipal::for_tests(OWNER, Uuid::from_u128(0x472_5e55), at(0));
    let pressed = owner_refund(&pool, (&stripe, &secret), &principal, PICK, at(10)).await;
    assert_eq!(
        pressed,
        Ok(RefundOutcome::Refunded("re_FakeL472".to_owned()))
    );
    assert_eq!(written(&pool).await, (1, 0, 1));
    sqlx::query("DROP TRIGGER fail_owner_refund_audit ON ops.audit_log")
        .execute(&pool)
        .await
        .expect("drop");
    let again = owner_refund(&pool, (&stripe, &secret), &principal, PICK, at(20)).await;
    assert_eq!(again, Ok(RefundOutcome::Unchanged));
    assert_eq!(written(&pool).await, (1, 1, 1));
    assert_eq!(stripe.refunds.load(Ordering::SeqCst), 1);
}
