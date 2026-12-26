//! What a page may say about a fee fixed at a pick: how it was set and the package the homeowner
//! chose (PICK-021, PICK-034, PICK-053, FEE-003, FEE-004, FEE-031).
//!
//! `payments` stores the fee fixed at a pick but not how it was set. [`fee_shown`] works that out
//! again from the picked quote, the stored package and the job's fee facts, through the same
//! `fee_inputs` the pick was priced with. A quote can't change once it is picked (PICK-051).
//! When these inputs don't give the stored fee, or the fee was set by job type (FEE-007), the
//! reason is unknown and the page leaves it out. Nothing here changes a fee. The Confirm page
//! (`portals`) and "Why was I charged?" (`server`) both read it.

use laftly_jobs::api::job_facts;
use laftly_payments::api::{
    Fee, FeeMode, JobCodes, JobFeeFacts, Period as FeePeriod, RECURRING_MONTHS, StoredPickFee,
    Tier, period_fee_for, resolve_fee_facts,
};
use laftly_quotes::api::{Price, quoted_prices, visit_schedule_of};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::confirm::FeeBasis;
use crate::models::PicksError;
use crate::service::{ChosenTier, fee_inputs, stored_tier};

/// How the fee fixed at a pick was set. Amounts are in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeeSetBy {
    /// The price is set on site, so the category's usual visit fee was used (FEE-004).
    VisitFee,
    /// The quote's one price, or the price of the package the homeowner chose (PICK-053).
    Price(u64),
    /// The midpoint of a range or of an hourly estimate (FEE-003, FEE-043).
    Midpoint(u64),
    /// 4 months of a recurring price (REC-002, PICK-034).
    FourMonths(FeeBasis),
}

/// What a page may say about the fee fixed at one pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeeShown {
    /// The package the homeowner chose on a tiers quote, if any (PICK-053).
    pub package: Option<ChosenTier>,
    /// How the fee was set; `None` when no fee is charged or the reason is unknown.
    pub set_by: Option<FeeSetBy>,
}

/// PICK-021, PICK-053, FEE-005, FEE-007, FEE-031: the package chosen at `pick` and how its fee
/// `fixed` was set. The reason is `None` for a fee set by job type (flat fees, FEE-007), a
/// fee-free job type, a quote that no longer reads back, and inputs that give another fee than
/// the stored one, so a page never states a guess.
///
/// # Errors
///
/// [`PicksError::Quotes`] or [`PicksError::Database`] when a read fails.
pub async fn fee_shown(
    db: &mut PgConnection,
    pick: Uuid,
    fixed: &StoredPickFee,
) -> Result<FeeShown, PicksError> {
    let package = stored_tier(db, pick).await?;
    let set_by = if fixed.mode == FeeMode::Tiers && fixed.charged {
        set_by(db, package.as_ref(), fixed).await?
    } else {
        None
    };
    Ok(FeeShown { package, set_by })
}

/// Reads the picked quote and the job's fee facts for [`explained`].
async fn set_by(
    db: &mut PgConnection,
    package: Option<&ChosenTier>,
    fixed: &StoredPickFee,
) -> Result<Option<FeeSetBy>, PicksError> {
    let (job, business) = (fixed.job, fixed.business.0);
    let quotes = quoted_prices(db, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    let own = quotes
        .into_iter()
        .find(|q| q.business == business && !q.withdrawn);
    let Some(price) = own.and_then(|q| q.price) else {
        return Ok(None);
    };
    let schedule = visit_schedule_of(db, (job, business))
        .await
        .map_err(|_| PicksError::Quotes)?;
    let row = job_facts(db, job).await.map_err(|_| PicksError::Database)?;
    let codes = row.as_ref().map(|r| JobCodes {
        category: &r.category,
        job_types: &r.job_types,
    });
    // Unsettled facts are the emergency default: no other job is picked on unsettled facts (D-2331).
    let facts = resolve_fee_facts(db, codes)
        .await
        .map_err(|_| PicksError::Database)?
        .unwrap_or(JobFeeFacts::EMERGENCY_DEFAULT);
    let Some((quote, period, job)) = fee_inputs(&price, (package, schedule), facts) else {
        return Ok(None);
    };
    let Ok(Fee::Charged { basis, tier }) = period_fee_for(quote, period, job) else {
        return Ok(None);
    };
    Ok((tier.cents() == fixed.cents)
        .then(|| explained(&price, period, (basis, tier)))
        .flatten())
}

/// How `price` with its fee `period` set the fee of `tier`: no `basis` is a visit fee. `None` only
/// for an amount past `i64`, which no stored price reaches.
fn explained(
    price: &Price,
    period: Option<FeePeriod>,
    (basis, tier): (Option<u64>, Tier),
) -> Option<FeeSetBy> {
    let Some(cents) = basis else {
        return Some(FeeSetBy::VisitFee);
    };
    if period.is_some() {
        let monthly = (u128::from(cents) + RECURRING_MONTHS / 2) / RECURRING_MONTHS;
        return Some(FeeSetBy::FourMonths(FeeBasis {
            monthly_cents: i64::try_from(monthly).ok()?,
            basis_cents: i64::try_from(cents).ok()?,
            capped: Tier::for_basis(cents) != tier,
        }));
    }
    Some(match price {
        Price::Range { .. } | Price::Hourly { .. } => FeeSetBy::Midpoint(cents),
        _ => FeeSetBy::Price(cents),
    })
}
