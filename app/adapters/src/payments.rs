//! The payments adapter: every call the app makes to Stripe, behind one trait.
//!
//! Only `payments`, and `server` which wires it, may hold this adapter. Every create carries a
//! derived idempotency key with no personal data, and nothing here retries a charge: a decline goes
//! back to the caller. `create_refund` answers only an ID; [`PaymentsAdapter::send_refund`] also
//! gives the status. A payment's client secret stays a [`SecretString`], out of logs, and reaches
//! the page only when a bank asks for an approval. The stand-in, test mode and live differ only by
//! base URL and key.
//!
//! Requirements: FEE-014, FEE-016, FEE-027, FEE-029, FEE-032, FEE-036, FEE-047, FEE-050, FEE-051,
//! SEC-018, SEC-032.

mod cancel;
mod refund_recovery;

use std::future::Future;
use std::sync::Arc;

use reqwest::Method;
use secrecy::SecretString;

use crate::base::{AdapterError, Auth, IdempotencyKey, VendorHttp, is_vendor_id};

/// The fields of a Stripe PaymentIntent the release check compares after the
/// re-fetch: livemode, customer, amount, currency and pick (PICK-022, SEC-030,
/// SEC-039). Every field but `livemode` and `latest_charge` is required, so a body missing one
/// fails with [`AdapterError::Decode`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct PaymentIntent {
    /// `pi_…`.
    pub id: String,
    /// Stripe's status, `succeeded` once paid.
    pub status: String,
    /// The amount in cents.
    pub amount: i64,
    /// The three-letter currency, `usd`.
    pub currency: String,
    /// The Stripe customer charged (`cus_…`).
    pub customer: String,
    /// The metadata Laftly set on the create.
    pub metadata: IntentMetadata,
    /// Stripe's `livemode`; `None` when the body did not say (real Stripe and
    /// the stand-in always say). The release check (SEC-030)
    /// treats `None` as a mismatch in every mode, never as test mode.
    pub livemode: Option<bool>,
    /// Stripe's `latest_charge`, unexpanded: the `ch_…` ID of the intent's most recent charge,
    /// for the charge ledger entry and evidence record (FEE-042, SEC-030). It is no
    /// proof of payment: after a decline real Stripe names the failed charge here while the
    /// status is `requires_payment_method`, so only `status == "succeeded"` decides payment.
    /// `None` when Stripe sent `null` (no charge attempted yet) or a body lacks the field;
    /// requiring it on a succeeded intent is the release check's job, not the decode's.
    #[serde(default)]
    pub latest_charge: Option<String>,
}

/// The metadata on a PaymentIntent: the pick it pays for (PICK-022).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct IntentMetadata {
    /// The pick's record ID, compared with the pick being released.
    pub pick_id: String,
}

/// A Stripe Refund object as Stripe sent it (FEE-026): `payments` checks the status and
/// the PaymentIntent before anything is recorded, so an unknown status is never a success.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct StripeRefund {
    /// `re_…`.
    pub id: String,
    /// Stripe's status: `pending`, `requires_action`, `succeeded`, `failed` or `canceled`.
    pub status: String,
    /// The refunded amount in cents; `None` when the adapter did not report it.
    pub amount: Option<i64>,
    /// The three-letter currency; `None` when the adapter did not report it.
    pub currency: Option<String>,
    /// The refunded PaymentIntent (`pi_…`).
    pub payment_intent: Option<String>,
}

/// A pick's PaymentIntent made unconfirmed (FEE-047): nothing is charged yet.
#[derive(Debug, Clone)]
pub struct UnconfirmedIntent {
    /// `pi_…`.
    pub id: String,
    /// Stripe's status, `requires_payment_method` for a new intent.
    pub status: String,
    /// The secret Stripe Elements needs on the page; never logged (`Debug` redacts it).
    pub client_secret: SecretString,
}

/// One confirm's answer (FEE-014, FEE-016): the intent as Stripe left it, and its client secret
/// only while the bank must approve (`requires_action`), for the page's 3-D Secure step.
#[derive(Clone)]
pub struct ConfirmedIntent {
    /// The intent after the confirm; a decline is a 402 [`AdapterError::Vendor`] instead.
    pub intent: PaymentIntent,
    /// `Some` only when `intent.status` is `requires_action`.
    pub client_secret: Option<SecretString>,
    /// FEE-014, FEE-048: the `pm_…` Stripe's answer names as the intent's
    /// `payment_method`, the one a saved card is stored under; `Debug` never shows it.
    pub payment_method: Option<String>,
}

impl std::fmt::Debug for ConfirmedIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmedIntent")
            .field("intent", &self.intent)
            .field("client_secret", &self.client_secret)
            .finish_non_exhaustive()
    }
}

/// FEE-014: what Stripe reports of a payment method: its type and, for a card, its
/// brand and last four (empty for any other type); no card data and no `pm_…` ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFacts {
    /// Stripe's `type`, `card` for a card.
    pub method_type: String,
    /// `card.brand`, for example `visa`.
    pub brand: String,
    /// `card.last4`.
    pub last4: String,
}

/// FEE-011, FEE-014: what [`StripePayments::fetch_card_read`] answers: the
/// [`CardFacts`] and Stripe's `card.fingerprint` (the same for every `pm_…` of one card), kept
/// secret so its `Debug` never shows it; `None` for a non-card method or an answer without one.
#[derive(Debug, Clone)]
pub struct CardRead {
    /// The type, brand and last four.
    pub facts: CardFacts,
    /// Stripe's `card.fingerprint`, for the free-first-win entity key only (never logged).
    pub fingerprint: Option<SecretString>,
}

/// FEE-048: a $0 Confirm's SetupIntent as Stripe answered its create-and-confirm: the
/// status (`succeeded` once set up) and the `pm_…` it names; `Debug` never shows the ID.
#[derive(Clone, serde::Deserialize)]
pub struct SetUpIntent {
    /// Stripe's status; `requires_action` saves no card.
    pub status: String,
    /// The SetupIntent's `payment_method`.
    #[serde(default)]
    pub payment_method: Option<String>,
}

impl std::fmt::Debug for SetUpIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetUpIntent")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// A payment method (`GET /v1/payment_methods/{id}`) or a charge's `payment_method_details`.
#[derive(serde::Deserialize)]
struct RawMethod {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    card: Option<RawCard>,
}

#[derive(serde::Deserialize)]
struct RawCard {
    brand: String,
    last4: String,
    #[serde(default)]
    fingerprint: Option<String>,
}

#[derive(serde::Deserialize)]
struct RawChargeMethod {
    payment_method_details: RawMethod,
}

impl RawMethod {
    fn read(self) -> CardRead {
        let (brand, last4, fingerprint) = self
            .card
            .map(|c| (c.brand, c.last4, c.fingerprint))
            .unwrap_or_default();
        CardRead {
            facts: CardFacts {
                method_type: self.kind,
                brand,
                last4,
            },
            fingerprint: fingerprint
                .filter(|f| !f.trim().is_empty())
                .map(SecretString::from),
        }
    }
}

/// Whether a payment was 3-D Secure authenticated (FEE-050), read apart from
/// [`PaymentIntent`] by [`StripePayments::fetch_three_ds`]; anything Stripe did not report as
/// `authenticated` is [`ThreeDs::NotAuthenticated`], never unknown-as-yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreeDs {
    /// The card's bank authenticated the payment (`three_d_secure.result` `authenticated`).
    Authenticated,
    /// Any other result, no 3-D Secure, or nothing readable.
    NotAuthenticated,
}

impl ThreeDs {
    /// FEE-050: Stripe's `three_d_secure.result`, `None` when the charge had none; only
    /// `authenticated` is [`ThreeDs::Authenticated`].
    #[must_use]
    pub fn from_result(result: Option<&str>) -> Self {
        if result == Some("authenticated") {
            Self::Authenticated
        } else {
            Self::NotAuthenticated
        }
    }

    /// FEE-050: reads an intent fetched with `latest_charge` expanded.
    fn of_intent(intent: &serde_json::Value) -> Self {
        Self::from_result(
            intent
                .pointer("/latest_charge/payment_method_details/card/three_d_secure/result")
                .and_then(serde_json::Value::as_str),
        )
    }
}

/// An unconfirmed create's answer, read once; the secret is wrapped at once.
#[derive(serde::Deserialize)]
struct NewIntent {
    id: String,
    status: String,
    client_secret: String,
}

/// A confirm's answer: the [`PaymentIntent`] and, beside it, its client secret and method.
#[derive(serde::Deserialize)]
struct Confirmed {
    #[serde(flatten)]
    intent: PaymentIntent,
    client_secret: Option<String>,
    #[serde(default)]
    payment_method: Option<String>,
}

#[derive(serde::Deserialize)]
struct Created {
    id: String,
}

/// Stripe's largest list page (`limit` 1 to 100).
pub const CHARGE_PAGE_MAX: usize = 100;

/// One succeeded charge as Stripe lists it: IDs and amounts only (FEE-029, FEE-051).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedCharge {
    /// `ch_…`.
    pub id: String,
    /// Its PaymentIntent, `pi_…`, if any.
    pub payment_intent: Option<String>,
    /// Its `metadata[pick_id]`, if any (copied from the PaymentIntent).
    pub pick_id: Option<String>,
    /// The gross amount in cents.
    pub amount: i64,
    /// What Stripe has refunded of it so far, in cents.
    pub amount_refunded: i64,
    /// Its balance transaction, `txn_…`, and that transaction's processing fee in cents.
    pub balance_transaction: Option<(String, i64)>,
    /// Its dispute, `dp_…`, and the disputed amount in cents.
    pub dispute: Option<(String, i64)>,
}

/// A charge ID as Stripe lists it: `ch_…`, or `py_…` for a non-card payment.
fn is_charge_id(id: &str) -> bool {
    is_vendor_id(id, "ch_") || is_vendor_id(id, "py_")
}

/// One page of [`ListedCharge`]s and the cursor of the next, `None` after the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeList {
    /// The page's succeeded charges.
    pub charges: Vec<ListedCharge>,
    /// The `starting_after` of the next page: the last charge Stripe listed, of any status.
    pub next: Option<String>,
}

#[derive(serde::Deserialize)]
struct RawList<T> {
    data: Vec<T>,
    has_more: bool,
}

#[derive(serde::Deserialize)]
struct RawCharge {
    id: String,
    status: String,
    payment_intent: Option<String>,
    amount: i64,
    amount_refunded: i64,
    #[serde(default)]
    disputed: bool,
    #[serde(default)]
    metadata: RawMetadata,
    balance_transaction: Option<RawTransaction>,
}

#[derive(Default, serde::Deserialize)]
struct RawMetadata {
    pick_id: Option<String>,
}

#[derive(serde::Deserialize)]
struct RawTransaction {
    id: String,
    fee: i64,
}

#[derive(serde::Deserialize)]
struct RawDispute {
    status: Option<String>,
    id: String,
    amount: i64,
}

impl RawCharge {
    fn listed(self, dispute: Option<(String, i64)>) -> ListedCharge {
        ListedCharge {
            id: self.id,
            payment_intent: self.payment_intent,
            pick_id: self.metadata.pick_id,
            amount: self.amount,
            amount_refunded: self.amount_refunded,
            balance_transaction: self.balance_transaction.map(|t| (t.id, t.fee)),
            dispute,
        }
    }
}

/// One introduction fee charge: record IDs and the amount only, no card data (FEE-014).
#[derive(Debug, Clone, Copy)]
pub struct Charge<'a> {
    /// The Stripe customer (`cus_…`).
    pub customer: &'a str,
    /// The saved PaymentMethod ID (`pm_…`).
    pub payment_method: &'a str,
    /// The fee in cents, computed on the server (FEE-032).
    pub amount_cents: u32,
    /// The pick's record ID, kept in Stripe metadata.
    pub pick_id: &'a str,
}

/// Moving money through Stripe, for the crates that take payments and refund them. Every create
/// takes an idempotency key (FEE-032, SEC-018).
///
/// [`StripePayments`] is the real client, and has more calls of its own:
///
/// - The Confirm page: [`StripePayments::create_unconfirmed_intent`] makes a pick's one payment
///   without charging it, and [`StripePayments::confirm_payment_intent`] charges it while the
///   business is on the page, with a new key for each try (FEE-014, FEE-016, FEE-047).
/// - Proof for a dispute: [`StripePayments::fetch_three_ds`] says whether the bank checked the
///   cardholder (3-D Secure), as a [`ThreeDs`] value of its own, and
///   [`StripePayments::submit_dispute_evidence`] sends Stripe the evidence (FEE-050, FEE-027).
/// - The nightly check of our ledger: [`StripePayments::list_charge_page`] lists the charges that
///   succeeded, with their processing fee, refunded amount and dispute (FEE-029, FEE-051).
///
/// `payments` puts its own traits (`ReconcileStripe`, `DisputeStripe`) over the last two groups.
pub trait PaymentsAdapter {
    /// Creates a customer for the business record `business_id`; returns `cus_…`.
    fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send;

    /// Creates the one PaymentIntent of a pick (FEE-047), confirmed at once.
    fn create_payment_intent(
        &self,
        idempotency: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send;

    /// Re-fetches a PaymentIntent before release (PICK-022); `id` must be
    /// `pi_…` or the call fails with [`AdapterError::InvalidId`].
    fn fetch_payment_intent(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send;

    /// Refunds the PaymentIntent `pi_…` in full (FEE-026); returns `re_…`.
    fn create_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send;

    /// FEE-026: refunds `pi_…` in full and returns the Refund with Stripe's
    /// status. [`StripePayments`] posts it and reads the answer; the provided body, kept only for
    /// the test fakes that still implement `create_refund` alone, reports `create_refund`'s
    /// `re_…` as `succeeded`, with no amount or currency, since a fake that knows only the ID
    /// can't say more.
    fn send_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> impl Future<Output = Result<StripeRefund, AdapterError>> + Send {
        let sent = self.create_refund(idempotency, payment_intent);
        let asked = payment_intent.to_owned();
        async move {
            Ok(StripeRefund {
                id: sent.await?,
                status: "succeeded".to_owned(),
                amount: None,
                currency: None,
                payment_intent: Some(asked),
            })
        }
    }

    /// Refund the pick's charge. The real client can recover a full refund whose answer was lost.
    /// Older test adapters keep their scripted refund behavior.
    fn send_pick_refund(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        _expected: (&str, i64),
    ) -> impl Future<Output = Result<StripeRefund, AdapterError>> + Send {
        self.send_refund(idempotency, intent)
    }

    /// FEE-026: re-reads the Refund `re_…` with Stripe's status now. The provided body
    /// asks nothing and answers [`AdapterError::NotSent`], so a refund it cannot read stays where
    /// it stands; [`StripePayments`] reads it from Stripe.
    fn read_refund(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<StripeRefund, AdapterError>> + Send {
        let _ = id;
        std::future::ready(Err(AdapterError::NotSent))
    }
}

/// The one HTTP Stripe client.
#[derive(Debug, Clone)]
pub struct StripePayments {
    http: VendorHttp,
}

impl StripePayments {
    /// A client for `base_url` (already checked by `check_base_url`) and `key`.
    ///
    /// # Errors
    ///
    /// [`AdapterError::BadConfig`] for an unusable base URL.
    pub fn new(base_url: &str, key: SecretString) -> Result<Self, AdapterError> {
        let http = VendorHttp::new(base_url, Auth::Bearer(Arc::new(key)))?;
        Ok(Self { http })
    }

    async fn post<T: serde::de::DeserializeOwned>(
        &self,
        kind: &str,
        form: &[(&str, &str)],
        key: &IdempotencyKey,
    ) -> Result<T, AdapterError> {
        let request = self.http.request(Method::POST, &["v1", kind], Some(key));
        self.http.json(request.form(form)).await
    }

    /// FEE-047, FEE-036: creates the pick's one PaymentIntent for `amount_cents` on
    /// `customer` with `metadata[pick_id]`, `confirm=false`, so nothing is charged until a press
    /// confirms it, and `card` as the only method type (FEE-014). The caller derives `idempotency` from the pick (`pick-<id>-intent`).
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for a customer that is not `cus_…` (nothing sent); the HTTP
    /// errors; [`AdapterError::Decode`] for an answer with no `client_secret`.
    pub async fn create_unconfirmed_intent(
        &self,
        idempotency: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> Result<UnconfirmedIntent, AdapterError> {
        if !is_vendor_id(customer, "cus_") {
            return Err(AdapterError::InvalidId);
        }
        let amount = amount_cents.to_string();
        let form = [
            ("amount", amount.as_str()),
            ("currency", "usd"),
            ("customer", customer),
            ("confirm", "false"),
            ("metadata[pick_id]", pick_id),
            ("payment_method_types[]", "card"),
        ];
        let made: NewIntent = self.post("payment_intents", &form, idempotency).await?;
        Ok(UnconfirmedIntent {
            id: made.id,
            status: made.status,
            client_secret: SecretString::from(made.client_secret),
        })
    }

    /// FEE-050, FEE-027: whether the PaymentIntent `pi_…` was paid with 3-D Secure, read
    /// from `GET /v1/payment_intents/{id}?expand[]=latest_charge`. Only a
    /// `latest_charge.payment_method_details.card.three_d_secure.result` of `authenticated` is
    /// [`ThreeDs::Authenticated`]; every other result, no `three_d_secure`, a missing or
    /// unexpanded `latest_charge` and a card-less method are [`ThreeDs::NotAuthenticated`].
    /// Nothing else of the answer (card data included) is kept.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for an ID not `pi_…` (nothing sent); the HTTP errors.
    pub async fn fetch_three_ds(&self, id: &str) -> Result<ThreeDs, AdapterError> {
        if !is_vendor_id(id, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let path = ["v1", "payment_intents", id];
        let answer: serde_json::Value = self
            .get_query(&path, &[("expand[]", "latest_charge")])
            .await?;
        Ok(ThreeDs::of_intent(&answer))
    }

    /// A GET of `path` with `query` appended (the client has no query feature).
    pub(crate) async fn get_query<T: serde::de::DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, AdapterError> {
        let (client, request) = self.http.request(Method::GET, path, None).build_split();
        let mut request = request.map_err(|_| AdapterError::NotSent)?;
        request.url_mut().query_pairs_mut().extend_pairs(query);
        self.http
            .json(reqwest::RequestBuilder::from_parts(client, request))
            .await
    }

    /// FEE-029, FEE-051: one page of the charges created at or after `created_gte`
    /// (Unix seconds; an earlier time reads from 0), newest first as Stripe lists them, at most
    /// `limit` (1 to [`CHARGE_PAGE_MAX`]) after the cursor `starting_after` (`ch_…` or `py_…`), from
    /// `GET /v1/charges` with `expand[]=data.balance_transaction`. Only `succeeded` charges are
    /// kept; each `disputed` one has its dispute read from `GET /v1/disputes?charge=`, because a
    /// Charge names no dispute. Nothing but IDs and amounts is kept (no card data, FEE-014).
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for a cursor not `ch_…` or `py_…` (nothing sent); the HTTP errors;
    /// [`AdapterError::Decode`] for an answer that is not a charge list.
    pub async fn list_charge_page(
        &self,
        created_gte: i64,
        starting_after: Option<&str>,
        limit: usize,
    ) -> Result<ChargeList, AdapterError> {
        if starting_after.is_some_and(|c| !is_charge_id(c)) {
            return Err(AdapterError::InvalidId);
        }
        let (since, limit) = (
            created_gte.max(0).to_string(),
            limit.clamp(1, CHARGE_PAGE_MAX).to_string(),
        );
        let mut query = vec![
            ("created[gte]", since.as_str()),
            ("limit", limit.as_str()),
            ("expand[]", "data.balance_transaction"),
        ];
        query.extend(starting_after.map(|c| ("starting_after", c)));
        let page: RawList<RawCharge> = self.get_query(&["v1", "charges"], &query).await?;
        let next = page
            .has_more
            .then(|| page.data.last().map(|c| c.id.clone()))
            .flatten();
        let mut charges = Vec::with_capacity(page.data.len());
        for raw in page.data.into_iter().filter(|c| c.status == "succeeded") {
            charges.push(self.listed(raw).await?);
        }
        Ok(ChargeList { charges, next })
    }

    /// FEE-029, FEE-051: one charge as Stripe holds it now, by
    /// `GET /v1/charges/{id}` with `expand[]=balance_transaction`, read as
    /// [`list_charge_page`](Self::list_charge_page) reads a listed one; `None` when Stripe
    /// answers 404 or the charge has not succeeded (the list keeps only succeeded charges).
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for an ID not `ch_…` or `py_…` (nothing sent); the other
    /// HTTP errors; [`AdapterError::Decode`] for an answer that is not a charge.
    pub async fn fetch_charge(&self, id: &str) -> Result<Option<ListedCharge>, AdapterError> {
        if !is_charge_id(id) {
            return Err(AdapterError::InvalidId);
        }
        let query = [("expand[]", "balance_transaction")];
        let raw: RawCharge = match self.get_query(&["v1", "charges", id], &query).await {
            Err(AdapterError::Vendor { status: 404, .. }) => return Ok(None),
            other => other?,
        };
        if raw.status != "succeeded" {
            return Ok(None);
        }
        self.listed(raw).await.map(Some)
    }

    /// A succeeded raw charge as a [`ListedCharge`], its dispute read when it is `disputed`.
    async fn listed(&self, raw: RawCharge) -> Result<ListedCharge, AdapterError> {
        let dispute = if raw.disputed {
            self.dispute_of(&raw.id).await?
        } else {
            None
        };
        Ok(raw.listed(dispute))
    }

    /// The first chargeback Stripe lists for charge `id`, as its ID and amount (FEE-027).
    async fn dispute_of(&self, id: &str) -> Result<Option<(String, i64)>, AdapterError> {
        let query = [("charge", id), ("limit", "100")];
        let list: RawList<RawDispute> = self.get_query(&["v1", "disputes"], &query).await?;
        let chargeback = list.data.into_iter().find(|d| {
            !matches!(
                d.status.as_deref(),
                Some("warning_needs_response" | "warning_under_review" | "warning_closed")
            )
        });
        if chargeback.is_none() && list.has_more {
            return Err(AdapterError::Decode);
        }
        Ok(chargeback.map(|d| (d.id, d.amount)))
    }

    /// FEE-027, FEE-050: sends `evidence` (its `evidence[…]` fields; any other field is
    /// dropped) as the evidence of `dispute` (`dp_…`) with `submit=true` by
    /// `POST /v1/disputes/{id}` under `idempotency`, so a repeat of the key submits once.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for a dispute not `dp_…` (nothing sent); the HTTP errors.
    pub async fn submit_dispute_evidence(
        &self,
        idempotency: &IdempotencyKey,
        dispute: &str,
        evidence: &[(&str, String)],
    ) -> Result<(), AdapterError> {
        if !is_vendor_id(dispute, "dp_") {
            return Err(AdapterError::InvalidId);
        }
        let mut form: Vec<(&str, &str)> = evidence
            .iter()
            .filter(|(k, _)| k.starts_with("evidence["))
            .map(|(k, v)| (*k, v.as_str()))
            .collect();
        form.push(("submit", "true"));
        let path = ["v1", "disputes", dispute];
        let request = self.http.request(Method::POST, &path, Some(idempotency));
        let _: Created = self.http.json(request.form(&form)).await?;
        Ok(())
    }

    /// FEE-014, FEE-016: confirms `intent` on-session with `payment_method` under one
    /// attempt's key (`pick-<id>-try<n>`); a repeat of the key gets Stripe's first answer, and
    /// nothing here retries. A decline is Stripe's 402, returned as [`AdapterError::Vendor`].
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for an intent not `pi_…` or a card not `pm_…` (nothing sent);
    /// the HTTP errors; [`AdapterError::Decode`] for an answer missing a [`PaymentIntent`] field.
    pub async fn confirm_payment_intent(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> Result<ConfirmedIntent, AdapterError> {
        let form = [("payment_method", payment_method)];
        self.confirm_with(idempotency, intent, &form).await
    }

    /// FEE-048, FEE-014: [`Self::confirm_payment_intent`] with
    /// `setup_future_usage=off_session`, for a card the business saves on the Confirm page; the
    /// charge itself stays on-session. The answer's `payment_method` is the card to store.
    ///
    /// # Errors
    /// As [`Self::confirm_payment_intent`].
    pub async fn confirm_payment_intent_saving(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> Result<ConfirmedIntent, AdapterError> {
        let form = [
            ("payment_method", payment_method),
            ("setup_future_usage", "off_session"),
        ];
        self.confirm_with(idempotency, intent, &form).await
    }

    /// The confirm of `intent` with `form` (its first field the `payment_method`).
    async fn confirm_with(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        form: &[(&str, &str)],
    ) -> Result<ConfirmedIntent, AdapterError> {
        let card = form.first().map_or("", |(_, v)| *v);
        if !is_vendor_id(intent, "pi_") || !is_vendor_id(card, "pm_") {
            return Err(AdapterError::InvalidId);
        }
        let path = ["v1", "payment_intents", intent, "confirm"];
        let request = self.http.request(Method::POST, &path, Some(idempotency));
        let answer: Confirmed = self.http.json(request.form(form)).await?;
        let approval = answer.intent.status == "requires_action";
        Ok(ConfirmedIntent {
            client_secret: answer
                .client_secret
                .filter(|_| approval)
                .map(SecretString::from),
            intent: answer.intent,
            payment_method: answer.payment_method,
        })
    }

    /// FEE-014: the type, brand and last four Stripe reports for `id`: a charge
    /// (`ch_…` or `py_…`, its `payment_method_details` from `GET /v1/charges/{id}`) or a payment
    /// method (`pm_…`, `GET /v1/payment_methods/{id}`). Nothing else of the answer is kept.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for any other ID (nothing sent); the HTTP errors;
    /// [`AdapterError::Decode`] for an answer without a method type.
    pub async fn fetch_card_facts(&self, id: &str) -> Result<CardFacts, AdapterError> {
        Ok(self.fetch_card_read(id).await?.facts)
    }

    /// FEE-011, FEE-014: [`Self::fetch_card_facts`]'s one read, with Stripe's
    /// `card.fingerprint` beside the facts (a secret, never logged; `None` when Stripe gave none).
    ///
    /// # Errors
    /// As [`Self::fetch_card_facts`].
    pub async fn fetch_card_read(&self, id: &str) -> Result<CardRead, AdapterError> {
        if is_vendor_id(id, "pm_") {
            let request = self
                .http
                .request(Method::GET, &["v1", "payment_methods", id], None);
            let method: RawMethod = self.http.json(request).await?;
            return Ok(method.read());
        }
        if !is_charge_id(id) {
            return Err(AdapterError::InvalidId);
        }
        let request = self.http.request(Method::GET, &["v1", "charges", id], None);
        let charge: RawChargeMethod = self.http.json(request).await?;
        Ok(charge.payment_method_details.read())
    }

    /// FEE-048, FEE-036: creates and confirms a $0 Confirm's SetupIntent from `form`
    /// (`payments::api::SetupIntentRequest::form`: customer, `usage=off_session`, cards only) with
    /// `payment_method`, by `POST /v1/setup_intents` under `idempotency`; charges nothing.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for a card not `pm_…` (nothing sent); the HTTP errors.
    pub async fn set_up_card(
        &self,
        idempotency: &IdempotencyKey,
        form: &[(&str, &str)],
        payment_method: &str,
    ) -> Result<SetUpIntent, AdapterError> {
        if !is_vendor_id(payment_method, "pm_") {
            return Err(AdapterError::InvalidId);
        }
        let mut fields = form.to_vec();
        fields.extend([("payment_method", payment_method), ("confirm", "true")]);
        self.post("setup_intents", &fields, idempotency).await
    }
}

impl PaymentsAdapter for StripePayments {
    async fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        let form = [("metadata[business_id]", business_id)];
        let created: Created = self.post("customers", &form, idempotency).await?;
        Ok(created.id)
    }

    async fn create_payment_intent(
        &self,
        idempotency: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        if !is_vendor_id(charge.customer, "cus_") || !is_vendor_id(charge.payment_method, "pm_") {
            return Err(AdapterError::InvalidId);
        }
        let amount = charge.amount_cents.to_string();
        let form = [
            ("amount", amount.as_str()),
            ("currency", "usd"),
            ("customer", charge.customer),
            ("payment_method", charge.payment_method),
            ("confirm", "true"),
            ("metadata[pick_id]", charge.pick_id),
        ];
        self.post("payment_intents", &form, idempotency).await
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        if !is_vendor_id(id, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let request = self
            .http
            .request(Method::GET, &["v1", "payment_intents", id], None);
        self.http.json(request).await
    }

    async fn create_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> Result<String, AdapterError> {
        if !is_vendor_id(payment_intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let form = [("payment_intent", payment_intent)];
        let created: Created = self.post("refunds", &form, idempotency).await?;
        Ok(created.id)
    }

    async fn send_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> Result<StripeRefund, AdapterError> {
        if !is_vendor_id(payment_intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let form = [("payment_intent", payment_intent)];
        self.post("refunds", &form, idempotency).await
    }

    async fn send_pick_refund(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        expected: (&str, i64),
    ) -> Result<StripeRefund, AdapterError> {
        refund_recovery::send(self, idempotency, intent, expected).await
    }

    async fn read_refund(&self, id: &str) -> Result<StripeRefund, AdapterError> {
        if !is_vendor_id(id, "re_") {
            return Err(AdapterError::InvalidId);
        }
        let request = self.http.request(Method::GET, &["v1", "refunds", id], None);
        self.http.json(request).await
    }
}

/// FEE-027: the submission facts of a Stripe dispute, without its evidence or contact data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceState {
    /// Stripe is awaiting a response and has no previous submission.
    Open,
    /// Stripe has at least one recorded submission.
    Submitted,
    /// No response is currently requested and none was submitted.
    Closed,
}

#[derive(serde::Deserialize)]
struct EvidenceStatus {
    id: String,
    payment_intent: Option<String>,
    status: String,
    evidence_details: SubmissionCount,
}

#[derive(serde::Deserialize)]
struct SubmissionCount {
    submission_count: u32,
}

impl StripePayments {
    /// FEE-050: check the exact dispute on this intent before submitting or retrying.
    /// Draft evidence alone does not establish a submission.
    ///
    /// # Errors
    /// An invalid ID, failed request, missing matching dispute or unrecognized status.
    pub async fn dispute_evidence_state(
        &self,
        dispute: &str,
        intent: &str,
    ) -> Result<EvidenceState, AdapterError> {
        if !is_vendor_id(dispute, "dp_") || !is_vendor_id(intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let query = [("payment_intent", intent), ("limit", "100")];
        let list: RawList<EvidenceStatus> = self.get_query(&["v1", "disputes"], &query).await?;
        let row = list
            .data
            .into_iter()
            .find(|d| d.id == dispute && d.payment_intent.as_deref() == Some(intent))
            .ok_or(AdapterError::Decode)?;
        if row.evidence_details.submission_count > 0 {
            return Ok(EvidenceState::Submitted);
        }
        match row.status.as_str() {
            "needs_response" | "warning_needs_response" => Ok(EvidenceState::Open),
            "lost" | "won" | "warning_closed" | "prevented" => Ok(EvidenceState::Closed),
            _ => Err(AdapterError::Decode),
        }
    }
}

#[cfg(test)]
mod tests {
    //! The two Confirm-page calls against a one-request scripted vendor that records the
    //! request (FEE-014); fake data only.

    mod reconciliation;

    use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use secrecy::{ExposeSecret, SecretString};

    use super::{Charge, ChargeList, PaymentIntent, PaymentsAdapter, StripePayments, ThreeDs};
    use crate::base::{AdapterError, IdempotencyKey};

    /// Stops the one-request vendor thread and joins it when the test ends.
    struct ScriptedGuard {
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl ScriptedGuard {
        /// Signals shutdown and joins the worker if it ends within `limit`.
        fn finish_within(&mut self, limit: Duration) -> bool {
            self.stop.store(true, Ordering::SeqCst);
            let started = Instant::now();
            while started.elapsed() < limit && !self.worker_finished() {
                thread::sleep(Duration::from_millis(5));
            }
            self.worker_finished() && self.join_worker()
        }

        fn worker_finished(&self) -> bool {
            self.worker.as_ref().is_none_or(JoinHandle::is_finished)
        }

        fn join_worker(&mut self) -> bool {
            match self.worker.take() {
                Some(worker) => worker.join().is_ok(),
                None => true,
            }
        }
    }

    impl Drop for ScriptedGuard {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = self.join_worker();
        }
    }

    /// A client for a vendor that answers one request with `answer` and hands back the request
    /// line, headers and body it received. Hold the guard until the test ends so a no-request
    /// path still stops the worker.
    fn scripted(answer: &'static str) -> (StripePayments, Receiver<String>, ScriptedGuard) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let port = listener.local_addr().expect("address").port();
        let (send, got) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::spawn(move || serve_one(listener, answer, send, &worker_stop));
        let base = format!("http://127.0.0.1:{port}/stripe");
        let stripe =
            StripePayments::new(&base, SecretString::from("sk_test_fake")).expect("client");
        (
            stripe,
            got,
            ScriptedGuard {
                stop,
                worker: Some(worker),
            },
        )
    }

    /// Answers one request, or exits when `stop` is set before a client connects.
    fn serve_one(
        listener: TcpListener,
        answer: &'static str,
        send: Sender<String>,
        stop: &AtomicBool,
    ) {
        let Some(stream) = accept_until_stop(&listener, stop) else {
            return;
        };
        stream.set_nonblocking(false).expect("blocking");
        let mut reader = BufReader::new(stream);
        let request = read_request(&mut reader);
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{answer}",
            answer.len()
        );
        let _ = reader.into_inner().write_all(reply.as_bytes());
        let _ = send.send(request);
    }

    /// Waits for one connection, polling so a shutdown flag can interrupt accept.
    fn accept_until_stop(listener: &TcpListener, stop: &AtomicBool) -> Option<TcpStream> {
        loop {
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            match listener.accept() {
                Ok((stream, _)) => return Some(stream),
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(err) if err.kind() == ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
    }

    /// One request's line, headers and body (read up to its `Content-Length`).
    fn read_request(reader: &mut BufReader<TcpStream>) -> String {
        let (mut head, mut line) = (String::new(), String::new());
        while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
            head.push_str(&line);
            line.clear();
        }
        let length = head
            .lines()
            .find_map(|h| {
                h.to_ascii_lowercase()
                    .strip_prefix("content-length:")?
                    .trim()
                    .parse()
                    .ok()
            })
            .unwrap_or(0);
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("body");
        head + &String::from_utf8_lossy(&body)
    }

    fn key(label: &str) -> IdempotencyKey {
        IdempotencyKey::derive(&SecretString::from("fake-id-secret"), "t260", &[label])
    }

    const MADE: &str =
        r#"{"id":"pi_fake1","status":"requires_payment_method","client_secret":"fake-cs"}"#;

    /// FEE-014: the unconfirmed create posts `confirm=false` and `card` as the only
    /// method type, and wraps the secret.
    #[tokio::test]
    async fn the_unconfirmed_intent_asks_for_cards_only() {
        let (stripe, got, _hold) = scripted(MADE);
        let made = stripe
            .create_unconfirmed_intent(&key("pick-fake-1-intent"), "cus_fake1", 7500, "pick-fake-1")
            .await
            .expect("made");
        assert_eq!(made.client_secret.expose_secret(), "fake-cs");
        let request = got.recv().expect("request");
        assert!(
            request.starts_with("POST /stripe/v1/payment_intents "),
            "{request}"
        );
        assert!(request.contains("confirm=false"), "{request}");
        assert!(
            request.contains("payment_method_types%5B%5D=card"),
            "{request}"
        );
    }

    /// An unconfirmed create's answer without a `client_secret` is [`AdapterError::Decode`].
    #[tokio::test]
    async fn an_intent_without_a_client_secret_is_a_decode_error() {
        let (stripe, _got, _hold) =
            scripted(r#"{"id":"pi_fake1","status":"requires_payment_method"}"#);
        let made = stripe
            .create_unconfirmed_intent(&key("pick-fake-1-intent"), "cus_fake1", 7500, "pick-fake-1")
            .await;
        assert!(matches!(made, Err(AdapterError::Decode)));
    }

    /// SEC-032: a card that is not `pm_…` is refused before any request.
    #[tokio::test]
    async fn a_card_not_pm_is_refused_unsent() {
        let stripe = StripePayments::new(
            "http://127.0.0.1:9/stripe",
            SecretString::from("sk_test_fake"),
        )
        .expect("client");
        for card in ["", "pm_", "card_fake1", "pm_a.b"] {
            let got = stripe
                .confirm_payment_intent(&key("pick-fake-1-try1"), "pi_fake1", card)
                .await;
            assert!(matches!(got, Err(AdapterError::InvalidId)), "{card:?}");
        }
    }

    /// FEE-014: the confirm hands back the secret only for `requires_action`.
    #[tokio::test]
    async fn the_secret_is_dropped_unless_the_bank_must_approve() {
        let answer = r#"{"id":"pi_fake1","status":"succeeded","amount":7500,"currency":"usd","customer":"cus_fake1","metadata":{"pick_id":"pick-fake-1"},"client_secret":"fake-cs"}"#;
        let (stripe, got, _hold) = scripted(answer);
        let paid = stripe
            .confirm_payment_intent(&key("pick-fake-1-try1"), "pi_fake1", "pm_card_visa")
            .await
            .expect("paid");
        assert_eq!(paid.intent.status, "succeeded");
        assert!(paid.client_secret.is_none());
        let request = got.recv().expect("request");
        assert!(request.starts_with("POST /stripe/v1/payment_intents/pi_fake1/confirm "));
        assert!(request.contains("payment_method=pm_card_visa"), "{request}");
    }

    /// FEE-050: only `authenticated` is authenticated; every other result, no 3-D Secure,
    /// a missing or unexpanded `latest_charge` and a card-less method are not.
    #[test]
    fn only_an_authenticated_result_reads_as_authenticated() {
        let charge = |card: &str| {
            format!(r#"{{"latest_charge":{{"payment_method_details":{{"card":{card}}}}}}}"#)
        };
        let result = |r: &str| charge(&format!(r#"{{"three_d_secure":{{"result":"{r}"}}}}"#));
        assert_eq!(read(&result("authenticated")), ThreeDs::Authenticated);
        let others = [
            "attempt_acknowledged",
            "exempted",
            "failed",
            "not_supported",
            "processing_error",
        ];
        let mut not = others.map(result).to_vec();
        not.extend([
            charge(r#"{"three_d_secure":null}"#),
            charge("{}"),
            r#"{"latest_charge":"ch_fake1"}"#.to_owned(),
            r#"{"latest_charge":null}"#.to_owned(),
            "{}".to_owned(),
            r#"{"latest_charge":{"payment_method_details":{"type":"us_bank_account"}}}"#.to_owned(),
        ]);
        for body in not {
            assert_eq!(read(&body), ThreeDs::NotAuthenticated, "{body}");
        }
    }

    fn read(body: &str) -> ThreeDs {
        ThreeDs::of_intent(&serde_json::from_str(body).expect("json"))
    }

    /// FEE-050: the read asks `expand[]=latest_charge` on a GET with no key, and refuses
    /// an ID not `pi_…` unsent.
    #[tokio::test]
    async fn the_three_ds_read_expands_the_latest_charge() {
        let answer = r#"{"id":"pi_fake1","latest_charge":{"payment_method_details":{"card":{"three_d_secure":{"result":"authenticated"}}}}}"#;
        let (stripe, got, _hold) = scripted(answer);
        let read = stripe.fetch_three_ds("pi_fake1").await.expect("read");
        assert_eq!(read, ThreeDs::Authenticated);
        let request = got.recv().expect("request");
        assert!(
            request
                .starts_with("GET /stripe/v1/payment_intents/pi_fake1?expand%5B%5D=latest_charge "),
            "{request}"
        );
        assert!(!request.to_ascii_lowercase().contains("idempotency-key"));
        let refused = stripe.fetch_three_ds("ch_fake1").await;
        assert!(matches!(refused, Err(AdapterError::InvalidId)));
    }

    /// TD-FEE-61 (FEE-029, FEE-051): the page read sends the filter, limit, cursor and expand,
    /// keeps only succeeded charges with their fee and refund, and takes the next cursor from
    /// the last charge listed.
    #[tokio::test]
    async fn td_fee_61_the_charge_page_keeps_succeeded_charges_and_the_cursor() {
        let answer = r#"{"object":"list","has_more":true,"data":[
            {"id":"ch_fake1","status":"succeeded","payment_intent":"pi_fake1","amount":7500,
             "amount_refunded":0,"disputed":false,"metadata":{"pick_id":"pick-fake-1"},
             "balance_transaction":{"id":"txn_fake1","fee":248}},
            {"id":"ch_fake2","status":"failed","payment_intent":"pi_fake2","amount":2500,
             "amount_refunded":0,"balance_transaction":null}]}"#;
        let (stripe, got, _hold) = scripted(answer);
        let page = stripe
            .list_charge_page(-5, Some("ch_fake0"), 500)
            .await
            .expect("page");
        let request = got.recv().expect("request");
        assert!(
            request.starts_with(
                "GET /stripe/v1/charges?created%5Bgte%5D=0&limit=100\
                 &expand%5B%5D=data.balance_transaction&starting_after=ch_fake0 "
            ),
            "{request}"
        );
        assert_eq!(page.next.as_deref(), Some("ch_fake2"));
        assert_eq!(page.charges.len(), 1);
        let charge = &page.charges[0];
        assert_eq!(
            (
                charge.pick_id.as_deref(),
                charge.amount,
                charge.amount_refunded
            ),
            (Some("pick-fake-1"), 7500, 0)
        );
        assert_eq!(charge.balance_transaction, Some(("txn_fake1".into(), 248)));
        assert_eq!(charge.dispute, None);
        let refused = stripe.list_charge_page(0, Some("pi_fake1"), 10).await;
        assert!(matches!(refused, Err(AdapterError::InvalidId)));
    }

    /// A `py_…` last item is a cursor like a `ch_…` one, so the next page is read.
    #[tokio::test]
    async fn a_py_cursor_is_sent_as_the_next_page() {
        let (stripe, got, _hold) = scripted(r#"{"object":"list","has_more":false,"data":[]}"#);
        let page = stripe
            .list_charge_page(0, Some("py_fake1"), 10)
            .await
            .expect("page");
        let request = got.recv().expect("request");
        assert!(request.contains("&starting_after=py_fake1 "), "{request}");
        assert_eq!(
            page,
            ChargeList {
                charges: vec![],
                next: None
            }
        );
    }

    /// FEE-029: the one-charge read retrieves by ID with the transaction expanded;
    /// a charge that has not succeeded is none, and a non-charge ID is refused unsent.
    #[tokio::test]
    async fn the_charge_read_expands_the_transaction_and_keeps_only_succeeded() {
        let (stripe, got, _hold) = scripted(
            r#"{"id":"ch_fake3","status":"failed","payment_intent":"pi_fake3","amount":2500,
                "amount_refunded":0,"balance_transaction":null}"#,
        );
        assert_eq!(stripe.fetch_charge("ch_fake3").await.expect("read"), None);
        let request = got.recv().expect("request");
        assert!(
            request
                .starts_with("GET /stripe/v1/charges/ch_fake3?expand%5B%5D=balance_transaction "),
            "{request}"
        );
        let refused = stripe.fetch_charge("pi_fake3").await;
        assert!(matches!(refused, Err(AdapterError::InvalidId)));
    }

    /// Only a matching dispute on the expected intent can authorize another POST.
    #[tokio::test]
    async fn evidence_state_checks_the_dispute_and_intent_before_the_count() {
        use super::EvidenceState;

        let list = r#"{"has_more":false,"data":[
            {"id":"dp_other","payment_intent":"pi_test","status":"under_review",
             "evidence_details":{"submission_count":1}},
            {"id":"dp_test","payment_intent":"pi_test","status":"needs_response",
             "evidence_details":{"has_evidence":true,"submission_count":0}},
            {"id":"dp_closed","payment_intent":"pi_test","status":"lost",
             "evidence_details":{"submission_count":0}}]}"#;
        for (id, intent, expected) in [
            ("dp_test", "pi_test", Ok(EvidenceState::Open)),
            ("dp_other", "pi_test", Ok(EvidenceState::Submitted)),
            ("dp_closed", "pi_test", Ok(EvidenceState::Closed)),
            ("dp_test", "pi_other", Err(AdapterError::Decode)),
            ("dp_missing", "pi_test", Err(AdapterError::Decode)),
        ] {
            let (stripe, got, _hold) = scripted(list);
            assert_eq!(stripe.dispute_evidence_state(id, intent).await, expected);
            let request = got.recv().expect("status read");
            assert!(request.starts_with("GET /stripe/v1/disputes?"));
            assert!(request.contains(&format!("payment_intent={intent}")));
        }
    }

    /// TD-FEE-61 (FEE-027): the evidence submit posts only the evidence fields and
    /// `submit=true` under the key.
    #[tokio::test]
    async fn td_fee_61_the_evidence_submit_posts_submit_true_with_the_key() {
        let (stripe, got, _hold) = scripted(r#"{"id":"dp_fake1","status":"under_review"}"#);
        let form = [
            ("evidence[uncategorized_text]", "fake record".to_owned()),
            ("submit", "false".to_owned()),
            ("metadata[x]", "dropped".to_owned()),
        ];
        stripe
            .submit_dispute_evidence(&key("dp-fake1"), "dp_fake1", &form)
            .await
            .expect("submitted");
        let request = got.recv().expect("request");
        assert!(
            request.starts_with("POST /stripe/v1/disputes/dp_fake1 "),
            "{request}"
        );
        assert!(request.to_ascii_lowercase().contains("idempotency-key:"));
        assert!(
            request.ends_with("evidence%5Buncategorized_text%5D=fake+record&submit=true"),
            "{request}"
        );
        let refused = stripe
            .submit_dispute_evidence(&key("x"), "ch_fake1", &form)
            .await;
        assert!(matches!(refused, Err(AdapterError::InvalidId)));
    }

    /// A stand-in shaped PaymentIntent body, `latest_charge` given as raw JSON or left out.
    fn intent_body(status: &str, latest_charge: Option<&str>) -> String {
        let charge = latest_charge.map_or(String::new(), |c| format!(r#","latest_charge":{c}"#));
        format!(
            r#"{{"id":"pi_fake66","object":"payment_intent","status":"{status}","amount":7500,"currency":"usd","customer":"cus_fake66","metadata":{{"pick_id":"pick-fake-66"}}{charge}}}"#
        )
    }

    /// TD-FEE-66 (FEE-042, SEC-030): a succeeded intent decodes with its `ch_` charge
    /// ID; Stripe's `null` on an unpaid intent and a body without the field decode to `None`.
    #[test]
    fn td_fee_66_the_intent_decodes_its_latest_charge() {
        let decode = |body: String| serde_json::from_str::<PaymentIntent>(&body).expect("decodes");
        let paid = decode(intent_body("succeeded", Some(r#""ch_fake66""#)));
        assert_eq!(paid.latest_charge.as_deref(), Some("ch_fake66"));
        let unpaid = decode(intent_body("requires_payment_method", Some("null")));
        assert_eq!(unpaid.latest_charge, None);
        let without = decode(intent_body("requires_payment_method", None));
        assert_eq!(without.latest_charge, None);
        assert_eq!(without.id, "pi_fake66");
    }

    /// TD-SEC-70 (FEE-048, FEE-014): the saving confirm posts
    /// `setup_future_usage=off_session` and hands back the answer's `pm_…`, which `Debug` hides.
    #[tokio::test]
    async fn td_sec_70_the_saving_confirm_asks_for_off_session_use() {
        let answer = r#"{"id":"pi_fake1","status":"succeeded","amount":7500,"currency":"usd","customer":"cus_fake1","metadata":{"pick_id":"pick-fake-1"},"payment_method":"pm_fake_answered","latest_charge":"ch_fake1"}"#;
        let (stripe, got, _hold) = scripted(answer);
        let paid = stripe
            .confirm_payment_intent_saving(&key("pick-fake-1-try1"), "pi_fake1", "pm_card_visa")
            .await
            .expect("paid");
        assert_eq!(paid.payment_method.as_deref(), Some("pm_fake_answered"));
        assert!(!format!("{paid:?}").contains("pm_fake_answered"));
        let request = got.recv().expect("request");
        assert!(
            request.contains("setup_future_usage=off_session"),
            "{request}"
        );
        assert!(request.contains("payment_method=pm_card_visa"), "{request}");
    }

    /// TD-SEC-70 (FEE-014): a charge's card facts come from its `payment_method_details`.
    #[tokio::test]
    async fn td_sec_70_the_charge_read_gives_type_brand_and_last_four() {
        let answer = r#"{"id":"ch_fake1","object":"charge","payment_method_details":{"type":"card","card":{"brand":"visa","last4":"4242"}}}"#;
        let (stripe, got, _hold) = scripted(answer);
        let facts = stripe.fetch_card_facts("ch_fake1").await.expect("facts");
        assert_eq!(
            (
                facts.method_type.as_str(),
                facts.brand.as_str(),
                facts.last4.as_str()
            ),
            ("card", "visa", "4242")
        );
        let request = got.recv().expect("request");
        assert!(
            request.starts_with("GET /stripe/v1/charges/ch_fake1 "),
            "{request}"
        );
    }

    /// TD-FEE-08 (FEE-011): the read keeps Stripe's card fingerprint, secret in `Debug`;
    /// a blank or missing one is `None`.
    #[tokio::test]
    async fn td_fee_08_the_card_read_keeps_the_fingerprint_secret() {
        let answer = r#"{"id":"pm_fake7","type":"card","card":{"brand":"visa","last4":"4242","fingerprint":"fakeFp929"}}"#;
        let (stripe, _got, _hold) = scripted(answer);
        let read = stripe.fetch_card_read("pm_fake7").await.expect("read");
        let fingerprint = read.fingerprint.as_ref().expect("fingerprint");
        assert_eq!(
            secrecy::ExposeSecret::expose_secret(fingerprint),
            "fakeFp929"
        );
        assert!(!format!("{read:?}").contains("fakeFp929"));
        let blank = r#"{"id":"pm_fake8","type":"card","card":{"brand":"visa","last4":"4242","fingerprint":" "}}"#;
        let (stripe, _got, _hold) = scripted(blank);
        let read = stripe.fetch_card_read("pm_fake8").await.expect("read");
        assert!(read.fingerprint.is_none());
        let (stripe, _got, _hold) = scripted(r#"{"id":"pm_fake9","type":"us_bank_account"}"#);
        let read = stripe.fetch_card_read("pm_fake9").await.expect("read");
        assert!(read.fingerprint.is_none());
    }

    /// TD-SEC-70 (FEE-014): a bank debit reads as its own type with no brand or last four.
    #[tokio::test]
    async fn td_sec_70_a_non_card_method_has_no_card_facts() {
        let (stripe, got, _hold) = scripted(r#"{"id":"pm_fake2","type":"us_bank_account"}"#);
        let facts = stripe.fetch_card_facts("pm_fake2").await.expect("facts");
        assert_eq!(facts.method_type, "us_bank_account");
        assert_eq!((facts.brand.as_str(), facts.last4.as_str()), ("", ""));
        let request = got.recv().expect("request");
        assert!(
            request.starts_with("GET /stripe/v1/payment_methods/pm_fake2 "),
            "{request}"
        );
        let refused = stripe.fetch_card_facts("pi_fake2").await;
        assert!(matches!(refused, Err(AdapterError::InvalidId)));
    }

    /// TD-SEC-70 (FEE-048): the $0 save creates and confirms an off-session SetupIntent.
    #[tokio::test]
    async fn td_sec_70_the_zero_save_posts_an_off_session_setup_intent() {
        let answer = r#"{"id":"seti_fake1","status":"succeeded","payment_method":"pm_fake3"}"#;
        let (stripe, got, _hold) = scripted(answer);
        let form = [("customer", "cus_fake1"), ("usage", "off_session")];
        let set = stripe
            .set_up_card(&key("pick-fake-1-save"), &form, "pm_card_visa")
            .await
            .expect("set up");
        assert_eq!(set.status, "succeeded");
        assert!(!format!("{set:?}").contains("pm_fake3"));
        let request = got.recv().expect("request");
        assert!(
            request.starts_with("POST /stripe/v1/setup_intents "),
            "{request}"
        );
        for field in [
            "usage=off_session",
            "confirm=true",
            "payment_method=pm_card_visa",
        ] {
            assert!(request.contains(field), "{request}");
        }
    }

    /// TD-SEC-70 (FEE-014): a bad intent, card or method ID is refused before anything is
    /// sent; a `py_` charge read is allowed.
    #[tokio::test]
    async fn td_sec_70_bad_ids_send_nothing() {
        let (stripe, got, _hold) = scripted(
            r#"{"id":"py_fake4","payment_method_details":{"type":"card","card":{"brand":"mastercard","last4":"4444"}}}"#,
        );
        let k = key("pick-fake-4-try1");
        for (intent, card) in [("ch_fake4", "pm_card_visa"), ("pi_fake4", "card_fake4")] {
            let saving = stripe.confirm_payment_intent_saving(&k, intent, card).await;
            assert!(matches!(saving, Err(AdapterError::InvalidId)));
        }
        let form = [("usage", "off_session")];
        let set = stripe.set_up_card(&k, &form, "card_fake4").await;
        assert!(matches!(set, Err(AdapterError::InvalidId)));
        assert!(matches!(
            stripe.fetch_card_facts("").await,
            Err(AdapterError::InvalidId)
        ));
        let facts = stripe.fetch_card_facts("py_fake4").await.expect("facts");
        assert_eq!(
            (facts.brand.as_str(), facts.last4.as_str()),
            ("mastercard", "4444")
        );
        let request = got.recv().expect("only the py_ read was sent");
        assert!(
            request.starts_with("GET /stripe/v1/charges/py_fake4 "),
            "{request}"
        );
    }

    /// TD-SEC-70 (FEE-014): a saving confirm the bank must approve keeps the client secret,
    /// and `Debug` shows neither it nor the `pm_…`.
    #[tokio::test]
    async fn td_sec_70_a_saving_confirm_needing_approval_hides_its_secrets() {
        let answer = r#"{"id":"pi_fake5","status":"requires_action","amount":7500,"currency":"usd","customer":"cus_fake5","metadata":{"pick_id":"pick-fake-5"},"payment_method":"pm_fake_held","client_secret":"pi_fake5_secret_fake","latest_charge":null}"#;
        let (stripe, _got, _hold) = scripted(answer);
        let held = stripe
            .confirm_payment_intent_saving(&key("pick-fake-5-try1"), "pi_fake5", "pm_card_visa")
            .await
            .expect("held");
        assert!(held.client_secret.is_some());
        let shown = format!("{held:?}");
        assert!(!shown.contains("pm_fake_held"), "{shown}");
        assert!(!shown.contains("secret_fake"), "{shown}");
    }

    /// TD-SEC-70 (FEE-048): a payment-method read of a card gives its brand and last four,
    /// and a SetupIntent the bank must approve reads as `requires_action` with no ID shown.
    #[tokio::test]
    async fn td_sec_70_a_card_method_read_and_a_held_set_up() {
        let (stripe, _got, _hold) =
            scripted(r#"{"id":"pm_fake6","type":"card","card":{"brand":"visa","last4":"1881"}}"#);
        let facts = stripe.fetch_card_facts("pm_fake6").await.expect("facts");
        assert_eq!(facts.method_type, "card");
        assert_eq!(
            (facts.brand.as_str(), facts.last4.as_str()),
            ("visa", "1881")
        );
        let (stripe, _got, _hold) = scripted(r#"{"id":"seti_fake6","status":"requires_action"}"#);
        let form = [("usage", "off_session")];
        let set = stripe
            .set_up_card(&key("pick-fake-6-save"), &form, "pm_card_visa")
            .await
            .expect("held");
        assert_eq!(set.status, "requires_action");
        assert_eq!(set.payment_method, None);
        assert!(format!("{set:?}").contains("requires_action"));
    }

    /// SEC-018, PRIV-016: a create, charge or refund with an ID of the wrong kind is refused
    /// before anything reaches Stripe. The unused scripted worker then stops.
    #[tokio::test]
    async fn wrong_kind_ids_reach_no_vendor() {
        let (stripe, got, mut hold) = scripted("{}");
        let k = key("pick-fake-7-try1");
        let unconfirmed = stripe.create_unconfirmed_intent(&k, "pm_fake7", 7500, "pick-fake-7");
        assert!(matches!(unconfirmed.await, Err(AdapterError::InvalidId)));
        let charge = |customer, payment_method| Charge {
            customer,
            payment_method,
            amount_cents: 7500,
            pick_id: "pick-fake-7",
        };
        for (customer, method) in [("pm_fake7", "pm_fake7"), ("cus_fake7", "cus_fake7")] {
            let made = stripe
                .create_payment_intent(&k, charge(customer, method))
                .await;
            assert!(matches!(made, Err(AdapterError::InvalidId)));
        }
        let refund = stripe.send_refund(&k, "ch_fake7").await;
        assert!(matches!(refund, Err(AdapterError::InvalidId)));
        let read = stripe.read_refund("pi_fake7").await;
        assert!(matches!(read, Err(AdapterError::InvalidId)));
        assert!(got.try_recv().is_err(), "nothing was sent");
        assert!(
            hold.finish_within(Duration::from_secs(2)),
            "scripted worker still running"
        );
        assert!(got.try_recv().is_err(), "shutdown recorded no request");
    }
}
