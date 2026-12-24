//! The license facts one quote card shows for one business and one job category (T393, IC-71;
//! PICK-041, LIC-024, LIC-026, LIC-034, LIC-037, LIC-038, LIC-047, D-3080, D-3642).
//!
//! [`card_facts`] reads the category's license rule from the stored catalog and, from the rows
//! `holder_for` reads, the license that makes the business eligible: for an ROC category its
//! latest daily check, the one `holder_for` reads, only when it showed Active (the number as
//! checked, the Arizona day of that check and the original-issue year the ROC list gives), for an
//! agency category its `business_license` row unless a homeowner's report paused it, as
//! `holder_for` reads a paused row as reported wrong, or it is a `typed_unchecked` BTR number nobody
//! checked (D-4310) (the day it was recorded as the check day; a pest row is self-attested, so `licensed_lines` gives it no check line, LIC-047; D-3646). With
//! none of these the card is a no-license card: whether the latest city list matches the business
//! and the year of the matching entry, when it has one (LIC-038, D-3646). On an ROC category whose
//! latest check exists and did not show Active (a lapse) the card makes no city-license claim
//! (`city_listed` false, no year), since LIC-038's lines are for work that needs no license; a
//! handyman still gets LIC-024's line from `portals`. A business with no ROC check row keeps the
//! city lookup, as handyman and city-listed businesses quote ROC kinds that allow handymen; no
//! false claim either way, PICK-041 shows only checked facts (D-4052, D-4064). Read only: no table,
//! column or writer. Licensing never calls `businesses`, so the handyman tick and the insurance
//! answer of [`NoLicenseFacts`] are left `false` and `None` for `portals::quote_cards` to fill.

use std::collections::HashMap;

use laftly_catalog::api::category;
use laftly_core::api::arizona_time;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

use crate::lines::{Issuer, LicenseFacts, NoLicenseFacts};
use crate::models::{Agency, CityListStanding, CityRecord, LicenseKind};
use crate::rules::city_list_standing;

/// Why a card's license facts could not be read. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CardFactsError {
    /// The catalog or licensing read failed.
    #[error("the card license facts read failed")]
    Database,
}

/// What one card says about a business's license (PICK-041).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardFacts {
    /// The licenses that make it eligible, ROC first (LIC-026, LIC-034, LIC-047).
    Licensed(Vec<LicenseFacts>),
    /// A no-license card; `handyman` and `insurance` are the caller's to fill (LIC-024, LIC-038).
    NoLicense {
        /// The card's facts; `city_since_year` is the matching city entry's year.
        facts: NoLicenseFacts,
        /// Whether the latest city list matches the business; without a match the card makes no
        /// city-license claim (D-3646).
        city_listed: bool,
    },
}

/// PICK-041, LIC-024, LIC-026, LIC-034, LIC-038, LIC-047, D-3642, D-4064: the card facts of
/// `business` on a job of catalog `category`, or none for a category the catalog does not hold.
/// `city_names` are the business's own names for the city-list match; `None` matches nothing. On
/// an ROC category whose latest check did not show Active the city list is not read. No page calls
/// it: it stays for the tests that ask about one business in many places, through the statement the
/// quote cards run (D-7660).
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

/// PICK-041, D-7660: [`card_facts`] of each `(business, its city names)` of `asked`, by business,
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

/// LIC-024, LIC-038, D-3646, D-4064: the no-license card of each business, matched against the
/// latest city list by its names; the list is read only when one has names to match (none after an
/// ROC lapse).
async fn no_license(
    conn: &mut PgConnection,
    businesses: &[(Uuid, Option<&CityRecord>)],
) -> Result<Vec<(Uuid, CardFacts)>, CardFactsError> {
    let list = if businesses.iter().any(|(_, names)| names.is_some()) {
        city_list(conn).await?
    } else {
        Vec::new()
    };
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

/// LIC-026, LIC-037, D-3646, D-4064: each business's latest daily check, when it showed the ROC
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
    .map_err(|_| CardFactsError::Database)?;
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

/// LIC-034, LIC-047, CARD-015, WORD-003, D-3646, D-4310: each business's `agency` license row, its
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
    .map_err(|_| CardFactsError::Database)?;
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

/// LIC-038: every entry of the latest city list with its issue year, if dated.
async fn city_list(
    conn: &mut PgConnection,
) -> Result<Vec<(CityRecord, Option<i16>)>, CardFactsError> {
    let rows = sqlx::query!(
        r#"SELECT business_name, trade_name, owner_name, license_number,
                  EXTRACT(YEAR FROM issued_on)::int2 AS "year"
           FROM licensing.city_license_entry
           WHERE import_id = (SELECT id FROM licensing.list_import WHERE source = 'city'
                              ORDER BY list_date DESC LIMIT 1)"#,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| CardFactsError::Database)?;
    let entries = rows.into_iter().map(|r| {
        let entry = CityRecord {
            business_name: r.business_name,
            trade_name: r.trade_name,
            owner_name: r.owner_name,
            license_number: r.license_number,
        };
        (entry, r.year)
    });
    Ok(entries.collect())
}

/// LIC-038, D-3646: none when no entry of `list` matches `names` by the LIC-011 rule, else the
/// earliest issue year of the matching entries (none when none has a date).
fn city_year(list: &[(CityRecord, Option<i16>)], names: &CityRecord) -> Option<Option<i16>> {
    let years: Vec<Option<i16>> = list
        .iter()
        .filter(|(entry, _)| {
            city_list_standing(names, std::slice::from_ref(entry)) == CityListStanding::Matched
        })
        .map(|(_, year)| *year)
        .collect();
    (!years.is_empty()).then(|| years.into_iter().flatten().min())
}
