//! Key rotation: moves sealed rows and digests to the active key versions, one batch at a time.
//!
//! [`rotate_batch`] is safe to run again; every row it moves is audited.
//! Requirements: PRIV-024.

use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::ExposeSecret;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{ContactDetails, Field, IndexPurpose, Purpose, VaultError};

use super::index::index_phone;
use super::reads::{audit_read, count_read, open_row, own_grant};
use super::{AddressTable, STATED_TABLE, Vault, db_err};

/// Re-seals up to `limit` contacts still under an older `VAULT_KEY` version, or with a phone whose
/// `homeowner-phone` digests miss a configured `VAULT_INDEX_KEY` version or include a dropped one,
/// rebuilding each phone digest under every configured version (D-4418); returns how many it moved.
/// Only the phone digest is selected, as it is the only one [`reseal`] rebuilds, so a stale digest
/// of another purpose never makes a batch that never ends (D-753). Run it until it returns 0: both
/// versions stay readable throughout (PRIV-024). Each move is its own transaction and audits its
/// plaintext read as `privacy`'s rotation (PRIV-003). Stated names (D-1752), then her conversation
/// and update addresses (L-1355, D-7422), under an older version follow, up to `limit` more each.
/// A contact deleted since it was listed (a typed number nobody proved, PRIV-032, D-7676) is passed
/// over, with nothing read or audited, and the next listed; any other failure stops the batch.
///
/// PRIV-024's order for an index key: add the new version, run this until 0 (every phone contact
/// then holds one digest per configured version), and only then drop the old one, which a later
/// run removes; a phone-less contact is never selected for a stale digest (nothing rebuilds it).
///
/// # Errors
///
/// [`VaultError::Sealed`], [`VaultError::Audit`] or [`VaultError::Database`].
pub async fn rotate_batch(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let mut moved = 0;
    loop {
        let remaining = limit - moved;
        let ids = contacts_to_rotate(db, vault, remaining).await?;
        let full = i64::try_from(ids.len()) == Ok(remaining);
        for id in ids {
            let mut tx = db.begin().await.map_err(db_err)?;
            let details = match open_row(&mut tx, vault, id, &Field::ALL, true).await {
                Err(VaultError::NotFound) => continue,
                opened => opened?,
            };
            let reader = (own_grant(Purpose::Rotation), Actor::System);
            audit_read(&mut tx, reader, id, &Field::ALL).await?;
            reseal(&mut tx, vault, details).await?;
            tx.commit().await.map_err(db_err)?;
            moved += 1;
        }
        // A full selection may hide more work if a delete won a race (PRIV-032).
        if !full || moved == limit {
            break;
        }
    }
    let contacts = u64::try_from(moved).map_err(|_| VaultError::Database)?;
    let stated = rotate_stated(db, vault, limit).await?;
    let emails = rotate_emails(db, vault, limit).await?;
    Ok(contacts + stated + emails)
}

/// Up to `limit` contacts with a value or a phone digest to move, in ID order (PRIV-024).
async fn contacts_to_rotate(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<Vec<Uuid>, VaultError> {
    sqlx::query_scalar!(
        "SELECT c.id FROM privacy.contact c WHERE c.oldest_key_version < $1 \
         OR (c.phone IS NOT NULL AND ( \
           EXISTS (SELECT 1 FROM privacy.contact_index i WHERE i.contact_id = c.id \
             AND i.purpose = $4 AND i.key_version <> ALL($2::int4[])) \
           OR EXISTS (SELECT 1 FROM unnest($2::int4[]) AS k(v) WHERE NOT EXISTS ( \
             SELECT 1 FROM privacy.contact_index i WHERE i.contact_id = c.id \
             AND i.purpose = $4 AND i.key_version = k.v)))) \
         ORDER BY c.id LIMIT $3",
        i32::from(vault.seal_version()),
        &vault.index_versions_sql(),
        limit,
        IndexPurpose::HomeownerPhone.label(),
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// Re-seals up to `limit` stated names still under an older `VAULT_KEY` or `VAULT_INDEX_KEY`
/// version, each in its own transaction: the row is deleted and written again under the active
/// versions with its ID and time (the app role has no UPDATE on it), and the read is audited and
/// counted as `privacy`'s rotation (AI-020, PRIV-003, PRIV-024, D-1752). If the contact already
/// holds the same name under the active digest (stated again after the key change), the old row
/// is still deleted and the re-insert adds nothing (D-2089).
async fn rotate_stated(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let mut moved = 0;
    loop {
        let remaining = limit - moved;
        let ids = sqlx::query_scalar!(
            "SELECT id FROM privacy.stated_name WHERE key_version < $1 OR index_version < $2 \
             ORDER BY id LIMIT $3",
            i32::from(vault.seal_version()),
            i32::from(vault.index_version()),
            remaining,
        )
        .fetch_all(&mut *db)
        .await
        .map_err(db_err)?;
        let full = i64::try_from(ids.len()) == Ok(remaining);
        for id in ids {
            if rotate_one_stated(db, vault, id).await? {
                moved += 1;
            }
        }
        // A full selection may hide more work if erasure won a race (L-0923).
        if !full || moved == limit {
            return u64::try_from(moved).map_err(|_| VaultError::Database);
        }
    }
}

/// A name erased after selection needs neither a move nor a read audit.
async fn rotate_one_stated(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
) -> Result<bool, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let Some(row) = sqlx::query!(
        "DELETE FROM privacy.stated_name WHERE id = $1 RETURNING contact_id, name, created_at",
        id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    else {
        tx.rollback().await.map_err(db_err)?;
        return Ok(false);
    };
    let word = vault.open_stated(row.contact_id, &row.name)?;
    audit_rotation(&mut tx, id).await?;
    let sealed = vault.seal_stated(row.contact_id, word.expose_secret())?;
    let (index_version, digest) = vault.stated_digest(word.expose_secret())?;
    sqlx::query!(
        "INSERT INTO privacy.stated_name (id, contact_id, name, key_version, digest, index_version, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (contact_id, digest) DO NOTHING",
        id, row.contact_id, sealed, i32::from(vault.seal_version()), &digest[..],
        i32::from(index_version), row.created_at,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

/// Audits and counts the rotation's read of stated name `id` (PRIV-003, SEC-047, D-1752).
async fn audit_rotation(db: &mut PgConnection, id: Uuid) -> Result<(), VaultError> {
    audit_rotation_of(db, (STATED_TABLE, "name"), id).await
}

/// Audits and counts the rotation's read of field `field` of row `id` of `table` (PRIV-003,
/// SEC-047): the field's name only, never the value.
async fn audit_rotation_of(
    db: &mut PgConnection,
    (table, field): (&'static str, &'static str),
    id: Uuid,
) -> Result<(), VaultError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: own_grant(Purpose::Rotation).action,
        subject_kind: table,
        subject_id: id,
        change: Change::Field(field),
    };
    audit(db, &entry).await.map_err(|_| VaultError::Audit)?;
    count_read(db, entry.action).await
}

/// PRIV-024 (L-1355, D-7422): re-seals up to `limit` rows of each typed-address table still under
/// an older `VAULT_KEY` version, each in its own transaction, in place: the row keeps its ID and
/// contact (the seal's associated data) and every other column, and the read is audited and counted as
/// `privacy`'s rotation (PRIV-003). Oldest version first, the order of each table's
/// `*_key_version_idx`, so a batch never walks over rows already moved (L-3311). Returns how many it
/// moved.
async fn rotate_emails(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let seal = i32::from(vault.seal_version());
    let mut moved = 0;
    for table in AddressTable::ALL {
        let ids = match table {
            AddressTable::Conversation => {
                sqlx::query_scalar!(
                    "SELECT id FROM privacy.conversation_email WHERE key_version < $1 \
                 ORDER BY key_version, id LIMIT $2",
                    seal,
                    limit,
                )
                .fetch_all(&mut *db)
                .await
            }
            AddressTable::Update => {
                sqlx::query_scalar!(
                    "SELECT id FROM privacy.update_email WHERE key_version < $1 \
                 ORDER BY key_version, id LIMIT $2",
                    seal,
                    limit,
                )
                .fetch_all(&mut *db)
                .await
            }
        }
        .map_err(db_err)?;
        for id in ids {
            moved += u64::from(reseal_email(db, vault, table, id).await?);
        }
    }
    Ok(moved)
}

/// Re-seals the `email` of row `id` of `table` under the active key, locked and re-checked in
/// one transaction; `false` when the row is gone or already moved (replaced or rotated meanwhile).
async fn reseal_email(
    db: &mut PgConnection,
    vault: &Vault,
    table: AddressTable,
    id: Uuid,
) -> Result<bool, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let seal = i32::from(vault.seal_version());
    let Some((contact, sealed)) = locked_email(&mut tx, table, id, seal).await? else {
        return Ok(false);
    };
    let address = vault.open_address(table, (id, contact), &sealed)?;
    audit_rotation_of(&mut tx, (table.name(), "email"), id).await?;
    let again = vault.seal_address(table, (id, contact), address.expose_secret())?;
    match table {
        AddressTable::Conversation => {
            sqlx::query!(
                "UPDATE privacy.conversation_email SET email = $2 WHERE id = $1",
                id,
                again,
            )
            .execute(&mut *tx)
            .await
        }
        AddressTable::Update => {
            sqlx::query!(
                "UPDATE privacy.update_email SET email = $2 WHERE id = $1",
                id,
                again,
            )
            .execute(&mut *tx)
            .await
        }
    }
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

/// The contact and sealed `email` of row `id` of `table`, locked `FOR UPDATE`, while it is under a version
/// below `seal`; `None` otherwise.
async fn locked_email(
    tx: &mut PgConnection,
    table: AddressTable,
    id: Uuid,
    seal: i32,
) -> Result<Option<(Uuid, Vec<u8>)>, VaultError> {
    match table {
        AddressTable::Conversation => {
            sqlx::query!(
                "SELECT contact_id, email FROM privacy.conversation_email WHERE id = $1 AND key_version < $2 \
             FOR UPDATE",
                id,
                seal,
            )
            .fetch_optional(tx)
            .await
            .map(|r| r.map(|r| (r.contact_id, r.email)))
        }
        AddressTable::Update => sqlx::query!(
            "SELECT contact_id, email FROM privacy.update_email WHERE id = $1 AND key_version < $2 FOR UPDATE",
            id,
            seal,
        )
        .fetch_optional(tx)
        .await
        .map(|r| r.map(|r| (r.contact_id, r.email))),
    }
    .map_err(db_err)
}

/// Writes `details` back sealed under the active key and re-indexes its phone.
async fn reseal(
    db: &mut PgConnection,
    vault: &Vault,
    mut details: ContactDetails,
) -> Result<(), VaultError> {
    let id = details.id;
    let mut sealed = Vec::with_capacity(Field::ALL.len());
    for field in Field::ALL {
        let value = details
            .slot(field)
            .as_ref()
            .map(|v| vault.seal(field.column(), id, v.expose_secret()));
        sealed.push(value.transpose()?);
    }
    let [name, phone, email, address, onsite] =
        <[Option<Vec<u8>>; 5]>::try_from(sealed).unwrap_or_else(|_| unreachable!());
    sqlx::query!(
        "UPDATE privacy.contact SET name = $2, phone = $3, email = $4, address = $5, onsite_contact = $6 WHERE id = $1",
        id, name, phone, email, address, onsite,
    )
    .execute(&mut *db)
    .await
    .map_err(db_err)?;
    if let Some(phone) = &details.phone {
        index_phone(db, vault, id, phone.expose_secret()).await?;
    }
    Ok(())
}
