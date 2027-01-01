//! Says what `messaging` holds for a vault contact, before that contact is deleted.
//!
//! Requirements: CON-022, CON-035, PRIV-032.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::consent_purge::try_lock_message_log;
use crate::models::OutboxError;

/// Whether `contact` has a message, a text or email setting, or an opt-out record of its number
/// (`digests`, its homeowner-phone digests): a STOP or START event, a place on the suppression list
/// or a recovery still to replay. `None` when a STOP or a message to this number is being written
/// now: the caller must then leave the contact for the next run.
///
/// It first takes the number's opt-out lock and its message-log lock, to the end of the caller's
/// transaction and without waiting, so an opt-out either committed before the answer and keeps the
/// contact, or waits and is then listed by digest with the contact already gone, which still
/// refuses every text (PRIV-032, CON-035).
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn contact_has_messages(
    tx: &mut PgConnection,
    contact: Uuid,
    digests: &[(u16, [u8; 32])],
) -> Result<Option<bool>, OutboxError> {
    if !try_lock_number(tx, digests).await? || !try_lock_message_log(tx, contact).await? {
        return Ok(None);
    }
    let hashes: Vec<Vec<u8>> = digests.iter().map(|(_, d)| d.to_vec()).collect();
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM messaging.optout_event e WHERE e.digest = ANY ($2))
             OR EXISTS (SELECT 1 FROM messaging.suppression s WHERE s.digest = ANY ($2))
             OR EXISTS (SELECT 1 FROM messaging.suppression_recovery r WHERE r.digest = ANY ($2))
             OR EXISTS (SELECT 1 FROM messaging.inbox_contact i WHERE i.contact_id = $1)
             OR EXISTS (SELECT 1 FROM messaging.update_channel u WHERE u.recipient_id = $1)
             OR EXISTS (SELECT 1 FROM messaging.outbox o
               WHERE o.recipient_id = $1 OR $1 = ANY (o.subject_ids))
             OR EXISTS (SELECT 1 FROM messaging.portal_notice n
               WHERE n.recipient_id = $1 OR $1 = ANY (n.subject_ids))
             OR EXISTS (SELECT 1 FROM messaging.email_outbox m
               WHERE m.recipient_id = $1 OR $1 = ANY (m.subject_ids))) AS "kept!""#,
        contact,
        &hashes
    )
    .fetch_one(tx)
    .await
    .map(Some)
    .map_err(database_failure(OutboxError::Database))
}

/// The per-number opt-out lock of `optout::lock_number`, without waiting; false when another
/// transaction holds one of its keys.
async fn try_lock_number(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<bool, OutboxError> {
    let mut keys: Vec<[u8; 32]> = digests.iter().map(|(_, digest)| *digest).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        let locked = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_xact_lock(hashtextextended(encode($1::bytea, 'hex'), 4418))
               AS "locked!""#,
            &key[..]
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database_failure(OutboxError::Database))?;
        if !locked {
            return Ok(false);
        }
    }
    Ok(true)
}
