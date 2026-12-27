//! Logs the homeowner's consent to share their first name and job address with a business.
//!
//! The box starts unticked, and the page pick refuses to go on without it. [`tick_share`] ties the
//! tick to the browser, [`share_ticked`] tells the code step it is there, and [`bind_share`] logs
//! it with the pick once the code passed. Rows are only ever added.
//! A tick is stored under the quote's kept shown number, never its place on the page: a place can
//! move to another business, and the consent would then name one the homeowner never agreed to. A
//! quote with no number yet can't be picked.
//! Requirements: PICK-008, PICK-049.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::backup_choice::{Browser, shown_number};
use crate::models::{self, PicksError};

/// PICK-049: logs the ticked share box `browser` sent with the final Pick of
/// `business`'s quote on `job`; nothing for a quote never shown or one this browser already ticked.
/// It is bound to a pick only by [`bind_share`] after her code passed.
///
/// # Errors
///
/// [`PicksError::Quotes`] or [`PicksError::Database`].
pub async fn tick_share(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    browser: &Browser,
    at: Timestamp,
) -> Result<(), PicksError> {
    let Some(quote) = shown_number(db, job, business).await? else {
        return Ok(());
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(PicksError::Database))?;
    models::lock_final_pick(&mut tx, job, browser).await?;
    if !ticked(&mut tx, (job, quote), browser).await? {
        sqlx::query!(
            "INSERT INTO picks.share_consent (job_id, for_quote, browser, set_at) \
             VALUES ($1, $2, $3, $4)",
            job,
            quote,
            browser.as_slice(),
            at.to_sqlx() as _,
        )
        .execute(&mut *tx)
        .await
        .map_err(database_failure(PicksError::Database))?;
    }
    tx.commit()
        .await
        .map_err(database_failure(PicksError::Database))
}

/// PICK-049: whether `browser` ticked the share box with a final Pick of `business`'s quote
/// on `job`; the code step stores no pick without it.
///
/// # Errors
///
/// [`PicksError::Quotes`] or [`PicksError::Database`].
pub async fn share_ticked(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    browser: &Browser,
) -> Result<bool, PicksError> {
    let Some(quote) = shown_number(db, job, business).await? else {
        return Ok(false);
    };
    ticked(db, (job, quote), browser).await
}

/// Whether `browser` has an unbound tick for shown quote `quote` on `job`.
async fn ticked(
    db: &mut PgConnection,
    (job, quote): (Uuid, i32),
    browser: &Browser,
) -> Result<bool, PicksError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM picks.share_consent WHERE job_id = $1 AND for_quote = $2 \
         AND browser = $3 AND pick_id IS NULL) AS \"ticked!\"",
        job,
        quote,
        browser.as_slice(),
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(PicksError::Database))
}

/// PICK-049: inside the transaction that stores (or keeps) waiting pick `pick` after her code
/// passed, logs `browser`'s tick with the pick (a new row with `pick_id`), for the pick's own job
/// and business.
///
/// # Errors
///
/// [`PicksError::MovedOn`] when the pick no longer waits and [`PicksError::Quotes`] for a quote with no
/// shown number (roll back: no pick is kept without its logged tick), or [`PicksError::Database`].
pub async fn bind_share(
    tx: &mut PgConnection,
    pick: Uuid,
    browser: &Browser,
    at: Timestamp,
) -> Result<(), PicksError> {
    let (job, business) = models::lock_waiting(tx, pick)
        .await?
        .ok_or(PicksError::MovedOn)?;
    let quote = shown_number(tx, job, business)
        .await?
        .ok_or(PicksError::Quotes)?;
    sqlx::query!(
        "INSERT INTO picks.share_consent (job_id, for_quote, browser, pick_id, set_at) \
         VALUES ($1, $2, $3, $4, $5)",
        job,
        quote,
        browser.as_slice(),
        pick,
        at.to_sqlx() as _,
    )
    .execute(tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(())
}
