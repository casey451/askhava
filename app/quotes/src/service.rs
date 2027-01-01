//! Records which businesses received a job's card.
//!
//! The caller reads the job and the businesses and passes them in. Each business gets one row, and
//! a second run adds nothing. This file does not send anything: `card_notices` queues the message.
//! A function ending in `_in_reach` also matches by radius; the one without it goes by town only.
//! The live paths go through `intake` and `late_cards`, which build the pool with `card_pool`;
//! several of the shorter functions here are called only by tests.
//!
//! Requirements: CARD-001, CARD-002, CARD-003, CARD-018, CARD-024, INT-017, INT-032, LIC-046,
//! OPS-006.

use jiff::Timestamp;
use laftly_businesses::api::active_in_category;
use laftly_core::api::database_failure;
use laftly_jobs::api::current;
use laftly_licensing::api::{ClassMap, RequestIntake, request_intake};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::card_pool::card_pool;
use crate::job_text::CardFacts;
use crate::models::{self, CardBusiness, CardJob, Coverage, Pool, QuotesError, Reach, Recipient};
use crate::rules;

/// Active businesses a launch-open category needs, category-wide, before it takes homeowner
/// requests: at least 1 (LIC-046, OPS-006; the setting's default).
pub const MIN_ACTIVE_BUSINESSES: u32 = 1;

/// CARD-001, CARD-002, CARD-003: chooses every business that receives the job's card, with no cap,
/// and records a card for each one not already holding one. Returns the recipients chosen.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn send_cards(
    db: &mut PgConnection,
    map: &ClassMap,
    job_id: Uuid,
    job: &CardJob,
    businesses: &[CardBusiness],
    now: Timestamp,
) -> Result<Vec<Recipient>, QuotesError> {
    let chosen = rules::recipients(map, job, businesses);
    models::insert_cards(db, job_id, &chosen, now).await?;
    Ok(chosen)
}

/// The businesses holding a card for the job, sorted by ID (CARD-001).
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn card_holders(db: &mut PgConnection, job_id: Uuid) -> Result<Vec<Uuid>, QuotesError> {
    models::card_holders(db, job_id).await
}

/// CARD-001, CARD-003, CARD-004, CARD-016: records a card for every business the full match
/// (`rules::match_job_held`, given the job's current card holders, so a rerun never turns
/// overflow on for a job a holder's checklist covers) reaches that holds none yet, each
/// sent `now`. Returns only the new ones.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn send_job_cards(
    db: &mut PgConnection,
    map: &ClassMap,
    job_id: Uuid,
    job: &CardJob,
    pool: &Pool<'_>,
    now: Timestamp,
) -> Result<Vec<Recipient>, QuotesError> {
    send_job_cards_in_reach(db, map, job_id, (job, pool, &Reach::default()), now).await
}

/// CARD-024, CARD-001, CARD-004, CARD-016: [`send_job_cards`] with the job's location and
/// the businesses' reach, so a business in reach by its radius gets its card too.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn send_job_cards_in_reach(
    db: &mut PgConnection,
    map: &ClassMap,
    job_id: Uuid,
    (job, pool, reach): (&CardJob, &Pool<'_>, &Reach),
    now: Timestamp,
) -> Result<Vec<Recipient>, QuotesError> {
    let holders = models::card_holders(db, job_id).await?;
    let new: Vec<Recipient> = rules::match_job_held_in_reach(map, job, pool, &holders, reach)
        .into_iter()
        .filter(|r| holders.binary_search(&r.business).is_err())
        .collect();
    models::insert_cards(db, job_id, &new, now).await?;
    Ok(new)
}

/// CARD-018: once a business becomes eligible (newly active, unpaused or newly ticked),
/// the caller runs this; while the job is Open or No quotes yet each business newly reached gets
/// its card now, so its 24 hours start now. Any other status sends nothing. The status read and
/// the inserts share one transaction; a move committed between them orders as a card sent just
/// before the move. `now` is recorded as `sent_at`, as in [`send_cards`]; a quiet-hours
/// hold is the delivery's, not this step's.
///
/// # Errors
///
/// [`QuotesError::Job`] or [`QuotesError::Database`]; nothing is kept on an error.
pub async fn send_late_cards(
    db: &mut PgConnection,
    map: &ClassMap,
    job_id: Uuid,
    job: &CardJob,
    pool: &Pool<'_>,
    now: Timestamp,
) -> Result<Vec<Recipient>, QuotesError> {
    send_late_cards_in_reach(db, map, job_id, (job, pool, &Reach::default()), now).await
}

/// CARD-024, CARD-018: [`send_late_cards`] with the job's location and the
/// businesses' reach.
///
/// # Errors
///
/// [`QuotesError::Job`] or [`QuotesError::Database`]; nothing is kept on an error.
pub async fn send_late_cards_in_reach(
    db: &mut PgConnection,
    map: &ClassMap,
    job_id: Uuid,
    (job, pool, reach): (&CardJob, &Pool<'_>, &Reach),
    now: Timestamp,
) -> Result<Vec<Recipient>, QuotesError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(QuotesError::Database))?;
    let status = current(&mut tx, job_id)
        .await
        .map_err(|_| QuotesError::Job)?
        .status;
    if !status.takes_late_cards() {
        return Ok(Vec::new());
    }
    let sent = send_job_cards_in_reach(&mut tx, map, job_id, (job, pool, reach), now).await?;
    tx.commit()
        .await
        .map_err(database_failure(QuotesError::Database))?;
    Ok(sent)
}

/// INT-017, INT-032: the coverage intake tells the homeowner, counted with the shipped license
/// map exactly as [`send_job_cards`] would send the card now.
///
/// # Errors
///
/// [`QuotesError::LicenseMap`] when the shipped map did not load.
pub fn coverage(job: &CardJob, pool: &Pool<'_>) -> Result<Coverage, QuotesError> {
    coverage_in_reach(job, pool, &Reach::default())
}

/// CARD-024, INT-017, INT-032: [`coverage`] by the same in-reach test as
/// [`send_job_cards_in_reach`], so the count and the recipients agree.
///
/// # Errors
///
/// [`QuotesError::LicenseMap`] when the shipped map did not load.
pub fn coverage_in_reach(
    job: &CardJob,
    pool: &Pool<'_>,
    reach: &Reach,
) -> Result<Coverage, QuotesError> {
    let map = ClassMap::shipped().map_err(|_| QuotesError::LicenseMap)?;
    Ok(rules::coverage_in_reach(map, job, pool, reach))
}

/// LIC-046, INT-017, OPS-006: the coverage for a new request in `town` at `zip` with the
/// stored card's `facts` and the homeowner's band floor. `map`'s opening for the category and the
/// category-wide active count go through `licensing::api::request_intake` with
/// [`MIN_ACTIVE_BUSINESSES`]: only [`RequestIntake::Open`] loads the job's pool and counts as
/// [`coverage_in_reach`] does; too few businesses, "Coming later" and an off category are
/// [`Coverage::NotCovered`], so INT-017's reply and the move to Not covered follow.
///
/// # Errors
///
/// [`QuotesError::Business`] when the active count cannot be read, else [`card_pool`]'s errors.
pub async fn request_coverage(
    conn: &mut PgConnection,
    map: &ClassMap,
    ((town, zip), facts): ((&str, Option<&str>), &CardFacts),
    band_floor_cents: Option<u64>,
) -> Result<Coverage, QuotesError> {
    let active = active_in_category(conn, &facts.category)
        .await
        .map_err(|_| QuotesError::Business)?;
    let opening = map.opening(&facts.category);
    if request_intake(opening, active, MIN_ACTIVE_BUSINESSES) != RequestIntake::Open {
        return Ok(Coverage::NotCovered);
    }
    let pool = card_pool(conn, ((town, zip), facts), String::new(), band_floor_cents).await?;
    let chosen = Pool {
        businesses: &pool.businesses,
        pauses: &pool.pauses,
    };
    Ok(rules::coverage_in_reach(
        map,
        &pool.job,
        &chosen,
        &pool.reach,
    ))
}
