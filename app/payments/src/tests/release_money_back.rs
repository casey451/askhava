//! FEE-026, PICK-022, SEC-030 (D-4419): a refund or a dispute sets no `ended_at` and Stripe still
//! reports the intent `succeeded`, so every way a paid pick is cleared reads them before it
//! clears. A pick whose stored success was refunded (here by Casey's press) or disputed before
//! Stripe's resend of its success is never cleared by `paid_release` (L-0752), and the same holds
//! for `held_release` and the re-clear's `Releasable::from_stored_success` (the class guard: one
//! table over the three makers);
//! none queues a late-success refund, since the money is already back or held by the bank.
//!
//! Stripe is a fake whose intent has succeeded for the pick; the webhook is signed with a fake
//! secret. All IDs are fake.

use askhava_adapters::api::{
    AdapterError, Charge, Delivery, IdempotencyKey, IntentMetadata, PaymentIntent, PaymentsAdapter,
    WebhookVendor, verify_webhook,
};
use askhava_core::api::{NewTask, enqueue};
use askhava_privacy::api::ReleaseBasis;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::json;
use sha2::Sha256;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::api::{
    LATE_KIND, Releasable, ReleaseError, StripeAccount, VerifiedStripeEvent, held_release,
    paid_release,
};
use crate::handlers::record;
use crate::status::AttemptStatus;

const BUSINESS: Uuid = Uuid::from_u128(0xb752_0001);
const PICK: Uuid = Uuid::from_u128(0x752_0042);
const JOB: Uuid = Uuid::from_u128(0x752_0142);
const INTENT: &str = "pi_FakeL752";
const CHARGE: &str = "ch_FakeL752";
const SECRET: &str = "whsec_fake_l752_not_a_real_secret";
const NOW: i64 = 1_794_400_000;

/// A Stripe whose intent has succeeded for the pick.
struct FakeStripe;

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
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        assert_eq!(id, INTENT);
        Ok(PaymentIntent {
            id: INTENT.to_owned(),
            status: "succeeded".to_owned(),
            amount: 7500,
            currency: "usd".to_owned(),
            customer: "cus_FakeL752".to_owned(),
            metadata: IntentMetadata {
                pick_id: PICK.to_string(),
            },
            livemode: Some(false),
            latest_charge: Some(CHARGE.to_owned()),
        })
    }
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no clearing refunds anything itself")
    }
}

fn at(offset: i64) -> Timestamp {
    Timestamp::from_second(NOW + offset).expect("time")
}

fn account() -> StripeAccount {
    StripeAccount {
        live: false,
        account: "acct_FakeL752".to_owned(),
    }
}

/// Stripe's resend of the pick's `payment_intent.succeeded`, signature-checked.
fn resent_success() -> VerifiedStripeEvent {
    let body = json!({"id": "evt_FakeL752", "type": "payment_intent.succeeded",
        "livemode": false, "data": {"object": {"id": INTENT, "object": "payment_intent"}}})
    .to_string();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SECRET.as_bytes()).expect("key");
    mac.update(format!("{NOW}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let header = format!("t={NOW},v1={sig}");
    let headers = [("Stripe-Signature", header.as_str())];
    let delivery = Delivery {
        url: "https://hooks.example.test/webhooks/stripe",
        body: body.as_bytes(),
        headers: &headers,
    };
    let secret = SecretString::from(SECRET.to_owned());
    let hook = verify_webhook(WebhookVendor::Stripe, &secret, delivery, NOW).expect("signed");
    VerifiedStripeEvent::from_webhook(&hook).expect("event")
}

/// One $75 pick whose success the first delivery of its event already stored (attempt
/// `succeeded`, evidence, ledger charge), as when the release sink then failed and Stripe resends.
async fn stored_success(pool: &PgPool) {
    sqlx::query!(
        "INSERT INTO payments.customer (business_id, stripe_customer_id)
         VALUES ($1, 'cus_FakeL752')",
        BUSINESS
    )
    .execute(pool)
    .await
    .expect("customer");
    sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at)
         VALUES ($1, $2, $3, 7500, $4, false, now() - interval '10 minutes')",
        PICK,
        BUSINESS,
        JOB,
        INTENT
    )
    .execute(pool)
    .await
    .expect("intent");
    sqlx::query!(
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at)
         VALUES ($1, 1, $2, 'sent', now() - interval '10 minutes')",
        PICK,
        BUSINESS
    )
    .execute(pool)
    .await
    .expect("attempt");
    let paid = (AttemptStatus::Succeeded, Some(CHARGE));
    record(pool, PICK, 1, paid, at(-300)).await.expect("stored");
}

/// The money came back after the success was stored: Casey's refund, or the bank's dispute.
#[derive(Clone, Copy, Debug)]
enum MoneyBack {
    Refunded,
    Disputed,
}

async fn money_back(pool: &PgPool, how: MoneyBack) {
    let done = match how {
        MoneyBack::Refunded => {
            sqlx::query!(
                "INSERT INTO payments.refund (pick_id, trigger, status, tries, stripe_refund_id,
                   requested_at) VALUES ($1, 'owner', 'succeeded', 1, 're_FakeL752', now())",
                PICK
            )
            .execute(pool)
            .await
        }
        MoneyBack::Disputed => {
            sqlx::query!(
                "INSERT INTO payments.dispute (stripe_dispute_id, pick_id, amount_cents, due_at,
                   opened_at) VALUES ('dp_FakeL752', $1, 7500, now() + interval '7 days', now())",
                PICK
            )
            .execute(pool)
            .await
        }
    };
    done.expect("money back");
}

/// Whether the pick's one late-success refund task is queued (a probe with its dedupe key queues
/// nothing when one is).
async fn late_queued(pool: &PgPool) -> bool {
    let mut probe = NewTask::new(LATE_KIND, json!({ "pick": PICK }), at(0));
    probe.dedupe_key = Some(format!("{LATE_KIND}.{PICK}"));
    let mut conn = pool.acquire().await.expect("conn");
    enqueue(&mut conn, &probe).await.expect("probe").is_none()
}

/// The ways a paid pick is cleared. The re-clear's paid path is `Releasable::from_stored_success`
/// (D-3358 keeps `reclear_release`'s callers to its named files).
#[derive(Clone, Copy, Debug)]
enum Maker {
    Paid,
    Held,
    Reclear,
}

async fn clear(pool: &PgPool, maker: Maker) -> Result<ReleaseBasis, ReleaseError> {
    let cleared = match maker {
        Maker::Paid => {
            let event = resent_success();
            paid_release(pool, &FakeStripe, &account(), &event, PICK, at(0)).await
        }
        Maker::Held => held_release(pool, &FakeStripe, &account(), PICK, at(0)).await,
        Maker::Reclear => {
            let mut conn = pool.acquire().await.expect("conn");
            Releasable::from_stored_success(&mut conn, PICK).await
        }
    };
    cleared.map(|done| done.basis())
}

/// L-0752: Casey refunds a stored success before Stripe's resend of its event; the resend clears
/// nothing and queues no late-success refund.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn paid_release_refuses_a_pick_refunded_after_its_success(pool: PgPool) {
    stored_success(&pool).await;
    money_back(&pool, MoneyBack::Refunded).await;
    assert_eq!(
        clear(&pool, Maker::Paid).await,
        Err(ReleaseError::PickEnded)
    );
    assert!(!late_queued(&pool).await);
}

/// Control: with no refund and no dispute each maker clears the stored success.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn every_maker_clears_a_stored_success(pool: PgPool) {
    stored_success(&pool).await;
    for maker in [Maker::Paid, Maker::Held, Maker::Reclear] {
        let cleared = clear(&pool, maker).await;
        assert_eq!(cleared, Ok(ReleaseBasis::PaidCharge), "{maker:?}");
    }
}

/// Every maker refuses the pick once the money came back `how`, and none queues a refund.
async fn no_maker_clears(pool: &PgPool, how: MoneyBack) {
    stored_success(pool).await;
    money_back(pool, how).await;
    for maker in [Maker::Paid, Maker::Held, Maker::Reclear] {
        let cleared = clear(pool, maker).await;
        assert_eq!(cleared, Err(ReleaseError::PickEnded), "{maker:?} {how:?}");
    }
    assert!(!late_queued(pool).await, "{how:?}");
}

/// Class guard (L-0752): no maker clears a refunded pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn no_maker_clears_a_refunded_pick(pool: PgPool) {
    no_maker_clears(&pool, MoneyBack::Refunded).await;
}

/// Class guard (L-0752): no maker clears a disputed pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn no_maker_clears_a_disputed_pick(pool: PgPool) {
    no_maker_clears(&pool, MoneyBack::Disputed).await;
}
