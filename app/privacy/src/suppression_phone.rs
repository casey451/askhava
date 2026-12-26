//! Opens one opted-out phone number so the opt-out list can move to a new index key.
//!
//! The list holds only a digest of each number, and a digest can't be turned into a new one. So the
//! number stays sealed on its contact for as long as it is listed. The read is audited and counted,
//! and neither the number nor the digest is ever logged.
//! Requirements: CON-013, CON-035, PRIV-003, PRIV-024.

use laftly_ops::api::Actor;
use secrecy::SecretString;
use sqlx::PgConnection;

use crate::models::{Field, IndexPurpose, Purpose, VaultError};
use crate::vault::{Vault, db_err, ensure_bare, own_grant, read_audited};

/// The kept vault phone of the number whose homeowner-phone digest under index key `version` is
/// `digest`, or `None` when no contact with a phone holds that digest (the caller then leaves the
/// listing, never guessing; PRIV-024, CON-035). The read is `privacy`'s rotation
/// read of the phone field alone, audited and counted in a transaction that commits before the
/// phone is returned (PRIV-003, SEC-047), so `conn` must be outside any transaction.
///
/// # Errors
///
/// [`VaultError::InTransaction`], [`VaultError::Sealed`], [`VaultError::Audit`] or
/// [`VaultError::Database`]; none carries the phone or the digest.
pub async fn phone_for_index(
    conn: &mut PgConnection,
    vault: &Vault,
    (version, digest): (u16, [u8; 32]),
) -> Result<Option<SecretString>, VaultError> {
    ensure_bare(conn).await?;
    let contact = sqlx::query_scalar!(
        "SELECT i.contact_id FROM privacy.contact_index i \
         JOIN privacy.contact c ON c.id = i.contact_id \
         WHERE i.purpose = $1 AND i.key_version = $2 AND i.digest = $3 AND c.phone IS NOT NULL \
         ORDER BY i.contact_id LIMIT 1",
        IndexPurpose::HomeownerPhone.label(),
        i32::from(version),
        &digest[..],
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(db_err)?;
    let Some(contact) = contact else {
        return Ok(None);
    };
    let grant = (own_grant(Purpose::Rotation), Actor::System, None);
    let details = read_audited(conn, vault, grant, contact, &[Field::Phone]).await?;
    Ok(details.phone)
}
