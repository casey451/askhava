//! The blind index of homeowner phones: storing and finding a digest, and the index key versions.
//!
//! A digest is kept under every configured version until the old one is retired, so a phone is
//! found and an opt-out held through a rotation.
//! Requirements: PRIV-002, PRIV-024, PRIV-032.

use laftly_core::api::database_failure;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{IndexPurpose, VaultError, normalize_phone};

use super::{Vault, db_err};

/// A unique violation on the blind index is another contact taking the same phone in a race with
/// this one; anything else is a database failure (PRIV-002).
fn index_err(error: sqlx::Error) -> VaultError {
    match error {
        sqlx::Error::Database(e) if e.is_unique_violation() => VaultError::PhoneTaken,
        _ => VaultError::Database,
    }
}

/// Replaces contact `id`'s phone digests with one per configured index key version.
pub(super) async fn index_phone(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
    phone: &str,
) -> Result<(), VaultError> {
    let purpose = IndexPurpose::HomeownerPhone;
    let (versions, digests) = digest_rows(vault.blind_index(purpose, phone));
    sqlx::query!(
        "DELETE FROM privacy.contact_index WHERE contact_id = $1 AND purpose = $2",
        id,
        purpose.label()
    )
    .execute(&mut *db)
    .await
    .map_err(db_err)?;
    sqlx::query!(
        "INSERT INTO privacy.contact_index (purpose, key_version, digest, contact_id) SELECT $1, k.v, k.d, $4 FROM unnest($2::int4[], $3::bytea[]) AS k(v, d)",
        purpose.label(), &versions, &digests, id,
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(index_err)
}

/// The contact whose phone is `phone`, looked up by its digest under every index key version, so
/// a number indexed under v1 is still found while v2 is active (PRIV-024). Reads no plaintext.
/// PRIV-032: finding a contact made from a typed number moves its mark's `last_found_at`, so the
/// purge of such contacts leaves it alone while the caller uses it; a look-up that meets that purge
/// waits for it, then looks again.
///
/// # Errors
///
/// [`VaultError::BadPhone`] or [`VaultError::Database`].
pub async fn find_by_phone(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
) -> Result<Option<Uuid>, VaultError> {
    let phone = normalize_phone(phone)?;
    let digests = digest_rows(vault.blind_index(IndexPurpose::HomeownerPhone, &phone));
    for _ in 0..LOOKS {
        let Some((contact, typed)) = look_up(db, &digests).await? else {
            return Ok(None);
        };
        if !typed || touch(db, contact).await? {
            return Ok(Some(contact));
        }
    }
    Err(VaultError::Database)
}

/// How often [`find_by_phone`] looks: the mark it found can go once under it, with its contact or
/// because a record now keeps the contact, and a new contact of the number once more (PRIV-032).
const LOOKS: usize = 3;

/// The contact holding any of `digests`, and whether it is marked as a typed number (PRIV-032).
async fn look_up(
    db: &mut PgConnection,
    (versions, digests): &(Vec<i32>, Vec<Vec<u8>>),
) -> Result<Option<(Uuid, bool)>, VaultError> {
    sqlx::query!(
        "SELECT i.contact_id, t.contact_id IS NOT NULL AS \"typed!\" \
         FROM privacy.contact_index i \
         JOIN unnest($2::int4[], $3::bytea[]) AS k(v, d) ON i.key_version = k.v AND i.digest = k.d \
         LEFT JOIN privacy.typed_contact t ON t.contact_id = i.contact_id \
         WHERE i.purpose = $1 LIMIT 1",
        IndexPurpose::HomeownerPhone.label(),
        versions,
        digests,
    )
    .fetch_optional(db)
    .await
    .map(|row| row.map(|r| (r.contact_id, r.typed)))
    .map_err(db_err)
}

/// PRIV-032: marks typed contact `id` as found now; false when its mark is gone. It waits for a
/// purge that holds the mark, and inside a transaction it holds the mark until the end.
async fn touch(db: &mut PgConnection, id: Uuid) -> Result<bool, VaultError> {
    sqlx::query!(
        "UPDATE privacy.typed_contact SET last_found_at = now() WHERE contact_id = $1",
        id
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(db_err)
}

/// `digests` as the parallel version and digest arrays an `unnest` query binds (PRIV-024).
fn digest_rows(digests: Vec<(u16, [u8; 32])>) -> (Vec<i32>, Vec<Vec<u8>>) {
    digests
        .into_iter()
        .map(|(v, d)| (i32::from(v), d.to_vec()))
        .unzip()
}

/// Contact `contact`'s homeowner-phone digests as `privacy.contact_index` holds them, one per index
/// key version, highest version first (the active one once rotated, as [`Vault::blind_index`]
/// orders them); empty for a contact with no phone. Static SQL, no plaintext read, no audit row,
/// no row lock, and it may run inside the caller's transaction: these are HMAC blind indexes, not
/// contact values, so no vault-read grant applies, as for [`find_by_phone`] (PRIV-002, PRIV-024,
/// CON-035).
///
/// # Errors
///
/// [`VaultError::Database`], also for a stored row that is not a version and a 32-byte digest.
pub async fn phone_digests(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<(u16, [u8; 32])>, VaultError> {
    let rows = sqlx::query!(
        "SELECT key_version, digest FROM privacy.contact_index \
         WHERE contact_id = $1 AND purpose = $2 ORDER BY key_version DESC",
        contact,
        IndexPurpose::HomeownerPhone.label(),
    )
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    rows.into_iter()
        .map(|r| {
            let version = u16::try_from(r.key_version).map_err(|_| VaultError::Database)?;
            let digest = <[u8; 32]>::try_from(r.digest).map_err(|_| VaultError::Database)?;
            Ok((version, digest))
        })
        .collect()
}

/// Why [`settle_index_versions`] refused the start; it names versions and a count only, never a
/// contact ID or a digest (PRIV-016, PRIV-024).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IndexVersionsError {
    /// Contacts hold homeowner-phone digests, none under a configured `VAULT_INDEX_KEY` version: a
    /// version was dropped before [`rotate_batch`] finished under both (PRIV-024's order is add the
    /// new version, rotate until 0, then drop the old).
    #[error(
        "{count} contacts hold no homeowner-phone digest under a configured VAULT_INDEX_KEY version \
         (configured: {configured:?}); configure the dropped version again and rotate until 0"
    )]
    Unindexed {
        /// The configured index key versions, ascending.
        configured: Vec<u16>,
        /// How many contacts hold homeowner-phone rows under dropped versions only.
        count: i64,
    },
    /// The index could not be read or pruned.
    #[error("the blind index could not be settled")]
    Database,
}

/// The start step run by the server and the worker after building their `Vault` (PRIV-024):
/// refuses, deleting nothing, when any contact holds homeowner-phone digests and none
/// under a configured index key version; otherwise deletes, in one static statement and with no
/// plaintext read, the homeowner-phone rows under a version no longer configured of the contacts
/// that hold one under a configured version (a row an old process wrote during a rolling deploy).
/// `sender-dir` and `email` rows are never touched. Fails closed: a refused start texts nothing.
///
/// # Errors
///
/// [`IndexVersionsError::Unindexed`] or [`IndexVersionsError::Database`].
pub async fn settle_index_versions(
    db: &mut PgConnection,
    vault: &Vault,
) -> Result<(), IndexVersionsError> {
    let versions = vault.index_versions_sql();
    let purpose = IndexPurpose::HomeownerPhone.label();
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IndexVersionsError::Database))?;
    let count = sqlx::query_scalar!(
        r#"SELECT count(DISTINCT i.contact_id) AS "count!" FROM privacy.contact_index i
           WHERE i.purpose = $1 AND NOT EXISTS (SELECT 1 FROM privacy.contact_index j
             WHERE j.contact_id = i.contact_id AND j.purpose = $1 AND j.key_version = ANY($2::int4[]))"#,
        purpose,
        &versions,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(IndexVersionsError::Database))?;
    if count > 0 {
        let configured = vault.index_versions();
        return Err(IndexVersionsError::Unindexed { configured, count });
    }
    sqlx::query!(
        "DELETE FROM privacy.contact_index i WHERE i.purpose = $1 AND i.key_version <> ALL($2::int4[]) \
         AND EXISTS (SELECT 1 FROM privacy.contact_index j WHERE j.contact_id = i.contact_id \
         AND j.purpose = $1 AND j.key_version = ANY($2::int4[]))",
        purpose,
        &versions,
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(IndexVersionsError::Database))?;
    tx.commit()
        .await
        .map_err(database_failure(IndexVersionsError::Database))
}
