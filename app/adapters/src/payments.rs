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

mod stripe_adapter;
pub use stripe_adapter::EvidenceState;

#[cfg(test)]
#[path = "tests/payments.rs"]
mod tests;
