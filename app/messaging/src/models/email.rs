//! Stores email, coordinates producer and drain leases, and records provider events.
//!
//! A lease belongs to one claim time. A late reply cannot release another worker's lease.
//! Requirements: JOB-025, OPS-038, PRIV-016, SEC-051, TXT-018.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

/// Why an email call failed. No variant carries an address or a body (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EmailError {
    /// The LLC postal address is empty or not a P.O. box or private mailbox (SEC-028).
    #[error("the postal address is not a P.O. box or private mailbox")]
    PostalAddress,
    /// The daily limit is zero or its share is outside 1 to 100 (OPS-038).
    #[error("the email limit setting is out of range")]
    Limit,
    /// The email layout did not render.
    #[error("the email could not be rendered")]
    Template,
    /// No address is on file for the recipient (the vault read worked and found none, or the
    /// contact does not exist): the drain drops the row.
    #[error("no email address on file")]
    NoAddress,
    /// The vault read of the recipient's address failed (the database, the audit write, a key
    /// that does not open the value): nothing is known about the address, so the row is kept and
    /// backed off, never dropped as having none.
    #[error("the email address could not be read")]
    AddressUnread,
    /// The row was queued for the other kind of recipient; it is left as it was.
    #[error("the email was queued for another kind of recipient")]
    RecipientKind,
    /// The provider refused the send or its outcome is unknown; a resend carries the same key.
    #[error("the email provider did not confirm the send")]
    Provider,
    /// The provider refused this one email (a 400 or
    /// 422): the row is `dropped`, never sent again.
    #[error("the email provider refused this email")]
    Refused,
    /// The email outbox has no row with this ID.
    #[error("no such email")]
    NotFound,
    /// The webhook is not the email provider's, has no message ID, or its body does not parse;
    /// nothing was stored.
    #[error("the webhook is not a well-formed email-provider event")]
    BadWebhook,
    /// The database refused or dropped the statement.
    #[error("the messaging database statement failed")]
    Database,
}

/// One email's notice-log state (BIZ-045, OPS-038).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailLog {
    /// Whether OPS-038 may hold it.
    pub bulk: bool,
    /// When it was queued.
    pub queued_at: Timestamp,
    /// It is not sent before this time.
    pub not_before: Timestamp,
    /// What it waited for last, if anything: `daily_limit` or `provider_limit`.
    pub waiting_for: Option<String>,
    /// When the provider took it; a window counted from the send starts here.
    pub sent_at: Option<Timestamp>,
    /// Whether it was given up for good and is never sent.
    pub dropped: bool,
}

/// A claimed email: its key's IDs and its rendered parts.
pub(crate) struct ClaimedEmail {
    pub(crate) lease_start: Timestamp,
    pub(crate) template_id: String,
    pub(crate) recipient: Uuid,
    pub(crate) subject: Vec<Uuid>,
    pub(crate) rendered: crate::email::Rendered,
}

/// Inserts one email under `key` unless it is already queued; returns its ID and whether it is new.
/// The stored row is read in a second statement: the insert's own cannot see a row that another
/// transaction committed while it waited.
pub(crate) async fn insert_email(
    db: &mut PgConnection,
    (key, (template, to, subject), kind, bulk): (&str, (&str, Uuid, &[Uuid]), &str, bool),
    r: &crate::email::Rendered,
    now: Timestamp,
) -> Result<(Uuid, bool), EmailError> {
    let new = sqlx::query_scalar!(
        "INSERT INTO messaging.email_outbox (idempotency_key, template_id, \
         recipient_id, recipient_kind, subject_ids, class, subject, html, plain, not_before, \
         queued_at) VALUES ($1, $2, $3, $4, $5, CASE WHEN $6 THEN 'bulk' ELSE 'notice' END, $7, \
         $8, $9, $10, $10) ON CONFLICT (idempotency_key) DO NOTHING RETURNING id",
        key,
        template,
        to,
        kind,
        subject,
        bulk,
        r.subject,
        r.html,
        r.plain,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(EmailError::Database))?;
    if let Some(id) = new {
        return Ok((id, true));
    }
    let id = sqlx::query_scalar!(
        "SELECT id FROM messaging.email_outbox WHERE idempotency_key = $1",
        key
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(EmailError::Database))?;
    Ok((id, false))
}

/// How many emails were sent from `since` to `until`, both included (the day's count, OPS-038;
/// the sends a webhook should have followed, SEC-051).
pub(crate) async fn emails_sent_between(
    db: &mut PgConnection,
    (since, until): (Timestamp, Timestamp),
) -> Result<i64, EmailError> {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM messaging.email_outbox \
         WHERE status = 'sent' AND sent_at >= $1 AND sent_at <= $2",
        since.to_sqlx() as _,
        until.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

/// OPS-038: serialize admission for this UTC day. Read in a separate statement after
/// taking the lock so READ COMMITTED sees the preceding admission. A delivery counts
/// once, whether sent, in progress or unresolved (even a later drop). A retry
/// of the same idempotent row can use its own place. Return confirmed and pending
/// separately: only confirmed sends establish a full day for a provider 429.
pub(crate) async fn email_capacity(
    tx: &mut PgConnection,
    id: Uuid,
    (start, reset): (Timestamp, Timestamp),
) -> Result<(i64, i64), EmailError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('messaging.email_outbox', $1))",
        start.as_second()
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(EmailError::Database))?;
    let counts = sqlx::query!(
        r#"SELECT
          (SELECT count(*) FROM messaging.email_outbox
           WHERE status = 'sent' AND sent_at >= $1 AND sent_at < $2) AS "sent!",
          (SELECT count(*) FROM messaging.email_outbox
           WHERE id <> $3 AND status <> 'sent' AND
             ((status = 'sending' AND claimed_at >= $1 AND claimed_at < $2)
              OR (uncertain_usage_at >= $1 AND uncertain_usage_at < $2))) AS "pending!""#,
        start.to_sqlx() as _,
        reset.to_sqlx() as _,
        id
    )
    .fetch_one(tx)
    .await
    .map_err(database_failure(EmailError::Database))?;
    Ok((counts.sent, counts.pending))
}

/// Claims unsent, due email `id` for one attempt if it was queued for `kind` and is not a bulk
/// email held while `hold_bulk` (OPS-038). Preserve the drain's original lease
/// start for crash recovery. A direct send without a lease or retry
/// from a previous UTC day reserves a place in the current day.
pub(crate) async fn claim_email(
    db: &mut PgConnection,
    id: Uuid,
    (kind, hold_bulk): (&str, bool),
    now: Timestamp,
) -> Result<Option<ClaimedEmail>, EmailError> {
    let row = sqlx::query!(
        r#"UPDATE messaging.email_outbox SET status = 'sending', attempts = attempts + 1,
             claimed_at = CASE WHEN date_trunc('day', claimed_at, 'UTC') =
               date_trunc('day', $3::timestamptz, 'UTC') THEN claimed_at ELSE $3 END
           WHERE id = $1 AND status = 'queued' AND recipient_kind = $2
             AND not_before <= $3 AND NOT (class = 'bulk' AND $4)
           RETURNING claimed_at AS "lease_start!", template_id, recipient_id,
             subject_ids, subject, html, plain"#,
        id,
        kind,
        now.to_sqlx() as _,
        hold_bulk
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(EmailError::Database))?;
    row.map(|r| {
        let rendered = crate::email::Rendered {
            subject: r.subject.ok_or(EmailError::Database)?,
            html: r.html.ok_or(EmailError::Database)?,
            plain: r.plain.ok_or(EmailError::Database)?,
        };
        Ok(ClaimedEmail {
            lease_start: r.lease_start.to_jiff(),
            template_id: r.template_id,
            recipient: r.recipient_id,
            subject: r.subject_ids,
            rendered,
        })
    })
    .transpose()
}

/// Release a reservation after a definite pre-delivery failure. Keep the lease
/// for the drain to drop or back off the row, without counting it against bulk.
pub(crate) async fn cancel_admission(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'queued' \
         WHERE id = $1 AND status = 'sending' AND claimed_at = $2",
        id,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Marks email `id` sent at `now` with the provider's ID and clears its parts (SEC-037).
pub(crate) async fn mark_email_sent(
    db: &mut PgConnection,
    id: Uuid,
    provider_id: &str,
    now: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'sent', provider_id = $2, sent_at = $3, \
         subject = NULL, html = NULL, plain = NULL, claimed_at = NULL, lease_count = 0 \
         WHERE id = $1 AND status = 'sending'",
        id,
        provider_id,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Puts unsent email `id` back in the queue until `until`, recording what it waits for, with no
/// lease and its back-off count reset; a `dropped` row is never held (OPS-038).
pub(crate) async fn hold_email(
    db: &mut PgConnection,
    id: Uuid,
    until: Timestamp,
    reason: &str,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'queued', not_before = $2, waiting_for = $3, \
         claimed_at = NULL, lease_count = 0 WHERE id = $1 AND status NOT IN ('sent', 'dropped')",
        id,
        until.to_sqlx() as _,
        reason
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Email `id`'s notice-log state, if the row exists.
pub(crate) async fn email_row(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<EmailLog>, EmailError> {
    let row = sqlx::query!(
        "SELECT class, queued_at, not_before, waiting_for, sent_at, \
         status = 'dropped' AS \"dropped!\" FROM messaging.email_outbox WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(EmailError::Database))?;
    Ok(row.map(|r| EmailLog {
        bulk: r.class == "bulk",
        queued_at: r.queued_at.to_jiff(),
        not_before: r.not_before.to_jiff(),
        waiting_for: r.waiting_for,
        sent_at: r.sent_at.map(|t| t.to_jiff()),
        dropped: r.dropped,
    }))
}

/// One email the drain leased: its IDs, its age and whether a body holds a mark.
pub(crate) struct LeasedEmail {
    pub(crate) id: Uuid,
    pub(crate) template_id: String,
    pub(crate) recipient: Uuid,
    pub(crate) homeowner: bool,
    pub(crate) subject: Vec<Uuid>,
    pub(crate) queued_at: Timestamp,
    pub(crate) first_unsure_at: Option<Timestamp>,
    pub(crate) marked: bool,
}

/// Leases up to `batch` due emails oldest first, skipping locked rows and templates in `never`.
/// Templates in `own` must be held first. A stale send keeps its first uncertain time. A new
/// lease stays queued until admission. Check
/// each marker within each field independently.
pub(crate) async fn lease_emails(
    db: &mut PgConnection,
    (now, stale, batch): (Timestamp, Timestamp, i64),
    (never, own): (&[String], &[String]),
    marks: [&str; 2],
) -> Result<Vec<LeasedEmail>, EmailError> {
    let rows = sqlx::query!(
        "WITH due AS (SELECT id FROM messaging.email_outbox WHERE \
         ((status = 'queued' AND not_before <= $1 AND (claimed_at IS NULL OR claimed_at <= $2)) \
         OR (status = 'sending' AND (claimed_at <= $2 OR (claimed_at IS NULL AND not_before <= $2)))) \
         AND template_id <> ALL($3) AND (template_id <> ALL($4) OR waiting_for IS NOT NULL) \
         ORDER BY not_before, queued_at, id LIMIT $5 FOR UPDATE SKIP LOCKED) \
         UPDATE messaging.email_outbox o SET status = 'queued', claimed_at = $1, \
         uncertain_usage_at = CASE WHEN o.status = 'sending' \
         THEN GREATEST(o.uncertain_usage_at, o.claimed_at, o.not_before) ELSE o.uncertain_usage_at END, \
         first_unsure_at = CASE WHEN o.status = 'sending' \
         THEN COALESCE(o.first_unsure_at, o.claimed_at, o.not_before) ELSE o.first_unsure_at END \
         FROM due WHERE o.id = due.id RETURNING o.id, o.template_id, o.recipient_id, \
         o.recipient_kind, o.subject_ids, o.queued_at, o.first_unsure_at, \
         COALESCE(strpos(o.subject, $6) > 0 OR strpos(o.subject, $7) > 0 \
               OR strpos(o.html, $6) > 0 OR strpos(o.html, $7) > 0 \
               OR strpos(o.plain, $6) > 0 OR strpos(o.plain, $7) > 0, \
                  false) AS \"marked!\" ",
        now.to_sqlx() as _,
        stale.to_sqlx() as _,
        never,
        own,
        batch,
        marks[0],
        marks[1]
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(EmailError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| LeasedEmail {
            id: r.id,
            template_id: r.template_id,
            recipient: r.recipient_id,
            homeowner: r.recipient_kind == "homeowner",
            subject: r.subject_ids,
            queued_at: r.queued_at.to_jiff(),
            first_unsure_at: r.first_unsure_at.map(|t| t.to_jiff()),
            marked: r.marked,
        })
        .collect())
}

/// Marks unsent email `id` `dropped`, never to be sent, its subject and bodies cleared in the same
/// statement. `refused` records that the provider refused it, so its alert is due
/// (`email::refusals`). Whether this call dropped it.
pub(crate) async fn drop_email(
    db: &mut PgConnection,
    id: Uuid,
    refused: bool,
) -> Result<bool, EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'dropped', subject = NULL, html = NULL, \
         plain = NULL, claimed_at = NULL, lease_count = 0, \
         refusal = CASE WHEN $2 THEN 'alert_due' END \
         WHERE id = $1 AND status NOT IN ('sent', 'dropped')",
        id,
        refused
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
    .map_err(database_failure(EmailError::Database))
}

/// Records that the provider call on leased email `id` had an unknown outcome: `first_unsure_at`
/// is set once, to the start of the lease before admission, never cleared.
pub(crate) async fn mark_unsure(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET first_unsure_at = \
         COALESCE(first_unsure_at, $2), uncertain_usage_at = GREATEST(uncertain_usage_at, $2) \
         WHERE id = $1 AND status = 'sending'",
        id,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Puts leased email `id` back to `queued` with no lease, `not_before` 1 minute after `now`
/// doubling with each back-off in a row, capped at 60 minutes.
/// Still sending includes an answer that failed to persist. Keep possible usage
/// and the first lease time atomically with backoff. Pre-send and setup failures
/// have returned to queued and add no uncertainty.
pub(crate) async fn back_off_email(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'queued', claimed_at = NULL, \
         first_unsure_at = CASE WHEN status = 'sending' THEN COALESCE(first_unsure_at, claimed_at, $2) \
         ELSE first_unsure_at END, uncertain_usage_at = CASE WHEN status = 'sending' \
         THEN GREATEST(uncertain_usage_at, claimed_at, $2) ELSE uncertain_usage_at END, \
         not_before = $2::timestamptz \
         + make_interval(mins => LEAST(60, power(2, LEAST(lease_count, 6))::int)), \
         lease_count = LEAST(lease_count, 1000) + 1 WHERE id = $1 \
         AND (status = 'sending' OR (status = 'queued' AND claimed_at IS NOT NULL))",
        id,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Gives back the leases a run took at `leased` and did not reach: `queued` again, unchanged
/// otherwise.
pub(crate) async fn release_emails(
    db: &mut PgConnection,
    ids: &[Uuid],
    leased: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'queued', claimed_at = NULL \
         WHERE id = ANY($1) AND status = 'queued' AND claimed_at = $2",
        ids,
        leased.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// Stores one provider event `kind` of email `provider_id`, at `event_at` by the provider's clock
/// and received at `now` (SEC-051); returns the outbox row it is about, if one is known.
pub(crate) async fn insert_email_event(
    db: &mut PgConnection,
    (provider_id, kind): (&str, &str),
    (event_at, now): (Timestamp, Timestamp),
) -> Result<Option<Uuid>, EmailError> {
    sqlx::query_scalar!(
        "WITH e AS (INSERT INTO messaging.email_event (provider_id, kind, event_at, received_at) \
         VALUES ($1, $2, $3, $4) RETURNING provider_id) \
         SELECT o.id AS \"id?\" FROM e LEFT JOIN messaging.email_outbox o ON o.provider_id = e.provider_id",
        provider_id,
        kind,
        event_at.to_sqlx() as _,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

/// The latest event kind of email `provider_id` by event time (SEC-051).
pub(crate) async fn latest_email_event(
    db: &mut PgConnection,
    provider_id: &str,
) -> Result<Option<String>, EmailError> {
    sqlx::query_scalar!(
        "SELECT kind FROM messaging.email_event WHERE provider_id = $1 \
         ORDER BY event_at DESC, id DESC LIMIT 1",
        provider_id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

/// How many provider webhooks arrived since `since` (SEC-051).
pub(crate) async fn email_events_since(
    db: &mut PgConnection,
    since: Timestamp,
) -> Result<i64, EmailError> {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM messaging.email_event WHERE received_at >= $1",
        since.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

/// The producer and drain take the same row lock before admission
/// or settlement. Compare lease starts in PostgreSQL at its stored precision.
pub(crate) async fn locked_email(
    db: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    lease: Option<Timestamp>,
) -> Result<(String, Option<Timestamp>, bool), EmailError> {
    let row = sqlx::query!(
        r#"SELECT status, claimed_at, claimed_at IS NOT DISTINCT FROM $2 AS "matches!"
           FROM messaging.email_outbox WHERE id = $1 FOR UPDATE"#,
        id,
        lease.map(|at| at.to_sqlx()) as _
    )
    .fetch_optional(&mut **db)
    .await
    .map_err(database_failure(EmailError::Database))?
    .ok_or(EmailError::NotFound)?;
    Ok((row.status, row.claimed_at.map(|t| t.to_jiff()), row.matches))
}

/// A producer task retries on its own schedule. Return the row only after
/// recording any uncertainty, and never release a drain's replacement lease.
pub(crate) async fn release_producer(
    db: &mut PgConnection,
    id: Uuid,
    lease: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "UPDATE messaging.email_outbox SET status = 'queued', claimed_at = NULL
         WHERE id = $1 AND claimed_at = $2 AND status IN ('sending', 'queued')",
        id,
        lease.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}
