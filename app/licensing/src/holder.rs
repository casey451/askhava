//! One business's licenses as the rules read them, and the sign-up writers for its other-agency
//! licenses (T374, D-2712; LIC-006, LIC-011, LIC-012, LIC-015, LIC-016, LIC-047, LIC-048).
//!
//! [`record_pest_attestation`] stores the LIC-047 attestation (`self_attested`) and
//! [`record_agency_license`] an inspector, alarm or septage-hauler license read from the agency's
//! own source (`agency_record`), and [`record_typed_agency_number`] a BTR number typed at sign-up
//! (`typed_unchecked`, never counted as a license, D-4310) in `licensing.business_license`, one
//! row per business and agency (the unique index refuses a second), each with one audit row that
//! names the agency as the field, never the number (PRIV-028). [`holder_for`] reads those rows, the Active classes on the latest ROC list for the
//! business's ROC license number (its latest daily check's number before the caller's, D-2744) and
//! its city-list standing ([`city_standing`]) from the caller's names, and returns [`HolderParts`]:
//! the [`Holder`] with `roc_covers` left false, set per job type by [`HolderParts::for_job`] through
//! [`ClassMap::covers`] (LIC-043). A holder never replaces `roc_check_allows_card` (CARD-015).
//! Licensing never calls `businesses`; `businesses::api::holding` supplies the handyman standing
//! (`kit/layers.json`).

use std::collections::BTreeSet;

use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
use thiserror::Error;

use crate::class_map::ClassMap;
use crate::imports::{ImportError, normalise_license_number};
use crate::models::PestRecordCategory::{WeedControl, WoodDestroying};
use crate::models::{Agency, CityRecord, Holder, PestAttestation};
use crate::service::city_standing;

/// The longest agency-record license number the table keeps (D-859).
const MAX_AGENCY_NUMBER_LEN: usize = 64;

/// Why a business's license could not be recorded or read. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HolderError {
    /// The business already has a license row for this agency: the unique index refused a second.
    #[error("the business already has a license for this agency")]
    AlreadyRecorded,
    /// The license number is blank or too long, or the pest license was offered as an agency record
    /// (it is only ever self-attested, LIC-047).
    #[error("the license record is not acceptable")]
    BadRecord,
    /// The audit row could not be written; nothing is stored (JOB-005).
    #[error("the license audit row failed")]
    Audit,
    /// The database refused a statement.
    #[error("the licensing database step failed")]
    Database,
}

/// What the caller knows of the business that licensing does not store: its ROC license number,
/// its own names for the city list and whether it chose the Handyman category (D-2712). No `Debug`,
/// so the names never reach a log (PRIV-016).
#[derive(Clone, Copy, Default)]
pub struct HolderInputs<'a> {
    /// The ROC license number, used only when the business has no daily check yet; its latest
    /// daily check's number wins over it (D-2744).
    pub roc_license: Option<&'a str>,
    /// The business's own names for the city-list match; `None` leaves it `Pending` (LIC-011).
    pub city_names: Option<&'a CityRecord>,
    /// Whether it chose the Handyman category at sign-up (LIC-019).
    pub handyman: bool,
}

/// A business's licenses read once: its ROC classes and the [`Holder`] with `roc_covers` false.
#[derive(Debug, Clone, Default)]
pub struct HolderParts {
    /// The Active classes on the latest ROC list for its license number, sorted; empty when none
    /// (an Inactive class is never held, D-2743).
    pub classes: Vec<String>,
    /// Agencies, pest attestation, handyman and city-list standing; `roc_covers` is false.
    pub holder: Holder,
}

impl HolderParts {
    /// LIC-043, CARD-001: the holder for one job type, `roc_covers` set from its classes by the
    /// license map.
    #[must_use]
    pub fn for_job(&self, map: &ClassMap, category: &str, job_type: &str) -> Holder {
        let classes: Vec<&str> = self.classes.iter().map(String::as_str).collect();
        Holder {
            roc_covers: map.covers(&classes, category, job_type),
            ..self.holder.clone()
        }
    }
}

/// LIC-047, LIC-012: stores a pest business's sign-up attestation (`self_attested`, its number and
/// the record categories it ticked) with one audit row, in one transaction.
///
/// # Errors
///
/// [`HolderError::AlreadyRecorded`] when the business already attested; `Audit`; `Database`.
pub async fn record_pest_attestation(
    conn: &mut PgConnection,
    business: Uuid,
    attestation: &PestAttestation,
    actor: Actor,
) -> Result<Uuid, HolderError> {
    let mut tx = conn.begin().await.map_err(|_| HolderError::Database)?;
    let id = sqlx::query_scalar!(
        "INSERT INTO licensing.business_license \
         (business_id, agency, license_number, verification, wood_destroying, weed_control) \
         VALUES ($1, 'pest_management', $2, 'self_attested', $3, $4) RETURNING id",
        business,
        attestation.number(),
        attestation.holds(WoodDestroying),
        attestation.holds(WeedControl),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(insert_error)?;
    finish(tx, Agency::PestManagement, id, actor).await
}

/// LIC-015, LIC-016, LIC-013, CARD-015: stores an inspector, alarm or septage-hauler license
/// number read from the agency's own source (`agency_record`) with one audit row, in one
/// transaction. Sign-up never calls it: a number the business typed is
/// [`record_typed_agency_number`]'s, since `recorded_at` would otherwise print as the LIC-034 check
/// day (D-4310).
///
/// # Errors
///
/// [`HolderError::BadRecord`] for the pest agency or a blank or over-long number (nothing stored);
/// `AlreadyRecorded`; `Audit`; `Database`.
pub async fn record_agency_license(
    conn: &mut PgConnection,
    business: Uuid,
    (agency, number): (Agency, &str),
    actor: Actor,
) -> Result<Uuid, HolderError> {
    if agency == Agency::PestManagement {
        return Err(HolderError::BadRecord);
    }
    insert_agency(conn, business, (agency, number, "agency_record"), actor).await
}

/// LIC-013, LIC-015, LIC-034, CARD-015, D-4310: stores a home-inspector or alarm-business (BTR)
/// number the business typed at sign-up as `typed_unchecked`, trimmed, with one audit row naming
/// the agency, never the number (PRIV-028). No BTR source checks it, so [`holder_for`] does not
/// count it as an agency license and `card_facts` prints no check line for it.
///
/// # Errors
///
/// [`HolderError::BadRecord`] for the pest or septage-hauler agency or a blank or over-long
/// number (nothing stored); `AlreadyRecorded`; `Audit`; `Database`.
pub async fn record_typed_agency_number(
    conn: &mut PgConnection,
    business: Uuid,
    (agency, number): (Agency, &str),
    actor: Actor,
) -> Result<Uuid, HolderError> {
    if !matches!(agency, Agency::HomeInspector | Agency::AlarmBusiness) {
        return Err(HolderError::BadRecord);
    }
    insert_agency(conn, business, (agency, number, "typed_unchecked"), actor).await
}

/// LIC-047, D-4310 (L-3451, D-7642): whether `business`'s stored licenses are exactly the pest
/// attestation and agency numbers typed, so the same sign-up form posted again is known. It only
/// reads.
///
/// # Errors
///
/// [`HolderError::Database`].
pub async fn same_typed_licenses(
    conn: &mut PgConnection,
    business: Uuid,
    (pest, agencies): (Option<&PestAttestation>, &[(Agency, &str)]),
) -> Result<bool, HolderError> {
    let rows = sqlx::query!(
        "SELECT agency, license_number, wood_destroying, weed_control \
         FROM licensing.business_license WHERE business_id = $1",
        business,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| HolderError::Database)?;
    let pest = pest.map(|p| {
        let classes = (p.holds(WoodDestroying), p.holds(WeedControl));
        (Agency::PestManagement.code(), p.number(), classes)
    });
    let agencies = agencies
        .iter()
        .map(|(agency, number)| (agency.code(), number.trim(), (false, false)));
    let typed: BTreeSet<_> = agencies.chain(pest).collect();
    let stored: BTreeSet<_> = rows
        .iter()
        .map(|r| {
            let classes = (r.wood_destroying, r.weed_control);
            (r.agency.as_str(), r.license_number.as_str(), classes)
        })
        .collect();
    Ok(typed == stored)
}

/// Inserts one non-pest agency row with `verification` and its audit row; a blank or over-long
/// trimmed number is `BadRecord` (D-859).
async fn insert_agency(
    conn: &mut PgConnection,
    business: Uuid,
    (agency, number, verification): (Agency, &str, &str),
    actor: Actor,
) -> Result<Uuid, HolderError> {
    let number = number.trim();
    if number.is_empty() || number.chars().count() > MAX_AGENCY_NUMBER_LEN {
        return Err(HolderError::BadRecord);
    }
    let mut tx = conn.begin().await.map_err(|_| HolderError::Database)?;
    let id = sqlx::query_scalar!(
        "INSERT INTO licensing.business_license (business_id, agency, license_number, verification) \
         VALUES ($1, $2, $3, $4) RETURNING id",
        business,
        agency.code(),
        number,
        verification,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(insert_error)?;
    finish(tx, agency, id, actor).await
}

fn insert_error(e: sqlx::Error) -> HolderError {
    match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => HolderError::AlreadyRecorded,
        _ => HolderError::Database,
    }
}

/// Writes the audit row (the agency code as the field name, PRIV-028) and commits.
async fn finish(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    agency: Agency,
    id: Uuid,
    actor: Actor,
) -> Result<Uuid, HolderError> {
    let entry = AuditEntry {
        actor,
        action: "licensing.license_recorded",
        subject_kind: "licensing.business_license",
        subject_id: id,
        change: Change::Field(agency.code()),
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| HolderError::Audit)?;
    tx.commit().await.map_err(|_| HolderError::Database)?;
    Ok(id)
}

/// LIC-006, LIC-011, LIC-012, LIC-015, LIC-016, LIC-047, LIC-048: reads everything `business`
/// holds for the license rules: its agency rows and pest attestation (a reported one paused), its
/// Active classes on the latest ROC list for its latest daily check's number, or `inputs.roc_license`
/// before any check (D-2743, D-2744), its city-list standing from `inputs.city_names` and the
/// caller's handyman standing. No row and no list read as an empty holder. The ROC classes say what
/// the license map covers, not that a card may go: an ROC card still needs
/// `roc_check_allows_card` (CARD-015).
///
/// # Errors
///
/// [`HolderError::Database`] on a database failure. A stored pest number the attestation rule
/// refuses reads as no pest attestation, so the other licenses still count (L-2008).
pub async fn holder_for(
    conn: &mut PgConnection,
    business: Uuid,
    inputs: HolderInputs<'_>,
) -> Result<HolderParts, HolderError> {
    let mut holder = read_rows(conn, business).await?;
    holder.handyman = inputs.handyman;
    if let Some(names) = inputs.city_names {
        holder.city_list = city_standing(conn, names).await.map_err(read_error)?;
    }
    let number = match last_checked(conn, business).await? {
        Some(checked) => Some(checked),
        None => inputs.roc_license.map(normalise_license_number),
    };
    let classes = match number {
        Some(n) => active_classes(conn, &n).await?,
        None => Vec::new(),
    };
    Ok(HolderParts { classes, holder })
}

/// D-2743: the classes the latest ROC list shows Active for the normalised `number`, sorted; an
/// Inactive class is never held, and no list or no Active class is none.
async fn active_classes(conn: &mut PgConnection, number: &str) -> Result<Vec<String>, HolderError> {
    sqlx::query_scalar!(
        "SELECT class_code FROM licensing.agency_record \
         WHERE import_id = (SELECT id FROM licensing.list_import WHERE source = 'roc' \
                            ORDER BY list_date DESC LIMIT 1) \
         AND license_number = $1 AND status = 'active' ORDER BY class_code",
        number,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| HolderError::Database)
}

fn read_error(_: ImportError) -> HolderError {
    HolderError::Database
}

/// The business's `licensing.business_license` rows as a holder: agencies and pest attestation. An
/// agency counts only from an `agency_record` row; a `typed_unchecked` number gives none (D-4310).
async fn read_rows(conn: &mut PgConnection, business: Uuid) -> Result<Holder, HolderError> {
    let rows = sqlx::query!(
        r#"SELECT agency, license_number, wood_destroying, weed_control,
                  verification = 'agency_record' AS "checked!",
                  paused_at IS NOT NULL AS "paused!"
           FROM licensing.business_license WHERE business_id = $1"#,
        business,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| HolderError::Database)?;
    let mut holder = Holder::default();
    for row in rows {
        let agencies = Agency::ALL.into_iter().filter(|a| a.code() == row.agency);
        for agency in agencies {
            if agency == Agency::PestManagement {
                let ticks = (row.wood_destroying, row.weed_control);
                holder.pest = attestation(&row.license_number, ticks, row.paused);
            } else if row.checked {
                holder.agencies.insert(agency);
            }
        }
    }
    Ok(holder)
}

/// A stored pest row as its attestation, paused when a homeowner reported it wrong (LIC-047);
/// `None` when the number is one [`PestAttestation::new`] refuses (L-2008).
fn attestation(number: &str, (wood, weed): (bool, bool), paused: bool) -> Option<PestAttestation> {
    let pest = PestAttestation::new(true, number, wood, weed).ok()?;
    Some(if paused { pest.reported_wrong() } else { pest })
}

/// The ROC license number of the business's latest daily check, if any (CARD-015).
async fn last_checked(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Option<String>, HolderError> {
    sqlx::query_scalar!(
        "SELECT license_number FROM licensing.license_check WHERE business_id = $1 \
         ORDER BY checked_at DESC, id DESC LIMIT 1",
        business,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| HolderError::Database)
}
