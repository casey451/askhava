//! Removes unused web chat contacts after 48 hours from typing or verification.
//!
//! The web chat stores the contact before its code comes back right, and marks it in
//! `privacy.typed_contact`. Each successful web verification restarts the 48 hours.
//! [`keep_typed_contact`] ends the mark once a request or another record needs it. `server`'s
//! daily purge locks the mark and the contact, asks every crate whether it holds the contact, and
//! then deletes it. Someone who starts to use the number meanwhile moves `last_found_at` first, so
//! either the delete waits for them or they find nothing, as for a number never typed.
//! Requirements: PRIV-001, PRIV-010, PRIV-032.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{NewContact, UsPhone, VaultError};
use crate::vault::{Vault, db_err, phone_digests, store_contact};

/// PRIV-032: how long a contact made from a typed number is kept without a record that keeps it.
pub const TYPED_CONTACT_LIFE: SignedDuration = SignedDuration::from_hours(48);
/// PRIV-032: a contact looked up by its number this recently is in use. A day, so no web chat
/// binding (an hour), texted code (10 minutes) or per-number daily send limit, which is counted on
/// the contact's ID (PICK-055), outlives its contact.
pub const IN_USE: SignedDuration = SignedDuration::from_hours(24);
/// The audit action of a deleted contact; its subject is the contact's ID (PRIV-032, PRIV-028).
pub const TYPED_CONTACT_DELETED: &str = "typed_contact_deleted";

/// PRIV-001, PRIV-032: [`store_contact`] for the number a stranger typed, marked in the same
/// transaction as not yet proven, so [`claim_typed_contact`] may claim it 48 hours later.
///
/// # Errors
///
/// As [`store_contact`]; nothing is stored then.
pub async fn store_typed_contact(
    db: &mut PgConnection,
    vault: &Vault,
    number: &UsPhone,
) -> Result<Uuid, VaultError> {
    let new = NewContact {
        phone: Some(SecretString::from(number.e164().to_owned())),
        ..NewContact::default()
    };
    let mut tx = db.begin().await.map_err(db_err)?;
    let id = store_contact(&mut tx, vault, &new).await?;
    sqlx::query!(
        "INSERT INTO privacy.typed_contact (contact_id) VALUES ($1)",
        id
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(id)
}

/// PRIV-032: restart the cleanup clock on a successful web check, even if no request
/// opens. A repeated or out-of-order reply cannot shorten it. Never mark an unmarked contact.
///
/// # Errors
///
/// [`VaultError::Database`] if the timestamp cannot be written.
pub async fn verify_web_contact(
    db: &mut PgConnection,
    id: Uuid,
    at: Timestamp,
) -> Result<(), VaultError> {
    sqlx::query!(
        "UPDATE privacy.typed_contact SET web_verified_at = GREATEST(web_verified_at, $2) \
         WHERE contact_id = $1",
        id,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(drop)
    .map_err(db_err)
}

/// PRIV-032: a portal sign-in, request or another record keeps contact `id` under its
/// own retention rules. Remove only the temporary web chat mark.
///
/// # Errors
///
/// [`VaultError::Database`].
pub async fn keep_typed_contact(db: &mut PgConnection, id: Uuid) -> Result<(), VaultError> {
    sqlx::query!(
        "DELETE FROM privacy.typed_contact WHERE contact_id = $1",
        id
    )
    .execute(db)
    .await
    .map(drop)
    .map_err(db_err)
}

/// PRIV-032: up to `most` marked contacts due at `now` and not in use, with
/// IDs after `after`, in ID order. Only a list to try: [`claim_typed_contact`] decides again.
///
/// # Errors
///
/// [`VaultError::Database`].
pub async fn typed_contacts_due(
    db: &mut PgConnection,
    (after, now): (Uuid, Timestamp),
    most: i64,
) -> Result<Vec<Uuid>, VaultError> {
    sqlx::query_scalar!(
        "SELECT t.contact_id FROM privacy.typed_contact t \
         JOIN privacy.contact c ON c.id = t.contact_id \
         WHERE t.contact_id > $1 AND GREATEST(c.created_at, t.web_verified_at) <= $2 \
         AND t.last_found_at <= $3 \
         ORDER BY t.contact_id LIMIT $4",
        after,
        (now - TYPED_CONTACT_LIFE).to_sqlx() as _,
        (now - IN_USE).to_sqlx() as _,
        most
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// A typed contact that is due, locked until the claiming transaction ends. Only
/// [`claim_typed_contact`] makes one, so nothing else can be deleted (PRIV-032). No `Debug`: it
/// holds blind-index digests (PRIV-002).
pub struct DueContact {
    id: Uuid,
    digests: Vec<(u16, [u8; 32])>,
    told: bool,
}

impl DueContact {
    /// The contact's ID.
    #[must_use]
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Its number's homeowner-phone digests, by which opt-outs are kept (CON-035).
    #[must_use]
    pub fn digests(&self) -> &[(u16, [u8; 32])] {
        &self.digests
    }

    /// Whether the vault itself keeps it: a stated name, any other contact field or an email
    /// address, or no digest left to look for an opt-out by.
    #[must_use]
    pub fn kept_by_vault(&self) -> bool {
        self.told || self.digests.is_empty()
    }
}

/// PRIV-032: locks contact `id` and its mark in the caller's transaction when it is still marked,
/// 48 hours past creation and any web verification, with no look-up in the last [`IN_USE`]; `None` otherwise,
/// and when another transaction holds either row (the next run tries again). The vault's own
/// records are read after the lock, which a new one of them has to wait for.
///
/// # Errors
///
/// [`VaultError::Database`].
pub async fn claim_typed_contact(
    tx: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<Option<DueContact>, VaultError> {
    let claimed = sqlx::query_scalar!(
        "SELECT c.id FROM privacy.typed_contact t JOIN privacy.contact c ON c.id = t.contact_id \
         WHERE t.contact_id = $1 AND GREATEST(c.created_at, t.web_verified_at) <= $2 \
         AND t.last_found_at <= $3 \
         FOR UPDATE OF t, c SKIP LOCKED",
        id,
        (now - TYPED_CONTACT_LIFE).to_sqlx() as _,
        (now - IN_USE).to_sqlx() as _
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let Some(id) = claimed else {
        return Ok(None);
    };
    let told = sqlx::query_scalar!(
        r#"SELECT (c.name IS NOT NULL OR c.email IS NOT NULL OR c.address IS NOT NULL
             OR c.onsite_contact IS NOT NULL
             OR EXISTS (SELECT 1 FROM privacy.stated_name s WHERE s.contact_id = c.id)
             OR EXISTS (SELECT 1 FROM privacy.update_email u WHERE u.contact_id = c.id)
             OR EXISTS (SELECT 1 FROM privacy.conversation_email e WHERE e.contact_id = c.id)
           ) AS "told!" FROM privacy.contact c WHERE c.id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    let digests = phone_digests(tx, id).await?;
    Ok(Some(DueContact { id, digests, told }))
}

/// PRIV-032: deletes a claimed contact for good, in the transaction that claimed it and after every
/// module said it holds nothing of it: its sealed fields, its digests and its mark, with one
/// [`TYPED_CONTACT_DELETED`] audit row that names its ID only (PRIV-028).
///
/// # Errors
///
/// [`VaultError::Database`], also when the claim is not this transaction's or the vault keeps the
/// contact, or [`VaultError::Audit`]; the caller rolls back.
pub async fn delete_typed_contact(
    tx: &mut PgConnection,
    due: DueContact,
) -> Result<(), VaultError> {
    if due.kept_by_vault() {
        return Err(VaultError::Database);
    }
    let gone = sqlx::query!(
        "DELETE FROM privacy.contact c USING privacy.typed_contact t \
         WHERE c.id = $1 AND t.contact_id = c.id",
        due.id
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?
    .rows_affected();
    if gone != 1 {
        return Err(VaultError::Database);
    }
    let entry = AuditEntry {
        actor: Actor::System,
        action: TYPED_CONTACT_DELETED,
        subject_kind: "privacy.contact",
        subject_id: due.id,
        change: Change::Action,
    };
    audit(tx, &entry)
        .await
        .map(drop)
        .map_err(|_| VaultError::Audit)
}
