//! The homeowner's share box at the pick (PICK-049; D-443, D-492, D-3032; T214).
//!
//! The pick review step's box "Share my first name and the job address with <Business> once they
//! accept." starts unticked and is required to pick: the final Pick refuses an unticked box and
//! stores nothing. [`tick_share`] logs a ticked final Pick, tied to her browser (the SHA256 of the
//! page's CSRF token; `migrations/0158_picks_share_box.sql`). As `backup_choice` does (D-7582),
//! `for_quote` holds the quote's kept shown number, found by its business, never a page place: a
//! place moves when a quote received earlier is confirmed later, and her tick would then stand for
//! a business she never agreed to share with (PICK-008). A quote never shown has no number, so its
//! tick is not stored and no pick of it goes on;
//! [`share_ticked`] tells the code step whether that browser ticked it for that quote, and
//! [`bind_share`] logs the tick with the pick, in the transaction that stores (or keeps) the pick
//! after her code passed. Each row is new; nothing is updated or deleted. A tick this browser already
//! gave for that quote stores no second row (L-3104, D-7665): the first one stands.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::backup_choice::{Browser, shown_number};
use crate::models::{self, PicksError};

/// PICK-049, D-3032: logs the ticked share box `browser` sent with the final Pick of
/// `business`'s quote on `job`; nothing for a quote never shown or one this browser already ticked
/// (L-3104). It is bound to a pick only by [`bind_share`] after her code passed.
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
    let mut tx = db.begin().await.map_err(|_| PicksError::Database)?;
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
        .map_err(|_| PicksError::Database)?;
    }
    tx.commit().await.map_err(|_| PicksError::Database)
}

/// PICK-049, D-3032: whether `browser` ticked the share box with a final Pick of `business`'s quote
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
    .map_err(|_| PicksError::Database)
}

/// PICK-049, D-3032: inside the transaction that stores (or keeps) waiting pick `pick` after her code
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
    .map_err(|_| PicksError::Database)?;
    Ok(())
}
