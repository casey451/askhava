//! The Confirm press's second license check and its move to Payment pending.
//!
//! A license or account can lapse between the pick and the press, so both are read again before any
//! money moves.
//! Never break: a refusal ends the pick and charges nothing, and a job that already moved on rolls
//! the press back, so a free first win recorded in it is not used up.
//! Requirements: JOB-013, JOB-014, PICK-019, PICK-020, PICK-044, PICK-046, PICK-047, FEE-020,
//! OPS-024.

use jiff::Timestamp;
use laftly_businesses::api::business;
use laftly_catalog::api::category;
use laftly_jobs::api::{current, job_facts};
use laftly_licensing::api::{LicenseKind, bound_roc_number};
use laftly_ops::api::Actor;
use laftly_payments::api::{ChargeOutcome, end_intent_unless_charging, press_may_charge};
use laftly_picks::api::{
    ConfirmMove, PendingEnd, Refusal, StoredFacts, check_at_confirm, confirm_deadline,
    confirm_move, end_pending, refuse_confirm,
};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::status::press_retries;

// --- Two steps of one press ---------------------------------------------------------------------
// 1. [`recheck`]: may this business still take the job? It reads stored
// results only, never a live lookup: the account's status and, where the trade
// needs a state license, the latest stored license check. A missing fact is a
// refusal, never a pass. It is called after the fee terms are accepted and
// before any $0 or charge decision. The first press must come before the
// Confirm deadline. A retry, for example after a declined card, may run past
// it.
//
// 2. [`press_move`]: moves the job to Payment pending, after the $0 or charge
// decision and in the same transaction. A paid press that will attempt no
// charge moves nothing, so the business keeps its Confirm window.

/// The press's own transaction.
pub(crate) type Tx = sqlx::Transaction<'static, sqlx::Postgres>;

/// One press: the waiting pick, its job and business, and the press's time.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pressed {
    /// The waiting pick.
    pub pick: Uuid,
    /// Its job.
    pub job: Uuid,
    /// Its business.
    pub business: Uuid,
    /// The press's time.
    pub now: Timestamp,
}

/// Why [`press_move`] moved nothing and the press goes no further.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A paid press carried no `pm_…` card (FEE-014).
    NoCard,
    /// Charges are paused (OPS-024).
    Paused,
    /// The business has no Stripe customer and one could not be made.
    NoCustomer,
    /// The job left Awaiting confirm and Payment pending: the pick ended.
    Ended,
}

// --- Reading the facts --------------------------------------------------------------------------
// A license's end date and a bond's end are stored nowhere, so they can't be
// checked here. What can be is whether the latest stored check of the license
// still counts. A trade that needs no ROC license skips that read.

/// Whether `job`'s category needs an ROC class, from its facts row and the catalog's
/// license kind; `None` for a job with no facts row (no category has the empty code), an unknown
/// category or an unreadable kind.
async fn needs_roc(tx: &mut PgConnection, job: Uuid) -> Result<Option<bool>, ()> {
    let facts = job_facts(tx, job).await.map_err(|_| ())?;
    let code = facts.map(|f| f.category).unwrap_or_default();
    let stored = category(tx, &code).await.map_err(|_| ())?;
    let kind = stored.and_then(|c| LicenseKind::parse(&c.license_kind).ok());
    Ok(kind.map(|k| matches!(k, LicenseKind::Roc | LicenseKind::RocAndStateAgency)))
}

/// Whether the business may confirm now. The deadline and the account come first. Only a trade that
/// needs a state (ROC) license also needs its number and a fresh stored check; with no number that
/// check fails. A missing job fact or an unknown license kind is a license refusal. A database
/// failure goes up to the press (PICK-020).
async fn verdict(
    tx: &mut PgConnection,
    p: Pressed,
    deadline: Timestamp,
) -> Result<Result<(), Refusal>, ()> {
    let facts = StoredFacts {
        account: business(tx, p.business).await.map_err(|_| ())?.status,
        license_ends_on: None,
        bond_cancelled_on: None,
    };
    if let Err(reason) = facts.check_window_and_account(p.now, deadline) {
        return Ok(Err(reason));
    }
    match needs_roc(tx, p.job).await? {
        Some(false) => return Ok(Ok(())),
        None => return Ok(Err(Refusal::License)),
        Some(true) => {}
    }
    let number = bound_roc_number(tx, p.business).await.map_err(|_| ())?;
    let ids = (p.business, number.as_deref().unwrap_or_default());
    let checked = check_at_confirm(tx, ids, facts, (p.now, deadline)).await;
    checked.map_err(|_| ())
}

/// Ends the pick on a refusal ([`ChargeOutcome::MovedOn`]), unless an earlier charge can still go
/// through ([`ChargeOutcome::Pending`], nothing changed) (PICK-020, JOB-013, JOB-014, FEE-020).
///
/// # Errors
/// `()` when a read or the ending fails; the transaction rolls back.
pub(crate) async fn recheck(mut tx: Tx, p: Pressed) -> Result<Result<Tx, ChargeOutcome>, ()> {
    let status = current(&mut tx, p.job).await.map_err(|_| ())?.status;
    let Some(retry) = press_retries(status) else {
        return Ok(Ok(tx));
    };
    let deadline = if retry {
        Timestamp::MAX
    } else {
        let due = confirm_deadline(&mut tx, p.pick).await.map_err(|_| ())?;
        due.unwrap_or(Timestamp::MAX)
    };
    let Err(refusal) = verdict(&mut tx, p, deadline).await? else {
        return Ok(Ok(tx));
    };
    let by = (Actor::Business(p.business), p.now);
    let ids = (p.pick, p.job);
    if retry {
        let ended = end_pending(&mut tx, ids, PendingEnd::Ineligible, by).await;
        ended.map_err(|_| ())?;
    } else {
        let idle = end_intent_unless_charging(&mut tx, p.pick, p.now).await;
        if !idle.map_err(|_| ())? {
            tx.rollback().await.map_err(|_| ())?;
            return Ok(Err(ChargeOutcome::Pending));
        }
        let ended = refuse_confirm(&mut tx, ids, refusal, false, by).await;
        ended.map_err(|_| ())?;
    }
    tx.commit().await.map_err(|_| ())?;
    Ok(Err(ChargeOutcome::MovedOn))
}

/// OPS-024: why a paid press (`paid`: its card and whether its business has a Stripe
/// customer) will attempt no charge now; `None` for a $0 press or one that will.
async fn paid_stop(tx: &mut PgConnection, paid: Option<(&str, bool)>) -> Result<Option<Stop>, ()> {
    let Some((card, customer)) = paid else {
        return Ok(None);
    };
    if !card.starts_with("pm_") {
        return Ok(Some(Stop::NoCard));
    }
    if !press_may_charge(tx).await.map_err(|_| ())? {
        return Ok(Some(Stop::Paused));
    }
    Ok((!customer).then_some(Stop::NoCustomer))
}

/// JOB-013, JOB-014, PICK-019, FEE-020, OPS-024: the press's move to Payment pending,
/// after the $0 decision (`paid` none) or the charge decision, ending `tx`. A paid press that
/// will attempt no charge commits and moves nothing ([`Stop::NoCard`], [`Stop::Paused`],
/// [`Stop::NoCustomer`]). Otherwise `picks::api::confirm_move` runs and the press commits
/// (`None`: go on to the release or the charge), a job already in Payment pending (a retry)
/// included; a job that left both statuses rolls the press back and ends the pick through
/// `picks::api::end_pending` as `payment_failed` in a new transaction ([`Stop::Ended`]).
///
/// # Errors
/// `()` when a read, the move or the ending fails.
pub(crate) async fn press_move(
    mut tx: Tx,
    pool: &PgPool,
    p: Pressed,
    paid: Option<(&str, bool)>,
) -> Result<Option<Stop>, ()> {
    if let Some(stop) = paid_stop(&mut tx, paid).await? {
        tx.commit().await.map_err(|_| ())?;
        return Ok(Some(stop));
    }
    let ids = (p.pick, p.job);
    let moved = confirm_move(&mut tx, ids, p.now).await.map_err(|_| ())?;
    if moved != ConfirmMove::Lost {
        tx.commit().await.map_err(|_| ())?;
        return Ok(None);
    }
    tx.rollback().await.map_err(|_| ())?;
    let mut tx = pool.begin().await.map_err(|_| ())?;
    let by = (Actor::Business(p.business), p.now);
    let ended = end_pending(&mut tx, ids, PendingEnd::PaymentFailed, by).await;
    ended.map_err(|_| ())?;
    tx.commit().await.map_err(|_| ())?;
    Ok(Some(Stop::Ended))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laftly_businesses::api::{Checks, Event, PauseReason, apply, create};
    use laftly_jobs::api::{create as create_job, record_job_facts};

    async fn active(db: &mut PgConnection, now: Timestamp) -> Uuid {
        let id = create(db, false, now).await.expect("business");
        let checks = Checks {
            code_done: true,
            match_passed: true,
            flagged: false,
        };
        apply(db, id, Event::Checked(checks), Actor::System, now)
            .await
            .expect("active");
        id
    }

    async fn press(db: &mut PgConnection, business: Uuid, now: Timestamp) -> Pressed {
        let job = create_job(db, now, false, Actor::System)
            .await
            .expect("job");
        Pressed {
            pick: Uuid::new_v4(),
            job,
            business,
            now,
        }
    }

    /// PICK-020: a trade with no ROC license never reads the ROC store, which is broken here.
    #[sqlx::test(
        migrator = "laftly_core::api::MIGRATOR",
        fixtures("../../../tests/integration/fixtures/confirm_roc_unavailable.sql")
    )]
    async fn exempt_confirm_checks_window_and_account_without_roc_storage(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        laftly_catalog::api::load_embedded(&mut db)
            .await
            .expect("catalog");
        let now = Timestamp::now();
        let business = active(&mut db, now).await;
        let p = press(&mut db, business, now).await;
        let due = now + jiff::SignedDuration::from_mins(5);
        record_job_facts(&mut db, p.job, "handyman", &["door repair".to_owned()])
            .await
            .expect("exempt job");
        assert_eq!(verdict(&mut db, p, due).await, Ok(Ok(())));
        assert_eq!(verdict(&mut db, p, now).await, Ok(Err(Refusal::Expired)));

        let required = press(&mut db, business, now).await;
        assert_eq!(
            verdict(&mut db, required, due).await,
            Ok(Err(Refusal::License))
        );
        record_job_facts(
            &mut db,
            required.job,
            "plumbing_repair",
            &["leak repair".to_owned()],
        )
        .await
        .expect("ROC job");
        assert_eq!(verdict(&mut db, required, due).await, Err(()));

        let pause = Event::Pause(PauseReason::Owner);
        apply(&mut db, business, pause, Actor::System, now)
            .await
            .expect("pause");
        assert_eq!(verdict(&mut db, p, due).await, Ok(Err(Refusal::Account)));
    }
}
