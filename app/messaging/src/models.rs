//! Defines the `messaging` rows for texts, senders and opt-outs, and their queries.
//!
//! No query here holds a phone number: only opaque IDs, keys, Twilio message IDs and digests.
//!
//! Requirements: CON-014, CON-035, CON-036, PRIV-002, TXT-011, TXT-012, TXT-013, TXT-019.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::Dedupe;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use thiserror::Error;

use crate::retention;
use crate::rules::Listing;
use crate::service::ANY_HOUR_TEMPLATES;
use crate::status::DeliveryStatus;

/// Why a `messaging` outbox or directory call failed. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum OutboxError {
    /// A text to a past customer who has not written since the request closed (TXT-009).
    #[error("no text to a past customer who has not written first")]
    PastCustomer,
    /// The phone is not a US number the blind index accepts.
    #[error("the phone number is not a valid US number")]
    BadPhone,
    /// The phone is already linked to another business.
    #[error("the phone is linked to another business")]
    SenderTaken,
    /// The carrier refused the send outright; the row is `queued` again for a retry (TXT-014).
    #[error("the carrier did not confirm the send")]
    Carrier,
    /// 429 or code 20429: hold the queued row without counting a failure (TXT-011).
    #[error("the carrier's rate limit refused the send")]
    RateLimited,
    /// The carrier may have accepted. Settle as unknown without resending (TXT-011).
    #[error("the carrier's answer to the send is unknown")]
    OutcomeUnknown,
    /// A receipt arrived after this attempt lost its claim. Reconcile without resending (TXT-011).
    #[error("the text receipt no longer matches its sending attempt")]
    ReceiptConflict,
    /// The homeowner's number could not be read from the vault for the row's recipient.
    #[error("the recipient's number could not be read")]
    Recipient,
    /// The row was queued for the other kind of recipient (homeowner or business) than the send
    /// names; the row is left as it was.
    #[error("the text was queued for another kind of recipient")]
    RecipientKind,
    /// The outbox has no row with this ID.
    #[error("no such outbox row")]
    NotFound,
    /// The number is on the suppression list and the text is not one that may still go to it
    /// (CON-013, CON-035); the row is left as it was.
    #[error("the number opted out of texts")]
    Suppressed,
    /// The carrier refused the send with 21610 (recipient opted out); the row is blocked and the
    /// number listed, and it is never retried (CON-014).
    #[error("the carrier refused the text: the recipient opted out")]
    Blocked,
    /// The compiled-in template files are broken.
    #[error("the template could not be rendered")]
    Template,
    /// The database refused or dropped the statement.
    #[error("the messaging database statement failed")]
    Database,
}

/// Why a Twilio inbound or status webhook was not recorded. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum InboxError {
    /// The delivery is not Twilio's, or a field (MessageSid, ErrorCode) is missing or ill-shaped.
    #[error("the webhook is not a well-formed Twilio delivery")]
    BadWebhook,
    /// The database refused or dropped the statement.
    #[error("the messaging database statement failed")]
    Database,
}

/// Records `event_key` under `source` in `messaging.webhook_event`, received at `now` from the
/// injected clock; true on its first delivery (SEC-017, TXT-012).
pub(crate) async fn first_event(
    db: &mut PgConnection,
    (source, event_key): (&str, &str),
    now: Timestamp,
) -> Result<bool, InboxError> {
    let row = sqlx::query_scalar!(
        "INSERT INTO messaging.webhook_event (source, event_key, received_at) VALUES ($1, $2, $3) \
         ON CONFLICT (source, event_key) DO NOTHING RETURNING event_key",
        source,
        event_key,
        now.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(InboxError::Database))?;
    Ok(Dedupe::from_returning(row).is_first())
}

/// Inserts the inbox row of inbound text `sid`,
/// received at `now`, and returns its ID (TXT-012).
pub(crate) async fn insert_inbox(
    db: &mut PgConnection,
    sid: &str,
    now: Timestamp,
) -> Result<Uuid, InboxError> {
    sqlx::query_scalar!(
        "INSERT INTO messaging.inbox (message_sid, received_at) VALUES ($1, $2) RETURNING id",
        sid,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(InboxError::Database))
}

/// Appends one delivery event for provider SID `sid`, received at `now` (TXT-013).
pub(crate) async fn insert_delivery(
    db: &mut PgConnection,
    sid: &str,
    (status, error_code): (DeliveryStatus, Option<i32>),
    now: Timestamp,
) -> Result<(), InboxError> {
    sqlx::query!(
        "INSERT INTO messaging.delivery_event (provider_sid, status, error_code, received_at) \
         VALUES ($1, $2, $3, $4)",
        sid,
        status.as_str(),
        error_code,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(InboxError::Database))
}

/// Outbox row `id`'s own status and provider SID, if the row exists.
pub(crate) async fn outbox_state(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<(String, Option<String>)>, OutboxError> {
    let row = sqlx::query!(
        "SELECT status, provider_sid FROM messaging.outbox WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| (r.status, r.provider_sid)))
}

/// Every delivery event of provider SID `sid`, oldest first (TXT-013).
pub(crate) async fn delivery_events(
    db: &mut PgConnection,
    sid: &str,
) -> Result<Vec<String>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT status FROM messaging.delivery_event WHERE provider_sid = $1 ORDER BY id",
        sid
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// The body, key material and stored QH-004 exemption of a claimed text.
pub(crate) struct Claim {
    pub(crate) template_id: String,
    pub(crate) recipient: Uuid,
    pub(crate) subject: Vec<Uuid>,
    pub(crate) body: String,
    pub(crate) exemption: QuietExempt,
    pub(crate) attempt: i32,
}

/// Insert under the shared contact lock even in autocommit (CON-022). Return the ID and
/// creation flag. Store ID, language and QH-004 exemption (TXT-011, TXT-019).
pub(crate) async fn insert_text(
    db: &mut PgConnection,
    (key, kind): (&str, &str),
    (template_id, recipient, subject): (&str, Uuid, &[Uuid]),
    body: &str,
    exempt: QuietExempt,
) -> Result<(Uuid, bool), OutboxError> {
    let language = retention::language_of(template_id, body);
    let (forever, until) = match exempt {
        QuietExempt::None => (false, None),
        QuietExempt::Always => (true, None),
        QuietExempt::Until(at) => (false, Some(at.to_sqlx())),
    };
    let new = sqlx::query_scalar!(
        "INSERT INTO messaging.outbox \
         (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, body, language, \
         quiet_exempt_until) \
         SELECT $1, $2, $3, $4, $5, $6, $7, CASE WHEN $8 THEN 'infinity'::timestamptz ELSE $9 END \
         FROM pg_advisory_xact_lock_shared(hashtextextended($3::uuid::text, 942)) \
         ON CONFLICT (idempotency_key) DO NOTHING RETURNING id",
        key,
        template_id,
        recipient,
        kind,
        subject,
        body,
        language,
        forever,
        until as _
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    if let Some(id) = new {
        return Ok((id, true));
    }
    let id = sqlx::query_scalar!(
        "SELECT id FROM messaging.outbox WHERE idempotency_key = $1",
        key
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok((id, false))
}

/// The QH-004 exemption a row is queued with: none, at any hour, or until an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuietExempt {
    /// Held by quiet hours like any text.
    None,
    /// Sent at any hour (`infinity`).
    Always,
    /// Sent at any hour before this instant (a direct reply's inbound time plus 15 minutes).
    Until(Timestamp),
}

/// Claims queued row `id` for one attempt unless it was queued for another recipient `kind`:
/// moves it to `sending` with `sending_since` (`at`, else the database's now) and counts the
/// attempt once. Returns the key IDs, body and QH-004 exemption. A row that is no longer
/// queued yields `None` (TXT-011, CON-014). A row whose
/// `not_before` is still ahead of the claim time (`at`, else the database's now) stays `queued`
/// (`None`) on every path, so neither a quiet-hours hold nor a retry wait is ever skipped (QH-006,
/// TXT-014). A kind mismatch is [`OutboxError::RecipientKind`] and changes
/// nothing.
/// Consent first (CON-001, CON-005): a homeowner row that is neither a
/// [`CONSENT_TEMPLATES`] text nor an `ANY_HOUR_TEMPLATES` one (the 911 text and the keyword
/// replies) is not claimed while a consent text to the same homeowner, queued at or before it, is
/// still `queued` or `sending`: it stays `queued` (`None`) and goes on a later run, once the
/// carrier accepted the consent text, so a refused consent text holds her ZIP question too.
pub(crate) async fn claim(
    db: &mut PgConnection,
    id: Uuid,
    kind: &str,
    at: Option<Timestamp>,
) -> Result<Option<Claim>, OutboxError> {
    let free: Vec<&str> = CONSENT_TEMPLATES
        .iter()
        .chain(&ANY_HOUR_TEMPLATES)
        .copied()
        .collect();
    let row = sqlx::query!(
        "UPDATE messaging.outbox o SET status = 'sending', attempts = attempts + 1, \
         sending_since = COALESCE($3, now()) \
         WHERE o.id = $1 AND o.status = 'queued' AND NOT o.recovery_hold AND o.recipient_kind = $2 \
         AND (o.not_before IS NULL OR o.not_before <= COALESCE($3, now())) \
         AND NOT (o.recipient_kind = 'homeowner' AND o.template_id <> ALL($4::text[]) \
         AND EXISTS (SELECT 1 FROM messaging.outbox c WHERE c.recipient_id = o.recipient_id \
         AND c.recipient_kind = 'homeowner' AND c.id <> o.id AND c.template_id = ANY($5::text[]) \
         AND c.status IN ('queued', 'sending') AND c.created_at <= o.created_at)) \
         RETURNING o.template_id, o.recipient_id, o.subject_ids, o.body, o.attempts, \
         o.quiet_exempt_until IS NOT NULL AS \"exempt!\", NULLIF(o.quiet_exempt_until, 'infinity') AS deadline",
        id,
        kind,
        at.map(|t| t.to_sqlx()) as _,
        &free as &[&str],
        &CONSENT_TEMPLATES as &[&str]
    )
    .fetch_optional(&mut *db)
    .await;
    if let Some(row) = row.map_err(database_failure(OutboxError::Database))? {
        return Ok(Some(Claim {
            template_id: row.template_id,
            recipient: row.recipient_id,
            subject: row.subject_ids,
            body: row.body.ok_or(OutboxError::Database)?,
            exemption: QuietExempt::stored(row.exempt, row.deadline),
            attempt: row.attempts,
        }));
    }
    let stored = sqlx::query_scalar!(
        "SELECT recipient_kind FROM messaging.outbox WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    match stored {
        None => Err(OutboxError::NotFound),
        Some(stored) if stored != kind => Err(OutboxError::RecipientKind),
        Some(_) => Ok(None),
    }
}

/// The template IDs of `intake`'s consent texts (CON-031, CALL-022): the texts every other
/// homeowner text waits behind, queued right after the 911 text.
pub const CONSENT_TEMPLATES: [&str; 2] = ["consent", "consent_safety_call"];

/// Save the SID and clear the body only for the attempt that sent it (TXT-011).
/// A late reply must not overwrite an unknown outcome or a newer attempt.
pub(crate) async fn mark_sent(
    db: &mut PgConnection,
    (id, attempt): crate::send_cleanup::Key,
    sid: &str,
) -> Result<Timestamp, OutboxError> {
    sqlx::query_scalar!(
        "UPDATE messaging.outbox SET status = 'sent', provider_sid = $2, sent_at = now(), body = NULL \
         WHERE id = $1 AND status = 'sending' AND attempts = $3 RETURNING sent_at AS \"at!\"",
        id,
        sid,
        attempt
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?
    .map(|at| at.to_jiff())
    .ok_or(OutboxError::ReceiptConflict)
}

/// Release an unsent row for a safe retry after refusal or failed lookup (TXT-014).
pub(crate) async fn release(db: &mut PgConnection, id: Uuid) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET status = 'queued', sending_since = NULL \
         WHERE id = $1 AND status = 'sending'",
        id
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// Move a sending row to unknown and return its cleared body and language, or none if
/// no longer sending or newer than the cutoff (TXT-011, SEC-037).
pub(crate) async fn mark_unknown(
    db: &mut PgConnection,
    id: Uuid,
    stale_before: Option<Timestamp>,
) -> Result<Option<(FailedText, Option<String>)>, OutboxError> {
    let row = sqlx::query!(
        "WITH old AS (SELECT id, body FROM messaging.outbox WHERE id = $1 AND status = 'sending' \
         AND ($2::timestamptz IS NULL OR sending_since IS NULL OR sending_since < $2) FOR UPDATE) \
         UPDATE messaging.outbox o SET status = 'unknown', body = NULL FROM old \
         WHERE o.id = old.id RETURNING o.recipient_id, o.recipient_kind, o.template_id, \
         o.subject_ids, o.language, old.body AS \"body!\"",
        id,
        stale_before.map(|t| t.to_sqlx()) as _
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| {
        let text = FailedText {
            recipient: r.recipient_id,
            kind: r.recipient_kind,
            template_id: r.template_id,
            subject: r.subject_ids,
            body: r.body,
        };
        (text, r.language)
    }))
}

/// TXT-011, INT-004: puts safety text `id`, still `sending` (and claimed before `stale_before`, as
/// [`mark_unknown`] tests it) after its first try, back to `queued` with its body kept, due at
/// `again`, in one guarded statement; false when it is not such a row, which then settles as any.
pub(crate) async fn requeue_safety(
    db: &mut PgConnection,
    id: Uuid,
    stale_before: Option<Timestamp>,
    again: Timestamp,
) -> Result<bool, OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET status = 'queued', not_before = $3 \
         WHERE id = $1 AND status = 'sending' AND template_id = ANY($4::text[]) AND attempts < 2 \
         AND ($2::timestamptz IS NULL OR sending_since IS NULL OR sending_since < $2)",
        id,
        stale_before.map(|t| t.to_sqlx()) as _,
        again.to_sqlx() as _,
        &crate::safety_timing::SAFETY_TEMPLATES[..] as &[&str]
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(database_failure(OutboxError::Database))
}

/// Sets queued row `id`'s `not_before` to `until`: held by quiet hours or waiting for a retry
/// (QH-006, QH-008, TXT-014).
pub(crate) async fn hold(
    db: &mut PgConnection,
    id: Uuid,
    until: Timestamp,
) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET not_before = $2 WHERE id = $1 AND status = 'queued'",
        id,
        until.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// One row the sender may try now: its ID, template, queue time and language, whether its
/// QH-004 exemption still holds at the instant asked about, and whether it was queued for a
/// business phone (its `recipient` is then the phone's line ID).
pub(crate) struct Due {
    pub(crate) id: Uuid,
    pub(crate) business: bool,
    pub(crate) template_id: String,
    pub(crate) recipient: Uuid,
    pub(crate) queued_at: Timestamp,
    pub(crate) exempt: bool,
    pub(crate) language: Option<String>,
}

/// The queued rows whose `not_before` has passed at `now` (or is unset), at most `limit`, oldest
/// first (QH-006), rows queued at the same instant (one transaction) in a fixed order:
/// the 911 text, then the consent text, then the rest by ID (CON-001):
/// homeowner rows, and with `business` (the business line is open, TXT-035) business rows too;
/// while it is closed they wait untaken, so they
/// never fill the batch ahead of a homeowner row.
pub(crate) async fn due(
    db: &mut PgConnection,
    now: Timestamp,
    (limit, business): (i64, bool),
) -> Result<Vec<Due>, OutboxError> {
    let rows = sqlx::query!(
        "SELECT id, template_id, recipient_id, created_at, language, \
         recipient_kind = 'business' AS \"business!\", \
         COALESCE(quiet_exempt_until > $1, false) AS \"exempt!\" FROM messaging.outbox \
         WHERE status = 'queued' AND NOT recovery_hold AND (recipient_kind = 'homeowner' OR $3) \
         AND (not_before IS NULL OR not_before <= $1) \
         ORDER BY created_at, template_id NOT IN ('emergency_911', 'emergency_hurt'), template_id <> ALL($4::text[]), id \
         LIMIT $2",
        now.to_sqlx() as _,
        limit,
        business,
        &CONSENT_TEMPLATES as &[&str]
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| Due {
            id: r.id,
            business: r.business,
            template_id: r.template_id,
            recipient: r.recipient_id,
            queued_at: r.created_at.to_jiff(),
            exempt: r.exempt,
            language: r.language,
        })
        .collect())
}

/// Defer a failed step only while still due. A concurrent claim
/// or a newer hold takes precedence, including on a repeated write.
pub(crate) async fn hold_failed_if_due(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
    until: Timestamp,
) -> Result<bool, OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET not_before = $3 WHERE id = $1 AND status = 'queued' \
         AND (not_before IS NULL OR not_before <= $2)",
        id,
        now.to_sqlx() as _,
        until.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|result| result.rows_affected() == 1)
    .map_err(database_failure(OutboxError::Database))
}

/// QH-004, QH-008: whether queued row `id`'s stored exemption still holds at
/// `now`, read again for each row at its own send instant, so an exemption that ran out after the
/// batch was read never sends the row in quiet hours.
pub(crate) async fn still_exempt(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<bool, OutboxError> {
    sqlx::query_scalar!(
        "SELECT COALESCE(quiet_exempt_until > $2, false) AS \"exempt!\" \
         FROM messaging.outbox WHERE id = $1",
        id,
        now.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map(|e| e.unwrap_or(false))
    .map_err(database_failure(OutboxError::Database))
}

/// At most `limit` stale claims due for settlement. An unstamped claim
/// comes first. A failed settlement moves behind claims already waiting, even
/// if the next sweep runs after its hold expires. A send's own `not_before`
/// has already passed when it is claimed, so it cannot delay the first sweep.
pub(crate) async fn stale_sending(
    db: &mut PgConnection,
    (before, now): (Timestamp, Timestamp),
    limit: i64,
) -> Result<Vec<(Uuid, Option<Timestamp>)>, OutboxError> {
    let rows = sqlx::query!(
        "SELECT id, sending_since FROM messaging.outbox WHERE status = 'sending' \
         AND (sending_since IS NULL OR sending_since < $1) \
         AND (not_before IS NULL OR not_before <= $2) AND NOT EXISTS (SELECT 1 FROM messaging.send_cleanup p WHERE p.outbox_id = messaging.outbox.id AND p.attempt = messaging.outbox.attempts) \
         ORDER BY GREATEST(sending_since, not_before) NULLS FIRST, id LIMIT $3",
        before.to_sqlx() as _,
        now.to_sqlx() as _,
        limit
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| (r.id, r.sending_since.map(|t| t.to_jiff())))
        .collect())
}

/// TXT-011: after a settlement rolls back, defer only the original claim.
/// Never release it to the carrier or change the claim time used by replay.
pub(crate) async fn defer_settlement(
    db: &mut PgConnection,
    (id, since): (Uuid, Option<Timestamp>),
    until: Timestamp,
) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.outbox SET not_before = $3 \
         WHERE id = $1 AND status = 'sending' AND sending_since IS NOT DISTINCT FROM $2 \
         AND (not_before IS NULL OR not_before < $3)",
        id,
        since.map(|t| t.to_sqlx()) as _,
        until.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

mod suppression;
pub(crate) use suppression::{
    OptOutEvent, block, delete_sender, expire, expire_answered_rows, expire_job_rows, find_sender,
    homeowner_paused_at, insert_optout_event, lift_suppression, line_business, listing,
    outbox_target, put_sender, put_suppression,
};

mod email;

pub(crate) use email::{
    ClaimedEmail, LeasedEmail, back_off_email, cancel_admission, claim_email, drop_email,
    email_capacity, email_events_since, email_row, emails_sent_between, hold_email, insert_email,
    insert_email_event, latest_email_event, lease_emails, locked_email, mark_email_sent,
    mark_unsure, release_emails, release_producer,
};
pub use email::{EmailError, EmailLog};

/// Homeowner `contact`'s stored update channel, if she chose one (TXT-018).
pub(crate) async fn update_channel(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<String>, EmailError> {
    sqlx::query_scalar!(
        "SELECT channel FROM messaging.update_channel WHERE recipient_id = $1",
        contact
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

/// Stores homeowner `contact`'s update channel at `now` (TXT-018).
pub(crate) async fn put_update_channel(
    db: &mut PgConnection,
    contact: Uuid,
    channel: &str,
    now: Timestamp,
) -> Result<(), EmailError> {
    sqlx::query!(
        "INSERT INTO messaging.update_channel (recipient_id, channel, updated_at) \
         VALUES ($1, $2, $3) ON CONFLICT (recipient_id) \
         DO UPDATE SET channel = EXCLUDED.channel, updated_at = EXCLUDED.updated_at",
        contact,
        channel,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(EmailError::Database))
}

/// One text given up after its retries: who it was for and what it said (TXT-014).
pub(crate) struct FailedText {
    pub(crate) recipient: Uuid,
    pub(crate) kind: String,
    pub(crate) template_id: String,
    pub(crate) subject: Vec<Uuid>,
    pub(crate) body: String,
}

/// Counts outbox text `id`'s failed send at `now` unless its retries already ended; returns the
/// failures and the first failure (TXT-014). Only refusals count: the first is failure 1,
/// and each later one adds 1 only when the row was claimed again since the last counted one
/// (`counted_attempt`), so a repeat call for the same claim counts nothing twice, and claims that
/// ended in a rate limit or a held step count nothing.
pub(crate) async fn record_failure(
    db: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<Option<(i32, Timestamp)>, OutboxError> {
    let row = sqlx::query!(
        r#"WITH counted AS (
             INSERT INTO messaging.text_retry (outbox_id, failures, first_failed_at, counted_attempt)
             SELECT id, 1, $2, attempts FROM messaging.outbox
             WHERE id = $1 AND status IN ('queued', 'sending')
             ON CONFLICT (outbox_id) DO UPDATE SET failures = messaging.text_retry.failures + 1,
               counted_attempt = EXCLUDED.counted_attempt
             WHERE messaging.text_retry.outcome IS NULL
               AND EXCLUDED.counted_attempt > messaging.text_retry.counted_attempt
             RETURNING failures, first_failed_at)
           SELECT failures AS "failures!", first_failed_at AS "first_failed_at!" FROM counted
           UNION ALL
           SELECT r.failures, r.first_failed_at FROM messaging.text_retry r
           JOIN messaging.outbox o ON o.id = r.outbox_id
           WHERE r.outbox_id = $1 AND r.outcome IS NULL AND o.status IN ('queued', 'sending')
             AND NOT EXISTS (SELECT 1 FROM counted)"#,
        id,
        now.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| (r.failures, r.first_failed_at.to_jiff())))
}

/// Records when text `id`'s next retry is due (TXT-015).
pub(crate) async fn set_next_retry(
    db: &mut PgConnection,
    id: Uuid,
    at: Timestamp,
) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.text_retry SET next_at = $2 WHERE outbox_id = $1",
        id,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// Marks unsent text `id` failed and clears its body, returning what it was (TXT-014, SEC-037);
/// `None` when it was sent, blocked or already failed.
pub(crate) async fn fail_text(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<FailedText>, OutboxError> {
    let row = sqlx::query!(
        "WITH old AS (SELECT id, body FROM messaging.outbox \
         WHERE id = $1 AND status IN ('queued', 'sending') FOR UPDATE) \
         UPDATE messaging.outbox o SET status = 'failed', body = NULL FROM old WHERE o.id = old.id \
         RETURNING o.recipient_id, o.recipient_kind, o.template_id, o.subject_ids, \
         old.body AS \"body!\"",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(row.map(|r| FailedText {
        recipient: r.recipient_id,
        kind: r.recipient_kind,
        template_id: r.template_id,
        subject: r.subject_ids,
        body: r.body,
    }))
}

/// Lists failed important text `id` for the recipient's portal at `now` (TXT-014).
pub(crate) async fn insert_portal_notice(
    db: &mut PgConnection,
    id: Uuid,
    text: &FailedText,
    now: Timestamp,
) -> Result<(), OutboxError> {
    sqlx::query!(
        "INSERT INTO messaging.portal_notice (outbox_id, recipient_id, template_id, subject_ids, \
         created_at) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (outbox_id) DO NOTHING",
        id,
        text.recipient,
        text.template_id,
        &text.subject,
        now.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

/// Records how text `id`'s retries ended: `emailed`, `call_back` (due at `due`) or `failed`.
pub(crate) async fn end_retry(
    db: &mut PgConnection,
    id: Uuid,
    (outcome, due): (&str, Option<Timestamp>),
) -> Result<(), OutboxError> {
    sqlx::query!(
        "UPDATE messaging.text_retry SET outcome = $2, call_back_due = $3, next_at = NULL \
         WHERE outbox_id = $1",
        id,
        outcome,
        due.map(|t| t.to_sqlx()) as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(OutboxError::Database))
}

impl QuietExempt {
    /// SQL removes PostgreSQL infinity before timestamp decoding. A non-null
    /// exemption with no finite deadline is the permanent QH-004 case.
    fn stored(exempt: bool, deadline: Option<jiff_sqlx::Timestamp>) -> Self {
        match deadline {
            Some(at) => Self::Until(at.to_jiff()),
            None if exempt => Self::Always,
            None => Self::None,
        }
    }
}
