//! Stores the daily license lists and runs each business's daily check.
//!
//! An import writes all its rows or none, and a second one for the same list and day writes
//! nothing. Lists are read by number or against one business's own names, never listed out.
//! [`check_license`] records a business's check, and `check_once` skips one already made against
//! the latest list. [`latest_check_allows_card`] is what the card sender asks.
//!
//! Requirements: CARD-015, LIC-006, LIC-007, LIC-008, LIC-010, LIC-027.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::city_list::{candidates, names_of};
use crate::handlers::arizona_day;
use crate::imports::{self, CityRow, ImportError, ParsedList, RocRow};
use crate::models::{CityListStanding, CityRecord};
use crate::rules::standing_for;

#[track_caller]
fn db<T>(r: Result<T, sqlx::Error>) -> Result<T, ImportError> {
    r.map_err(laftly_core::api::database_failure(ImportError::Database))
}

/// What one list import did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportSummary {
    /// Rows recorded.
    pub recorded: u32,
    /// Malformed or repeated rows skipped.
    pub skipped: u32,
    /// The list for this source and day was already imported, so nothing new was recorded.
    pub already_imported: bool,
}

/// The result of one daily check of a business's ROC license (CARD-015, LIC-007).
///
/// Only [`DailyCheck::Active`] lets a card go. The other two are kept apart because a number that
/// is missing from a list may be a gap in the list, while an inactive one is a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyCheck {
    /// The latest list shows it Active.
    Active,
    /// The latest list shows it, but not Active.
    Inactive,
    /// The latest list does not show the number.
    NotListed,
}

/// How fresh a daily check must be for a card; the caller sets both limits (CARD-015).
///
/// Two limits, because a check made today can still have read an old list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freshness {
    /// The check must have run at or after this instant.
    pub checked_since: Timestamp,
    /// The list the check read must be dated on or after this day.
    pub listed_since: Date,
}

/// What a license covers, read back at sign-up from the state record, never typed (LIC-006, LIC-027).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadBack {
    /// The classes on the latest ROC list, sorted; the license map turns them into job types.
    pub classes: Vec<String>,
    /// The earliest original issue year, for "ROC license since <year>" (LIC-037).
    pub since_year: Option<i32>,
}

/// Records the day's ROC list (LIC-006, LIC-007). A malformed row is skipped and counted; rows
/// repeating a number and class keep the stricter status (Inactive over Active).
///
/// # Errors
///
/// [`ImportError::BadHeader`] for a changed layout; [`ImportError::TooFewRows`] for an empty or
/// mostly malformed list, or one under half the previous list's rows (nothing recorded);
/// [`ImportError::Database`] on a database failure.
pub async fn import_roc_list(
    conn: &mut PgConnection,
    list_date: Date,
    text: &str,
) -> Result<ImportSummary, ImportError> {
    let mut list = imports::parse_roc_list(text)?;
    let before = list.rows.len();
    dedup_roc_rows(&mut list.rows);
    let mut tx = db(conn.begin().await)?;
    let Some(id) = start_import(&mut tx, "roc", list_date, &list, before).await? else {
        return existing_summary(&mut tx, "roc", list_date).await;
    };
    insert_roc_rows(&mut tx, id, list_date, &list.rows).await?;
    db(tx.commit().await)?;
    Ok(summary(&list, before))
}

/// Compare the number and class by reference. For equal pairs, inactive
/// sorts before active so the first record has the stricter status.
fn roc_key(row: &RocRow) -> (&str, &str, bool) {
    (&row.license_number, &row.class_code, row.status.is_active())
}

/// Records the day's city business-license list (LIC-010, LIC-011).
///
/// # Errors
///
/// [`ImportError::BadHeader`] for a changed layout; [`ImportError::TooFewRows`] for an empty or
/// mostly malformed list, or one under half the previous list's rows (nothing recorded);
/// [`ImportError::Database`] on a database failure.
pub async fn import_city_list(
    conn: &mut PgConnection,
    list_date: Date,
    text: &str,
) -> Result<ImportSummary, ImportError> {
    let list = imports::parse_city_list(text)?;
    let before = list.rows.len();
    let mut tx = db(conn.begin().await)?;
    let Some(id) = start_import(&mut tx, "city", list_date, &list, before).await? else {
        return existing_summary(&mut tx, "city", list_date).await;
    };
    insert_city_rows(&mut tx, id, list_date, &list.rows).await?;
    db(tx.commit().await)?;
    Ok(summary(&list, before))
}

fn summary<T>(list: &ParsedList<T>, before: usize) -> ImportSummary {
    let repeated = u32::try_from(before - list.rows.len()).unwrap_or(u32::MAX);
    ImportSummary {
        recorded: u32::try_from(list.rows.len()).unwrap_or(u32::MAX),
        skipped: list.skipped.saturating_add(repeated),
        already_imported: false,
    }
}

async fn start_import<T>(
    tx: &mut PgConnection,
    source: &str,
    list_date: Date,
    list: &ParsedList<T>,
    before: usize,
) -> Result<Option<Uuid>, ImportError> {
    let s = summary(list, before);
    let (recorded, skipped) = (i32::try_from(s.recorded), i32::try_from(s.skipped));
    let (Ok(recorded), Ok(skipped)) = (recorded, skipped) else {
        return Err(ImportError::Database);
    };
    if imports::shrank_too_far(s.recorded, previous_rows(tx, source, list_date).await?) {
        return Err(ImportError::TooFewRows);
    }
    db(sqlx::query_scalar!(
        "INSERT INTO licensing.list_import (source, list_date, rows_recorded, rows_skipped) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (source, list_date) DO NOTHING RETURNING id",
        source,
        list_date.to_sqlx() as _,
        recorded,
        skipped,
    )
    .fetch_optional(&mut *tx)
    .await)
}

/// The rows recorded by the latest list of `source` dated before `list_date`, if any.
async fn previous_rows(
    tx: &mut PgConnection,
    source: &str,
    list_date: Date,
) -> Result<Option<u32>, ImportError> {
    let rows = db(sqlx::query_scalar!(
        "SELECT rows_recorded FROM licensing.list_import WHERE source = $1 AND list_date < $2 \
         ORDER BY list_date DESC LIMIT 1",
        source,
        list_date.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    Ok(rows.map(|n| u32::try_from(n).unwrap_or(0)))
}

pub(crate) async fn stored_summary(
    tx: &mut PgConnection,
    source: &str,
    list_date: Date,
) -> Result<Option<ImportSummary>, ImportError> {
    let row = db(sqlx::query!(
        "SELECT rows_recorded, rows_skipped FROM licensing.list_import \
         WHERE source = $1 AND list_date = $2",
        source,
        list_date.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    Ok(row.map(|row| ImportSummary {
        recorded: u32::try_from(row.rows_recorded).unwrap_or(0),
        skipped: u32::try_from(row.rows_skipped).unwrap_or(0),
        already_imported: true,
    }))
}

/// The most rows one insert statement carries, so a long list never makes one huge message.
const ROWS_PER_INSERT: usize = 1_000;

/// LIC-006: the list's rows, [`ROWS_PER_INSERT`] to a statement, in the caller's transaction.
async fn insert_roc_rows(
    tx: &mut PgConnection,
    import_id: Uuid,
    list_date: Date,
    rows: &[RocRow],
) -> Result<(), ImportError> {
    for rows in rows.chunks(ROWS_PER_INSERT) {
        let numbers: Vec<&str> = rows.iter().map(|r| r.license_number.as_str()).collect();
        let classes: Vec<&str> = rows.iter().map(|r| r.class_code.as_str()).collect();
        let statuses: Vec<&str> = rows.iter().map(|r| r.status.code()).collect();
        let issued: Vec<_> = rows
            .iter()
            .map(|r| r.issued_on.map(ToSqlx::to_sqlx))
            .collect();
        db(sqlx::query!(
            "INSERT INTO licensing.agency_record \
             (import_id, source, list_date, license_number, class_code, status, issued_on) \
             SELECT $1, 'roc', $2, r.number, r.class, r.status, r.issued \
             FROM unnest($3::text[], $4::text[], $5::text[], $6::date[]) \
             AS r (number, class, status, issued)",
            import_id,
            list_date.to_sqlx() as _,
            &numbers[..] as _,
            &classes[..] as _,
            &statuses[..] as _,
            &issued[..] as _,
        )
        .execute(&mut *tx)
        .await)?;
    }
    Ok(())
}

/// LIC-010: as [`insert_roc_rows`], for the city list.
async fn insert_city_rows(
    tx: &mut PgConnection,
    import_id: Uuid,
    list_date: Date,
    rows: &[CityRow],
) -> Result<(), ImportError> {
    for rows in rows.chunks(ROWS_PER_INSERT) {
        let of = |field: fn(&CityRecord) -> Option<&str>| -> Vec<Option<&str>> {
            rows.iter().map(|r| field(&r.record)).collect()
        };
        let numbers = of(|r| r.license_number.as_deref());
        let names = of(|r| Some(&r.business_name));
        let trades = of(|r| r.trade_name.as_deref());
        let owners = of(|r| r.owner_name.as_deref());
        let issued: Vec<_> = rows
            .iter()
            .map(|r| r.issued_on.map(ToSqlx::to_sqlx))
            .collect();
        db(sqlx::query!(
            "INSERT INTO licensing.city_license_entry (import_id, source, list_date, \
             license_number, business_name, trade_name, owner_name, issued_on) \
             SELECT $1, 'city', $2, r.number, r.name, r.trade, r.owner, r.issued \
             FROM unnest($3::text[], $4::text[], $5::text[], $6::text[], $7::date[]) \
             AS r (number, name, trade, owner, issued)",
            import_id,
            list_date.to_sqlx() as _,
            &numbers[..] as _,
            &names[..] as _,
            &trades[..] as _,
            &owners[..] as _,
            &issued[..] as _,
        )
        .execute(&mut *tx)
        .await)?;
    }
    Ok(())
}

/// The sign-up read-back of an ROC license from the latest ROC list: its classes and issue year;
/// `None` when that list does not show the number (LIC-006, LIC-027).
///
/// # Errors
///
/// [`ImportError::NoList`] before any ROC list; [`ImportError::Database`] on a database failure.
pub async fn read_back(
    conn: &mut PgConnection,
    license_number: &str,
) -> Result<Option<ReadBack>, ImportError> {
    let latest = latest_import(conn, "roc").await?;
    let rows = db(sqlx::query!(
        "SELECT class_code, EXTRACT(YEAR FROM issued_on)::int AS year FROM licensing.agency_record \
         WHERE import_id = $1 AND license_number = $2 ORDER BY class_code",
        latest,
        imports::normalise_license_number(license_number),
    )
    .fetch_all(&mut *conn)
    .await)?;
    if rows.is_empty() {
        return Ok(None);
    }
    let since_year = rows.iter().filter_map(|r| r.year).min();
    let classes = rows.into_iter().map(|r| r.class_code).collect();
    Ok(Some(ReadBack {
        classes,
        since_year,
    }))
}

async fn latest_import(conn: &mut PgConnection, source: &str) -> Result<Uuid, ImportError> {
    db(sqlx::query_scalar!(
        "SELECT id FROM licensing.list_import WHERE source = $1 ORDER BY list_date DESC LIMIT 1",
        source,
    )
    .fetch_optional(&mut *conn)
    .await)?
    .ok_or(ImportError::NoList)
}

/// Runs and records one business's daily check against the latest ROC list (CARD-015, LIC-007).
/// The check is per license number: `active` when any class on the number is Active.
/// Its `checked_at` is database time; tests and sign-up keep this, and a caller on the app clock
/// uses [`check_license_at`].
///
/// # Errors
///
/// [`ImportError::NoList`] before any ROC list (nothing is recorded); [`ImportError::Database`].
pub async fn check_license(
    conn: &mut PgConnection,
    business_id: Uuid,
    license_number: &str,
) -> Result<DailyCheck, ImportError> {
    record_check(conn, business_id, license_number, None).await
}

/// [`check_license`] on the caller's clock (CARD-015, LIC-007): `checked_at` is the later
/// of `now` and database time, so a check on an app clock ahead of real time is fresh at that
/// clock, and a clock behind gets database time as before (one clock in production: unchanged).
///
/// # Errors
///
/// As [`check_license`].
pub async fn check_license_at(
    conn: &mut PgConnection,
    business_id: Uuid,
    license_number: &str,
    now: Timestamp,
) -> Result<DailyCheck, ImportError> {
    record_check(conn, business_id, license_number, Some(now)).await
}

/// The check behind [`check_license`] and [`check_license_at`]; `now` `None` is database time
/// (`GREATEST` skips a null) (CARD-015, LIC-007).
async fn record_check(
    conn: &mut PgConnection,
    business_id: Uuid,
    license_number: &str,
    now: Option<Timestamp>,
) -> Result<DailyCheck, ImportError> {
    let number = imports::normalise_license_number(license_number);
    let latest = latest_import(conn, "roc").await?;
    let statuses = db(sqlx::query_scalar!(
        "SELECT status FROM licensing.agency_record WHERE import_id = $1 AND license_number = $2",
        latest,
        number,
    )
    .fetch_all(&mut *conn)
    .await)?;
    let (check, code) = match statuses.iter().any(|s| s == "active") {
        true => (DailyCheck::Active, "active"),
        false if statuses.is_empty() => (DailyCheck::NotListed, "not_listed"),
        false => (DailyCheck::Inactive, "inactive"),
    };
    db(sqlx::query!(
        "WITH l AS (SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 4810))) \
         INSERT INTO licensing.license_check (business_id, source, license_number, list_date, \
         status, checked_at) SELECT $1, 'roc', $2, list_date, $3, GREATEST($5::timestamptz, \
         clock_timestamp()) FROM licensing.list_import, l WHERE id = $4",
        business_id,
        &number,
        code,
        latest,
        now.map(|t| t.to_sqlx()) as _,
    )
    .execute(&mut *conn)
    .await)?;
    Ok(check)
}

/// CARD-015, LIC-007: the daily list run's [`check_license_at`] of one business at the
/// run's `now`, unless the business already has a check dated the latest ROC list's day
/// (a retry, a re-run or a check made since the list loaded), so no second row is written; true
/// when it recorded one. It asks and records under the business's check lock, so two callers at
/// once record one check.
pub(crate) async fn check_once(
    conn: &mut PgConnection,
    business_id: Uuid,
    license_number: &str,
    now: Timestamp,
) -> Result<bool, ImportError> {
    let mut tx = db(conn.begin().await)?;
    crate::daily_lists::lock_checks(&mut tx, business_id).await?;
    let checked = db(sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM licensing.license_check WHERE business_id = $1 AND list_date = \
         (SELECT max(list_date) FROM licensing.list_import WHERE source = 'roc')) AS \"checked!\"",
        business_id,
    )
    .fetch_one(&mut *tx)
    .await)?;
    if !checked {
        check_license_at(&mut tx, business_id, license_number, now).await?;
    }
    db(tx.commit().await)?;
    Ok(!checked)
}

/// Records a read live lookup of the normalised `number` at `now` as a check dated its Arizona
/// day, `checked_at` the later of `now` and database time (LIC-007).
pub(crate) async fn record_lookup(
    conn: &mut PgConnection,
    business_id: Uuid,
    number: &str,
    active: bool,
    now: Timestamp,
) -> Result<(), ImportError> {
    db(sqlx::query!(
        "WITH l AS (SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 4810))) \
         INSERT INTO licensing.license_check \
         (business_id, source, license_number, list_date, status, checked_at) \
         SELECT $1, 'roc', $2, $3, $4, GREATEST($5::timestamptz, clock_timestamp()) FROM l",
        business_id,
        number,
        arizona_day(now).to_sqlx() as _,
        if active { "active" } else { "inactive" },
        now.to_sqlx() as _,
    )
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

/// Whether the ROC license `license_number` that covers a job lets the business receive its card:
/// only if the business's latest daily check of that license was Active and is within `fresh`
/// (CARD-015, LIC-007). For ROC-licensed categories only: a pest card is attested (LIC-048), and
/// other-agency, no-license and handyman cards are decided by `eligibility`, so none calls this.
///
/// # Errors
///
/// [`ImportError::Database`] on a database failure.
pub async fn roc_check_allows_card(
    conn: &mut PgConnection,
    business_id: Uuid,
    license_number: &str,
    fresh: Freshness,
) -> Result<bool, ImportError> {
    let latest = db(sqlx::query!(
        "SELECT status, checked_at >= $3 AND list_date >= $4 AS \"fresh!\" \
         FROM licensing.license_check WHERE business_id = $1 AND license_number = $2 \
         ORDER BY checked_at DESC, id DESC LIMIT 1",
        business_id,
        imports::normalise_license_number(license_number),
        fresh.checked_since.to_sqlx() as _,
        fresh.listed_since.to_sqlx() as _,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(latest.is_some_and(|r| r.status == "active" && r.fresh))
}

/// Whether the business's latest ROC check overall, of whatever number (the row `holder_for`
/// reads), lets it receive ROC cards: only if that check was Active and is within `fresh`; a
/// business with no check gets none (CARD-015, LIC-008, LIC-007, PICK-020).
///
/// # Errors
///
/// [`ImportError::Database`] on a database failure.
pub async fn latest_check_allows_card(
    conn: &mut PgConnection,
    business_id: Uuid,
    fresh: Freshness,
) -> Result<bool, ImportError> {
    let latest = db(sqlx::query!(
        "SELECT status, checked_at >= $2 AND list_date >= $3 AS \"fresh!\" \
         FROM licensing.license_check WHERE business_id = $1 \
         ORDER BY checked_at DESC, id DESC LIMIT 1",
        business_id,
        fresh.checked_since.to_sqlx() as _,
        fresh.listed_since.to_sqlx() as _,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(latest.is_some_and(|r| r.fresh && r.status == "active"))
}

/// Matches one business's own names on the latest city list (LIC-010, LIC-011), reading only the
/// rows that may match; `Pending` before any city list.
///
/// # Errors
///
/// [`ImportError::Database`] on a database failure.
pub async fn city_standing(
    conn: &mut PgConnection,
    business: &CityRecord,
) -> Result<CityListStanding, ImportError> {
    let found = candidates(conn, names_of(business)).await?;
    Ok(standing_for(
        business,
        found.iter().map(|entry| &entry.record),
    ))
}

/// An import conflict means a completed summary must exist. A continuation
/// without that conflict can instead treat absence as a reason to fetch.
async fn existing_summary(
    tx: &mut PgConnection,
    source: &str,
    list_date: Date,
) -> Result<ImportSummary, ImportError> {
    stored_summary(tx, source, list_date)
        .await?
        .ok_or(ImportError::Database)
}

/// Keep the first entry with the strictest status for each license and class.
/// A stable sort preserves file order when only the original issue dates differ.
fn dedup_roc_rows(rows: &mut Vec<RocRow>) {
    rows.sort_by(|a, b| roc_key(a).cmp(&roc_key(b)));
    rows.dedup_by(|a, b| a.license_number == b.license_number && a.class_code == b.class_code);
}

/// Repeated classes keep the stricter record and the first date at equal status.
#[test]
fn roc_import_preserves_equal_status_order_and_counts() {
    let text = "license_number,class,status,issued_on\n\
        ROC900011,R-37,Active,\n\
        ROC900010,R-39,Active,\n\
        ROC900010,R-37,Active,2002-01-01\n\
        roc 900010,r-37,Suspended,2018-05-02\n\
        ROC900010,R-37,Inactive,2010-06-01\n";
    let mut list = imports::parse_roc_list(text).expect("test list");
    let before = list.rows.len();
    dedup_roc_rows(&mut list.rows);
    let keys: Vec<_> = list.rows.iter().map(roc_key).collect();
    assert_eq!(
        keys,
        [
            ("ROC900010", "R-37", false),
            ("ROC900010", "R-39", true),
            ("ROC900011", "R-37", true),
        ]
    );
    assert_eq!(list.rows[0].issued_on, Some(jiff::civil::date(2018, 5, 2)));
    let import = summary(&list, before);
    assert_eq!((import.recorded, import.skipped), (3, 2));
}
