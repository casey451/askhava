//! Leaving the service from the portal, and the optional reason a business gives.
//!
//! Only the owner can leave, after a fresh code. [`leave`] does everything in one transaction: it
//! closes the account, passes each waiting pick to the homeowner's backup, withdraws open quotes,
//! marks saved cards removed, ends every session and sign-in link, and queues one task per card to
//! detach it at Stripe.
//! Never break: the ledger and earlier audit rows stay. A card that Stripe doesn't detach right
//! after the commit is left to its queued task.
//! [`pause_reason`] stores the answer the pause screen asks for after 14 days.
//! Requirements: BIZ-051, BIZ-054, SEC-038, PICK-047, PICK-051.

use askama::Template;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::AdapterError;
use laftly_businesses::api::{
    AskedBy, BusinessesError, LeaveReason, ReasonAnswer, leave as leave_now, record_pause_reason,
    record_reason,
};
use laftly_core::api::{HandlerError, NewTask, enqueue};
use laftly_intake::api::paused_by_homeowner;
use laftly_ops::api::{Actor, AuditEntry, audit_once, audited};
use laftly_payments::api::{BusinessId, detach_id, remove_saved_cards, removed_card_for_detach};
use laftly_picks::api::{Backup, end_for_leaving, waiting_picks_of};
use laftly_quotes::api::LeavingQuotes;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool, Postgres, pool::PoolConnection};

use crate::business_auth::{BusinessPrincipal, Need};
use crate::business_portal::{SensitiveChange, StepUpError, require_step_up};

/// The leave page's route.
pub const LEAVE_ROUTE: &str = "/b/leave";
/// The pause question's route.
pub const PAUSE_REASON_ROUTE: &str = "/b/pause-reason";

/// Which screen [`leave_page`] shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveScreen {
    /// What leaving does and the button; `ask` adds the BIZ-054 question.
    Leave {
        /// The business was never asked the reason.
        ask: bool,
    },
    /// The BIZ-054 question after a pause past 14 days.
    PauseAsk,
    /// The business has left.
    Left,
}

#[derive(Template)]
#[template(path = "business_leave.html")]
struct LeaveView<'a> {
    name: &'a str,
    left: bool,
    leaving: bool,
    ask: bool,
    reasons: Vec<(&'static str, &'static str)>,
    action: &'static str,
    csrf: &'a str,
}

/// BIZ-051, BIZ-054, A11Y-030: the leave, pause-question or left screen; the choices in
/// [`LeaveReason::ALL`] order, "Busy for a while" first with its BUSY line, none selected.
///
/// # Errors
///
/// A template render failure.
pub fn leave_page(screen: LeaveScreen, csrf: &str) -> Result<String, askama::Error> {
    let (left, leaving, ask) = match screen {
        LeaveScreen::Leave { ask } => (false, true, ask),
        LeaveScreen::PauseAsk => (false, false, true),
        LeaveScreen::Left => (true, false, false),
    };
    LeaveView {
        name: laftly_core::api::brand().display_name(),
        left,
        leaving,
        ask,
        reasons: LeaveReason::ALL.map(|r| (r.code(), r.label())).to_vec(),
        action: if leaving {
            LEAVE_ROUTE
        } else {
            PAUSE_REASON_ROUTE
        },
        csrf,
    }
    .render()
}

/// BIZ-051: removes a saved card at Stripe (`POST /v1/payment_methods/{pm}/detach`); the
/// composition's Stripe client implements it.
pub trait CardDetach {
    /// Detaches `payment_method` (`pm_…`) from its customer.
    fn detach(&self, payment_method: &str)
    -> impl Future<Output = Result<(), AdapterError>> + Send;
}

/// Why [`leave`] changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LeaveError {
    /// Only the owner may leave.
    #[error("only the owner may leave")]
    NotOwner,
    /// No code from the last 5 minutes (SEC-038); the refusal is logged.
    #[error("a fresh code is needed")]
    NeedsCode,
    /// The business already left.
    #[error("the business already left")]
    AlreadyLeft,
    /// A database call failed; nothing changed.
    #[error("leaving failed")]
    Database,
}

/// What leaving did (BIZ-051).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// Each ended pick's job and what its backup move did; the caller sends her PICK-047 or
    /// PICK-046 text from it.
    pub picks: Vec<(Uuid, Backup)>,
    /// Quotes withdrawn.
    pub quotes: u64,
    /// Saved cards removed.
    pub cards: usize,
    /// Cards Stripe did not detach (marked removed here all the same).
    pub detach_failed: usize,
    /// Sessions ended.
    pub sessions: u64,
}

/// BIZ-051, BIZ-054, SEC-038: the owner's leave button with the optional `answer`; see the
/// module comment. The step-up check runs before the transaction, so its refusal event is kept.
///
/// # Errors
///
/// [`LeaveError`]; on any error nothing changed.
pub async fn leave<D: CardDetach + Sync>(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (answer, detach): (Option<&ReasonAnswer>, &D),
    now: Timestamp,
) -> Result<Left, LeaveError> {
    let result = commit_leave(db, principal, answer, now).await?;
    Ok(detach_cards(result, detach, ConfirmOn::Borrowed(db)).await)
}

async fn commit_leave(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    answer: Option<&ReasonAnswer>,
    now: Timestamp,
) -> Result<(Left, Vec<String>), LeaveError> {
    if !principal.owner {
        return Err(LeaveError::NotOwner);
    }
    let step = (SensitiveChange::SavedCard, LEAVE_ROUTE);
    // Only a recorded refusal should prompt for a code. A failed lookup
    // or refusal write must reach the route as a service failure.
    require_step_up(db, principal, step, now).await?;
    leave_in_one(db, principal.business, answer, now).await
}

fn db_err<E>(_: E) -> LeaveError {
    LeaveError::Database
}

/// The one transaction of [`leave`]; returns what it did and the cards to detach.
async fn leave_in_one(
    db: &mut PgConnection,
    business: Uuid,
    answer: Option<&ReasonAnswer>,
    now: Timestamp,
) -> Result<(Left, Vec<String>), LeaveError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    if let Err(error) = leave_now(&mut tx, business, now).await {
        // Release the failed attempt before classifying a concurrent departure.
        tx.rollback().await.map_err(db_err)?;
        return Err(leave_failure(db, business, error).await);
    }
    record_reason(&mut tx, business, (AskedBy::Left, answer), now)
        .await
        .map_err(db_err)?;
    let waiting = waiting_picks_of(&mut tx, business).await.map_err(db_err)?;
    let jobs = waiting.iter().map(|&(_, job)| job);
    let locked = LeavingQuotes::lock(&mut tx, business, jobs)
        .await
        .map_err(db_err)?;
    let picks = end_picks(&mut tx, business, waiting, now).await?;
    let quotes = locked.withdraw(&mut tx, now).await.map_err(db_err)?;
    let cards = remove_saved_cards(&mut tx, BusinessId(business))
        .await
        .map_err(db_err)?;
    queue_detaches(&mut tx, business, &cards, now).await?;
    let sessions = end_sessions(&mut tx, business, now).await?;
    tx.commit().await.map_err(db_err)?;
    let count = cards.len();
    let left = Left {
        picks,
        quotes,
        cards: count,
        detach_failed: 0,
        sessions,
    };
    Ok((left, cards))
}

/// BIZ-051: durable fallback for one card, including when the request is cancelled.
pub const DETACH_KIND: &str = "portals.detach_card";

/// Give the synchronous call a head start. Overlap is safe because both calls use Stripe's
/// same per-method idempotency key. The queue sees only the business and an opaque card ID.
async fn queue_detaches(
    db: &mut PgConnection,
    business: Uuid,
    cards: &[String],
    now: Timestamp,
) -> Result<(), LeaveError> {
    let due = now
        .checked_add(SignedDuration::from_mins(1))
        .map_err(db_err)?;
    for method in cards {
        let card = detach_id(method);
        let payload = serde_json::json!({ "business": business, "card": card });
        let mut task = NewTask::new(DETACH_KIND, payload, due);
        task.dedupe_key = Some(format!("{DETACH_KIND}.{card}"));
        enqueue(db, &task)
            .await
            .map_err(db_err)?
            .ok_or(LeaveError::Database)?;
    }
    Ok(())
}

const DETACHED: &str = "portals.card_detached";
const METHOD: &str = "payments.payment_method";

/// Record success only after Stripe confirms it. A missed mark leaves safe work to retry.
async fn mark_detached(db: &mut PgConnection, card: Uuid) -> Result<(), HandlerError> {
    let entry = AuditEntry::system_action(DETACHED, (METHOD, card));
    audit_once(db, &entry)
        .await
        .map(drop)
        .map_err(|_| HandlerError("card detach confirmation failed"))
}

/// BIZ-051, JOB-006: complete one unconfirmed detach, without repeating any departure effects.
/// Neither the lookup connection nor a transaction is held during the provider call.
///
/// # Errors
///
/// A malformed task, missing removed card, storage failure or unconfirmed provider outcome.
pub async fn run_card_detach<D: CardDetach + Sync>(
    pool: &PgPool,
    detach: &D,
    payload: &serde_json::Value,
) -> Result<(), HandlerError> {
    let id = |key: &str| {
        payload[key]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or(HandlerError("invalid card detach task"))
    };
    let (business, card) = (BusinessId(id("business")?), id("card")?);
    let read = HandlerError("card detach read failed");
    let method = {
        let mut db = pool.acquire().await.map_err(|_| read)?;
        if audited(&mut db, DETACHED, (METHOD, card))
            .await
            .map_err(|_| read)?
        {
            return Ok(());
        }
        removed_card_for_detach(&mut db, business, card)
            .await
            .map_err(|_| read)?
            .ok_or(HandlerError("removed card not found"))?
    };
    detach
        .detach(&method)
        .await
        .map_err(|_| HandlerError("card detach failed"))?;
    let mut db = pool.acquire().await.map_err(|_| read)?;
    mark_detached(&mut db, card).await
}

/// BIZ-051, PICK-047, CON-029: ends each waiting pick of `business`, with the job's homeowner
/// pause read under the transaction. Keep oldest-first pick order after locking
/// all affected jobs in UUID order.
async fn end_picks(
    tx: &mut PgConnection,
    business: Uuid,
    waiting: Vec<(Uuid, Uuid)>,
    now: Timestamp,
) -> Result<Vec<(Uuid, Backup)>, LeaveError> {
    let mut ended = Vec::new();
    for (pick, job) in waiting {
        let paused = paused_by_homeowner(tx, job).await.map_err(db_err)?;
        let by = (Actor::Business(business), now);
        let backup = end_for_leaving(tx, (pick, job), paused, by)
            .await
            .map_err(db_err)?;
        ended.push((job, backup));
    }
    Ok(ended)
}

/// BIZ-051, SEC-024: uses up every unused sign-in link of `business` and ends every session
/// signed in to it; returns the sessions ended.
async fn end_sessions(
    tx: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<u64, LeaveError> {
    sqlx::query!(
        "UPDATE portals.login_link SET used_at = $2 WHERE business_id = $1 AND used_at IS NULL",
        business,
        now.to_sqlx(),
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let ended = sqlx::query!(
        "DELETE FROM portals.session WHERE id IN \
         (SELECT session_id FROM portals.business_session WHERE business_id = $1)",
        business,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    Ok(ended.rows_affected())
}

/// BIZ-054: the pause question's answer (or `None`, skipped), stored once, only from the
/// owner or a "Confirm and billing" member while the business has been paused more than 14 days
/// and was never asked; `false` when nothing was stored. Changes no status, card or fee.
///
/// # Errors
///
/// [`LeaveError::Database`].
pub async fn pause_reason(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    answer: Option<&ReasonAnswer>,
    now: Timestamp,
) -> Result<bool, LeaveError> {
    let business = principal.business;
    if !principal.may(business, Need::ConfirmAndBilling) {
        return Ok(false);
    }
    record_pause_reason(db, business, answer, now)
        .await
        .map_err(db_err)
}

impl From<StepUpError> for LeaveError {
    fn from(error: StepUpError) -> Self {
        match error {
            StepUpError::NeedsCode => Self::NeedsCode,
            StepUpError::Database => Self::Database,
        }
    }
}

/// BIZ-051: a status race is a repeat only if the winner removed the
/// account. A missing business or failed read cannot confirm a departure.
async fn leave_failure(
    db: &mut PgConnection,
    business: Uuid,
    error: BusinessesError,
) -> LeaveError {
    match error {
        BusinessesError::Refused => LeaveError::AlreadyLeft,
        BusinessesError::MovedOn => {
            if let Ok(true) = laftly_businesses::api::locked_business_has_left(db, business).await {
                LeaveError::AlreadyLeft
            } else {
                LeaveError::Database
            }
        }
        _ => LeaveError::Database,
    }
}

/// The served [`leave`] flow. Return the session checkout after committing
/// departure, before contacting Stripe. Confirm each success before the
/// next call so interrupted departures retry only outstanding cards.
///
/// # Errors
///
/// [`LeaveError`] if the owner cannot leave. After commit, the queued task
/// recovers any missing detach confirmation.
pub async fn leave_pooled<D: CardDetach + Sync>(
    (pool, mut db): (&PgPool, PoolConnection<Postgres>),
    principal: &BusinessPrincipal,
    (answer, detach): (Option<&ReasonAnswer>, &D),
    now: Timestamp,
) -> Result<Left, LeaveError> {
    let result = commit_leave(&mut db, principal, answer, now).await?;
    drop(db);
    Ok(detach_cards(result, detach, ConfirmOn::Pool(pool)).await)
}

/// Direct callers lend a connection. The served route checks one out
/// only for a confirmation, releasing it before the next provider call.
enum ConfirmOn<'a> {
    Borrowed(&'a mut PgConnection),
    Pool(&'a PgPool),
}

impl ConfirmOn<'_> {
    async fn record(&mut self, card: Uuid) -> Result<(), HandlerError> {
        match self {
            Self::Borrowed(db) => mark_detached(db, card).await,
            Self::Pool(pool) => {
                let mut db = pool
                    .acquire()
                    .await
                    .map_err(|_| HandlerError("card detach confirmation failed"))?;
                mark_detached(&mut db, card).await
            }
        }
    }
}

/// A failed confirmation leaves the durable retry in place.
async fn detach_cards<D: CardDetach + Sync>(
    (mut left, cards): (Left, Vec<String>),
    detach: &D,
    mut confirm: ConfirmOn<'_>,
) -> Left {
    for card in &cards {
        if detach.detach(card).await.is_err() {
            left.detach_failed += 1;
        } else if confirm.record(detach_id(card)).await.is_err() {
            tracing::warn!("card detach confirmation pending");
        }
    }
    if left.detach_failed > 0 {
        tracing::warn!(failed = left.detach_failed, "saved card detach failed");
    }
    left
}
