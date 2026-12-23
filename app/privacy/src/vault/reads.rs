//! The audited plaintext reads of a contact: the grant, the audit rows and the hourly read-rate check.
//!
//! [`read_audited`] writes one `ops.audit_log` row per field in the read's own transaction; an
//! unregistered reader is refused and raises an alert.
//! An in-crate comparison or scrub that hands on no plaintext is not a read (D-7623);
//! `tests/security/tests/vault_unaudited_opens.rs` lists the four that exist.
//! Requirements: PRIV-003, PRIV-004, SEC-047.

use std::sync::LazyLock;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, Change, NewAlert, Severity, audit, raise_alert};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{ContactDetails, Field, GRANTS, Grant, Purpose, Reader, VaultError};

use super::{Vault, db_err};

/// A read count above this multiple of its 14-day hourly baseline raises a High alert (SEC-047).
pub const RATE_MULTIPLE: f64 = 3.0;
/// The baseline window in hours: 14 days (SEC-047).
pub const BASELINE_HOURS: f64 = 336.0;
/// The least baseline used, in reads per hour, so a reader's first few reads in a quiet fortnight
/// are not a spike; a burst above three reads in one hour still alerts (SEC-047, D-750).
pub const BASELINE_FLOOR: f64 = 1.0;
/// The alert raised for a read whose reader, purpose or field is not a grant (SEC-047).
pub(crate) const UNREGISTERED_ALERT: &str = "privacy.vault_read_unregistered";
/// The alert raised for an hour's reads above three times their baseline (SEC-047).
const SPIKE_ALERT: &str = "privacy.vault_read_spike";

/// Every reader and purpose's `vault_read.<reader>.<purpose>` code name, built once, so a refusal's
/// alert can name both in its `'static` subject kind (SEC-047, D-752).
static READ_NAMES: LazyLock<Vec<(Reader, Purpose, String)>> = LazyLock::new(|| {
    Reader::ALL
        .into_iter()
        .flat_map(|r| {
            Purpose::ALL
                .into_iter()
                .map(move |p| (r, p, format!("vault_read.{}.{}", r.label(), p.label())))
        })
        .collect()
});

/// The `vault_read.<reader>.<purpose>` code name of `reader` and `purpose` (SEC-047).
fn read_name(reader: Reader, purpose: Purpose) -> &'static str {
    READ_NAMES
        .iter()
        .find(|(r, p, _)| *r == reader && *p == purpose)
        .map_or(UNREGISTERED_ALERT, |(.., name)| name.as_str())
}

/// Whether `db` is inside a transaction, whether sqlx opened it or a raw `BEGIN` did: sqlx's own
/// depth counter is checked first, then the server's state. A transaction-local setting made by
/// one statement outlives it only inside a transaction block; outside one, each statement is its
/// own transaction and the setting is gone by the next. No error is raised, so the probe adds
/// nothing to the server log. The one probe for the vault reads and `photos::open_link`, whose
/// audit a caller's later rollback could otherwise undo (PRIV-003, SEC-047, D-753, D-1838).
///
/// # Errors
///
/// The database error of either probe statement.
pub(crate) async fn in_transaction(db: &mut PgConnection) -> Result<bool, sqlx::Error> {
    if db.is_in_transaction() {
        return Ok(true);
    }
    sqlx::query_scalar!("SELECT set_config('laftly.vault_probe', 'open', true)")
        .fetch_one(&mut *db)
        .await?;
    sqlx::query_scalar!(
        r#"SELECT coalesce(current_setting('laftly.vault_probe', true), '') = 'open' AS "open!""#
    )
    .fetch_one(&mut *db)
    .await
}

/// Fails with [`VaultError::InTransaction`] when `db` is inside a transaction ([`in_transaction`]),
/// so a caller's later rollback cannot undo a read's audit rows or a refusal's alert (PRIV-003,
/// SEC-047, D-753).
pub(crate) async fn ensure_bare(db: &mut PgConnection) -> Result<(), VaultError> {
    if in_transaction(db).await.map_err(db_err)? {
        return Err(VaultError::InTransaction);
    }
    Ok(())
}

/// Refuses a read of contact `id` that matches no grant and raises a High alert at once, its
/// subject kind `vault_read.<reader>.<purpose>` and its subject the contact (SEC-047, D-752). The
/// alert commits on its own: a connection inside a transaction, whose rollback could undo it, is
/// refused first (D-753).
///
/// # Errors
///
/// [`VaultError::UnregisteredPurpose`], or [`VaultError::InTransaction`], or
/// [`VaultError::Audit`] if the alert failed.
pub(crate) async fn refuse(
    db: &mut PgConnection,
    (reader, purpose): (Reader, Purpose),
    id: Uuid,
) -> Result<ContactDetails, VaultError> {
    ensure_bare(db).await?;
    let alert = NewAlert {
        kind: UNREGISTERED_ALERT,
        severity: Severity::High,
        subject: Some((read_name(reader, purpose), id)),
    };
    raise_alert(db, &alert)
        .await
        .map_err(|_| VaultError::Audit)?;
    Err(VaultError::UnregisteredPurpose)
}

/// Reads `fields` of contact `id` under `grant`: one audit row per field naming the reader and
/// purpose (the grant's action), one more naming the pick when `pick` is a release's, and the read
/// counted for SEC-047, all in one transaction that commits before any plaintext is returned
/// (PRIV-003, PRIV-004, SEC-030). Refused on a connection already in a transaction, whose later
/// rollback would undo the audit rows after the plaintext left (D-752, D-753).
///
/// # Errors
///
/// [`VaultError::InTransaction`], [`VaultError::NotFound`], [`VaultError::Sealed`],
/// [`VaultError::Audit`] or [`VaultError::Database`].
pub(crate) async fn read(
    db: &mut PgConnection,
    vault: &Vault,
    (grant, actor, pick): (&Grant, Actor, Option<Uuid>),
    id: Uuid,
    fields: &[Field],
) -> Result<ContactDetails, VaultError> {
    ensure_bare(db).await?;
    read_audited(db, vault, (grant, actor, pick), id, fields).await
}

/// [`read`] without the bare-connection check, for a read whose plaintext never leaves `privacy`
/// (`read_inbound_for`, D-1752): on a connection inside a transaction its audit rows and count go
/// in a savepoint, so they commit or roll back with the caller's transaction (PRIV-003, SEC-047).
///
/// # Errors
///
/// As [`read`], without [`VaultError::InTransaction`].
pub(crate) async fn read_audited(
    db: &mut PgConnection,
    vault: &Vault,
    (grant, actor, pick): (&Grant, Actor, Option<Uuid>),
    id: Uuid,
    fields: &[Field],
) -> Result<ContactDetails, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let details = open_row(&mut tx, vault, id, fields, false).await?;
    audit_read(&mut tx, (grant, actor), id, fields).await?;
    if let Some(pick) = pick {
        let entry = AuditEntry {
            actor,
            action: grant.action,
            subject_kind: "picks.pick",
            subject_id: pick,
            change: Change::Action,
        };
        audit(&mut tx, &entry)
            .await
            .map_err(|_| VaultError::Audit)?;
    }
    tx.commit().await.map_err(db_err)?;
    Ok(details)
}

/// Opens `fields` of contact `id`; with `lock`, the row is locked for the transaction, which only
/// [`rotate_batch`]'s re-seal needs.
pub(super) async fn open_row(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
    fields: &[Field],
    lock: bool,
) -> Result<ContactDetails, VaultError> {
    let sealed = if lock {
        sqlx::query!(
            "SELECT name, phone, email, address, onsite_contact FROM privacy.contact WHERE id = $1 FOR UPDATE",
            id,
        )
        .fetch_optional(db)
        .await
        .map(|r| r.map(|r| [r.name, r.phone, r.email, r.address, r.onsite_contact]))
    } else {
        sqlx::query!(
            "SELECT name, phone, email, address, onsite_contact FROM privacy.contact WHERE id = $1",
            id,
        )
        .fetch_optional(db)
        .await
        .map(|r| r.map(|r| [r.name, r.phone, r.email, r.address, r.onsite_contact]))
    }
    .map_err(db_err)?
    .ok_or(VaultError::NotFound)?;
    let mut details = ContactDetails {
        id,
        ..ContactDetails::default()
    };
    for (field, value) in Field::ALL.into_iter().zip(sealed) {
        if let (true, Some(value)) = (fields.contains(&field), value) {
            *details.slot(field) = Some(vault.open(field.column(), id, &value)?);
        }
    }
    Ok(details)
}

/// Writes one audit row per field read and adds the read to this hour's count (PRIV-003, SEC-047).
pub(super) async fn audit_read(
    db: &mut PgConnection,
    (grant, actor): (&Grant, Actor),
    id: Uuid,
    fields: &[Field],
) -> Result<(), VaultError> {
    for field in fields {
        let entry = AuditEntry {
            actor,
            action: grant.action,
            subject_kind: "privacy.contact",
            subject_id: id,
            change: Change::Field(field.column()),
        };
        audit(db, &entry).await.map_err(|_| VaultError::Audit)?;
    }
    count_read(db, grant.action).await
}

/// Adds one read to `action`'s count for this UTC hour (SEC-047, D-750).
pub(crate) async fn count_read(db: &mut PgConnection, action: &str) -> Result<(), VaultError> {
    sqlx::query!(
        "INSERT INTO privacy.read_count (hour, action, reads) VALUES (date_trunc('hour', now(), 'UTC'), $1, 1) \
         ON CONFLICT (action, hour) DO UPDATE SET reads = privacy.read_count.reads + 1",
        action,
    )
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// The grant `privacy` reads under for `purpose`.
pub(crate) fn own_grant(purpose: Purpose) -> &'static Grant {
    GRANTS
        .iter()
        .find(|g| g.reader == Reader::Privacy && g.purpose == purpose)
        .unwrap_or_else(|| unreachable!())
}

/// Compares each reader-purpose count of the hour holding `hour` (rounded down to the UTC hour,
/// D-753) with its 14-day hourly baseline
/// and raises one High alert for each count above three times it (floored at
/// [`BASELINE_FLOOR`]); returns how many it raised. Safe to run twice: an hour alerts once (SEC-047).
///
/// # Errors
///
/// [`VaultError::Audit`] or [`VaultError::Database`].
pub async fn check_read_rates(db: &mut PgConnection, hour: Timestamp) -> Result<usize, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let spikes = sqlx::query_scalar!(
        "WITH h AS (SELECT date_trunc('hour', $1::timestamptz, 'UTC') AS start) \
         UPDATE privacy.read_count c SET alerted = true FROM h WHERE c.hour = h.start AND NOT c.alerted \
         AND c.reads > $2::float8 * greatest($3::float8, (SELECT coalesce(sum(p.reads), 0) FROM privacy.read_count p \
           WHERE p.action = c.action AND p.hour >= h.start - interval '14 days' AND p.hour < h.start) / $4::float8) \
         RETURNING c.id",
        hour.to_sqlx() as _, RATE_MULTIPLE, BASELINE_FLOOR, BASELINE_HOURS,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    for id in &spikes {
        let alert = NewAlert {
            kind: SPIKE_ALERT,
            severity: Severity::High,
            subject: Some(("privacy.read_count", *id)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| VaultError::Audit)?;
    }
    tx.commit().await.map_err(db_err)?;
    Ok(spikes.len())
}
