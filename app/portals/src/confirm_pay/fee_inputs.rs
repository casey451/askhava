//! The stored pick in the shapes that the $0 decision, the charge and the page read.
//!
//! Never break: the amount always comes from the fee stored at the pick, never from the browser.
//! Requirements: FEE-001, FEE-005, FEE-013, FEE-016, INT-032.

use jiff::Timestamp;
use laftly_intake::api::{job_homeowner, jobs_of_contact};
use laftly_payments::api::{
    Fee, FeeJob, FeeMode, FeeQuote, PeriodJob, PickNow, PickedFee, Press, RecurringCap, Service,
    StoredPickFee, Tier, VisitTier, fee_at_pick,
};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::access::Mine;
use crate::confirm_moves::Pressed;
use crate::confirm_waiver::ConfirmedPick;

/// The tier a stored fee of `cents` is (FEE-001).
fn tier_of(cents: u64) -> Option<Tier> {
    [Tier::Small, Tier::Medium, Tier::Large]
        .into_iter()
        .find(|t| t.cents() == cents)
}

/// The amount and tier fixed at the pick. Its `basis` stays empty, because the page takes how the
/// fee was set from [`FeeWords`] (FEE-005).
pub(super) fn shown_fee(fee: &StoredPickFee) -> Fee {
    match tier_of(fee.cents).filter(|_| fee.charged) {
        Some(tier) => Fee::Charged { basis: None, tier },
        None => Fee::FeeFree { basis: None },
    }
}

/// The stored fee in the shape the $0 decision reads, which uses its amount only. None when a
/// charged fee matches no tier (FEE-005).
pub(super) fn picked_fee(fee: &StoredPickFee) -> Option<PickedFee> {
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: !fee.charged,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let tier = tier_of(fee.cents);
    if fee.charged && tier.is_none() {
        return None;
    }
    fee_at_pick(FeeQuote::Fixed(fee.cents), None, job, FeeMode::Flat, tier).ok()
}

/// The other jobs of the homeowner who made the pick, so a repeat customer is found. Empty when no
/// open request led to the job. Jobs added by an ALSO reply count too (FEE-013, INT-032).
pub(super) async fn her_jobs(conn: &mut PgConnection, job: Uuid) -> Result<Vec<Uuid>, ()> {
    let Some(her) = job_homeowner(conn, job).await.map_err(|_| ())? else {
        return Ok(Vec::new());
    };
    jobs_of_contact(conn, her.contact).await.map_err(|_| ())
}

/// FEE-013: the pick for `confirm_waiver`: its own business and job, and `jobs`, the homeowner's
/// jobs from [`her_jobs`].
pub(super) const fn confirmed<'a>(
    mine: &Mine,
    picked: &'a PickedFee,
    jobs: &'a [Uuid],
) -> ConfirmedPick<'a> {
    ConfirmedPick {
        pick: mine.pick,
        business: mine.fee.business,
        job: mine.fee.job,
        picked,
        same_customer_jobs: jobs,
    }
}

/// FEE-005, FEE-016: the press of exactly the stored fee, with `card` and press `id`.
pub(super) fn press_of<'a>(
    mine: &Mine,
    card: &'a str,
    id: Uuid,
    emergency: bool,
) -> Option<Press<'a>> {
    Some(Press {
        pick: mine.pick,
        business: mine.fee.business,
        job: mine.fee.job,
        amount_cents: u32::try_from(mine.fee.cents).ok()?,
        payment_method: card,
        press: id,
        emergency,
        now: PickNow::Payable,
    })
}

/// The press of `mine`'s pick on `job` at `now`, for `confirm_moves`.
pub(super) const fn pressed_of(mine: &Mine, job: Uuid, now: Timestamp) -> Pressed {
    Pressed {
        pick: mine.pick,
        job,
        business: mine.fee.business.0,
        now,
    }
}
