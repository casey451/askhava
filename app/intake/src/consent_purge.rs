//! The daily sweep that deletes consent and message records 5 years after the last message.
//!
//! The newest of a number's messages, consents, opt-outs and requests starts the 5 years. Each
//! number is one transaction. It first checks the opt-out list under that number's lock: a number
//! that opted out keeps its phone, because a key change rebuilds the listing from it.
//! Deletes go through two database functions, and each leaves an audit row of IDs only.
//! Requirements: CON-022, CON-035, CON-036, PRIV-024.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError, NewTask, TaskError, enqueue};
use laftly_messaging::api::{
    ListingKey, delete_message_log, due_numbers, listing_key, purge_optout_events,
    quiet_optout_digests, still_unlisted, try_lock_message_log, without_messages,
};
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use laftly_privacy::api::{
    PhoneClear, Vault, clear_consent_phone, contacts_of_phone_digests, phone_digests,
};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::IntakeError;

/// The daily consent sweep's task kind (CON-022).
pub const CONSENT_SWEEP_KIND: &str = "intake.consent_sweep";

/// The audit action of each row the sweep deletes, its subject the row's table and ID (CON-022).
pub const CONSENT_PURGED: &str = "consent_purged";

/// Each list rotates one batch per UTC day so even a full batch of failures yields its turn.
const BATCH: i64 = 500;

const DAY: SignedDuration = SignedDuration::from_hours(24);

const FAILED: HandlerError = HandlerError("intake consent sweep database call failed");

/// A due number as the sweep found it before its transaction: the contact, its homeowner-phone
/// digests as `privacy.contact_index` holds them, and the listing key built from them, `None` when a
/// configured index key version has no digest for it (CON-022). No `Debug`: it holds
/// blind-index digests (PRIV-002).
pub struct DueNumber {
    contact: Uuid,
    digests: Vec<(u16, [u8; 32])>,
    key: Option<ListingKey>,
}

/// What [`sweep_number`] did with one number (CON-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepStep {
    /// Its rows past the 5 years are gone and so is its vault phone.
    Cleared,
    /// Its rows past the 5 years are gone; its phone is kept (listed, no key yet, no phone, or not due).
    Kept,
    /// Message activity or another transaction held the contact: nothing changed, the next run tries again.
    Busy,
}

/// Reads contact `contact`'s homeowner-phone digests and builds its listing key under `vault`'s
/// configured index key versions (`None` without a vault or with a version missing), outside any
/// transaction and with no plaintext read (CON-022, PRIV-024).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn due_number(
    db: &mut PgConnection,
    vault: Option<&Vault>,
    contact: Uuid,
) -> Result<DueNumber, IntakeError> {
    let digests = phone_digests(db, contact)
        .await
        .map_err(|_| IntakeError::Database)?;
    let key = vault.and_then(|v| listing_key(v, &digests));
    Ok(DueNumber {
        contact,
        digests,
        key,
    })
}

/// The sweep's step for one number, in one READ COMMITTED transaction whose first statement is the
/// suppression re-check (CON-022, CON-035, CON-036): the old opt-out
/// events and consent records, then the message log, each deleted row audited by ID, then the vault
/// phone of a number still unlisted and past the 5 years, cleared last. A held contact row rolls
/// everything back ([`SweepStep::Busy`]); a phone kept because its digests changed since
/// [`due_number`] read them (a rotation or settle in between) waits for the next run.
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Audit`]; nothing is kept then.
pub async fn sweep_number(
    db: &mut PgConnection,
    due: &DueNumber,
) -> Result<SweepStep, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let unlisted = match &due.key {
        Some(key) => still_unlisted(&mut tx, key)
            .await
            .map_err(|_| IntakeError::Database)?,
        None => false,
    };
    // CON-022: the digest lock alone does not cover every writer or a keyless sweep.
    if !try_lock_message_log(&mut tx, due.contact)
        .await
        .map_err(|_| IntakeError::Database)?
    {
        return Ok(SweepStep::Busy);
    }
    let past = take_due(&mut tx, due).await?;
    if past {
        purge_rows(&mut tx, due).await?;
    }
    let mut step = SweepStep::Kept;
    if past && !due.digests.is_empty() {
        if due.key.is_none() {
            wait_for_key(&mut tx, due.contact).await?;
        } else if unlisted {
            match clear_consent_phone(&mut tx, due.contact, &due.digests).await {
                Ok(PhoneClear::Busy) => return Ok(SweepStep::Busy),
                Ok(PhoneClear::Cleared) => step = SweepStep::Cleared,
                Ok(PhoneClear::Kept) => wait_for_key(&mut tx, due.contact).await?,
                Err(_) => return Err(IntakeError::Database),
            }
        }
    }
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(step)
}

/// Whether the number is past CON-022's 5 years (`intake.consent_number_due`, read before any
/// delete: the newest of its last message, consent record, opt-out event and request opened).
/// A due number's wait row is dropped, and [`wait_for_key`] writes it again if it still has
/// no key; one not due keeps it, so its phone is looked at again.
async fn take_due(tx: &mut PgConnection, due: &DueNumber) -> Result<bool, IntakeError> {
    let hashes: Vec<Vec<u8>> = due.digests.iter().map(|(_, d)| d.to_vec()).collect();
    let past = sqlx::query_scalar!(
        r#"SELECT intake.consent_number_due($1, $2) AS "due!""#,
        due.contact,
        &hashes
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "DELETE FROM intake.consent_phone_wait WHERE contact_id = $1 AND $2",
        due.contact,
        past
    )
    .execute(tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(past)
}

/// Lists the contact in `intake.consent_phone_wait`, so a later run clears its kept phone once a
/// rotation gave it a digest under every configured version, or with the digests read afresh after
/// they changed under the step.
async fn wait_for_key(tx: &mut PgConnection, contact: Uuid) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.consent_phone_wait (contact_id, since) VALUES ($1, now())",
        contact
    )
    .execute(tx)
    .await
    .map(drop)
    .map_err(database_failure(IntakeError::Database))
}

/// Deletes the number's CON-022 rows past the 5 years, both purge functions before the message log
/// (their guard reads it), and audits each deleted row by table and ID only (CON-022, CON-036).
async fn purge_rows(tx: &mut PgConnection, due: &DueNumber) -> Result<(), IntakeError> {
    let events = purge_optout_events(tx, due.contact, &due.digests)
        .await
        .map_err(|_| IntakeError::Database)?;
    let consent = sqlx::query_scalar!(
        r#"SELECT intake.purge_expired_consent($1) AS "id!""#,
        due.contact
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let log = delete_message_log(tx, due.contact)
        .await
        .map_err(|_| IntakeError::Database)?;
    let gone = [
        ("messaging.optout_event", events),
        ("intake.consent_record", consent),
        ("messaging.outbox", log.outbox),
        ("messaging.inbox", log.inbox),
    ];
    for (kind, ids) in gone {
        for id in ids {
            let entry = AuditEntry {
                actor: Actor::System,
                action: CONSENT_PURGED,
                subject_kind: kind,
                subject_id: id,
                change: Change::Action,
            };
            audit(tx, &entry).await.map_err(|_| IntakeError::Audit)?;
        }
    }
    Ok(())
}

/// The contacts with no message in either direction whose newest opt-out event or newest consent
/// record is strictly older than 1,827 days, up to [`BATCH`] of each kind, rotated one batch per UTC
/// day (CON-022). [`sweep_number`] decides again with both kinds under its locks.
async fn quiet_contacts(db: &mut PgConnection) -> Result<Vec<Uuid>, IntakeError> {
    let digests = quiet_optout_digests(db, BATCH)
        .await
        .map_err(|_| IntakeError::Database)?;
    let mut contacts = contacts_of_phone_digests(db, &digests)
        .await
        .map_err(|_| IntakeError::Database)?;
    contacts.extend(
        sqlx::query_scalar!(
            "WITH quiet AS (SELECT h.contact_id FROM intake.consent_record r
               JOIN intake.homeowner h ON h.id = r.homeowner_id GROUP BY h.contact_id
               HAVING max(r.consented_at) < now() - interval '1827 days')
             SELECT q.contact_id FROM quiet q
             ORDER BY (row_number() OVER (ORDER BY q.contact_id) - 1
                       + floor(extract(epoch FROM now()) / 86400) * $1::bigint) % count(*) OVER ()
             LIMIT $1",
            BATCH
        )
        .fetch_all(&mut *db)
        .await
        .map_err(database_failure(IntakeError::Database))?,
    );
    without_messages(db, &contacts)
        .await
        .map_err(|_| IntakeError::Database)
}

/// Those of `contacts` whose newest consent record, request opened and web chat, if any, are strictly
/// older than 1,827 days (`intake.consent_last_event_at`, the date [`take_due`] decides by too;
/// CON-022).
async fn without_newer_events(
    db: &mut PgConnection,
    contacts: &[Uuid],
) -> Result<Vec<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT c.id AS "id!" FROM unnest($1::uuid[]) AS c (id)
           WHERE coalesce(intake.consent_last_event_at(c.id) < now() - interval '1827 days', true)
           ORDER BY 1"#,
        contacts
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Every contact one run looks at, each once, in ID order: the due numbers, the ones with no message
/// ([`quiet_contacts`]) and the waiting ones, but none with a newer consent or request
/// ([`without_newer_events`]; CON-022).
async fn listed_contacts(db: &mut PgConnection) -> Result<Vec<Uuid>, IntakeError> {
    let mut contacts = due_numbers(db, BATCH)
        .await
        .map_err(|_| IntakeError::Database)?;
    contacts.extend(quiet_contacts(db).await?);
    contacts.extend(
        sqlx::query_scalar!(
            "SELECT contact_id FROM intake.consent_phone_wait
             ORDER BY (row_number() OVER (ORDER BY contact_id) - 1
                       + floor(extract(epoch FROM now()) / 86400) * $1::bigint) % count(*) OVER ()
             LIMIT $1",
            BATCH
        )
        .fetch_all(&mut *db)
        .await
        .map_err(database_failure(IntakeError::Database))?,
    );
    without_newer_events(db, &contacts).await
}

/// One run of the sweep: every contact [`listed_contacts`] gives, up to [`BATCH`] of each kind, one
/// transaction per number ([`sweep_number`]); returns how many phones it cleared (CON-022).
/// A number left [`SweepStep::Busy`] keeps its rows and is found again the next day.
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Audit`]. A failed number stays eligible.
/// Finish the batch before returning its first error unless the connection fails.
pub async fn sweep_consent(
    db: &mut PgConnection,
    vault: Option<&Vault>,
) -> Result<u64, IntakeError> {
    let contacts = listed_contacts(db).await?;
    let mut cleared = 0;
    let mut failed = 0;
    let mut first_error = None;
    for contact in contacts {
        let result = match due_number(db, vault, contact).await {
            Ok(due) => sweep_number(db, &due).await,
            Err(error) => Err(error),
        };
        match result {
            Ok(SweepStep::Cleared) => cleared += 1,
            Ok(SweepStep::Busy | SweepStep::Kept) => {}
            Err(error) => {
                // Flush any rollback before reusing the connection. A broken session
                // belongs to the worker retry, not to each remaining number.
                db.ping()
                    .await
                    .map_err(database_failure(IntakeError::Database))?;
                failed += 1;
                first_error.get_or_insert(error);
            }
        }
    }
    if let Some(error) = first_error {
        tracing::warn!(
            failed,
            cleared,
            "consent sweep left failed numbers for retry"
        );
        return Err(error);
    }
    Ok(cleared)
}

/// Queues the next day's sweep, one per UTC day (CON-022, JOB-006).
///
/// # Errors
///
/// The [`TaskError`] of the insert.
pub async fn schedule_consent_sweep(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<(), TaskError> {
    let run_at = now + DAY;
    let mut task = NewTask::new(CONSENT_SWEEP_KIND, json!({}), run_at);
    task.dedupe_key = Some(format!(
        "{CONSENT_SWEEP_KIND}:{}",
        run_at.as_second() / 86_400
    ));
    enqueue(db, &task).await.map(drop)
}

/// The [`CONSENT_SWEEP_KIND`] handler at `now` (the worker's clock): queues the next day's run
/// first, so a run that fails for good still leaves it, then [`sweep_consent`] (CON-022). Without
/// the vault keys (dev and CI) no listing key is built, so rows go and every phone is kept.
///
/// # Errors
///
/// A fixed [`HandlerError`] when a database call fails.
pub async fn run_consent_sweep_at(
    pool: PgPool,
    vault: Option<Arc<Vault>>,
    _task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_consent_sweep(&mut db, now)
        .await
        .map_err(|_| FAILED)?;
    sweep_consent(&mut db, vault.as_deref())
        .await
        .map(drop)
        .map_err(|_| FAILED)
}
