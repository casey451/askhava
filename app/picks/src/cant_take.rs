//! Lets a business say "Can't take it" and ends its waiting pick at once, with no fee.
//!
//! The pick notice carries the page's link ([`cant_take_link`]); only an owner or a "Confirm and
//! billing" member may press it. [`cant_take`] ends the pick, holds nothing against the business
//! and moves the pick to the homeowner's backup, or returns the job to Quotes ready. The
//! homeowner's text is queued after that move.
//! A pick already confirmed ends through `connect::end_pending`, so a charge that still succeeds is
//! refunded and nothing is released. A job that has just become final gets no backup and no text.
//! [`end_for_fee_terms`] ends a waiting pick the same way when the owner changed the fee mode after
//! the pick, but only if no charge may still succeed.
//! Requirements: FEE-005, FEE-016, FEE-017, FEE-021, OPS-034, PICK-046, PICK-047, PICK-050.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_core::api::{Guarded, brand};
use laftly_jobs::api::{JobStatus, current, move_to};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    end_intent_unless_charging, end_pick_intent, fee_terms_in_force, pick_fee,
};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::backup_choice::{Backup, backup_choice};
use crate::connect::{PendingEnd, end_pending};
use crate::models::{self, PicksError};
use crate::pick_ended::{pick_business, queue_backup_text};
use crate::status::{PickStatus, awaits_charge, awaits_confirm};

/// PICK-050: the on-domain address of pick `pick`'s "Can't take it" page: the pick ID
/// only, no token, secret or homeowner detail.
#[must_use]
pub fn cant_take_link(pick: Uuid) -> String {
    format!("https://{}/b/picks/{pick}/cant-take", brand().domain())
}

/// PICK-050: the job of pick `pick`, locked, while it waits for `business`'s Confirm; `None`
/// for another business's pick or one that no longer waits (the page then acts on nothing).
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn cant_take_job(
    tx: &mut PgConnection,
    pick: Uuid,
    business: Uuid,
) -> Result<Option<Uuid>, PicksError> {
    let row = sqlx::query_scalar!(
        "SELECT job_id FROM picks.pick WHERE id = $1 AND business_id = $2 AND status = $3 \
         FOR UPDATE",
        pick,
        business,
        PickStatus::AwaitingConfirm.code(),
    )
    .fetch_optional(tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(row)
}

/// PICK-050, PICK-047, PICK-046: inside the caller's transaction, ends waiting pick `pick`
/// of `job` at once as `cant_take` (no fee, never counted against the business) and moves it to
/// the backup she named ([`Backup::Moved`], queuing her PICK-047 text event); [`Backup::NoBackup`]
/// queues her PICK-046 text event (not on a paused job). With no pick waiting after it, the job returns from Awaiting
/// confirm to Quotes ready. `paused` is the job's homeowner pause (CON-029). A pick no longer
/// waiting is [`Backup::Done`]. FEE-021: on a job in Payment pending the pick ends
/// through `end_pending` as `cant_take` (its intent ended, a later success refunded, the job back
/// to Quotes ready), so the business is never charged for it nor given her details. A job in a
/// final status goes the same way: the pick and its intent end, [`Backup::Done`], no text.
///
/// # Errors
///
/// [`PicksError::Database`], [`PicksError::Job`], [`PicksError::MovedOn`] (roll back) or the
/// backup move's errors.
pub async fn cant_take(
    tx: &mut PgConnection,
    (pick, job): (Uuid, Uuid),
    paused: bool,
    (actor, at): (Actor, Timestamp),
) -> Result<Backup, PicksError> {
    let status = current(tx, job).await.map_err(|_| PicksError::Job)?.status;
    if awaits_charge(status) || status.is_final() {
        return end_pending(tx, (pick, job), PendingEnd::CantTake, (actor, at)).await;
    }
    end_waiting(tx, (pick, job), "cant_take", paused, (actor, at)).await
}

/// PICK-050, PICK-047, PICK-046, OPS-034, FEE-005, FEE-016, FEE-017: inside the
/// caller's transaction, ends waiting pick `pick` of `job` whose fee terms changed before its
/// Confirm. It locks the pick row first (always `picks.pick` before `payments.pick_intent`), and
/// only when the job is in Awaiting confirm and the pick's stored fee has another mode than the
/// terms in force, and `payments` ended the pick's intent because no charge of it may still
/// succeed, ends the pick as `cancelled` with `fee_terms_changed` (no fee, never `expired`, never
/// counted against the business), moves it to her backup with her PICK-047 text or queues her PICK-046 text, as
/// [`cant_take`] does. Every other case changes nothing and is [`Backup::Done`].
///
/// # Errors
///
/// [`PicksError::Database`] for a failed read or write, [`PicksError::Job`],
/// [`PicksError::MovedOn`] (roll back) or the backup move's errors.
pub async fn end_for_fee_terms(
    tx: &mut PgConnection,
    (pick, job): (Uuid, Uuid),
    paused: bool,
    (actor, at): (Actor, Timestamp),
) -> Result<Backup, PicksError> {
    match models::lock_waiting(tx, pick).await? {
        Some((waiting_job, _)) if waiting_job == job => {}
        _ => return Ok(Backup::Done),
    }
    let status = current(tx, job).await.map_err(|_| PicksError::Job)?.status;
    if !awaits_confirm(status) {
        return Ok(Backup::Done);
    }
    let Some(fee) = pick_fee(tx, pick).await.map_err(|_| PicksError::Database)? else {
        return Ok(Backup::Done);
    };
    let terms = fee_terms_in_force(tx)
        .await
        .map_err(|_| PicksError::Database)?;
    if fee.mode == terms.mode() {
        return Ok(Backup::Done);
    }
    let ended = end_intent_unless_charging(tx, pick, at).await;
    if !ended.map_err(|_| PicksError::Database)? {
        return Ok(Backup::Done);
    }
    end_waiting(tx, (pick, job), "fee_terms_changed", paused, (actor, at)).await
}

/// PICK-050, PICK-047, PICK-046: ends waiting pick `pick` as `cancelled` with
/// `reason`, ends its PaymentIntent if one is still open (FEE-021: a charge in flight that succeeds
/// later is refunded), moves it to her backup, returns the job to Quotes ready when no pick waits, and only
/// after that move queues her PICK-047 text (moved) or, with no pause, her PICK-046 text (no
/// backup) at the job's new version.
async fn end_waiting(
    tx: &mut PgConnection,
    (pick, job): (Uuid, Uuid),
    reason: &str,
    paused: bool,
    (actor, at): (Actor, Timestamp),
) -> Result<Backup, PicksError> {
    if !models::end_pick(tx, pick, reason, at).await? {
        return Ok(Backup::Done);
    }
    end_pick_intent(tx, pick, at)
        .await
        .map_err(|_| PicksError::Database)?;
    let backup = backup_choice(tx, pick, paused, (actor, at)).await?;
    let status = current(tx, job).await.map_err(|_| PicksError::Job)?.status;
    if awaits_confirm(status) && models::waiting_pick(tx, job).await?.is_none() {
        let arrow = (JobStatus::AwaitingConfirm, JobStatus::QuotesReady);
        match move_to(tx, job, arrow, at, actor).await {
            Ok(Guarded::Applied(())) => {}
            Ok(Guarded::MovedOn) => return Err(PicksError::MovedOn),
            Err(_) => return Err(PicksError::Job),
        }
    }
    let business = pick_business(tx, pick).await?;
    queue_backup_text(tx, (job, pick, business), (backup, paused), at).await?;
    Ok(backup)
}
