//! Expires text rows and stores sender and suppression changes.
//! Requirements: CON-014, CON-015, CON-022, CON-030, CON-035, CON-036, INT-025, QH-007, SEC-037, TXT-021.

use super::*;

/// Marks queued row `id` `expired` and drops its body; true when it moved (CON-030).
pub(crate) async fn expire(db: &mut PgConnection, id: Uuid) -> Result<bool, OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET status = 'expired', body = NULL \
         WHERE id = $1 AND status = 'queued'",
        id
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(database_failure(OutboxError::Database))
}

/// INT-025: marks `expired` (body dropped) every queued or held row of one of `templates` about
/// `about`; the IDs moved.
pub(crate) async fn expire_answered_rows(
    db: &mut PgConnection,
    about: Uuid,
    templates: &[&str],
) -> Result<Vec<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        "UPDATE messaging.outbox SET status = 'expired', body = NULL \
         WHERE status = 'queued' AND $1 = ANY(subject_ids) \
         AND template_id = ANY($2::text[]) RETURNING id",
        about,
        templates as &[&str]
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// QH-007: marks `expired` (body dropped) every queued or held row about `job` created
/// before `closed_at` whose template matches none of the `exempt` LIKE patterns; the IDs moved.
pub(crate) async fn expire_job_rows(
    db: &mut PgConnection,
    (job, closed_at): (Uuid, Timestamp),
    exempt: &[String],
) -> Result<Vec<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        "UPDATE messaging.outbox SET status = 'expired', body = NULL \
         WHERE status = 'queued' AND $1 = ANY(subject_ids) AND created_at < $2 \
         AND template_id NOT LIKE ALL($3) RETURNING id",
        job,
        closed_at.to_sqlx() as _,
        exempt
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// Whether the homeowner line was paused (switched off, suspended or restored but not yet on) at
/// `at`, by its latest `messaging.mode_state` row then; none means on (TXT-021).
pub(crate) async fn homeowner_paused_at(
    db: &mut PgConnection,
    at: Timestamp,
) -> Result<bool, OutboxError> {
    let open = sqlx::query_scalar!(
        "SELECT texting_on AND line_state = 'working' FROM messaging.mode_state \
         WHERE audience = 'homeowner' AND changed_at <= $1 ORDER BY changed_at DESC, seq DESC LIMIT 1",
        at.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(open.flatten() == Some(false))
}

/// Replaces phone `phone_ref`'s digests with `digests`, linked to `business`. A digest
/// another phone holds is [`OutboxError::SenderTaken`].
pub(crate) async fn put_sender(
    db: &mut PgConnection,
    (business, phone_ref): (Uuid, Uuid),
    digests: &[(u16, [u8; 32])],
) -> Result<(), OutboxError> {
    delete_sender(&mut *db, phone_ref).await?;
    for (version, digest) in digests {
        sqlx::query!(
            "INSERT INTO messaging.sender_directory (line_id, index_version, digest, business_id) \
             VALUES ($1, $2, $3, $4)",
            phone_ref,
            i16::try_from(*version).map_err(|_| OutboxError::Database)?,
            &digest[..],
            business
        )
        .execute(&mut *db)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => OutboxError::SenderTaken,
            _ => OutboxError::Database,
        })?;
    }
    Ok(())
}

/// Deletes every digest of phone `phone_ref`.
pub(crate) async fn delete_sender(
    db: &mut PgConnection,
    phone_ref: Uuid,
) -> Result<(), OutboxError> {
    sqlx::query!(
        "DELETE FROM messaging.sender_directory WHERE line_id = $1",
        phone_ref
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// The business holding any of `digests`.
pub(crate) async fn find_sender(
    db: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<Option<Uuid>, OutboxError> {
    let (versions, hashes) = split_digests(digests);
    sqlx::query_scalar!(
        "SELECT d.business_id FROM messaging.sender_directory d \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON d.index_version = k.v AND d.digest = k.h LIMIT 1",
        &versions,
        &hashes
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// The business that sender-directory phone `line` is linked to; `None` for an unlinked phone or an
/// ID that is no line, such as a business ID in an older row.
pub(crate) async fn line_business(
    db: &mut PgConnection,
    line: Uuid,
) -> Result<Option<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT business_id FROM messaging.sender_directory WHERE line_id = $1 LIMIT 1",
        line
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// One opt-out or START to log (CON-022, CON-035, CON-036): `action` is `opt_out` or `start`,
/// `channel` the stored channel name, `detected` how it was detected, `digest` the number's active
/// blind-index digest, `inbox` the inbound text that carried a texted opt-out (kept with the
/// event after its body is cut, CON-036) and `at` the instant suppression took effect.
pub(crate) struct OptOutEvent<'a> {
    pub(crate) action: &'static str,
    pub(crate) channel: &'static str,
    pub(crate) detected: &'a str,
    pub(crate) inbox: Option<Uuid>,
    pub(crate) digest: (u16, [u8; 32]),
    pub(crate) at: Timestamp,
}

/// Appends `event` to `messaging.optout_event` and returns its ID (CON-022, CON-035).
pub(crate) async fn insert_optout_event(
    db: &mut PgConnection,
    event: &OptOutEvent<'_>,
) -> Result<Uuid, OutboxError> {
    let (version, digest) = event.digest;
    sqlx::query_scalar!(
        "INSERT INTO messaging.optout_event \
         (action, channel, detected, index_version, digest, effective_at, inbox_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        event.action,
        event.channel,
        event.detected,
        i16::try_from(version).map_err(|_| OutboxError::Database)?,
        &digest[..],
        event.at.to_sqlx() as _,
        event.inbox
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// The number with `digests`'s current listing on the suppression list, if it is listed: the
/// earliest row's time and the event that listed it (CON-035).
pub(crate) async fn listing(
    db: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<Option<Listing>, OutboxError> {
    let (versions, hashes) = split_digests(digests);
    let row = sqlx::query!(
        "SELECT s.since AS \"since!\", s.event_id AS \"event_id!\" FROM ( \
         SELECT since, event_id, index_version, digest FROM messaging.suppression \
         UNION ALL SELECT since, request_id, index_version, digest \
         FROM messaging.suppression_recovery WHERE NOT lifted) s \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON s.index_version = k.v AND s.digest = k.h \
         ORDER BY s.since, s.event_id LIMIT 1",
        &versions,
        &hashes
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| Listing {
        since: r.since.to_jiff(),
        event: r.event_id,
    }))
}

/// Puts the number with `digests` on the suppression list since `at`, by opt-out event `event`
/// (CON-035). A version already listed keeps its earlier row. Returns how many rows it added: a
/// concurrent opt-out that listed the number first leaves this one adding none, as the insert
/// waits for that transaction's rows.
pub(crate) async fn put_suppression(
    db: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
    event: Uuid,
    at: Timestamp,
) -> Result<u64, OutboxError> {
    let (versions, hashes) = split_digests(digests);
    sqlx::query!(
        "INSERT INTO messaging.suppression (index_version, digest, event_id, since) \
         SELECT v, h, $3, $4 FROM UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON CONFLICT (index_version, digest) DO NOTHING",
        &versions,
        &hashes,
        event,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected())
    .map_err(database_failure(OutboxError::Database))
}

/// Takes the number with `digests` off the suppression list (CON-015).
/// If START beats the recovery task, retain one event per lifted hold (CON-022, CON-035).
pub(crate) async fn lift_suppression(
    db: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<(), OutboxError> {
    let (versions, hashes) = split_digests(digests);
    sqlx::query!(
        "WITH matching AS (SELECT r.request_id FROM messaging.suppression_recovery r \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON r.index_version = k.v AND r.digest = k.h), \
         lifted AS (DELETE FROM messaging.suppression_recovery p USING matching m \
         WHERE p.request_id = m.request_id RETURNING p.*), \
         logged AS (INSERT INTO messaging.optout_event \
         (action, channel, detected, index_version, digest, effective_at) \
         SELECT 'opt_out', channel, detected, index_version, digest, since \
         FROM lifted WHERE ordinal = 1) \
         DELETE FROM messaging.suppression s USING UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         WHERE s.index_version = k.v AND s.digest = k.h",
        &versions,
        &hashes
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// Outbox row `id`'s recipient ID, template ID and subject IDs, if the row exists (CON-035).
pub(crate) async fn outbox_target(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<(Uuid, String, Vec<Uuid>)>, OutboxError> {
    let row = sqlx::query!(
        "SELECT recipient_id, template_id, subject_ids FROM messaging.outbox WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| (r.recipient_id, r.template_id, r.subject_ids)))
}

/// Marks row `id` blocked and clears its body: the carrier refused it with 21610, so it is never
/// claimed again (CON-014, SEC-037).
pub(crate) async fn block(db: &mut PgConnection, id: Uuid) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET status = 'blocked', body = NULL \
         WHERE id = $1 AND status IN ('queued', 'sending')",
        id
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// Splits digests into the parallel version and hash arrays the `UNNEST` queries take.
fn split_digests(digests: &[(u16, [u8; 32])]) -> (Vec<i16>, Vec<Vec<u8>>) {
    digests
        .iter()
        .filter_map(|(v, d)| Some((i16::try_from(*v).ok()?, d.to_vec())))
        .unzip()
}
