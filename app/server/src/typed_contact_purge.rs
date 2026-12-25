//! The daily delete of contacts made from a typed number that nobody proved.
//! Requirements: PRIV-032, PRIV-001, CON-035. Decisions: D-7676.
//!
//! The web chat stores a typed number's contact before its code is checked. 48 hours after it was
//! made, such a contact is deleted when no module holds a record of it ([`held`]); a right code ends
//! its mark at once, so it is never asked about here. Only `server` may
//! call every module, so the question is put here, one contact per transaction. The order matters:
//!
//! 1. `privacy` locks the contact and its mark, skipping one another transaction holds. A look-up of
//!    the number, which every new use starts with, moves the mark first or waits for this one.
//! 2. `messaging` locks the number's opt-outs and messages, or answers that one is being written.
//! 3. Each module is asked, in a statement of its own, so a row committed before the lock is seen.
//! 4. The contact is deleted and audited, or its mark is ended because a record keeps it, or it is
//!    left as it is for the next run.
//!
//! Every reference to a contact is asked for; `tests/integration/tests/typed_contact_purge.rs` reads
//! the database's ID columns and fails when one with a new name is not.

use jiff::Timestamp;
use laftly_core::api::HandlerError;
use laftly_privacy::api::{
    DueContact, claim_typed_contact, delete_typed_contact, keep_typed_contact, typed_contacts_due,
};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const FAILED: HandlerError = HandlerError("the typed-contact purge database call failed");

/// Why a claimed contact stays, or that it goes (PRIV-032).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A record keeps it for good: it is no longer only a typed number.
    Record,
    /// Someone may be using it now, or writing about it: the next run asks again.
    InUse,
    /// Nothing holds it.
    Nothing,
}

/// PRIV-032: deletes every contact made from a typed number at least 48 hours before `now` that has
/// no verified code, request, job, consent record, opt-out event, stated name or any other record,
/// and is not in use; reads `most` at a time and returns how many went. One that fails does not
/// stop the others. Safe to run twice.
///
/// # Errors
///
/// A fixed [`HandlerError`] when the list or any contact failed; the deleted ones stay deleted.
pub async fn purge_typed_contacts(
    pool: &PgPool,
    now: Timestamp,
    most: i64,
) -> Result<u64, HandlerError> {
    let (mut gone, mut failed, mut after) = (0, false, Uuid::nil());
    loop {
        let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
        let due = typed_contacts_due(&mut conn, (after, now), most)
            .await
            .map_err(|_| FAILED)?;
        drop(conn);
        let Some(last) = due.last().copied() else {
            break;
        };
        for id in due {
            match purge_one(pool, id, now).await {
                Ok(deleted) => gone += u64::from(deleted),
                Err(_) => failed = true,
            }
        }
        after = last;
    }
    if failed { Err(FAILED) } else { Ok(gone) }
}

/// PRIV-032: claims, asks and decides for contact `id` in one transaction; whether it was deleted.
async fn purge_one(pool: &PgPool, id: Uuid, now: Timestamp) -> Result<bool, HandlerError> {
    let mut tx = pool.begin().await.map_err(|_| FAILED)?;
    let claimed = claim_typed_contact(&mut tx, id, now)
        .await
        .map_err(|_| FAILED)?;
    let Some(due) = claimed else {
        return Ok(false);
    };
    let deleted = match held(&mut tx, &due, now).await? {
        Held::InUse => return Ok(false),
        Held::Record => {
            keep_typed_contact(&mut tx, id).await.map_err(|_| FAILED)?;
            false
        }
        Held::Nothing => {
            delete_typed_contact(&mut tx, due)
                .await
                .map_err(|_| FAILED)?;
            true
        }
    };
    tx.commit().await.map_err(|_| FAILED)?;
    Ok(deleted)
}

/// PRIV-032: what holds the claimed contact, asked of every module that can name one. A failed read
/// is an error, never "nothing".
async fn held(
    tx: &mut PgConnection,
    due: &DueContact,
    now: Timestamp,
) -> Result<Held, HandlerError> {
    let id = due.id();
    let messages = laftly_messaging::api::contact_has_messages(&mut *tx, id, due.digests())
        .await
        .map_err(|_| FAILED)?;
    let Some(messages) = messages else {
        return Ok(Held::InUse);
    };
    if messages || due.kept_by_vault() || has_record(&mut *tx, id).await? {
        return Ok(Held::Record);
    }
    let in_use = laftly_intake::api::contact_in_open_chat(&mut *tx, id, now)
        .await
        .map_err(|_| FAILED)?
        || laftly_portals::api::contact_code_pending(&mut *tx, id, now)
            .await
            .map_err(|_| FAILED)?
        || laftly_core::api::task_names(&mut *tx, id)
            .await
            .map_err(|_| FAILED)?;
    Ok(if in_use { Held::InUse } else { Held::Nothing })
}

/// Whether a request, a used code, a call line, a pick, a HELP or an alert names contact `id`.
async fn has_record(tx: &mut PgConnection, id: Uuid) -> Result<bool, HandlerError> {
    Ok(laftly_intake::api::contact_has_request(&mut *tx, id)
        .await
        .map_err(|_| FAILED)?
        || laftly_portals::api::contact_used_a_code(&mut *tx, id)
            .await
            .map_err(|_| FAILED)?
        || laftly_calls::api::contact_has_line(&mut *tx, id)
            .await
            .map_err(|_| FAILED)?
        || laftly_picks::api::contact_has_pick(&mut *tx, id)
            .await
            .map_err(|_| FAILED)?
        || laftly_ops::api::contact_has_help_or_alert(&mut *tx, id)
            .await
            .map_err(|_| FAILED)?)
}
