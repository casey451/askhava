//! The stored pick in the shapes that the $0 decision, the charge and the page read.
//!
//! Never break: the amount always comes from the fee stored at the pick, never from the browser.
//! Requirements: FEE-001, FEE-005, FEE-013, FEE-016, INT-032.

use jiff::Timestamp;
use laftly_intake::api::{job_homeowner, jobs_of_contact};
use laftly_payments::api::{PickNow, Press, StoredPickFee, tier_of_fee};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::ConfirmFailure;
use super::access::Mine;
use super::page_view::PageFee;
use crate::confirm_moves::Pressed;
use crate::confirm_waiver::ConfirmedPick;

/// The amount fixed at the pick, as the page states it. When the fee table changed after the pick,
/// the amount stays as it was and the page names no size of job (FEE-005).
pub(super) fn shown_fee(fee: &StoredPickFee) -> PageFee {
    if fee.charged {
        PageFee::Charged {
            cents: fee.cents,
            tier: tier_of_fee(fee.cents),
            basis: None,
        }
    } else {
        PageFee::Free
    }
}

/// The other jobs of the homeowner who made the pick, so a repeat customer is found. Empty when no
/// open request led to the job. Jobs added by an ALSO reply count too (FEE-013, INT-032).
pub(super) async fn her_jobs(
    conn: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<Uuid>, ConfirmFailure> {
    let Some(her) = job_homeowner(conn, job)
        .await
        .map_err(|_| ConfirmFailure::Pick)?
    else {
        return Ok(Vec::new());
    };
    jobs_of_contact(conn, her.contact)
        .await
        .map_err(|_| ConfirmFailure::Pick)
}

/// FEE-013: the pick for `confirm_waiver`: its own business, job and stored fee, and `jobs`, the
/// homeowner's jobs from [`her_jobs`].
pub(super) const fn confirmed<'a>(mine: &Mine, jobs: &'a [Uuid]) -> ConfirmedPick<'a> {
    ConfirmedPick {
        pick: mine.pick,
        business: mine.fee.business,
        job: mine.fee.job,
        fee_cents: mine.fee.cents,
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
