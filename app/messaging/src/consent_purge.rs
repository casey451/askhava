//! The `messaging` half of the CON-022 five-year purge (CON-022, CON-036; D-2208, D-3155, D-3753).
//!
//! CON-022 keeps a number's consent and opt-out records and its message logs 5 years after the last
//! message to that number. A number's last message is the later of its newest
//! `messaging.inbox_contact` row (each inbound text's vault contact, written by `on_inbound_text`)
//! and its newest `messaging.outbox` row (sent, else queued). "Older than 5 years" is always
//! strictly older than `now() - 1827 days` on the database clock, never a time the caller passes, so
//! a leap day never cuts it short. [`due_numbers`] lists the numbers past it; [`purge_optout_events`]
//! deletes their old opt-out events through `messaging.purge_expired_optout_events` (migration
//! 0195: `SECURITY DEFINER`, since the table is append-only for the app role; it keeps an event a
//! suppression row references and the number's newest one); [`delete_message_log`] deletes their
//! outbox and inbox rows. The caller (the daily `intake.consent_sweep`, T563) runs, per number in
//! one transaction, the opt-out purge and its `intake` purge before the message-log delete (the
//! guards read those rows) and writes the `ops` audit rows from the IDs returned. Only opaque IDs
//! and blind-index digests pass through here (PRIV-002).
//!
//! A number's newest consent or opt-out event counts too, alone when it has no message at all
//! (D-7672, migration 0269): [`quiet_optout_digests`] lists the opt-out half of the numbers with no
//! message, by digest, and [`without_messages`] keeps the contacts with none; `intake` holds the
//! consent half and decides with both (`intake.consent_number_due`) before it calls
//! [`purge_optout_events`]. An event kept under a dropped index key version is the number's when a
//! listing of the number points to it or `messaging.optout_event_digest` files it under one of the
//! number's digests (`optout_link`); any other concerns no record we hold.

use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::OutboxError;

/// The message-log rows [`delete_message_log`] removed, IDs only, for the audit rows (CON-022).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeletedLog {
    /// The `messaging.outbox` rows (with their retry, portal-notice and delivery-event rows).
    pub outbox: Vec<Uuid>,
    /// The `messaging.inbox` IDs whose `messaging.inbox_contact` rows went (with the inbox rows).
    pub inbox: Vec<Uuid>,
}

/// Up to `limit` vault contacts whose last message (inbound or outbound) is strictly older than
/// 1,827 days, in ID order. Rotate one batch per UTC day to pass stuck IDs (CON-022).
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn due_numbers(db: &mut PgConnection, limit: i64) -> Result<Vec<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        r#"WITH batch AS (SELECT m.contact FROM (
             SELECT c.contact_id AS contact, c.received_at AS at FROM messaging.inbox_contact c
             UNION ALL
             SELECT o.recipient_id, coalesce(o.sent_at, o.created_at) FROM messaging.outbox o
           ) AS m
           GROUP BY m.contact
           HAVING max(m.at) < now() - interval '1827 days'
           ORDER BY (row_number() OVER (ORDER BY m.contact) - 1
                     + floor(extract(epoch FROM now()) / 86400) * $1::bigint) % count(*) OVER ()
           LIMIT $1)
           SELECT contact AS "contact!" FROM batch ORDER BY contact"#,
        limit
    )
    .fetch_all(db)
    .await
    .map_err(|_| OutboxError::Database)
}

/// Up to `limit` homeowner-phone digests, with their index version, whose newest opt-out or START
/// event, logged or filed under them, is strictly older than 1,827 days, except one whose every event
/// a suppression row keeps for good (CON-022, CON-036, D-7672). They rotate one batch per UTC day, as [`due_numbers`] does.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn quiet_optout_digests(
    db: &mut PgConnection,
    limit: i64,
) -> Result<Vec<(u16, [u8; 32])>, OutboxError> {
    let rows = sqlx::query!(
        r#"WITH quiet AS (
             SELECT k.index_version, k.digest FROM (
               SELECT id, index_version, digest FROM messaging.optout_event
               UNION ALL SELECT event_id, index_version, digest FROM messaging.optout_event_digest
             ) AS k
             JOIN messaging.optout_event e ON e.id = k.id
             LEFT JOIN messaging.suppression s ON s.event_id = k.id
             GROUP BY k.index_version, k.digest
             HAVING max(e.effective_at) < now() - interval '1827 days'
               AND bool_or(s.event_id IS NULL)
           )
           SELECT q.index_version AS "index_version!", q.digest AS "digest!" FROM quiet q
           ORDER BY (row_number() OVER (ORDER BY q.index_version, q.digest) - 1
                     + floor(extract(epoch FROM now()) / 86400) * $1::bigint) % count(*) OVER ()
           LIMIT $1"#,
        limit
    )
    .fetch_all(db)
    .await
    .map_err(|_| OutboxError::Database)?;
    rows.into_iter()
        .map(|row| {
            let version = u16::try_from(row.index_version).map_err(|_| OutboxError::Database)?;
            let digest = <[u8; 32]>::try_from(row.digest).map_err(|_| OutboxError::Database)?;
            Ok((version, digest))
        })
        .collect()
}

/// Those of `contacts` with no message in either direction, in ID order (CON-022, D-7672).
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn without_messages(
    db: &mut PgConnection,
    contacts: &[Uuid],
) -> Result<Vec<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT c.id AS "id!" FROM unnest($1::uuid[]) AS c (id)
           WHERE NOT EXISTS (SELECT 1 FROM messaging.inbox_contact i WHERE i.contact_id = c.id)
             AND NOT EXISTS (SELECT 1 FROM messaging.outbox o WHERE o.recipient_id = c.id)
           ORDER BY 1"#,
        contacts
    )
    .fetch_all(db)
    .await
    .map_err(|_| OutboxError::Database)
}

/// CON-022: exclude inserts via the writers' shared lock. Lock existing rows against
/// sends and replays. Defer locked rows and in-flight sends until the next sweep to
/// avoid waiting on writers that may need the suppression lock. Check activity in a
/// subsequent READ COMMITTED statement for a fresh snapshot.
///
/// # Errors
///
/// [`OutboxError::Database`] if either lock query fails.
pub async fn try_lock_message_log(
    tx: &mut PgConnection,
    contact: Uuid,
) -> Result<bool, OutboxError> {
    let locked = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtextextended($1::uuid::text, 942)) AS "locked!""#,
        contact
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| OutboxError::Database)?;
    if !locked {
        return Ok(false);
    }
    sqlx::query_scalar!(
        r#"WITH held AS (
             SELECT id FROM messaging.outbox WHERE recipient_id = $1 AND status <> 'sending'
             ORDER BY id FOR UPDATE SKIP LOCKED
           )
           SELECT (SELECT count(*) FROM held) =
                  (SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1) AS "ready!""#,
        contact
    )
    .fetch_one(tx)
    .await
    .map_err(|_| OutboxError::Database)
}

/// Deletes the opt-out events of `contact`'s number (found by `digests`, its homeowner-phone
/// blind-index digests under every key version, from `privacy::api`; also one filed under them or that
/// a listing of theirs points to) that are past CON-022's
/// 5 years, only when its last message is too, or, with no message, its newest event (D-7672; the
/// caller has checked its newest consent record first), and returns their IDs. An event a
/// `messaging.suppression` row references and the number's newest event are always kept, so the
/// opt-out stays honored (CON-022, CON-035, CON-036, D-3753).
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn purge_optout_events(
    db: &mut PgConnection,
    contact: Uuid,
    digests: &[(u16, [u8; 32])],
) -> Result<Vec<Uuid>, OutboxError> {
    let hashes: Vec<Vec<u8>> = digests.iter().map(|(_, d)| d.to_vec()).collect();
    sqlx::query_scalar!(
        r#"SELECT messaging.purge_expired_optout_events($1, $2) AS "id!""#,
        contact,
        &hashes
    )
    .fetch_all(db)
    .await
    .map_err(|_| OutboxError::Database)
}

/// Deletes `contact`'s message log once its last message is past CON-022's 5 years: its outbox
/// rows (with their retry, portal-notice and delivery-event rows) and its inbound texts' inbox and
/// `inbox_contact` rows, each itself strictly older than 1,827 days on the database clock. A HELP
/// is its inbox row and its reply's outbox row, so it goes here too (D-3155). Nothing goes while
/// the number has a newer message or the log is busy. Runs in a savepoint of the caller's transaction.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn delete_message_log(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<DeletedLog, OutboxError> {
    let mut tx = db.begin().await.map_err(|_| OutboxError::Database)?;
    if !try_lock_message_log(&mut tx, contact).await? || !log_due(&mut tx, contact).await? {
        return Ok(DeletedLog::default());
    }
    let outbox = delete_outbox(&mut tx, contact).await?;
    let inbox = sqlx::query_scalar!(
        "WITH gone AS ( \
           DELETE FROM messaging.inbox_contact c \
           WHERE c.contact_id = $1 AND c.received_at < now() - interval '1827 days' \
           RETURNING c.inbox_id \
         ), inbox AS ( \
           DELETE FROM messaging.inbox i USING gone g WHERE i.id = g.inbox_id \
         ) \
         SELECT g.inbox_id FROM gone g ORDER BY g.inbox_id",
        contact
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| OutboxError::Database)?;
    tx.commit().await.map_err(|_| OutboxError::Database)?;
    Ok(DeletedLog { outbox, inbox })
}

/// Whether `contact`'s last message is strictly older than 1,827 days (the guard
/// `messaging.last_message_at` applies in the definer functions; CON-022).
async fn log_due(db: &mut PgConnection, contact: Uuid) -> Result<bool, OutboxError> {
    let due = sqlx::query_scalar!(
        r#"SELECT max(m.at) < now() - interval '1827 days' AS "due" FROM (
             SELECT c.received_at AS at FROM messaging.inbox_contact c WHERE c.contact_id = $1
             UNION ALL
             SELECT coalesce(o.sent_at, o.created_at) FROM messaging.outbox o
             WHERE o.recipient_id = $1
           ) AS m"#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(|_| OutboxError::Database)?;
    Ok(due.unwrap_or(false))
}

/// Deletes `contact`'s outbox rows older than 1,827 days, their rows that reference them first,
/// and returns the outbox IDs (CON-022).
async fn delete_outbox(db: &mut PgConnection, contact: Uuid) -> Result<Vec<Uuid>, OutboxError> {
    let ids = sqlx::query_scalar!(
        "SELECT o.id FROM messaging.outbox o WHERE o.recipient_id = $1 \
         AND coalesce(o.sent_at, o.created_at) < now() - interval '1827 days' ORDER BY o.id",
        contact
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| OutboxError::Database)?;
    sqlx::query!(
        "WITH retry AS (DELETE FROM messaging.text_retry t WHERE t.outbox_id = ANY ($1)), \
         notice AS (DELETE FROM messaging.portal_notice n WHERE n.outbox_id = ANY ($1)) \
         DELETE FROM messaging.delivery_event e USING messaging.outbox o \
         WHERE o.id = ANY ($1) AND e.provider_sid = o.provider_sid",
        &ids
    )
    .execute(&mut *db)
    .await
    .map_err(|_| OutboxError::Database)?;
    sqlx::query!("DELETE FROM messaging.outbox o WHERE o.id = ANY ($1)", &ids)
        .execute(db)
        .await
        .map_err(|_| OutboxError::Database)?;
    Ok(ids)
}
