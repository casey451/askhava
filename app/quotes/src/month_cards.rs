//! Last month's job cards per business for the monthly missed-cards email (BIZ-044, BIZ-025;
//! T685, D-331, D-1994).
//!
//! [`last_month_cards`] takes the Arizona calendar month before the one holding `now`
//! ([`last_month`]) and, for every business that got at least one job card in it, counts the cards
//! sent to it (`quotes.job_card.sent_at` in the month), the cards it quoted (a quote of this
//! business on the card's job, withdrawn or not) and the cards that ended without its quote (no
//! such quote and the card's own [`QUOTE_WINDOW`] over by `now`), as BIZ-025's "Your numbers"
//! panel counts them (`business_numbers.rs`). IDs and counts only, no homeowner detail.

use askhava_core::api::{arizona, arizona_time};
use askhava_messaging::api::MonthCards;
use jiff::{Span, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::intake::QUOTE_WINDOW;
use crate::models::QuotesError;

/// BIZ-044: the Arizona calendar month before the one holding `now`, as `[from, to)`.
///
/// # Errors
///
/// [`QuotesError::Database`] only if the date arithmetic overflows (never for real dates).
pub fn last_month(now: Timestamp) -> Result<(Timestamp, Timestamp), QuotesError> {
    let this = arizona_time(now).date().first_of_month();
    let prior = this
        .checked_sub(Span::new().months(1))
        .map_err(|_| QuotesError::Database)?;
    let at = |d: jiff::civil::Date| {
        d.to_zoned(arizona())
            .map(|z| z.timestamp())
            .map_err(|_| QuotesError::Database)
    };
    Ok((at(prior)?, at(this)?))
}

/// BIZ-044, BIZ-025, D-331: every business with a job card in last month (Arizona time, from
/// `now`), with its cards got, quoted and ended without its quote, by business ID.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn last_month_cards(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<Vec<(Uuid, MonthCards)>, QuotesError> {
    let (from, to) = last_month(now)?;
    let ended_by = now.saturating_sub(QUOTE_WINDOW).unwrap_or(now);
    let rows = sqlx::query!(
        r#"SELECT c.business_id AS "business!",
                  count(*) AS "got!",
                  count(*) FILTER (WHERE q.quoted) AS "quoted!",
                  count(*) FILTER (WHERE NOT q.quoted AND c.sent_at <= $3) AS "ended!"
             FROM quotes.job_card c
             CROSS JOIN LATERAL (SELECT EXISTS (SELECT 1 FROM quotes.quote x
                  WHERE x.job_id = c.job_id AND x.business_id = c.business_id) AS quoted) q
            WHERE c.sent_at >= $1 AND c.sent_at < $2
            GROUP BY c.business_id
            ORDER BY c.business_id"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
        ended_by.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
    Ok(rows
        .into_iter()
        .map(|r| {
            let month = MonthCards {
                got: count(r.got),
                quoted: count(r.quoted),
                ended_unquoted: count(r.ended),
            };
            (r.business, month)
        })
        .collect())
}
