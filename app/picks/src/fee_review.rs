//! Counts confirmed quotes near a fee threshold for the owner.
//!
//! This read-only review uses the same pricing rules as a pick. It never issues a charge.
//! Requirements: FEE-033, PICK-053.

use std::collections::HashMap;

use laftly_payments::api::{
    JobFeeFacts, LAST_BASES, TierEdgeFlag, TierEdgeRule, period_fee_for, tier_edge_flag,
};
use laftly_quotes::api::{Price, ReviewPrice, recent_prices};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::PicksError;
use crate::service::{ChosenTier, fee_inputs};

/// FEE-033: quote counts for one business under review, with no automatic action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeReview {
    /// The business for the owner to review.
    pub business: Uuid,
    /// Quotes priced just below an edge.
    pub near: usize,
    /// Quotes with a known basis.
    pub known: usize,
    /// Confirmed quotes in this sample.
    pub total: usize,
}

/// FEE-033: count each quote once, and only use a package the homeowner actually chose.
/// Rank before skipping missing bases so older prices never replace unknown ones.
///
/// # Errors
/// [`PicksError::Database`] or [`PicksError::Quotes`] if either batch read fails.
pub async fn edge_reviews(
    db: &mut PgConnection,
    rule: TierEdgeRule,
) -> Result<Vec<EdgeReview>, PicksError> {
    let limit = i64::try_from(LAST_BASES).map_err(|_| PicksError::Database)?;
    let rows = recent_prices(db, limit)
        .await
        .map_err(|_| PicksError::Quotes)?;
    let chosen = review_packages(db, &rows).await?;
    let mut out = Vec::new();
    for group in rows.chunk_by(|a, b| a.business == b.business) {
        let bases: Vec<_> = group
            .iter()
            .filter_map(|r| {
                let tier = chosen.get(&(r.job, r.business));
                // Fee exemptions and caps affect the charge, never the price basis.
                let facts = JobFeeFacts {
                    one_time: false,
                    ..JobFeeFacts::EMERGENCY_DEFAULT
                };
                let (quote, period, job) =
                    fee_inputs(r.price.as_ref()?, (tier, r.schedule), facts)?;
                period_fee_for(quote, period, job).ok()?.basis()
            })
            .collect();
        if let TierEdgeFlag::Flagged { near } = tier_edge_flag(rule, &bases) {
            out.push(EdgeReview {
                business: group[0].business,
                near,
                known: bases.len(),
                total: group.len(),
            });
        }
    }
    Ok(out)
}

/// Fetch selected packages in one read, only for jobs with a tiered price in the sample.
async fn review_packages(
    db: &mut PgConnection,
    rows: &[ReviewPrice],
) -> Result<HashMap<(Uuid, Uuid), ChosenTier>, PicksError> {
    let jobs: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.price, Some(Price::Tiers(_))))
        .map(|r| r.job)
        .collect();
    let mut chosen = HashMap::new();
    if !jobs.is_empty() {
        let picks = sqlx::query!(
            "SELECT DISTINCT ON (job_id, business_id) job_id, business_id, tier_index, tier_name, tier_cents
             FROM picks.pick WHERE job_id = ANY($1) AND tier_index IS NOT NULL
             ORDER BY job_id, business_id, picked_at DESC, id DESC",
            &jobs
        ).fetch_all(db).await.map_err(laftly_core::api::database_failure(PicksError::Database))?;
        for p in picks {
            if let (Some(index), Some(name), Some(cents)) =
                (p.tier_index, p.tier_name, p.tier_cents)
            {
                chosen.insert(
                    (p.job_id, p.business_id),
                    ChosenTier {
                        index: usize::try_from(index).map_err(|_| PicksError::Database)?,
                        name,
                        cents: u64::try_from(cents).map_err(|_| PicksError::Database)?,
                    },
                );
            }
        }
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laftly_payments::api::VisitTier;
    use laftly_quotes::api::Period;

    /// FEE-033, FEE-044, FEE-045: the review uses the price basis even when the fee is
    /// waived or capped. A visit without an estimate has no basis under either visit tier.
    fn check_basis(price: Price, tier: Option<&ChosenTier>, expected: Option<u64>) {
        for dollars in [25, 75] {
            let visit_tier = VisitTier::from_dollars(dollars).expect("valid visit tier");
            for (one_time, fee_free) in [(false, false), (false, true), (true, false), (true, true)]
            {
                let facts = JobFeeFacts {
                    visit_tier,
                    fee_free,
                    one_time,
                };
                let (quote, period, job) =
                    fee_inputs(&price, (tier, None), facts).expect("valid price");
                let fee = period_fee_for(quote, period, job).expect("valid fee");
                assert_eq!(fee.basis(), expected, "{price:?}, {facts:?}");
            }
        }
    }

    #[test]
    fn review_basis_is_independent_of_fee_exemptions_and_caps() {
        check_basis(Price::Firm(49_999), None, Some(49_999));
        check_basis(
            Price::Range {
                low: 40_000,
                high: 59_999,
                on_site: false,
            },
            None,
            Some(49_999),
        );
        check_basis(
            Price::Hourly {
                rate: 10_000,
                hours: Some((3, 6)),
            },
            None,
            Some(45_000),
        );
        check_basis(
            Price::Hourly {
                rate: 10_000,
                hours: None,
            },
            None,
            None,
        );
        check_basis(Price::VisitFee(7_500), None, None);
        check_basis(
            Price::Monthly {
                cents: 100_000,
                period: Period::Month,
                setup: Some(500),
            },
            None,
            Some(400_000),
        );
        let tier = ChosenTier {
            index: 1,
            name: "B".into(),
            cents: 49_999,
        };
        let packages = Price::Tiers(vec![("A".into(), 8_000), (tier.name.clone(), tier.cents)]);
        check_basis(packages, Some(&tier), Some(49_999));
    }
}
