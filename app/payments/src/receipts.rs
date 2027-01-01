//! Asks for each charge's receipt, and reads the facts for "Why was I charged?".
//!
//! `payments` can't call `messaging` or `businesses`, so [`queue_receipt`] queues one
//! task per charged pick, with IDs only, in the caller's transaction; `picks` turns
//! it into the email. [`receipt_for`] reads one charge, and only for its own
//! business.
//!
//! Requirements: FEE-031, FEE-042, FEE-053.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_core::api::{NewTask, enqueue};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::MoneyEventError;
use crate::rules::Tier;

/// The `core.task` kind of a charge's receipt event (FEE-031); `picks` handles it.
pub const RECEIPT_KIND: &str = "payments.receipt";

/// One charge as its receipt and its "Why was I charged?" page show it (FEE-031, FEE-053).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChargeReceipt {
    /// The pick the charge is for: one pick, one charge (FEE-053).
    pub pick: Uuid,
    /// The business charged.
    pub business: Uuid,
    /// The job the pick belongs to.
    pub job: Uuid,
    /// The introduction fee by job size charged, in cents, tax included (FEE-008).
    pub fee_cents: u64,
    /// The tier whose fee was charged (FEE-001), or `None` when the amount is no tier's fee (a
    /// tier price changed after the charge): the receipt still goes, naming no tier.
    pub tier: Option<Tier>,
    /// When Stripe took the charge.
    pub charged_at: Timestamp,
}

/// The tier whose fee is exactly `cents`; any other amount is no tier (FEE-001). The charged tier
/// is the fee's: a recurring job capped by FEE-039 (always a tier, `RecurringCap`) or a flat-mode
/// fee (FEE-007) is the capped or set tier, not the basis's, so no stored basis is needed here.
#[must_use]
pub fn tier_of_fee(cents: u64) -> Option<Tier> {
    Tier::of_cents(cents)
}

/// FEE-031: queues the receipt event of pick `pick` at `at` once, in the caller's
/// transaction, when the pick has a charge evidence record (a succeeded charge, FEE-042); the
/// dedupe key is the pick ID, so a second call queues nothing (JOB-006). Answers whether it queued.
///
/// # Errors
/// [`MoneyEventError::NothingCharged`] for a pick with no charge; [`MoneyEventError::Database`].
pub async fn queue_receipt(
    conn: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<bool, MoneyEventError> {
    let row = sqlx::query!(
        "SELECT business_id, job_id FROM payments.charge_evidence WHERE pick_id = $1",
        pick
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database_failure(MoneyEventError::Database))?
    .ok_or(MoneyEventError::NothingCharged)?;
    let payload = json!({"pick": pick, "business": row.business_id, "job": row.job_id});
    let mut task = NewTask::new(RECEIPT_KIND, payload, at);
    task.dedupe_key = Some(format!("{RECEIPT_KIND}.{pick}"));
    let queued = enqueue(conn, &task)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(queued.is_some())
}

/// FEE-031: the charge of pick `pick` for `business`, or `None` when that business was not
/// charged for it (a page asked for another business's pick shows nothing).
///
/// # Errors
/// [`MoneyEventError::Database`]; a stored amount below 0 is [`MoneyEventError::UnknownCharge`]
/// (the table allows none). An amount that is no tier's fee is a receipt with no tier.
pub async fn receipt_for(
    conn: &mut PgConnection,
    pick: Uuid,
    business: Uuid,
) -> Result<Option<ChargeReceipt>, MoneyEventError> {
    let row = sqlx::query!(
        "SELECT job_id, amount_cents, charged_at FROM payments.charge_evidence \
         WHERE pick_id = $1 AND business_id = $2",
        pick,
        business
    )
    .fetch_optional(conn)
    .await
    .map_err(database_failure(MoneyEventError::Database))?;
    let Some(row) = row else { return Ok(None) };
    let fee_cents = u64::try_from(row.amount_cents).map_err(|_| MoneyEventError::UnknownCharge)?;
    let tier = tier_of_fee(fee_cents);
    Ok(Some(ChargeReceipt {
        pick,
        business,
        job: row.job_id,
        fee_cents,
        tier,
        charged_at: row.charged_at.to_jiff(),
    }))
}

/// BIZ-032. The newest receipt for this business, optionally limited to
/// the job named in the question. A different job never substitutes for it.
///
/// # Errors
/// [`MoneyEventError::Database`] on read failure or an error of [`receipt_for`].
pub async fn latest_receipt(
    db: &mut PgConnection,
    business: Uuid,
    job: Option<Uuid>,
) -> Result<Option<ChargeReceipt>, MoneyEventError> {
    let pick = sqlx::query_scalar!(
        "SELECT pick_id FROM payments.charge_evidence WHERE business_id = $1
         AND ($2::uuid IS NULL OR job_id = $2) ORDER BY charged_at DESC, pick_id DESC LIMIT 1",
        business,
        job
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(MoneyEventError::Database))?;
    match pick {
        Some(id) => receipt_for(db, id, business).await,
        None => Ok(None),
    }
}
