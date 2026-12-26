//! Says whether a pest control business has passed its identity check.
//!
//! We check no state record for these businesses: the license is their own statement. So the match
//! is the city's business list plus that statement ([`pest_identity`], through
//! [`crate::holding::holding`]). A reported license is meant to pause its pest jobs.
//! Used only by tests: [`record_pest_match`]. In production `server`'s sign-up records the match.
//! Requirements: BIZ-016, CARD-015, LIC-011, LIC-012, LIC-043, LIC-047, LIC-048.

use jiff::Timestamp;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_licensing::api::CityListStanding;

use crate::holding::{Known, holding};
use crate::identity::record_match;
use crate::models::BusinessesError;
use crate::signup::SignupError;
use crate::status::AccountStatus;

/// Where a pest business's identity match stands (LIC-048).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PestIdentity {
    /// The city list matched its names and it attested to a Department license: the match passes.
    Matched,
    /// It has not attested to a Department pest-management license (LIC-047).
    NoAttestation,
    /// Its attested license was reported wrong and waits for a found number (LIC-047).
    Paused,
    /// It attested, but no daily city list has matched its names yet (LIC-011).
    CityListPending,
}

/// LIC-048, LIC-047, LIC-011: business `id`'s pest identity, from its attestation and the city
/// list match for the names in `known` (the attestation first, then the pause, then the list).
///
/// # Errors
///
/// As [`holding`]: [`BusinessesError::UnknownBusiness`] or [`BusinessesError::Database`].
pub async fn pest_identity(
    conn: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
) -> Result<PestIdentity, BusinessesError> {
    let parts = holding(conn, id, known).await?;
    let Some(attested) = parts.holder.pest else {
        return Ok(PestIdentity::NoAttestation);
    };
    if attested.is_paused() {
        return Ok(PestIdentity::Paused);
    }
    Ok(match parts.holder.city_list {
        CityListStanding::Matched => PestIdentity::Matched,
        CityListStanding::Pending => PestIdentity::CityListPending,
    })
}

/// Used only by tests: `server`'s sign-up records the match. Records a pest business's identity
/// match and settles it (LIC-048, BIZ-016): a [`PestIdentity::Matched`] business passes the match
/// (active once its code is done, no flag and the sign-up email verified); any other standing
/// records nothing and keeps the business as it is. Returns the identity and the status after it.
///
/// # Errors
///
/// [`SignupError::Businesses`] as [`pest_identity`] and `record_match`; `settle`'s errors.
pub async fn record_pest_match(
    conn: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
    now: Timestamp,
) -> Result<(PestIdentity, AccountStatus), SignupError> {
    let identity = pest_identity(conn, id, known).await?;
    let status = match identity {
        PestIdentity::Matched => record_match(conn, id, Some(true), None, now).await?,
        // A previous match may have committed before settlement. A nonmatch must
        // neither erase that evidence nor settle against it.
        PestIdentity::NoAttestation | PestIdentity::Paused | PestIdentity::CityListPending => {
            crate::models::read(conn, id).await?.status
        }
    };
    Ok((identity, status))
}
