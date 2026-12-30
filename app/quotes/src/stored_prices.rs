//! Reads confirmed prices for job pages, accepted quotes and the owner's fee review.
//!
//! All three reads decode the same stored fields. A missing price stays unknown.
//! Requirements: PICK-002, PICK-008, PICK-026, PICK-038, PICK-042, PICK-053, FEE-033.

use laftly_core::api::database_failure;
use sqlx::types::Uuid;

use crate::formats::VisitSchedule;
use crate::intake::{Format, Period, Price};
use crate::models::QuotesError;
use crate::price_words;

/// One stored quote's price columns, as [`quoted_prices`] reads them.
struct StoredPrice {
    business_id: Uuid,
    format: String,
    amount_cents: Option<i64>,
    low_cents: Option<i64>,
    high_cents: Option<i64>,
    tier_names: Option<Vec<String>>,
    tier_cents: Option<Vec<i64>>,
    period: Option<String>,
    setup_cents: Option<i64>,
    hourly_rate_cents: Option<i64>,
    hours_low: Option<i32>,
    hours_high: Option<i32>,
    confirm_on_site: bool,
    withdrawn: bool,
}

/// One business's confirmed quote on a job, as [`quoted_prices`] returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotedPrice {
    /// The business that quoted.
    pub business: Uuid,
    /// Its price as entered; none for a row whose stored price does not read back.
    pub price: Option<Price>,
    /// Whether the business withdrew the quote (PICK-051).
    pub withdrawn: bool,
}

impl QuotedPrice {
    /// PICK-002, PICK-053: "Type: Firm price" and "Amount: $245", in Spanish when `es`, the words
    /// the quote card uses; none for a withdrawn quote or a price that does not read back.
    #[must_use]
    pub fn lines(&self, es: bool) -> Option<[String; 2]> {
        let price = self.price.as_ref().filter(|_| !self.withdrawn)?;
        Some(price_words::price_lines(price, es))
    }
}

fn cents(v: Option<i64>) -> Option<u64> {
    v.and_then(|v| u64::try_from(v).ok())
}

impl StoredPrice {
    /// The price as the business entered it (PICK-002), or none for a row that does not read back.
    fn price(self) -> Option<Price> {
        let hours = |v: Option<i32>| v.and_then(|v| u32::try_from(v).ok());
        if let Some(rate) = cents(self.hourly_rate_cents) {
            let hours = hours(self.hours_low).zip(hours(self.hours_high));
            return Some(Price::Hourly { rate, hours });
        }
        let periods = [
            Period::Visit,
            Period::Week,
            Period::Month,
            Period::Quarter,
            Period::Year,
        ];
        Some(match Format::from_code(&self.format)? {
            Format::Firm => Price::Firm(cents(self.amount_cents)?),
            Format::DiagnosticVisit => Price::VisitFee(cents(self.amount_cents)?),
            Format::Range => Price::Range {
                low: cents(self.low_cents)?,
                high: cents(self.high_cents)?,
                on_site: self.confirm_on_site,
            },
            Format::Monthly => Price::Monthly {
                cents: cents(self.amount_cents)?,
                period: periods
                    .into_iter()
                    .find(|p| Some(p.code()) == self.period.as_deref())?,
                setup: cents(self.setup_cents),
            },
            Format::Tiers => {
                let prices = self.tier_cents?.into_iter().map(|v| cents(Some(v)));
                let tiers = self.tier_names?.into_iter().zip(prices);
                Price::Tiers(tiers.map(|(n, v)| Some((n, v?))).collect::<Option<_>>()?)
            }
        })
    }
}

/// PICK-026, PICK-038: every business with a confirmed quote on `job`,
/// withdrawn and unavailable ones included, with its price as entered (none when the stored price
/// does not read back) and whether it was withdrawn, in arrival order; no amount ever reaches
/// `picks`' loss text.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn quoted_prices(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> Result<Vec<QuotedPrice>, QuotesError> {
    let rows = sqlx::query_as!(
        StoredPrice,
        r#"SELECT business_id, format, amount_cents, low_cents, high_cents, tier_names, tier_cents,
         period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site,
         withdrawn_at IS NOT NULL AS "withdrawn!"
         FROM quotes.quote WHERE job_id = $1 AND confirmed
         ORDER BY received_at, business_id"#,
        job
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| QuotedPrice {
            business: r.business_id,
            withdrawn: r.withdrawn,
            price: r.price(),
        })
        .collect())
}

/// PICK-042: the quote a homeowner accepted, as her email and quote page show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedQuote {
    /// Its stable page number, assigned on first confirmation (PICK-008).
    pub number: usize,
    /// The price exactly as the business stored it (PICK-002, WORD-011).
    pub price: Price,
    /// The earliest visit day the business gave, if any.
    pub earliest_visit: Option<jiff::civil::Date>,
    /// The business's own words (PICK-003).
    pub original: String,
}

impl AcceptedQuote {
    /// PICK-042, PICK-053: the quote's type in English or Spanish (`es`), the card definitions'
    /// names.
    #[must_use]
    pub const fn kind(&self, es: bool) -> &'static str {
        price_words::kind(&self.price, es)
    }

    /// PICK-042, WORD-011: the amount as stored, nothing converted, rounded or added.
    #[must_use]
    pub fn amount(&self, es: bool) -> String {
        price_words::amount(&self.price, es)
    }

    /// PICK-040: the earliest visit day, "Nov 9" ("9 nov" in Spanish), if the business gave one.
    #[must_use]
    pub fn visit(&self, es: bool) -> Option<String> {
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const ES: [&str; 12] = [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ];
        let date = self.earliest_visit?;
        let i = usize::try_from(date.month() - 1)
            .unwrap_or_default()
            .min(11);
        Some(if es {
            format!("{} {}", date.day(), ES[i])
        } else {
            format!("{} {}", EN[i], date.day())
        })
    }
}

/// PICK-042, PICK-008: the confirmed, unwithdrawn quote
/// for this job and business. Read the number, price and words together so
/// a later confirmation or edit cannot change the meaning of the selection.
/// Return none if the quote, its shown number or a readable price is missing.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn accepted_quote(
    db: &mut sqlx::PgConnection,
    (job, business): (Uuid, Uuid),
) -> Result<Option<AcceptedQuote>, QuotesError> {
    let row = sqlx::query!(
        r#"SELECT shown_number AS "number!", original, earliest_visit AS "visit?: jiff_sqlx::Date",
                  format, amount_cents, low_cents, high_cents, tier_names, tier_cents,
                  period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site
           FROM quotes.quote
           WHERE job_id = $1 AND business_id = $2 AND confirmed
             AND withdrawn_at IS NULL AND shown_number IS NOT NULL"#,
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let stored = StoredPrice {
        business_id: business,
        format: row.format,
        amount_cents: row.amount_cents,
        low_cents: row.low_cents,
        high_cents: row.high_cents,
        tier_names: row.tier_names,
        tier_cents: row.tier_cents,
        period: row.period,
        setup_cents: row.setup_cents,
        hourly_rate_cents: row.hourly_rate_cents,
        hours_low: row.hours_low,
        hours_high: row.hours_high,
        confirm_on_site: row.confirm_on_site,
        withdrawn: false,
    };
    let number = usize::try_from(row.number).map_err(|_| QuotesError::Database)?;
    Ok(stored.price().map(|price| AcceptedQuote {
        number,
        price,
        earliest_visit: row.visit.map(jiff_sqlx::Date::to_jiff),
        original: row.original,
    }))
}

/// One entry in the owner's fee review. An unreadable price still occupies its place (FEE-033).
pub struct ReviewPrice {
    /// Job used to look up the chosen package.
    pub job: Uuid,
    /// Business that sent the quote.
    pub business: Uuid,
    /// Price as confirmed, if readable.
    pub price: Option<Price>,
    /// Frequency of a per-visit price.
    pub schedule: Option<VisitSchedule>,
}

/// FEE-033: confirmed quotes grouped by business, newest first within each group. Edits keep the same quote.
///
/// # Errors
/// [`QuotesError::Database`] if the read fails.
pub async fn recent_prices(
    db: &mut sqlx::PgConnection,
    limit: i64,
) -> Result<Vec<ReviewPrice>, QuotesError> {
    let rows = sqlx::query!(
        r#"SELECT job_id, business_id, format, amount_cents, low_cents, high_cents, tier_names,
        tier_cents, period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site,
        visit_schedule FROM (
            SELECT *, row_number() OVER (PARTITION BY business_id ORDER BY received_at DESC, id DESC) AS pos
            FROM quotes.quote WHERE confirmed
        ) AS ranked WHERE pos <= $1 ORDER BY business_id, pos"#,
        limit
    ).fetch_all(db).await.map_err(database_failure(QuotesError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let stored = StoredPrice {
                business_id: r.business_id,
                format: r.format,
                amount_cents: r.amount_cents,
                low_cents: r.low_cents,
                high_cents: r.high_cents,
                tier_names: r.tier_names,
                tier_cents: r.tier_cents,
                period: r.period,
                setup_cents: r.setup_cents,
                hourly_rate_cents: r.hourly_rate_cents,
                hours_low: r.hours_low,
                hours_high: r.hours_high,
                confirm_on_site: r.confirm_on_site,
                withdrawn: false,
            };
            ReviewPrice {
                job: r.job_id,
                business: r.business_id,
                price: stored.price(),
                schedule: r
                    .visit_schedule
                    .as_deref()
                    .and_then(VisitSchedule::from_code),
            }
        })
        .collect())
}
