//! What the Confirm page needs from Stripe beyond the shared payments interface.
//!
//! `ApprovalSecret` has the bank approval's client secret and the calls that save a card. `server`
//! implements it, since only `server` may name the Stripe client.
//! `Catching` wraps the shared client for one press.
//! Never break: `Catching` keeps Stripe's own answer, so a database failure afterwards can't lose
//! it.
//! Requirements: FEE-010, FEE-011, FEE-014, FEE-016, FEE-048.

use std::pin::Pin;
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, CardFacts, CardRead, Charge, ConfirmedIntent, IdempotencyKey, ListedIntent,
    PaymentIntent, PaymentsAdapter, SetUpIntent,
};
use laftly_payments::api::{IntentStripe, StripeRefund};
use secrecy::SecretString;

/// The served route's settings part: Stripe's publishable key, the launch
/// instant and `LAFTLY_ID_SECRET` (the idempotency and entity-key secret), which `main` builds.
#[derive(Clone)]
pub struct ConfirmSettings {
    /// `pk_test_…` or `pk_live_…`, public by design.
    pub publishable_key: String,
    /// The launch instant of FEE-010's launch window.
    pub launch: Timestamp,
    /// `LAFTLY_ID_SECRET`.
    pub secret: SecretString,
}

/// What [`ApprovalSecret::confirm_keeping_secret`] answers: the intent after the confirm and,
/// only while the bank must approve, its client secret.
pub type SecretAnswer<'a> = Pin<
    Box<
        dyn Future<Output = Result<(PaymentIntent, Option<SecretString>), AdapterError>>
            + Send
            + 'a,
    >,
>;

/// Confirms one attempt and answers Stripe's client secret, which `IntentStripe::confirm_intent`
/// drops. The secret comes from the confirm's own answer. Asking for the PaymentIntent again would
/// not do: Stripe forgets a create key after about 24 hours, so over a weekend a second
/// PaymentIntent could be made (FEE-014, FEE-016).
///
/// The calls that save a card have default bodies that save nothing. `server`'s Stripe client
/// overrides them (FEE-048).
pub trait ApprovalSecret: Send + Sync {
    /// Confirms `intent` on-session with `payment_method` under one attempt's `key`.
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> SecretAnswer<'a>;

    /// Confirms and lets the card be used again later (`setup_future_usage=off_session`), answering
    /// the `payment_method` Stripe names. By default a plain confirm that names no card (FEE-048).
    fn confirm_saving<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> Answer<'a, ConfirmedIntent> {
        Box::pin(async move {
            let (intent, client_secret) = self
                .confirm_keeping_secret(key, intent, payment_method)
                .await?;
            Ok(ConfirmedIntent {
                intent,
                client_secret,
                payment_method: None,
            })
        })
    }

    /// The type, brand and last four Stripe reports for a charge `ch_…` or a card `pm_…`; by
    /// default unavailable (FEE-014).
    fn read_card<'a>(&'a self, _id: &'a str) -> Answer<'a, CardFacts> {
        Box::pin(async { Err(AdapterError::NotSent) })
    }

    /// [`Self::read_card`] with Stripe's card fingerprint, which tells whether two businesses use
    /// one card. By default there is no fingerprint (FEE-011).
    fn read_card_with_fingerprint<'a>(&'a self, id: &'a str) -> Answer<'a, CardRead> {
        Box::pin(async move {
            let facts = self.read_card(id).await?;
            Ok(CardRead {
                facts,
                fingerprint: None,
            })
        })
    }

    /// Saves a card on a $0 Confirm: creates and confirms a SetupIntent from `form`; by default
    /// unavailable (FEE-048).
    fn set_up_card<'a>(
        &'a self,
        _key: &'a IdempotencyKey,
        _form: &'a [(&'a str, &'a str)],
        _payment_method: &'a str,
    ) -> Answer<'a, SetUpIntent> {
        Box::pin(async { Err(AdapterError::NotSent) })
    }
}

/// What a saved-card call of [`ApprovalSecret`] answers.
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdapterError>> + Send + 'a>>;

/// The Stripe client one press charges through. Every call goes to `stripe` except the confirm,
/// which goes through `approval` so its answer and client secret are kept. With `saving`, a paid
/// answer's card and charge are `kept` for the saved card (FEE-014, FEE-048).
pub(super) struct Catching<'a, S> {
    pub(super) stripe: &'a S,
    pub(super) approval: &'a dyn ApprovalSecret,
    pub(super) answered: Mutex<Option<(PaymentIntent, Option<SecretString>)>>,
    pub(super) saving: bool,
    pub(super) kept: Mutex<Option<(String, String)>>,
}

impl<S: PaymentsAdapter + Sync> PaymentsAdapter for Catching<'_, S> {
    async fn create_customer(
        &self,
        key: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        self.stripe.create_customer(key, business_id).await
    }

    async fn create_payment_intent(
        &self,
        key: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        self.stripe.create_payment_intent(key, charge).await
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        self.stripe.fetch_payment_intent(id).await
    }

    async fn create_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
    ) -> Result<String, AdapterError> {
        self.stripe.create_refund(key, intent).await
    }

    async fn send_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
    ) -> Result<StripeRefund, AdapterError> {
        self.stripe.send_refund(key, intent).await
    }

    async fn send_pick_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
        expected: (&str, i64),
    ) -> Result<StripeRefund, AdapterError> {
        self.stripe.send_pick_refund(key, intent, expected).await
    }

    async fn read_refund(&self, id: &str) -> Result<StripeRefund, AdapterError> {
        self.stripe.read_refund(id).await
    }
}

impl<S: IntentStripe + Sync> IntentStripe for Catching<'_, S> {
    async fn create_intent(
        &self,
        key: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> Result<String, AdapterError> {
        self.stripe
            .create_intent(key, customer, amount_cents, pick_id)
            .await
    }

    async fn customer_intents(
        &self,
        customer: &str,
        since: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        self.stripe.customer_intents(customer, since).await
    }

    async fn cancel_intent(&self, key: &IdempotencyKey, intent: &str) -> Result<(), AdapterError> {
        self.stripe.cancel_intent(key, intent).await
    }

    async fn confirm_intent(
        &self,
        key: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        // The one call that does not go to `self.stripe`: the approval client also answers the
        // client secret, and, when saving, the card Stripe used.
        let approval = self.approval;
        let answer = if self.saving {
            approval.confirm_saving(key, intent, payment_method).await?
        } else {
            let (intent, client_secret) = approval
                .confirm_keeping_secret(key, intent, payment_method)
                .await?;
            ConfirmedIntent {
                intent,
                client_secret,
                payment_method: None,
            }
        };
        let paid = answer.intent.status == "succeeded";
        let charge = answer.intent.latest_charge.clone().filter(|_| paid);
        if let (Some(method), Some(charge)) = (answer.payment_method, charge) {
            keep(&self.kept, (method, charge));
        }
        // Kept, so a later database failure never loses Stripe's answer.
        Ok(self.caught(answer.intent, answer.client_secret))
    }
}

impl<S> Catching<'_, S> {
    /// Keeps the confirm's own answer and any client secret; the answer goes on to the caller.
    pub(super) fn caught(
        &self,
        intent: PaymentIntent,
        secret: Option<SecretString>,
    ) -> PaymentIntent {
        keep(&self.answered, (intent.clone(), secret));
        intent
    }
}

/// Puts `value` in a [`Catching`] slot.
fn keep<T>(slot: &Mutex<Option<T>>, value: T) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
}

/// What a [`Catching`] slot caught.
pub(super) fn taken<T>(slot: Mutex<Option<T>>) -> Option<T> {
    slot.into_inner().unwrap_or_else(PoisonError::into_inner)
}
