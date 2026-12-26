//! Shows a business the name, address and email of a homeowner whose pick it paid for.
//!
//! [`read_released`] needs the proof of a signed-in business, and `picks` has already checked that
//! the pick is released and that this person may see it. It never gives the phone. Each field read
//! is audited, with one more row for the pick. A contact that was cleared opens nothing. The check
//! and the read lock the row together, so a deletion lands wholly before or wholly after.
//!
//! Requirements: PICK-022, PICK-023, PICK-024, PRIV-003, PRIV-005, PRIV-007, SEC-046.

use laftly_ops::api::Actor;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::api::BusinessSessionProof;
use crate::models::{ContactDetails, Field, Purpose, Reader, VaultError, grant_for};
use crate::vault::{self, Vault};

/// Reads `fields` of `contact`, the contact bound to released pick `pick`, for the signed-in
/// business person `proof` names (PICK-024, PRIV-003, PRIV-005, SEC-046): one audited read
/// row per field (`vault_read.picks.released_view`, actor the person as `Actor::Business`) and one
/// with subject `picks.pick` and the pick ID. `None` when the purge cleared her name, email and
/// address (PRIV-007, PRIV-011): nothing is opened or audited. A field outside the grant (the
/// phone) is refused and alerted (SEC-047). Only `picks` calls it (`vault_readers.rs`).
///
/// # Errors
///
/// [`VaultError::InTransaction`] on a connection inside a transaction, [`VaultError::NotFound`],
/// [`VaultError::UnregisteredPurpose`], [`VaultError::Sealed`], [`VaultError::Audit`] or
/// [`VaultError::Database`].
pub async fn read_released(
    db: &mut PgConnection,
    vault: &Vault,
    proof: &BusinessSessionProof,
    (pick, contact): (Uuid, Uuid),
    fields: &[Field],
) -> Result<Option<ContactDetails>, VaultError> {
    let access = (Reader::Picks, Purpose::ReleasedView);
    vault::ensure_bare(db).await?;
    let Some(grant) = grant_for(access.0, access.1, fields) else {
        return vault::refuse(db, access, contact).await.map(Some);
    };
    let gate = (grant, Actor::Business(proof.person()), Some(pick));
    let mut tx = db.begin().await.map_err(vault::db_err)?;
    if lock_cleared(&mut tx, contact).await? {
        return Ok(None);
    }
    let details = vault::read_audited(&mut tx, vault, gate, contact, fields).await?;
    tx.commit().await.map_err(vault::db_err)?;
    Ok(Some(details))
}

/// Share-locks contact `id`'s row until the transaction ends and says whether her name, email and
/// address are all gone (PRIV-007, PRIV-011); [`VaultError::NotFound`] when there is no such
/// contact. A purge in progress is waited for, at most 2 seconds: the view's caller holds the pick
/// on another connection, so PostgreSQL could not see a deadlock through it.
async fn lock_cleared(tx: &mut PgConnection, id: Uuid) -> Result<bool, VaultError> {
    sqlx::query!("SET LOCAL lock_timeout = '2s'")
        .execute(&mut *tx)
        .await
        .map_err(vault::db_err)?;
    sqlx::query_scalar!(
        r#"SELECT (name IS NULL AND email IS NULL AND address IS NULL) AS "cleared!"
           FROM privacy.contact WHERE id = $1 FOR SHARE"#,
        id,
    )
    .fetch_optional(tx)
    .await
    .map_err(vault::db_err)?
    .ok_or(VaultError::NotFound)
}
