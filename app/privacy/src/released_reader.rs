//! The released view's read: a released pick's name, address and (when she chose email contact)
//! email, again, for the signed-in business, through `picks` only (PICK-022 to PICK-024, PRIV-003,
//! PRIV-005, SEC-046; D-1739).
//!
//! [`read_released`] takes a [`BusinessSessionProof`], which only `portals`' business session
//! extractor makes, and the pick and the contact its `picks.release` row is bound to; `picks`
//! decides first that the pick is released, paid or free, and that the person is the owner or a
//! "Confirm and billing" member of its business (`picks::api::released_view`). It reads under the
//! `(Reader::Picks, Purpose::ReleasedView)` grant (name, address, email; never the phone,
//! PICK-023), audited per field with the person as actor and one more row with the pick as
//! subject (PRIV-003). A contact whose released fields the PRIV-007 purge or "Delete my data"
//! cleared opens nothing and writes no read row: the answer is `None`. That check and the read are
//! one transaction that share-locks her row, so a purge commits wholly before the check or wholly
//! after the read (L-0880, D-7651).

use laftly_ops::api::Actor;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::api::BusinessSessionProof;
use crate::models::{ContactDetails, Field, Purpose, Reader, VaultError, grant_for};
use crate::vault::{self, Vault};

/// Reads `fields` of `contact`, the contact bound to released pick `pick`, for the signed-in
/// business person `proof` names (PICK-024, PRIV-003, PRIV-005, SEC-046, D-1739): one audited read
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
/// on another connection, so PostgreSQL could not see a deadlock through it (D-6238, D-7651).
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
