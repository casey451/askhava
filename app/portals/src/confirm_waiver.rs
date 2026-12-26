//! Decides whether a Confirm is free, and releases a free one.
//!
//! A Confirm is free for a business's first win, a repeat customer or a job type with no fee.
//! Never break: a business with no sign-up row, or a server with no launch date set, never gets a
//! free first win. Both dates then count as the far future ([`join_dates`]).
//! Requirements: FEE-010, FEE-012, FEE-013, FEE-045, PICK-022.

use jiff::Timestamp;
use laftly_businesses::api::join_facts;
use laftly_catalog::api::trades_opened;
use laftly_payments::api::{
    BusinessId, FreeWinError, JoinDates, ReleaseError, ReleaseSink, Waiver, WinCheck,
    no_fee_release, waive_at_confirm,
};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

// --- How a $0 Confirm works ---------------------------------------------------------------------
// [`decide_at_confirm`] runs in the press's transaction, before any charge.
// [`release_no_fee`] runs after that transaction commits and hands the pick to the
// release sink, which settles and releases it once.
//
// If the server dies between the two, the next press finds the $0 already in the
// ledger, writes nothing new and hands the release over again. The sink's own row
// keeps it to one release.

/// The pick being confirmed: what [`decide_at_confirm`] and [`release_no_fee`] need.
#[derive(Clone, Copy, Debug)]
pub struct ConfirmedPick<'a> {
    /// The pick.
    pub pick: Uuid,
    /// The business confirming it, the pick's own (its `payments.pick_fee` row).
    pub business: BusinessId,
    /// The pick's job.
    pub job: Uuid,
    /// The introduction fee stored at the pick, in cents; 0 for a fee-free job type (FEE-005).
    pub fee_cents: u64,
    /// The customer's other jobs still on record (FEE-013).
    pub same_customer_jobs: &'a [Uuid],
}

// --- The two answers ----------------------------------------------------------------------------
// A fee is due, or none is. The route charges on the first and releases on the
// second.

/// What Confirm does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmFee {
    /// A fee is due: the route charges it.
    Charge,
    /// No fee is due ($0 recorded): the route calls [`release_no_fee`]. `Waiver::NotWaived` here
    /// is a fee-free job type (FEE-045).
    NoFee(Waiver),
}

/// Why the $0 decision or its release failed. No variant carries a value (R5, PRIV-016).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfirmWaiverError {
    /// The sign-up or category read failed.
    #[error("the join dates could not be read")]
    JoinDates,
    /// `waive_at_confirm` failed; `FreeWinError::Race` means press again.
    #[error("the free first win check failed")]
    FreeWin(#[from] FreeWinError),
    /// `no_fee_release` refused or the sink failed.
    #[error("the no-fee release failed")]
    Release(#[from] ReleaseError),
}

/// The dates that decide a free first win: when `business` signed up, when each of its trades
/// opened, and `launch`, the launch-date setting (`None`: no launch window). With no sign-up row
/// the join date is `Timestamp::MAX`. Read-only (FEE-010).
///
/// # Errors
/// [`ConfirmWaiverError::JoinDates`] when a read fails.
pub async fn join_dates(
    conn: &mut PgConnection,
    business: BusinessId,
    launch: Option<Timestamp>,
) -> Result<JoinDates, ConfirmWaiverError> {
    let facts = join_facts(conn, business.0)
        .await
        .map_err(|_| ConfirmWaiverError::JoinDates)?;
    let (joined, opened) = match facts {
        Some(facts) => {
            let opened = trades_opened(conn, facts.trades())
                .await
                .map_err(|_| ConfirmWaiverError::JoinDates)?;
            (facts.joined(), opened)
        }
        None => (Timestamp::MAX, Vec::new()),
    };
    Ok(JoinDates {
        joined,
        launch: launch.unwrap_or(Timestamp::MAX),
        trades_opened: opened,
    })
}

/// FEE-010 to FEE-013, FEE-045: reads the join dates and runs `waive_at_confirm` on
/// `conn`, the caller's Confirm transaction, before any charge; a repeat for the same job writes
/// nothing new. `secret` is the entity-key secret.
///
/// # Errors
/// [`ConfirmWaiverError::JoinDates`]; [`ConfirmWaiverError::FreeWin`].
pub async fn decide_at_confirm(
    conn: &mut PgConnection,
    secret: &SecretString,
    confirmed: ConfirmedPick<'_>,
    launch: Option<Timestamp>,
) -> Result<ConfirmFee, ConfirmWaiverError> {
    let dates = join_dates(conn, confirmed.business, launch).await?;
    let check = WinCheck {
        business: confirmed.business,
        job: confirmed.job,
        fee_cents: confirmed.fee_cents,
        dates: &dates,
        same_customer_jobs: confirmed.same_customer_jobs,
    };
    let waiver = waive_at_confirm(conn, secret, check).await?;
    Ok(match waiver {
        Waiver::NotWaived if confirmed.fee_cents > 0 => ConfirmFee::Charge,
        decided => ConfirmFee::NoFee(decided),
    })
}

/// FEE-012, PICK-022: after the $0 decision committed, clears the pick through
/// `no_fee_release` with its own business and job and hands it to `sink` once per call; the sink
/// releases once however often it is called.
///
/// # Errors
/// [`ConfirmWaiverError::Release`]: no $0 decision for the pick's own pair, or the sink failed.
pub async fn release_no_fee<R: ReleaseSink>(
    conn: &mut PgConnection,
    sink: &R,
    confirmed: ConfirmedPick<'_>,
) -> Result<(), ConfirmWaiverError> {
    let pair = (confirmed.business.0, confirmed.job);
    let cleared = no_fee_release(conn, confirmed.pick, pair).await?;
    sink.release(cleared).await?;
    Ok(())
}
