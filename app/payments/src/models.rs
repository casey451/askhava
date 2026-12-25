//! Stripe customers, the card authorization and saved cards: the checked types (FEE-009, FEE-014,
//! FEE-015, FEE-036, FEE-048, D-073, D-365).
//!
//! A Stripe customer is always a business's ([`BusinessId`]); no type here can name a homeowner,
//! so nothing in `payments` can make a homeowner a Stripe customer or charge one (FEE-009). A
//! saved card is a [`SavedCard`]: the PaymentMethod ID, brand and last four only, never card data,
//! which Stripe Elements keeps on Stripe's side (FEE-014); any method type but `card` is refused
//! (D-073). [`AUTHORIZATION_TEXT`] is the FEE-015 wording, stored with [`AUTHORIZATION_VERSION`]
//! and the acceptance time, and [`SetupIntentRequest`] is the one way a card is saved on a $0
//! Confirm page: `usage=off_session`, cards only (FEE-048).
//!
//! T061 (FEE-010, FEE-011, D-151, D-152, D-195): [`EntityKey`] is a free-first-win entity key
//! stored only as a keyed digest, [`JoinDates`] the dates the 90-day window is judged by, and
//! [`FreeWinError`] why a free-win step failed.
//!
//! T062 (FEE-016, FEE-017, FEE-047, D-1425): [`Press`] is one "Confirm and pay" press with the
//! caller's [`PickNow`] check, [`ChargeOutcome`] what it came to, [`ChargeError`] why it could not
//! finish, and [`intent_label`] and [`attempt_label`] the labels the Stripe keys derive from.
//!
//! T066 (FEE-026, FEE-027, FEE-042, PRIV-027, D-1542 to D-1544): [`RefundTrigger`] is why a pick
//! is refunded, [`RefundStep`] what a request or retry does next, [`RefundOutcome`] and
//! [`RefundError`] what it came to; [`DisputeOpened`] is a Stripe dispute as the webhook reports
//! it, [`EvidencePack`] the IDs-and-timestamps evidence built from a charge's FEE-042 record, and
//! [`DisputeView`] one dispute as the owner portal and the weekly digest list it, and
//! [`OwnerSubmission`] what Casey's press on one pick's dispute came to (D-4506).
//!
//! T067 (FEE-029, FEE-030, FEE-051, D-1552): [`StripeCharge`] is one charge from Stripe's list,
//! [`plan_charge`] decides from it and its [`PickFacts`] what the nightly reconcile appends and
//! whether it refunds ([`RefundWhy`]), and [`MoneyView`] and [`MoneyTotals`] are the owner money
//! view and the FEE-030 match, built only from ledger entries.

use jiff::Timestamp;
use laftly_adapters::api::IdempotencyKey;
use laftly_core::api::brand;
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::disputes::DISPUTE_FEE_CENTS;
use crate::ledger::{EntryKind, LedgerError};
use crate::refund_rules::RefundReason;

/// The FEE-015 card authorization, exactly as `docs/spec/fees.md` words it (D-195, D-196, D-365).
/// A change of wording is a new [`AUTHORIZATION_VERSION`], accepted again before the next charge
/// (FEE-007).
pub const AUTHORIZATION_TEXT: &str = "I authorize Laftly LLC to save this card with Stripe for \
introduction fees. I'm charged only when I press Confirm and pay for a homeowner's choice of my \
quote, or when a homeowner picks a quote I set to auto-confirm, and the fee is shown before I \
press it or set it: $25, $75 or $199 by job size, ongoing services counted at 4 months and capped \
at $75. First win free if I join in the first 90 days or within 90 days after my trade opens. \
Refunds per the Terms. I can remove this card at any time.";

/// The version of [`AUTHORIZATION_TEXT`] stored with each acceptance (FEE-015, FEE-007). Version 2
/// names the renamed legal entity (D-3347, D-3425); through the `required_version` floor a Confirm
/// needs an acceptance of version 2 or more, so every business accepts it again before its next
/// charge.
pub const AUTHORIZATION_VERSION: i32 = 2;

/// Why a customer or card step was refused or could not finish. No variant carries a card
/// detail, a vendor message or a database message (R5, D-698).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CardError {
    /// The payment method is not a card: bank debits and every other type are refused (FEE-014,
    /// D-073).
    #[error("only cards are accepted")]
    CardsOnly,
    /// A Stripe ID, brand or last four is not of the expected form.
    #[error("a card field has the wrong form")]
    BadField,
    /// The business has no Stripe customer yet, so no card can be saved for it.
    #[error("the business has no Stripe customer")]
    NoCustomer,
    /// The card is already saved for another business.
    #[error("the card is saved for another business")]
    OtherBusiness,
    /// The Stripe call failed; nothing was stored.
    #[error("the Stripe request failed")]
    Stripe,
    /// The database refused or dropped the statement.
    #[error("the payments database statement failed")]
    Database,
}

/// A business's record ID: the only party that can be a Stripe customer (FEE-009, FEE-036).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusinessId(pub Uuid);

/// A Stripe customer ID, `cus_…`, checked once at the edge (R1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomerId(String);

impl CustomerId {
    /// Checks `id` is a `cus_…` ID.
    ///
    /// # Errors
    /// [`CardError::BadField`] for any other form.
    pub fn parse(id: &str) -> Result<Self, CardError> {
        vendor_id(id, "cus_").map(Self)
    }

    /// The ID as Stripe knows it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A card saved through Stripe Elements: IDs, brand and last four only (FEE-014). Only
/// [`SavedCard::new`] makes one, so a bank debit never reaches the database (D-073, R2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCard {
    payment_method: String,
    brand: String,
    last4: String,
}

impl SavedCard {
    /// Checks a PaymentMethod Stripe reported (`setup_intent.succeeded` or the Confirm page):
    /// `method_type` must be `card` (FEE-014, D-073), the ID `pm_…`, the brand lower-case and
    /// the last four four digits.
    ///
    /// # Errors
    /// [`CardError::CardsOnly`] for any type but `card`; [`CardError::BadField`] for a bad field.
    pub fn new(
        payment_method: &str,
        method_type: &str,
        brand: &str,
        last4: &str,
    ) -> Result<Self, CardError> {
        if method_type != "card" {
            return Err(CardError::CardsOnly);
        }
        let brand_ok = (1..=30).contains(&brand.len())
            && brand.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        let last4_ok = last4.len() == 4 && last4.bytes().all(|b| b.is_ascii_digit());
        if !brand_ok || !last4_ok {
            return Err(CardError::BadField);
        }
        Ok(Self {
            payment_method: vendor_id(payment_method, "pm_")?,
            brand: brand.to_owned(),
            last4: last4.to_owned(),
        })
    }

    /// The PaymentMethod ID, `pm_…`.
    #[must_use]
    pub fn payment_method(&self) -> &str {
        &self.payment_method
    }

    /// The card brand, for example `visa`.
    #[must_use]
    pub fn brand(&self) -> &str {
        &self.brand
    }

    /// The last four digits.
    #[must_use]
    pub fn last4(&self) -> &str {
        &self.last4
    }
}

/// The SetupIntent that saves a card on a $0 Confirm page, charging nothing (FEE-036, FEE-048).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupIntentRequest {
    customer: CustomerId,
}

impl SetupIntentRequest {
    /// The request for `customer`, a business's Stripe customer (FEE-009).
    #[must_use]
    pub const fn for_customer(customer: CustomerId) -> Self {
        Self { customer }
    }

    /// The Stripe form fields: `usage=off_session`, because FEE-015 covers the optional PICK-048
    /// auto-confirm charge (FEE-048, D-490), and `card` as the only method type (FEE-014, D-073).
    #[must_use]
    pub fn form(&self) -> [(&'static str, &str); 3] {
        [
            ("customer", self.customer.as_str()),
            ("usage", "off_session"),
            ("payment_method_types[]", "card"),
        ]
    }
}

/// The most characters after a vendor ID's prefix, as the table checks allow
/// (`'^cus_[A-Za-z0-9_]{1,200}$'`, `'^pm_[A-Za-z0-9_]{1,200}$'`).
const VENDOR_TAIL_MAX: usize = 200;

fn vendor_id(id: &str, prefix: &str) -> Result<String, CardError> {
    let ok = id.strip_prefix(prefix).is_some_and(|tail| {
        (1..=VENDOR_TAIL_MAX).contains(&tail.len())
            && tail.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    });
    if ok {
        Ok(id.to_owned())
    } else {
        Err(CardError::BadField)
    }
}

/// The five free-first-win entity keys (FEE-011, D-019, D-151): a business may have several of
/// each, and a free first win is allowed once across every business sharing any one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    /// The Arizona ROC license number.
    Roc,
    /// The entity on the city business-license list.
    CityEntity,
    /// The Stripe card fingerprint of a saved card.
    CardFingerprint,
    /// The identity-code contact on the record (its phone or email, D-151).
    IdentityContact,
    /// The owner name on the city list (D-151).
    OwnerName,
}

impl EntityKind {
    /// The stored code, matching `payments.entity_key.kind`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Roc => "roc",
            Self::CityEntity => "city-entity",
            Self::CardFingerprint => "card-fingerprint",
            Self::IdentityContact => "identity-contact",
            Self::OwnerName => "owner-name",
        }
    }
}

/// The HMAC action under which an entity key's value is digested (PRIV-002, postgres brain P12).
pub const ENTITY_KEY_ACTION: &str = "payments.entity_key";

/// One entity key as stored: its kind and a keyed digest of the normalized value, never the value
/// itself, so no contact or owner name sits in a `payments` column (FEE-011, PRIV-002). Only
/// [`EntityKey::new`] makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityKey {
    kind: EntityKind,
    digest: String,
}

impl EntityKey {
    /// FEE-011: digests `value` under the ID secret after trimming, lower-casing and collapsing
    /// inner whitespace, so "ACME  Roofing " and "acme roofing" are one key. The caller passes
    /// the identity-code contact already in its stored form (`+1` and ten digits, or the email).
    ///
    /// # Errors
    /// [`FreeWinError::EmptyKey`] when nothing is left after normalizing.
    pub fn new(secret: &SecretString, kind: EntityKind, value: &str) -> Result<Self, FreeWinError> {
        let normal = value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if normal.is_empty() {
            return Err(FreeWinError::EmptyKey);
        }
        let digest = IdempotencyKey::derive(secret, ENTITY_KEY_ACTION, &[kind.code(), &normal]);
        Ok(Self {
            kind,
            digest: digest.as_str().to_owned(),
        })
    }

    /// The key's kind.
    #[must_use]
    pub const fn kind(&self) -> EntityKind {
        self.kind
    }

    /// The 64-hex-digit keyed digest stored in `payments.entity_key.digest`.
    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

/// The dates FEE-010 judges a business by: when its sign-up form was submitted (D-152), the
/// launch date (Gate C, a setting, D-019) and when each category it signed up for was switched on
/// (D-195). The caller reads them from `businesses` and `catalog`, which `payments` cannot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinDates {
    /// When the business's sign-up form was submitted (FEE-010, D-152).
    pub joined: Timestamp,
    /// Launch: the date of Gate C (D-019).
    pub launch: Timestamp,
    /// When each category the business signed up for was switched on; none while waitlisted.
    pub trades_opened: Vec<Timestamp>,
}

/// Why a free-win step was refused or could not finish. No variant carries a key value (R5).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FreeWinError {
    /// An entity key's value is empty after normalizing.
    #[error("an entity key is empty")]
    EmptyKey,
    /// Another Confirm used a shared key or this business's win at the same moment; nothing was
    /// written, and the caller runs its Confirm again, which then sees that win.
    #[error("a free first win was used at the same moment; try again")]
    Race,
    /// The ledger refused the $0 entry.
    #[error("the ledger refused the entry")]
    Ledger(#[from] LedgerError),
    /// The database refused or dropped the statement.
    #[error("the payments database statement failed")]
    Database,
}

/// What the caller read about the pick and its job just before the press: payable only while
/// the job is still waiting for payment and the pick is still the current one (FEE-017, D-491).
/// `payments` cannot read `picks` or `jobs`, so the Confirm page passes it; `payments` checks its
/// own record of the pick as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickNow {
    /// The job is in Payment pending and this pick is current.
    Payable,
    /// The job or the pick moved on: nothing is charged.
    MovedOn,
}

/// One "Confirm and pay" press (FEE-016): record IDs, the server's fee and the card, never card
/// data (FEE-014). `press` is the Confirm form's one-time ID, so a repeated press, a reload or a
/// duplicate callback is the same attempt with the same key.
#[derive(Debug, Clone, Copy)]
pub struct Press<'a> {
    /// The pick being paid for.
    pub pick: Uuid,
    /// The business pressing.
    pub business: BusinessId,
    /// The pick's job.
    pub job: Uuid,
    /// The fee fixed at the pick, in cents (FEE-005); above 0, a $0 pick never charges. It must
    /// equal the stored `payments.pick_fee` amount, or the press is `FeeMismatch` (D-1871).
    pub amount_cents: u32,
    /// The card chosen in Stripe Elements, `pm_…`.
    pub payment_method: &'a str,
    /// The press's one-time ID.
    pub press: Uuid,
    /// The job was chosen as an emergency: the card-fix window is 60 clock minutes (PICK-044).
    pub emergency: bool,
    /// The FEE-017 facts the caller read.
    pub now: PickNow,
}

/// What a press came to; the Confirm page (T224) shows each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChargeOutcome {
    /// Stripe says the PaymentIntent `pi_…` succeeded; the release waits on the verified event
    /// (PICK-022, T189).
    Succeeded(String),
    /// Stripe has not decided; the page waits, and the app asks Stripe at 30 minutes (FEE-019).
    Pending,
    /// The card failed: try again or use another card by the time given (FEE-020).
    Declined(Option<Timestamp>),
    /// The bank must approve the card in the page by the time given (FEE-020).
    NeedsApproval(Option<Timestamp>),
    /// Stripe could not be reached; nothing was charged (FEE-018).
    StripeDown,
    /// Charges are paused by safe mode or the charging switch: "try again later" (OPS-024).
    Paused,
    /// The press would take the month's charges over the business's limit: not charged, and the
    /// pick ended at once (FEE-041).
    OverLimit,
    /// The job or the pick moved on, or the pick already ended: nothing charged (FEE-017).
    MovedOn,
    /// The pick is already paid: nothing charged again (FEE-016, FEE-037).
    AlreadyPaid,
}

/// Why a charge step could not finish. No variant carries a card detail, a vendor message or a
/// database message (R5, D-698).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ChargeError {
    /// The amount is 0 or a Stripe ID has the wrong form.
    #[error("a charge field has the wrong form")]
    BadField,
    /// The business has no Stripe customer.
    #[error("the business has no Stripe customer")]
    NoCustomer,
    /// The press does not match the fee fixed at the pick: no fee stored, another business or
    /// job, a $0 fee or another amount, before Stripe is called; or the pick's PaymentIntent is of
    /// another amount (FEE-005, FEE-016, FEE-047, D-1871, D-7671).
    #[error("the press does not match the fee fixed at the pick")]
    FeeMismatch,
    /// The PaymentIntent could not be created or read; nothing was charged.
    #[error("the Stripe request failed")]
    Stripe,
    /// The database refused or dropped the statement.
    #[error("the payments database statement failed")]
    Database,
}

/// The label a pick's PaymentIntent key is derived from: `pick-<id>-intent` (FEE-047).
#[must_use]
pub fn intent_label(pick: Uuid) -> String {
    format!("pick-{pick}-intent")
}

/// The label attempt `try_no` of a pick is keyed by: `pick-<id>-try<n>` (FEE-016).
#[must_use]
pub fn attempt_label(pick: Uuid, try_no: i32) -> String {
    format!("pick-{pick}-try{try_no}")
}

/// The account statement-descriptor prefix set once in the Stripe dashboard: the brand file's
/// `statement_prefix`, the one place it is written, so it must match the account's setting
/// (FEE-049, D-490, D-1932).
#[must_use]
pub fn statement_prefix() -> &'static str {
    brand().statement_prefix()
}
/// The longest statement descriptor a card statement shows (FEE-049).
pub const DESCRIPTOR_MAX: usize = 22;

/// What a pick's PaymentIntent says on the receipt and the card statement: the description "<brand>
/// introduction service, job <n>" and the suffix "JOB <n>" after [`statement_prefix`]
/// (FEE-049, TD-FEE-38, D-491). The adapter form that sends them is T132's (D-1476).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentText {
    number: i64,
}

impl IntentText {
    /// The text for job number `number` (JOB-024's `jobs.job_number`).
    ///
    /// # Errors
    /// [`ChargeError::BadField`] for a number below 1, or one long enough to take the full
    /// descriptor over [`DESCRIPTOR_MAX`] characters (FEE-049).
    pub fn for_job(number: i64) -> Result<Self, ChargeError> {
        let text = Self { number };
        if number < 1 || text.statement_descriptor().len() > DESCRIPTOR_MAX {
            return Err(ChargeError::BadField);
        }
        Ok(text)
    }

    /// "<brand> introduction service, job <n>", the brand's display name first (D-491, D-1932).
    #[must_use]
    pub fn description(&self) -> String {
        let name = brand().display_name();
        format!("{name} introduction service, job {}", self.number)
    }

    /// The statement-descriptor suffix "JOB <n>" (FEE-049).
    #[must_use]
    pub fn statement_suffix(&self) -> String {
        format!("JOB {}", self.number)
    }

    /// The full descriptor as the card statement shows it, "<prefix>* JOB <n>" (FEE-049).
    #[must_use]
    pub fn statement_descriptor(&self) -> String {
        format!("{}* {}", statement_prefix(), self.statement_suffix())
    }
}

/// Why a pick's charge is refunded (FEE-022 to FEE-025 through T065's rules, FEE-052's early fraud
/// warning); stored as [`RefundTrigger::code`] in `payments.refund.trigger`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundTrigger {
    /// A refund rule of `refund_rules` decided it.
    Rule(RefundReason),
    /// FEE-052: an early fraud warning on a charge whose details were not yet released.
    FraudWarning,
    /// FEE-021: a payment that succeeded after its job or pick moved on (T332, D-2290).
    LateSuccess,
    /// FEE-026, SEC-006: the owner refunded the charge through the owner portal's review step
    /// (T205; T529, D-3883).
    Owner,
}

impl RefundTrigger {
    /// Every trigger, in the order of `payments.refund.trigger`'s check.
    pub const ALL: [Self; 6] = [
        Self::Rule(RefundReason::Unreachable),
        Self::Rule(RefundReason::CancelledBeforeTalk),
        Self::Rule(RefundReason::ChargedAfterCancel),
        Self::FraudWarning,
        Self::LateSuccess,
        Self::Owner,
    ];

    /// The stored code name (FEE-026; the check of migrations 0102, 0177 and 0197).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Rule(RefundReason::Unreachable) => "unreachable",
            Self::Rule(RefundReason::CancelledBeforeTalk) => "cancelled-before-talk",
            Self::Rule(RefundReason::ChargedAfterCancel) => "charged-after-cancel",
            Self::FraudWarning => "fraud-warning",
            Self::LateSuccess => "late-success",
            Self::Owner => "owner",
        }
    }

    /// Reads a stored code back (FEE-021, FEE-026, D-2290); `None` for a code no trigger has.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }
}

/// What a refund request or an hourly retry does next (FEE-026), from `RefundStatus::next`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundStep {
    /// Send try `n` to Stripe, keyed by the pick's refund label and `n`.
    Send(i32),
    /// Nothing: refunded already, a try still in flight, or a retry overtaken by a later try.
    Nothing,
    /// Record the block; `true` when it is new, so Casey is alerted once.
    Block(bool),
}

/// What a refund request came to (FEE-026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefundOutcome {
    /// Stripe took the refund (`re_…`); the ledger holds the pick's one refund entry.
    Refunded(String),
    /// Nothing was sent: the pick was refunded already, or a try is still in flight.
    Unchanged,
    /// The charge is disputed: no refund, Casey is alerted (FEE-026).
    Blocked,
    /// Not refunded (yet): Stripe refused, failed, canceled or could not be reached (an alert is
    /// raised and the hourly retry is queued), or holds the refund `pending` (the 30-minute check
    /// asks again, D-1753, D-2067). No "refunded" notice goes out on it.
    Failed,
}

/// Why a refund or dispute step could not finish. No variant carries a vendor or database message
/// (R5, D-698).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MoneyEventError {
    /// The pick has no charge evidence record: nothing was charged, so nothing is refunded.
    #[error("nothing was charged for this pick")]
    NothingCharged,
    /// A dispute names a PaymentIntent no pick was charged through, or has a malformed field.
    #[error("the dispute does not match a charge")]
    UnknownCharge,
    /// A dispute names the PaymentIntent of this pick, which has no FEE-042 evidence row yet:
    /// nothing is recorded, the webhook alerts once and answers 500 so Stripe resends (D-2289,
    /// D-7410).
    #[error("the disputed charge is not recorded yet")]
    NoEvidence(Uuid),
    /// Stripe refused the evidence or could not be reached; the task is run again.
    #[error("the Stripe request failed")]
    Stripe,
    /// The ledger refused the entry.
    #[error("the ledger refused the entry")]
    Ledger(#[from] LedgerError),
    /// The database refused or dropped the statement.
    #[error("the payments database statement failed")]
    Database,
}

/// A `charge.dispute.created` event's fields, after the webhook route checked its signature
/// (FEE-027). IDs, an amount and Stripe's evidence due date only.
#[derive(Debug, Clone, Copy)]
pub struct DisputeOpened<'a> {
    /// The dispute, `dp_…` (or `du_…`).
    pub dispute: &'a str,
    /// The disputed PaymentIntent, `pi_…`.
    pub payment_intent: &'a str,
    /// The disputed amount in cents.
    pub amount_cents: i64,
    /// `evidence_details.due_by`.
    pub due_at: Timestamp,
}

/// The evidence sent to Stripe for a dispute, built only from the charge's FEE-042 record and its
/// refund: IDs and timestamps, never a contact field or help-message text (PRIV-027, D-365).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidencePack {
    pub(crate) customer: String,
    pub(crate) payment_intent: String,
    pub(crate) attempt_label: String,
    pub(crate) authorization_version: Option<i32>,
    pub(crate) amount_cents: i64,
    pub(crate) pressed_at: Timestamp,
    pub(crate) charged_at: Timestamp,
    pub(crate) refund: Option<String>,
}

/// What the evidence calls the product: the introduction fee by job size (TERMS-027, WORD-002).
pub const EVIDENCE_PRODUCT: &str = "Introduction fee by job size. The business pressed Confirm \
    and pay to be put in touch with a homeowner about one home-service job.";

/// A time as the evidence shows it: `2026-11-04 10:00:00 UTC`.
fn utc(at: Timestamp) -> String {
    at.strftime("%Y-%m-%d %H:%M:%S UTC").to_string()
}

impl EvidencePack {
    /// The Stripe form fields: the product line, the record lines and `submit=true`.
    #[must_use]
    pub fn form(&self) -> Vec<(&'static str, String)> {
        let version = self
            .authorization_version
            .map_or_else(|| "none".to_owned(), |v| v.to_string());
        let refund = self.refund.clone().unwrap_or_else(|| "none".to_owned());
        let (dollars, cents) = (self.amount_cents / 100, self.amount_cents % 100);
        let record = format!(
            "Stripe customer: {}\nStripe payment ID: {}\nOur payment reference: {}\n\
             Card payment terms version the business accepted: {version}\n\
             Amount: ${dollars}.{cents:02}\nConfirm and pay pressed at: {}\n\
             Payment went through at: {}\nRefund: {refund}",
            self.customer,
            self.payment_intent,
            self.attempt_label,
            utc(self.pressed_at),
            utc(self.charged_at),
        );
        vec![
            ("evidence[product_description]", EVIDENCE_PRODUCT.to_owned()),
            ("evidence[uncategorized_text]", record),
            ("submit", "true".to_owned()),
        ]
    }
}

/// One dispute as the owner portal and the weekly digest list it (FEE-027, FEE-050).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisputeView {
    /// `dp_…`.
    pub dispute: String,
    /// The disputed amount in cents.
    pub amount_cents: i64,
    /// Stripe's evidence due date.
    pub due_at: Timestamp,
    /// Marked by T191 for auto-submit (FEE-050's condition held).
    pub auto_submit: bool,
    /// When the evidence went in, if it has.
    pub submitted_at: Option<Timestamp>,
    /// The countering fee at stake if Casey counters (FEE-050): `DISPUTE_FEE_CENTS`.
    pub fee_at_stake_cents: i64,
}

/// What Casey's "I submitted this dispute's evidence in Stripe myself" on one pick came to
/// (`record_pick_owner_submission`; FEE-050, D-229, SEC-006, D-4506).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerSubmission {
    /// Marked in by `owner` with its one countering-fee entry.
    Recorded,
    /// An automatic submission holds the decision until it finishes or the lease expires.
    InProgress,
    /// Already in (including a submission confirmed at Stripe); nothing written.
    AlreadyIn,
    /// No such dispute, or it is another pick's; nothing written.
    NotThisPick,
}

/// One succeeded Stripe charge as the nightly reconcile reads it from Stripe's list, with its
/// balance transaction's processing fee (FEE-029, FEE-051). IDs and cents only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeCharge {
    /// `ch_…`.
    pub id: String,
    /// The PaymentIntent it belongs to, `pi_…`.
    pub payment_intent: String,
    /// The pick its metadata names, if any.
    pub pick: Option<Uuid>,
    /// The gross amount in cents.
    pub amount_cents: i64,
    /// What Stripe has refunded of it so far, in cents.
    pub refunded_cents: i64,
    /// Its dispute, `dp_…`, with the disputed amount in cents.
    pub dispute: Option<(String, i64)>,
    /// Its balance transaction, `txn_…`.
    pub balance_transaction: String,
    /// The balance transaction's processing fee in cents (FEE-051).
    pub fee_cents: i64,
}

impl StripeCharge {
    /// True when every ID has its Stripe prefix and the amounts fit (`0 <= refunded <= amount`).
    #[must_use]
    pub fn is_well_formed(&self) -> bool {
        let id = |v: &str, p: &str| {
            v.strip_prefix(p).is_some_and(|rest| {
                (1..=200).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
            })
        };
        id(&self.id, "ch_")
            && id(&self.payment_intent, "pi_")
            && id(&self.balance_transaction, "txn_")
            && self
                .dispute
                .as_ref()
                .is_none_or(|(d, a)| id(d, "dp_") && *a > 0)
            && self.amount_cents > 0
            && (0..=self.amount_cents).contains(&self.refunded_cents)
            && self.fee_cents >= 0
    }
}

/// The pick a Stripe charge names, from `payments.pick_intent` (FEE-029).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickFacts {
    /// The pick.
    pub pick: Uuid,
    /// Its business.
    pub business: Uuid,
    /// Its job.
    pub job: Uuid,
    /// The charge is on the pick's one PaymentIntent (else it is a second charge, D-153).
    pub own_intent: bool,
    /// `payments` ended the pick, so its job is closed to charging.
    pub ended: bool,
}

/// Why the reconcile refunds a charge (FEE-029, D-153); the code is stored in
/// `payments.reconcile_charge.refund_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundWhy {
    /// The charge names no pick the service knows.
    NoPick,
    /// The charge is on a pick whose job is closed (always refunded).
    ClosedJob,
    /// A second kept charge for a pick that has its own PaymentIntent.
    SecondCharge,
}

impl RefundWhy {
    /// The stored code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoPick => "no-pick",
            Self::ClosedJob => "closed-job",
            Self::SecondCharge => "second-charge",
        }
    }
}

/// What the reconcile does with one charge: the ledger lines it appends now, the refund it sends,
/// and whether the charge was unknown (no ledger `charge` entry yet, alerted once).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargePlan {
    /// Entries to append now, as kind and cents.
    pub lines: Vec<(EntryKind, i64)>,
    /// The refund to send, if any; its ledger entry follows Stripe's answer.
    pub refund: Option<RefundWhy>,
    /// No ledger `charge` entry named this charge before.
    pub unknown: bool,
}

/// FEE-029, FEE-026, FEE-051, D-153: auto-matches or auto-refunds one Stripe charge. A charge on a
/// known pick gets its missing `charge` entry, its processing fee and any refund Stripe already
/// made; it is refunded when the job is closed or it is a second charge, and never when it is
/// disputed or already refunded. A charge naming no pick is refunded and never enters the ledger.
#[must_use]
pub fn plan_charge(
    charge: &StripeCharge,
    pick: Option<PickFacts>,
    (has_charge, has_refund): (bool, bool),
) -> ChargePlan {
    let untouched = charge.refunded_cents == 0 && charge.dispute.is_none();
    let Some(pick) = pick else {
        let refund = untouched.then_some(RefundWhy::NoPick);
        return ChargePlan {
            lines: Vec::new(),
            refund,
            unknown: true,
        };
    };
    let mut lines = Vec::new();
    if !has_charge {
        lines.push((EntryKind::Charge, charge.amount_cents));
    }
    if charge.fee_cents > 0 {
        lines.push((EntryKind::ProcessingFee, charge.fee_cents));
    }
    if charge.refunded_cents > 0 && !has_refund {
        lines.push((EntryKind::Refund, charge.refunded_cents));
    }
    let why = if pick.own_intent {
        RefundWhy::ClosedJob
    } else {
        RefundWhy::SecondCharge
    };
    let refund = (untouched && (pick.ended || !pick.own_intent)).then_some(why);
    ChargePlan {
        lines,
        refund,
        unknown: !has_charge,
    }
}

/// The FEE-030 match: gross charges, refunds and disputes in cents (FEE-051).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MoneyTotals {
    /// Gross charges.
    pub charged: i64,
    /// Refunds.
    pub refunded: i64,
    /// Disputed amounts, without the dispute fee.
    pub disputed: i64,
}

impl MoneyTotals {
    /// Stripe's side of the match, over the charges given (FEE-030).
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if a subtotal cannot be represented in cents.
    pub fn of_stripe<'a>(
        charges: impl IntoIterator<Item = &'a StripeCharge>,
    ) -> Result<Self, LedgerError> {
        let add = |sum: i128, cents: i64| {
            sum.checked_add(i128::from(cents))
                .ok_or(LedgerError::Amount)
        };
        let (mut charged, mut refunded, mut disputed) = (0, 0, 0);
        for charge in charges {
            charged = add(charged, charge.amount_cents)?;
            refunded = add(refunded, charge.refunded_cents)?;
            if let Some((_, amount)) = &charge.dispute {
                disputed = add(disputed, *amount)?;
            }
        }
        let narrow = |sum| i64::try_from(sum).map_err(|_| LedgerError::Amount);
        Ok(Self {
            charged: narrow(charged)?,
            refunded: narrow(refunded)?,
            disputed: narrow(disputed)?,
        })
    }

    /// FEE-030: combine two report pages with checked arithmetic.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if any combined subtotal is outside signed cents.
    pub(crate) fn checked_add(self, page: Self) -> Result<Self, LedgerError> {
        let add = |a: i64, b| a.checked_add(b).ok_or(LedgerError::Amount);
        Ok(Self {
            charged: add(self.charged, page.charged)?,
            refunded: add(self.refunded, page.refunded)?,
            disputed: add(self.disputed, page.disputed)?,
        })
    }
}

/// The owner money view and a statement's totals, in cents, folded from ledger entries only
/// (FEE-030, FEE-046, FEE-051). A `dispute` entry holds the amount plus `DISPUTE_FEE_CENTS`
/// (T066), so its fee is split out to `dispute_fees` with the countering fees; a won dispute's
/// `dispute-reversal` comes in as a negative `Dispute` and takes back only the amount, never the
/// fee (D-2625).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoneyView {
    /// Introduction fees charged.
    pub charges: i64,
    /// Refunds, less refunds Stripe later failed or canceled (a reversal folds in as a negative
    /// refund, D-1753, D-2068).
    pub refunds: i64,
    /// Credits given.
    pub credits: i64,
    /// Disputed amounts, without fees, less the amounts of disputes won (D-2625).
    pub disputes: i64,
    /// Stripe dispute fees and countering fees, less countering fees returned.
    pub dispute_fees: i64,
    /// Stripe processing fees (FEE-051).
    pub processing_fees: i64,
    /// Payouts to the bank.
    pub payouts: i64,
}

impl MoneyView {
    /// Folds ledger entries (kind and cents) into the view; $0 kinds add nothing.
    /// Reversals can bring a subtotal back into range, so narrow only after the last line.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if a subtotal or net cannot be represented in signed cents.
    pub fn from_entries(
        entries: impl IntoIterator<Item = (EntryKind, i64)>,
    ) -> Result<Self, LedgerError> {
        let (mut charges, mut refunds, mut credits, mut disputes) = (0, 0, 0, 0);
        let (mut dispute_fees, mut processing_fees, mut payouts) = (0, 0, 0);
        let add = |total: &mut i128, amount| {
            *total = total.checked_add(amount).ok_or(LedgerError::Amount)?;
            Ok::<_, LedgerError>(())
        };
        for (kind, cents) in entries {
            let cents = i128::from(cents);
            match kind {
                EntryKind::Charge => add(&mut charges, cents)?,
                EntryKind::Refund => add(&mut refunds, cents)?,
                EntryKind::Credit => add(&mut credits, cents)?,
                EntryKind::Dispute => {
                    let fee = cents.clamp(0, i128::from(DISPUTE_FEE_CENTS));
                    add(&mut disputes, cents - fee)?;
                    add(&mut dispute_fees, fee)?;
                }
                EntryKind::CounteringFee => add(&mut dispute_fees, cents)?,
                EntryKind::CounteringFeeReturn => add(&mut dispute_fees, -cents)?,
                EntryKind::ProcessingFee => add(&mut processing_fees, cents)?,
                EntryKind::Payout => add(&mut payouts, cents)?,
                EntryKind::FreeFirstWin | EntryKind::RepeatCustomer | EntryKind::FeeFreeJobType => {
                }
            }
        }
        let narrow = |n: i128| i64::try_from(n).map_err(|_| LedgerError::Amount);
        let view = Self {
            charges: narrow(charges)?,
            refunds: narrow(refunds)?,
            credits: narrow(credits)?,
            disputes: narrow(disputes)?,
            dispute_fees: narrow(dispute_fees)?,
            processing_fees: narrow(processing_fees)?,
            payouts: narrow(payouts)?,
        };
        view.net()?;
        Ok(view)
    }

    /// The ledger's side of the FEE-030 match.
    #[must_use]
    pub const fn gross(&self) -> MoneyTotals {
        MoneyTotals {
            charged: self.charges,
            refunded: self.refunds,
            disputed: self.disputes,
        }
    }

    /// What the service kept: charges less refunds, credits, disputes and every Stripe fee.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if the net is outside signed cents.
    pub fn net(&self) -> Result<i64, LedgerError> {
        let cents = i128::from(self.charges)
            - i128::from(self.refunds)
            - i128::from(self.credits)
            - i128::from(self.disputes)
            - i128::from(self.dispute_fees)
            - i128::from(self.processing_fees);
        i64::try_from(cents).map_err(|_| LedgerError::Amount)
    }
}

#[cfg(test)]
mod tests {
    use super::RefundTrigger;

    /// TD-FEE-14 (FEE-026; T529, D-3883): the owner's trigger is stored as `owner` and reads back.
    #[test]
    fn td_fee_14_owner_trigger_round_trips() {
        assert_eq!(RefundTrigger::Owner.code(), "owner");
        assert_eq!(
            RefundTrigger::from_code("owner"),
            Some(RefundTrigger::Owner)
        );
        assert!(RefundTrigger::ALL.contains(&RefundTrigger::Owner));
    }
}
