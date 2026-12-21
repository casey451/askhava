//! Stripe customers and saved cards: the steps that touch Stripe and `payments`' tables (FEE-009,
//! FEE-014, FEE-015, FEE-036, D-089, D-365).
//!
//! [`ensure_customer`] runs at business sign-up: it creates the business's Stripe customer with no
//! card, once, and stores its ID (FEE-036). [`save_card`] records a card the business saved through
//! Stripe Elements, with the FEE-015 authorization text, version and time, in one transaction; it
//! charges nothing. Neither takes a homeowner, and nothing in this file creates a charge (FEE-009,
//! FEE-014): charges are the Confirm-and-pay task's (T062). No transaction, and no pooled
//! connection, is held across the Stripe call (R11).
//!
//! T060 (FEE-005 to FEE-007, JOB-016, D-071, D-072): [`switch_fee_mode`] logs the owner's
//! fee-mode switch and returns the new [`FeeTerms`]; [`accept_authorization`] records a business's
//! acceptance of the new authorization version; [`may_confirm`] refuses a Confirm until it has and
//! must gate the charge itself: it runs before the Stripe charge and returns the [`Authorized`]
//! proof; `record_fee_at_confirm` (test-only; the production writers are `book_success` and
//! `waive_at_confirm`, D-2623, D-4052) takes that proof and writes the fee fixed at the pick with
//! no second authorization read (D-1415). T287 (D-1871): the switch stores the terms in
//! `payments.fee_terms`; [`may_confirm`] takes the pick, reads those terms itself and refuses a
//! pick whose stored fee was fixed under another mode before any charge; the test-only
//! `record_fee_at_confirm` writes the stored fee of that pick. No function here takes a final bill
//! or a check-in reply, so a PROBLEM reply about the bill can never change a fee (FEE-006, JOB-016,
//! D-071).

use askhava_adapters::api::{IdempotencyKey, PaymentsAdapter};
use askhava_ops::api::{Actor, AuditEntry, Change, audit};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::ledger::{Appended, EntryKind, LedgerEntry, LedgerError, NewEntry, ledger_append};
use crate::models::{
    AUTHORIZATION_TEXT, AUTHORIZATION_VERSION, BusinessId, CardError, CustomerId, SavedCard,
};
use crate::pick_fee::{authorized, fee_terms_in_force, pick_fee, required_version};
use crate::rules::{FeeMode, FeeTerms};

/// The idempotency action for a business's Stripe customer (SEC-018): the key is derived from the
/// business ID only, so a repeated sign-up step makes one customer.
pub const CUSTOMER_ACTION: &str = "payments.customer";

/// The business's stored Stripe customer, if it has one.
///
/// # Errors
/// [`CardError::Database`] when the query fails; [`CardError::BadField`] for a stored ID of the
/// wrong form.
pub async fn customer_of(
    conn: &mut PgConnection,
    business: BusinessId,
) -> Result<Option<CustomerId>, CardError> {
    let id = sqlx::query_scalar!(
        "SELECT stripe_customer_id FROM payments.customer WHERE business_id = $1",
        business.0,
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| CardError::Database)?;
    id.as_deref().map(CustomerId::parse).transpose()
}

/// Creates the business's Stripe customer at sign-up, with no card, or returns the one it has
/// (FEE-036, D-089). The customer names only the business record (FEE-009); the key is derived
/// from the business ID, so a retry after a lost answer reaches the same customer (SEC-018).
///
/// # Errors
/// [`CardError::Stripe`] when Stripe fails (nothing stored); [`CardError::BadField`] for an
/// answer that is not `cus_…`; [`CardError::Database`] when a statement fails.
pub async fn ensure_customer(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    id_secret: &SecretString,
    business: BusinessId,
) -> Result<CustomerId, CardError> {
    let mut conn = pool.acquire().await.map_err(|_| CardError::Database)?;
    if let Some(found) = customer_of(&mut conn, business).await? {
        return Ok(found);
    }
    // The pooled connection goes back before the Stripe call and is taken again after it (R11).
    drop(conn);
    let id_text = business.0.to_string();
    let key = IdempotencyKey::derive(id_secret, CUSTOMER_ACTION, &[&id_text]);
    let created = stripe
        .create_customer(&key, &id_text)
        .await
        .map_err(|_| CardError::Stripe)?;
    let customer = CustomerId::parse(&created)?;
    let mut conn = pool.acquire().await.map_err(|_| CardError::Database)?;
    sqlx::query!(
        "INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)
         ON CONFLICT (business_id) DO NOTHING",
        business.0,
        customer.as_str(),
    )
    .execute(&mut *conn)
    .await
    .map_err(|_| CardError::Database)?;
    customer_of(&mut conn, business)
        .await?
        .ok_or(CardError::Database)
}

/// What [`save_card`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The card and a new authorization acceptance were stored.
    New,
    /// The card was already saved for this business (a repeated webhook or page post).
    Already,
}

/// Records a card the business saved through Stripe Elements, with its acceptance of the FEE-015
/// authorization (text, version, `accepted_at`) in the same transaction; charges nothing
/// (FEE-014, FEE-015, FEE-036, FEE-048). The card is stored with `usage` `off_session`, as the
/// SetupIntent made it.
///
/// # Errors
/// [`CardError::NoCustomer`] when the business has no Stripe customer;
/// [`CardError::OtherBusiness`] when the card is another business's; [`CardError::Database`] when
/// a statement fails.
pub async fn save_card(
    conn: &mut PgConnection,
    business: BusinessId,
    card: &SavedCard,
    accepted_at: Timestamp,
) -> Result<Saved, CardError> {
    let mut tx = conn.begin().await.map_err(|_| CardError::Database)?;
    if customer_of(&mut tx, business).await?.is_none() {
        return Err(CardError::NoCustomer);
    }
    // A replay needs no new authorization, even temporarily.
    if let Some(saved) = existing_card(&mut tx, business, card).await? {
        return Ok(saved);
    }
    if !insert_card(&mut tx, business, card, accepted_at).await? {
        // The other save won. Discard our acceptance before reading its owner.
        tx.rollback().await.map_err(|_| CardError::Database)?;
        // If no owner is visible, a successful replay cannot be established.
        return existing_card(conn, business, card)
            .await?
            .ok_or(CardError::Database);
    }
    tx.commit().await.map_err(|_| CardError::Database)?;
    Ok(Saved::New)
}

/// Classify a saved method identically on replay and after a concurrent save.
async fn existing_card(
    conn: &mut PgConnection,
    business: BusinessId,
    card: &SavedCard,
) -> Result<Option<Saved>, CardError> {
    let owner = sqlx::query_scalar!(
        "SELECT business_id FROM payments.payment_method WHERE stripe_payment_method_id = $1",
        card.payment_method(),
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| CardError::Database)?;
    match owner {
        Some(id) if id == business.0 => Ok(Some(Saved::Already)),
        Some(_) => Err(CardError::OtherBusiness),
        None => Ok(None),
    }
}

/// FEE-015: on a method conflict, return false so the caller rolls back this acceptance.
async fn insert_card(
    tx: &mut PgConnection,
    business: BusinessId,
    card: &SavedCard,
    accepted_at: Timestamp,
) -> Result<bool, CardError> {
    let authorization = sqlx::query_scalar!(
        "INSERT INTO payments.card_authorization (business_id, version, text, accepted_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
        business.0,
        AUTHORIZATION_VERSION,
        AUTHORIZATION_TEXT,
        accepted_at.to_sqlx() as _,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| CardError::Database)?;
    let inserted = sqlx::query!(
        "INSERT INTO payments.payment_method (stripe_payment_method_id, business_id,
           authorization_id, method_type, usage, brand, last4, saved_at)
         VALUES ($1, $2, $3, 'card', 'off_session', $4, $5, $6)
         ON CONFLICT (stripe_payment_method_id) DO NOTHING",
        card.payment_method(),
        business.0,
        authorization,
        card.brand(),
        card.last4(),
        accepted_at.to_sqlx() as _,
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| CardError::Database)?;
    Ok(inserted.rows_affected() == 1)
}

/// The audit action of an owner's fee-mode switch (FEE-007).
pub const FEE_MODE_ACTION: &str = "payments.fee_mode_switched";
/// The audit subject kind of the fee-mode setting (FEE-007).
pub const FEE_MODE_SUBJECT_KIND: &str = "payments.fee_mode";
/// The one fee-mode setting's fixed record ID, the audit rows' subject (FEE-007, PRIV-028).
pub const FEE_MODE_ID: Uuid = Uuid::from_u128(0x0fee_0de0_0000_4000_8000_0000_0000_0007);
/// The idempotency action of the fee entry written at Confirm (SEC-018, JOB-006).
pub const CONFIRM_FEE_ACTION: &str = "payments.confirm_fee";

/// Why a fee-mode switch or a Confirm was refused. No variant carries a value (PRIV-016).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfirmError {
    /// The business has not accepted the authorization version the fee mode needs (FEE-007).
    #[error("the business must accept the new card authorization first")]
    NewAuthorizationNeeded,
    /// A charged fee came without a Stripe charge ID (`ch_…`), or a $0 fee with one (FEE-006).
    #[error("the charge ID does not fit the fee")]
    ChargeId,
    /// The [`Authorized`] proof is for another pick, business or fee mode than the stored fee,
    /// or the pick has no fee fixed (a wiring error, D-1417, D-1871).
    #[error("the authorization proof does not match the Confirm")]
    Mismatch,
    /// The fee mode changed after the pick: its fee was fixed under other terms, so nothing is
    /// charged and the pick ends with no fee (FEE-005, FEE-007, D-1871).
    #[error("the fee terms changed after this pick")]
    FeeModeChanged,
    /// The ledger refused the entry.
    #[error("the ledger refused the fee entry")]
    Ledger(#[from] LedgerError),
    /// The database, or the audit write, failed.
    #[error("the payments database statement failed")]
    Database,
}

/// FEE-007, D-072, D-1871: switches the fee mode in force to `to`, in its own transaction on
/// `conn`: the stored terms row is locked, the switch logged with the owner as actor (JOB-005) and
/// `payments.fee_terms` updated to the new terms (the version after [`required_version`] of the
/// stored one, so it is above every version a card save stored, D-3397), which it returns. Choosing the mode in force logs and stores nothing and returns none. A pick fixing its
/// fee holds the row's share lock, so a switch waits for it (and it for the switch).
///
/// # Errors
///
/// [`ConfirmError::Database`] when the terms cannot be read or stored or the audit row written;
/// nothing is then changed.
pub async fn switch_fee_mode(
    conn: &mut PgConnection,
    owner: Uuid,
    to: FeeMode,
) -> Result<Option<FeeTerms>, ConfirmError> {
    let mut tx = conn.begin().await.map_err(|_| ConfirmError::Database)?;
    let row = sqlx::query!("SELECT mode, authorization_version FROM payments.fee_terms FOR UPDATE")
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ConfirmError::Database)?;
    let from = if row.mode == FeeMode::Flat.code() {
        FeeMode::Flat
    } else {
        FeeMode::Tiers
    };
    let Some(next) = FeeTerms::new(from, required_version(row.authorization_version)).switched(to)
    else {
        return Ok(None);
    };
    let entry = AuditEntry {
        actor: Actor::Owner(owner),
        action: FEE_MODE_ACTION,
        subject_kind: FEE_MODE_SUBJECT_KIND,
        subject_id: FEE_MODE_ID,
        change: Change::Status {
            from: from.code(),
            to: to.code(),
        },
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| ConfirmError::Database)?;
    sqlx::query!(
        "UPDATE payments.fee_terms SET mode = $1, authorization_version = $2",
        to.code(),
        next.authorization_version(),
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| ConfirmError::Database)?;
    tx.commit().await.map_err(|_| ConfirmError::Database)?;
    Ok(Some(next))
}

/// FEE-007, FEE-015, D-072: records the business's acceptance of `terms`' authorization version,
/// with the exact text it was shown and the time; the table is append-only.
///
/// # Errors
///
/// [`CardError::NoCustomer`] when the business has no Stripe customer; [`CardError::Database`].
pub async fn accept_authorization(
    conn: &mut PgConnection,
    business: BusinessId,
    terms: FeeTerms,
    text: &str,
    accepted_at: Timestamp,
) -> Result<(), CardError> {
    if customer_of(conn, business).await?.is_none() {
        return Err(CardError::NoCustomer);
    }
    sqlx::query!(
        "INSERT INTO payments.card_authorization (business_id, version, text, accepted_at)
         VALUES ($1, $2, $3, $4)",
        business.0,
        terms.authorization_version(),
        text,
        accepted_at.to_sqlx() as _,
    )
    .execute(conn)
    .await
    .map_err(|_| CardError::Database)?;
    Ok(())
}

/// Proof that [`may_confirm`] passed for a pick under the fee terms in force: the pick, its
/// business and the terms whose authorization version was checked before the charge, whose mode
/// matched the pick's stored fee (FEE-007, D-072, D-1415, D-1871). Only [`may_confirm`] makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Authorized {
    pick: Uuid,
    business: BusinessId,
    terms: FeeTerms,
}

impl Authorized {
    /// The pick checked.
    #[must_use]
    pub const fn pick(self) -> Uuid {
        self.pick
    }

    /// The business checked.
    #[must_use]
    pub const fn business(self) -> BusinessId {
        self.business
    }

    /// The fee terms whose authorization version the business had accepted.
    #[must_use]
    pub const fn terms(self) -> FeeTerms {
        self.terms
    }
}

/// FEE-005, FEE-007, D-072, D-1871: `business` may confirm `pick`, and be charged, only when the
/// pick's stored fee was fixed under the fee mode in force (read here, never passed in) and the
/// business has accepted the authorization version those terms need and the current
/// [`AUTHORIZATION_TEXT`] (D-3397, checked by `authorized`); after any fee-mode change or wording
/// change it can't confirm until then. The Confirm step calls this before any PaymentIntent is opened or
/// confirmed, never after; tests pass the returned [`Authorized`] to `record_fee_at_confirm`
/// (test-only; the production writers are `book_success` and `waive_at_confirm`, D-4052).
///
/// # Errors
///
/// [`ConfirmError::Mismatch`] when the pick has no stored fee or it is another business's;
/// [`ConfirmError::FeeModeChanged`] when the mode in force differs from the pick's;
/// [`ConfirmError::NewAuthorizationNeeded`]; [`ConfirmError::Database`].
pub async fn may_confirm(
    conn: &mut PgConnection,
    business: BusinessId,
    pick: Uuid,
) -> Result<Authorized, ConfirmError> {
    let stored = pick_fee(conn, pick)
        .await
        .map_err(|_| ConfirmError::Database)?
        .filter(|fee| fee.business == business)
        .ok_or(ConfirmError::Mismatch)?;
    let terms = fee_terms_in_force(conn)
        .await
        .map_err(|_| ConfirmError::Database)?;
    if terms.mode() != stored.mode {
        return Err(ConfirmError::FeeModeChanged);
    }
    let rows = sqlx::query!(
        "SELECT version, text FROM payments.card_authorization WHERE business_id = $1",
        business.0,
    )
    .fetch_all(conn)
    .await
    .map_err(|_| ConfirmError::Database)?;
    let accepted: Vec<(i32, &str)> = rows
        .iter()
        .map(|row| (row.version, row.text.as_str()))
        .collect();
    if authorized(&accepted, terms.authorization_version(), AUTHORIZATION_TEXT) {
        Ok(Authorized {
            pick,
            business,
            terms,
        })
    } else {
        Err(ConfirmError::NewAuthorizationNeeded)
    }
}

/// The business's Confirm of a pick: who, which job and the succeeded charge's `ch_…` ID (none
/// for a $0 fee-free job type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confirmed<'a> {
    /// The confirming business.
    pub business: BusinessId,
    /// The job picked.
    pub job: Uuid,
    /// The Stripe charge of the fee, none for $0.
    pub charge: Option<&'a str>,
}

/// Test-only; the production writers are `book_success` and `waive_at_confirm` (D-2623, D-4052):
/// hidden from the docs, and `tests/security/tests/fee_writer_callers.rs` fails when non-test code
/// under `app/` calls it, since its key (job and business) differs from `charge_key(pick)` and a
/// new caller would book a second entry. FEE-005, FEE-006, FEE-007, FEE-045, JOB-016, D-1871:
/// writes the fee stored at `pick` to the ledger after the charge, in the caller's transaction: a charge of exactly that amount with its
/// `ch_…` ID, or a $0 fee-free entry with none. `authorized` is [`may_confirm`]'s proof for this
/// pick, taken before the charge when the pick's mode matched the terms in force; it is compared
/// with the stored mode, never with the terms now, so a switch committed after the gate cannot
/// make this write fail (D-1415). The key is derived from the job and business IDs only, so a
/// repeat appends once (SEC-018, JOB-006). The amount is never re-read from a quote, a final bill
/// or a reply. A success's `charge` entry is written by the success path under its per-pick key
/// (`book_success`) and a $0 entry by `waive_at_confirm`, so this must never be called for a
/// charge; only done tests call it.
///
/// # Errors
///
/// [`ConfirmError::Mismatch`] when the pick has no stored fee, or `authorized` or `confirmed` is
/// for another pick, business, job or fee mode; [`ConfirmError::ChargeId`] for a charged fee
/// without a `ch_…` ID, or a $0 fee with an ID; [`ConfirmError::Ledger`] when the ledger refuses
/// the entry; [`ConfirmError::Database`].
#[doc(hidden)]
pub async fn record_fee_at_confirm(
    conn: &mut PgConnection,
    id_secret: &SecretString,
    (pick, authorized): (Uuid, Authorized),
    confirmed: Confirmed<'_>,
) -> Result<Appended, ConfirmError> {
    let stored = pick_fee(conn, pick)
        .await
        .map_err(|_| ConfirmError::Database)?
        .ok_or(ConfirmError::Mismatch)?;
    let proof = (
        authorized.pick,
        authorized.business,
        authorized.terms.mode(),
    );
    let parties = (stored.business, stored.job);
    if proof != (pick, stored.business, stored.mode)
        || parties != (confirmed.business, confirmed.job)
    {
        return Err(ConfirmError::Mismatch);
    }
    let kind = match (stored.charged, confirmed.charge) {
        (true, Some(id)) if id.starts_with("ch_") => EntryKind::Charge,
        (false, None) => EntryKind::FeeFreeJobType,
        _ => return Err(ConfirmError::ChargeId),
    };
    let (job, business) = (confirmed.job.to_string(), confirmed.business.0.to_string());
    let key = IdempotencyKey::derive(id_secret, CONFIRM_FEE_ACTION, &[&job, &business]);
    let entry = LedgerEntry::new(NewEntry {
        kind,
        business: Some(confirmed.business.0),
        job: Some(confirmed.job),
        amount_cents: i64::try_from(stored.cents).map_err(|_| LedgerError::Amount)?,
        stripe_id: confirmed.charge,
        idempotency_key: key.as_str(),
    })?;
    Ok(ledger_append(conn, &entry).await?)
}
