//! FEE-047: never cancel an unrelated or already charged intent while recovering a lost create.
use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{
    AdapterError, Charge, IdempotencyKey, IntentMetadata, ListedIntent, PaymentIntent,
    PaymentsAdapter,
};
use secrecy::SecretString;
use sqlx::{PgPool, types::Uuid};

use crate::charge::IntentStripe;
use crate::models::ChargeError;
use crate::payment_hold::cancel_ended_open;

const PICK: Uuid = Uuid::from_u128(953);
const CUSTOMER: &str = "cus_FakeT706";
const ID: &str = "pi_Recovery953";

struct Provider {
    listed: Option<Vec<ListedIntent>>,
    fetched: Option<PaymentIntent>,
    cancellations: AtomicUsize,
    late_create: Option<PgPool>,
}

impl PaymentsAdapter for Provider {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("cleanup must not create a customer")
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("cleanup must not create an intent")
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        assert_eq!(id, ID);
        if let Some(pool) = &self.late_create {
            save_intent(pool).await;
        }
        self.fetched.clone().ok_or(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("cleanup must not refund")
    }
}

impl IntentStripe for Provider {
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: u32,
        _: &str,
    ) -> Result<String, AdapterError> {
        panic!("cleanup must not recreate a lost payment")
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("cleanup must not confirm")
    }

    async fn customer_intents(
        &self,
        customer: &str,
        _: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        assert_eq!(customer, CUSTOMER);
        self.listed.clone().ok_or(AdapterError::NotSent)
    }

    async fn cancel_intent(&self, _: &IdempotencyKey, id: &str) -> Result<(), AdapterError> {
        assert_eq!(id, ID);
        self.cancellations.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// The fee and customer exist before the network call. Only a started call can need cleanup.
async fn seed(pool: &PgPool, started: bool) {
    let now = Timestamp::from_second(1_794_500_000).expect("time");
    sqlx::query!(
        "INSERT INTO payments.customer (business_id, stripe_customer_id)
         VALUES ($1, 'cus_FakeT706')",
        PICK
    )
    .execute(pool)
    .await
    .expect("customer");
    sqlx::query!(
        "INSERT INTO payments.pick_fee (pick_id, business_id, job_id, mode, kind, amount_cents,
           terms_version, fixed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (pick_id) DO NOTHING",
        PICK,
        PICK,
        PICK,
        "tiers",
        "charged",
        7500_i64,
        1_i32,
        now.to_sqlx() as _
    )
    .execute(pool)
    .await
    .expect("fee");
    if started {
        sqlx::query!(
            "INSERT INTO payments.intent_start (pick_id, started_at) VALUES ($1, $2)
         ON CONFLICT (pick_id) DO NOTHING",
            PICK,
            now.to_sqlx() as _
        )
        .execute(pool)
        .await
        .expect("start");
    }
}

fn listed(intent: &PaymentIntent) -> ListedIntent {
    ListedIntent {
        id: intent.id.clone(),
        pick_id: Some(intent.metadata.pick_id.clone()),
        status: intent.status.clone(),
        amount: intent.amount,
        currency: intent.currency.clone(),
    }
}

fn payment() -> PaymentIntent {
    PaymentIntent {
        id: ID.to_owned(),
        status: "requires_confirmation".to_owned(),
        amount: 7500,
        currency: "usd".to_owned(),
        customer: CUSTOMER.to_owned(),
        metadata: IntentMetadata {
            pick_id: PICK.to_string(),
        },
        livemode: Some(false),
        latest_charge: None,
    }
}

async fn cleanup(
    pool: &PgPool,
    listed: Option<Vec<ListedIntent>>,
    fetched: Option<PaymentIntent>,
    expected: Result<(), ChargeError>,
    calls: usize,
) {
    let vendor = Provider {
        listed,
        fetched,
        cancellations: AtomicUsize::new(0),
        late_create: None,
    };
    let secret = SecretString::from("synthetic recovery test");
    assert_eq!(
        cancel_ended_open(pool, &vendor, &secret, PICK).await,
        expected
    );
    assert_eq!(vendor.cancellations.load(Ordering::SeqCst), calls);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_create_needs_no_lookup(pool: PgPool) {
    seed(&pool, false).await;
    cleanup(&pool, None, None, Ok(()), 0).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn recovery_needs_a_unique_live_match_or_a_confirmed_cancellation(pool: PgPool) {
    seed(&pool, true).await;
    let active = listed(&payment());
    let other = ListedIntent {
        pick_id: None,
        id: "pi_Unrelated".into(),
        ..active.clone()
    };
    let second = ListedIntent {
        id: "pi_Second".into(),
        ..active.clone()
    };
    let done = ListedIntent {
        id: "pi_Old".into(),
        status: "canceled".to_owned(),
        ..active.clone()
    };
    for list in [
        None,
        Some(vec![]),
        Some(vec![other.clone()]),
        Some(vec![active.clone(), second]),
    ] {
        cleanup(&pool, list, Some(payment()), Err(ChargeError::Stripe), 0).await;
    }
    cleanup(&pool, Some(vec![done.clone()]), None, Ok(()), 0).await;
    cleanup(
        &pool,
        Some(vec![active.clone()]),
        None,
        Err(ChargeError::Stripe),
        0,
    )
    .await;
    cleanup(
        &pool,
        Some(vec![other, done, active]),
        Some(payment()),
        Ok(()),
        1,
    )
    .await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn recovery_compares_all_payment_facts_before_cancelling(pool: PgPool) {
    seed(&pool, true).await;
    for mismatch in [
        PaymentIntent {
            id: "pi_Other".into(),
            ..payment()
        },
        PaymentIntent {
            customer: "cus_Other".into(),
            ..payment()
        },
        PaymentIntent {
            amount: 2500,
            ..payment()
        },
        PaymentIntent {
            currency: "cad".into(),
            ..payment()
        },
        PaymentIntent {
            metadata: IntentMetadata {
                pick_id: Uuid::nil().to_string(),
            },
            ..payment()
        },
    ] {
        cleanup(
            &pool,
            Some(vec![listed(&payment())]),
            Some(mismatch),
            Err(ChargeError::FeeMismatch),
            0,
        )
        .await;
    }
    for answer in [
        PaymentIntent {
            latest_charge: Some("ch_Previous".into()),
            ..payment()
        },
        PaymentIntent {
            status: "processing".into(),
            ..payment()
        },
        PaymentIntent {
            status: "canceled".into(),
            ..payment()
        },
    ] {
        cleanup(
            &pool,
            Some(vec![listed(&payment())]),
            Some(answer),
            Ok(()),
            0,
        )
        .await;
    }
    for state in ["requires_payment_method", "requires_confirmation"] {
        let response = PaymentIntent {
            status: state.into(),
            ..payment()
        };
        cleanup(
            &pool,
            Some(vec![listed(&response)]),
            Some(response),
            Ok(()),
            1,
        )
        .await;
    }
}

async fn save_intent(pool: &PgPool) {
    sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at) VALUES ($1, $1, $1, 7500, $2, false, now())",
        PICK,
        ID
    )
    .execute(pool)
    .await
    .expect("intent");
}

/// FEE-047: the missing local create result can arrive while cleanup is reading
/// Stripe. Both the current pass and the next retry must leave a live intent alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn local_create_committing_during_provider_read_stops_cancellation(pool: PgPool) {
    seed(&pool, true).await;
    let provider = Provider {
        listed: Some(vec![listed(&payment())]),
        fetched: Some(payment()),
        cancellations: AtomicUsize::new(0),
        late_create: Some(pool.clone()),
    };
    let key = SecretString::from("synthetic recovery test");
    cancel_ended_open(&pool, &provider, &key, PICK)
        .await
        .expect("recheck");
    assert_eq!(provider.cancellations.load(Ordering::SeqCst), 0);
    cleanup(&pool, None, None, Ok(()), 0).await;
}

/// A saved, unconfirmed intent needs no list lookup once the pick ends.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn locally_ended_intent_is_checked_by_id(pool: PgPool) {
    seed(&pool, true).await;
    save_intent(&pool).await;
    let mut tx = pool.begin().await.expect("tx");
    let ended = Timestamp::from_second(1_794_500_300).expect("end time");
    crate::payment_hold::queue_ended_open(&mut tx, PICK, ended)
        .await
        .expect("queue");
    tx.commit().await.expect("commit");
    cleanup(&pool, None, Some(payment()), Ok(()), 1).await;
}
