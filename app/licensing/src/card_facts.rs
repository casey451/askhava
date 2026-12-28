//! Reads the license facts that one quote card shows for a business.
//!
//! For state-licensed work it uses the latest daily check, and only when that showed Active. For
//! other agencies it uses the stored license, unless it is paused or nobody checked it. Otherwise
//! the card is a no-license card and may name the city list. After a lapsed license the card claims
//! no city license either, because that line is for work that needs none. The handyman tick and
//! insurance are left empty for `portals` to fill in: this crate may not ask `businesses`. A card
//! shows only checked facts.
//!
//! Requirements: LIC-024, LIC-026, LIC-034, LIC-037, LIC-038, LIC-047, PICK-041.

use std::collections::HashMap;

use laftly_catalog::api::category;
use laftly_core::api::arizona_time;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

use crate::city_list::{CityEntry, candidates, names_of};
use crate::lines::{Issuer, LicenseFacts, NoLicenseFacts};
use crate::models::{Agency, CityRecord, LicenseKind};
use crate::rules::CityMatch;

/// Why a card's license facts could not be read. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CardFactsError {
    /// The catalog or licensing read failed.
    #[error("the card license facts read failed")]
    Database,
}

/// What one card says about a business's license (PICK-041).
///
/// - State-licensed work shows the number as it was checked, the Arizona day of that check, and the
///   year the state list gives as the first year.
/// - Other agencies' work shows the stored license with the day it was recorded. A pest license is
///   the business's own word, so its card gets no check line (LIC-047).
/// - Everything else is a no-license card, with the year of the matching entry on the city list
///   when it has one (LIC-038). A business with no state check at all keeps the city lookup,
///   because handymen and businesses on the city list may quote some state-licensed work too.
///   A lapsed license never falls back to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardFacts {
    /// The licenses that make it eligible, ROC first (LIC-026, LIC-034, LIC-047).
    Licensed(Vec<LicenseFacts>),
    /// A no-license card; `handyman` and `insurance` are the caller's to fill (LIC-024, LIC-038).
    NoLicense {
        /// The card's facts; `city_since_year` is the matching city entry's year.
        facts: NoLicenseFacts,
        /// Whether the latest city list matches the business; without a match the card makes no
        /// city-license claim.
        city_listed: bool,
    },
}

/// PICK-041, LIC-024, LIC-026, LIC-034, LIC-038, LIC-047: the card facts of
/// `business` on a job of catalog `category`, or none for a category the catalog does not hold.
/// `city_names` are the business's own names for the city-list match; `None` matches nothing. On
/// an ROC category whose latest check did not show Active the city list is not read. No page calls
/// it: it stays for the tests that ask about one business in many places, through the statement the
/// quote cards run.
///
/// # Errors
///
/// [`CardFactsError::Database`].
pub async fn card_facts(
    conn: &mut PgConnection,
    business: Uuid,
    code: &str,
    city_names: Option<&CityRecord>,
) -> Result<Option<CardFacts>, CardFactsError> {
    let asked = [(business, city_names.cloned())];
    let read = card_facts_of(conn, code, &asked).await?;
    Ok(read.and_then(|mut facts| facts.remove(&business)))
}

/// PICK-041: [`card_facts`] of each `(business, its city names)` of `asked`, by business,
/// each license table and the city list read once for all of them; none for a category the catalog
/// does not hold. A business asked for twice gets the same facts both times.
///
/// # Errors
///
/// [`CardFactsError::Database`].
pub async fn card_facts_of(
    conn: &mut PgConnection,
    code: &str,
    asked: &[(Uuid, Option<CityRecord>)],
) -> Result<Option<HashMap<Uuid, CardFacts>>, CardFactsError> {
    let stored = category(conn, code)
        .await
        .map_err(|_| CardFactsError::Database)?;
    let Some(kind) = stored.and_then(|c| LicenseKind::parse(&c.license_kind).ok()) else {
        return Ok(None);
    };
    let ids: Vec<Uuid> = asked.iter().map(|(id, _)| *id).collect();
    let mut roc = HashMap::new();
    if matches!(kind, LicenseKind::Roc | LicenseKind::RocAndStateAgency) {
        roc = roc_facts(conn, &ids).await?;
    }
    let mut held = HashMap::new();
    let agency = Agency::for_category(code);
    if let (LicenseKind::StateAgency | LicenseKind::RocAndStateAgency, Some(a)) = (kind, agency) {
        held = agency_facts(conn, &ids, a).await?;
    }
    let mut found = HashMap::with_capacity(asked.len());
    let mut unlicensed = Vec::new();
    for (id, names) in asked {
        let checked = roc.get(id).cloned();
        let lapsed = matches!(checked, Some(None));
        let licenses: Vec<LicenseFacts> = (checked.flatten().into_iter())
            .chain(held.get(id).cloned())
            .collect();
        if licenses.is_empty() {
            unlicensed.push((*id, names.as_ref().filter(|_| !lapsed)));
        } else {
            found.insert(*id, CardFacts::Licensed(licenses));
        }
    }
    found.extend(no_license(conn, &unlicensed).await?);
    Ok(Some(found))
}

/// LIC-024, LIC-038. Read candidate city rows once for the page. A lapsed ROC
/// record contributes no names and can never obtain a city match.
async fn no_license(
    conn: &mut PgConnection,
    businesses: &[(Uuid, Option<&CityRecord>)],
) -> Result<Vec<(Uuid, CardFacts)>, CardFactsError> {
    let asked = businesses.iter().filter_map(|(_, names)| *names);
    let list = candidates(conn, asked.flat_map(names_of))
        .await
        .map_err(|_| CardFactsError::Database)?;
    let list = prepare_entries(list);
    let cards = businesses.iter().map(|(id, names)| {
        let city = names.and_then(|names| city_year(&list, names));
        let facts = NoLicenseFacts {
            handyman: false,
            city_since_year: city.flatten(),
            insurance: None,
        };
        let city_listed = city.is_some();
        (*id, CardFacts::NoLicense { facts, city_listed })
    });
    Ok(cards.collect())
}

/// LIC-026, LIC-037: each business's latest daily check, when it showed the ROC
/// license Active, with the earliest original-issue year any ROC list gives that number; absent
/// without a check, `None` when the latest one did not show Active (a lapse).
async fn roc_facts(
    conn: &mut PgConnection,
    businesses: &[Uuid],
) -> Result<HashMap<Uuid, Option<LicenseFacts>>, CardFactsError> {
    let rows = sqlx::query!(
        r#"SELECT c.business_id, c.license_number,
                  c.checked_at AS "checked_at!: jiff_sqlx::Timestamp",
                  (SELECT EXTRACT(YEAR FROM MIN(r.issued_on))::int2 FROM licensing.agency_record r
                   WHERE r.license_number = c.license_number) AS "since_year",
                  c.status = 'active' AS "active!"
           FROM (SELECT DISTINCT ON (business_id) business_id, license_number, checked_at, status
                 FROM licensing.license_check WHERE business_id = ANY($1)
                 ORDER BY business_id, checked_at DESC, id DESC) c"#,
        businesses,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database_failure(CardFactsError::Database))?;
    let checks = rows.into_iter().map(|r| {
        let facts = r.active.then(|| LicenseFacts {
            issuer: Issuer::Roc,
            number: r.license_number,
            checked_on: arizona_time(r.checked_at.to_jiff()).date(),
            since_year: r.since_year,
        });
        (r.business_id, facts)
    });
    Ok(checks.collect())
}

/// LIC-034, LIC-047, CARD-015, WORD-003: each business's `agency` license row, its
/// recorded day as the check day; the row carries no issue year. A row a homeowner's report paused
/// gives none, and so does a `typed_unchecked` number (a BTR number typed at sign-up), which no one
/// checked. The wording rule: a card says a license "showed Active ... when we checked on <date>"
/// only from a stored check of that number against the agency's own source, <date> being that
/// check's day, never the sign-up day; no "verified", "certified by" the brand or "vetted". A
/// `pest_management` row stays `self_attested` and keeps LIC-047's line.
async fn agency_facts(
    conn: &mut PgConnection,
    businesses: &[Uuid],
    agency: Agency,
) -> Result<HashMap<Uuid, LicenseFacts>, CardFactsError> {
    let rows = sqlx::query!(
        r#"SELECT business_id, license_number,
                  recorded_at AS "recorded_at!: jiff_sqlx::Timestamp"
           FROM licensing.business_license WHERE business_id = ANY($1) AND agency = $2
                 AND paused_at IS NULL AND verification <> 'typed_unchecked'"#,
        businesses,
        agency.code(),
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database_failure(CardFactsError::Database))?;
    let held = rows.into_iter().map(|r| {
        let facts = LicenseFacts {
            issuer: Issuer::Agency(agency),
            number: r.license_number,
            checked_on: arizona_time(r.recorded_at.to_jiff()).date(),
            since_year: None,
        };
        (r.business_id, facts)
    });
    Ok(held.collect())
}

/// Build the comparison keys once, before matching the businesses on the page.
fn prepare_entries(list: impl IntoIterator<Item = CityEntry>) -> Vec<(CityMatch, Option<i16>)> {
    list.into_iter()
        .map(|entry| (CityMatch::new(&entry.record), entry.year))
        .collect()
}

/// LIC-038: none when no entry of `list` matches `names` by the LIC-011 rule, else the
/// earliest issue year of the matching entries (none when none has a date).
fn city_year(list: &[(CityMatch, Option<i16>)], names: &CityRecord) -> Option<Option<i16>> {
    if list.is_empty() {
        return None;
    }
    let own = CityMatch::new(names);
    let mut years = list
        .iter()
        .filter_map(|(row, year)| own.matches(row).then_some(*year))
        .peekable();
    // A match without a year still establishes that the business is listed.
    years.peek()?;
    Some(years.flatten().min())
}

/// Each list row and each business needs its names compared only once per page.
/// A matching undated row still counts, while a conflicting number never does.
#[test]
fn city_aliases_keep_the_earliest_matching_year() {
    use crate::rules::NAME_READS;

    let record = |name: &str, number: &str| CityRecord {
        business_name: name.to_owned(),
        license_number: Some(number.to_owned()),
        ..CityRecord::default()
    };
    let business = CityRecord {
        trade_name: Some("Sample Air".to_owned()),
        owner_name: Some("Sample Owner".to_owned()),
        ..record("Sample LLC", "A-1")
    };
    NAME_READS.set(0);
    let list = [
        ("SAMPLE  AIR", "a 1", Some(2018)),
        ("Sample Owner", "a 1", Some(2014)),
        ("Sample LLC", "other", Some(2001)),
        ("Sample LLC", "a 1", None),
    ]
    .map(|(name, number, year)| CityEntry {
        record: record(name, number),
        year,
    });
    let list = prepare_entries(list);
    assert_eq!(city_year(&list, &business), Some(Some(2014)));
    assert_eq!(city_year(&list, &record("Sample LLC", "a 1")), Some(None));
    assert_eq!(city_year(&list, &record("Other", "a 1")), None);
    assert_eq!(NAME_READS.get(), list.len() + 3);
}
