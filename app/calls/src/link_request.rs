//! Remembers for 24 hours the unlinked phone that got through with a PIN.
//!
//! A blocked call is one from an unlinked phone, and its business is known only once the PIN
//! connects a line. So [`link_after_dial`] runs after the voice route has answered with the dial.
//! It sends the LINK notice once per line and stores the phone as keyed digests, never the number,
//! its last 4 digits or the PIN. `link_reply` reads the entry until it expires.
//! Requirements: CALL-003, CALL-011, PRIV-002.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_privacy::api::{IndexPurpose, Vault, normalize_phone};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::lifecycle::request_link;
use crate::models::{self, CallsError};
use crate::routing::{Party, party_of};

/// How long a pending link stays live after its request: 24 hours.
pub const LINK_REQUEST_LIFE: SignedDuration = SignedDuration::from_hours(24);

/// After a voice turn answered with the dial for call `call_sid` from `caller` at `now`: when the
/// caller is unlinked and the call's stored start names a line, queues that line's LINK notice
/// ([`request_link`]) and, in the same transaction, when it was queued now, stores one pending
/// link holding only the line, its business, the times and the caller's `sender-dir` digests
/// (CALL-011, CALL-003, PRIV-002). Returns whether a pending link was stored.
/// Call it outside a transaction; a failure rolls back both the notice and the pending link.
///
/// # Errors
///
/// [`CallsError::Database`] or [`CallsError::Messaging`].
pub async fn link_after_dial(
    db: &mut PgConnection,
    vault: &Vault,
    call_sid: &str,
    caller: &SecretString,
    now: Timestamp,
) -> Result<bool, CallsError> {
    let Ok(phone) = normalize_phone(caller.expose_secret()) else {
        return Ok(false);
    };
    if party_of(db, vault, caller).await? != Party::Unlinked {
        return Ok(false);
    }
    let Some((line, _)) = models::call_start(db, call_sid).await? else {
        return Ok(false);
    };
    let digests = vault.blind_index(IndexPurpose::SenderDir, &phone);
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    if !request_link(&mut tx, line, caller, now).await? {
        return Ok(false);
    }
    store_pending(&mut tx, line, &digests, now).await?;
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(true)
}

/// Inserts the pending link for `line` (its business read from the line) and its digests.
async fn store_pending(
    tx: &mut PgConnection,
    line: Uuid,
    digests: &[(u16, [u8; 32])],
    now: Timestamp,
) -> Result<(), CallsError> {
    let expires = now
        .checked_add(LINK_REQUEST_LIFE)
        .map_err(|_| CallsError::Database)?;
    let request = sqlx::query_scalar!(
        "INSERT INTO calls.link_request (line_id, business_id, requested_at, expires_at) \
         SELECT id, business_id, $2, $3 FROM calls.number_pool WHERE id = $1 RETURNING id",
        line,
        now.to_sqlx() as _,
        expires.to_sqlx() as _
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(CallsError::Database))?;
    let (versions, digests): (Vec<i32>, Vec<Vec<u8>>) = digests
        .iter()
        .map(|(v, d)| (i32::from(*v), d.to_vec()))
        .unzip();
    sqlx::query!(
        "INSERT INTO calls.link_request_digest (request_id, index_version, digest) \
         SELECT $1, v::smallint, d FROM unnest($2::int4[], $3::bytea[]) AS k(v, d)",
        request,
        &versions,
        &digests
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(CallsError::Database))?;
    Ok(())
}

/// Counts the live pending links whose blocked phone has no digest under `active`, the newest index
/// version: a `LINK` reply to one is matched only while the older index key is still held
/// (PRIV-024).
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn link_request_backlog(db: &mut PgConnection, active: u16) -> Result<u64, CallsError> {
    let count = sqlx::query_scalar!(
        "SELECT count(*) AS \"count!\" FROM calls.link_request r \
         WHERE r.used_at IS NULL AND r.expires_at > now() AND NOT EXISTS ( \
           SELECT 1 FROM calls.link_request_digest d \
           WHERE d.request_id = r.id AND d.index_version = $1::int4)",
        i32::from(active)
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(CallsError::Database))?;
    Ok(count.cast_unsigned())
}
