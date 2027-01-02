//! Settles uncertain deliveries and sends the email fallback.
//! Requirements: INT-023, JOB-006, TXT-011, TXT-014, TXT-015.

use super::*;

/// INT-023, TXT-015: how soon the homeowner with vault contact `contact` needs her
/// call-back, from the sender's [`UrgencySource`]; with none, no rush.
pub(super) async fn urgency<C, G, P>(
    db: &mut PgConnection,
    s: &OutboxSender<C, G, P>,
    contact: Uuid,
    now: Timestamp,
) -> Result<Urgency, OutboxError> {
    match &s.urgency {
        Some(source) => source.urgency(db, contact, now).await,
        None => Ok(Urgency::NoRush),
    }
}

/// TXT-011, TXT-014: a row the carrier's rate limit refused (nothing was sent) is held with
/// no counted failure, so rate limits never give a text up. The hold comes from the row's current
/// one: [`RATE_HOLD`] past the time from its queueing to that hold's end, at most
/// [`RATE_HOLD_MAX`]; a row tried as soon as it is due thus waits 1, 2, 4, 8, then 15 minutes.
pub(crate) async fn rate_limited(
    db: &mut PgConnection,
    row: &Due,
    now: Timestamp,
) -> Result<(), OutboxError> {
    let held = sqlx::query_scalar!(
        "SELECT not_before FROM messaging.outbox WHERE id = $1",
        row.id
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(dberr(OutboxError::Database))?
    .flatten()
    .map(|t| t.to_jiff());
    models::hold(db, row.id, now + rate_hold(row.queued_at, held)).await
}

/// The next rate-limit hold of a row queued at `queued_at` whose current hold ends at `held`.
fn rate_hold(queued_at: Timestamp, held: Option<Timestamp>) -> SignedDuration {
    let waited = held.map_or(SignedDuration::ZERO, |until| {
        until.duration_since(queued_at)
    });
    (waited.max(SignedDuration::ZERO) + RATE_HOLD).min(RATE_HOLD_MAX)
}

/// How long a refused row with no postal line to give it up waits before it is tried again.
pub(crate) const RETRY_LAST: SignedDuration = SignedDuration::from_mins(30);

/// The email recipient of a homeowner's text copy, in the row's language (English when unknown).
pub(super) fn email_to(id: Uuid, language: Option<&str>) -> Recipient<'static> {
    Recipient {
        id,
        audience: Audience::Homeowner,
        language: if language == Some("es") {
            Language::Es
        } else {
            Language::En
        },
        manage_url: MANAGE_URL.as_str(),
    }
}

// JOB-006: startup and repair use the same minute key as a successor.
pub(super) fn send_task(run_at: Timestamp) -> NewTask {
    let mut task = NewTask::new(SEND_DUE_KIND, json!({}), run_at);
    task.dedupe_key = Some(format!("{SEND_DUE_KIND}:{}", run_at.as_second() / 60));
    task
}

/// JOB-006: seed only a missing SMS chain. A pending retry,
/// lease or future successor already covers it. A dead or completed
/// minute keeps its key, so the next minute can start a fresh chain.
///
/// # Errors
/// [`TaskError::Db`] when the schedule cannot be checked or seeded.
pub async fn ensure_send_due(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    laftly_core::api::enqueue_if_idle(db, &send_task(now)).await
}

/// TXT-014: check the audience before any homeowner vault read.
/// A failed read leaves the address unresolved. Queue the same copy as for
/// an address on file so the email drain can retry the lookup.
async fn copy_recipient(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
) -> Result<Option<Uuid>, OutboxError> {
    let contact = sqlx::query_scalar!(
        "SELECT recipient_id FROM messaging.outbox WHERE id = $1 AND status = 'sending'
         AND recipient_kind = 'homeowner' AND template_id = ANY($2::text[])",
        id,
        &IMPORTANT_TEMPLATES[..] as _
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(dberr(OutboxError::Database))?;
    let Some(recipient) = contact else {
        return Ok(None);
    };
    match homeowner_email(db, vault, recipient).await {
        Ok(Some(_)) | Err(EmailError::AddressUnread) => Ok(Some(recipient)),
        Ok(None) | Err(EmailError::NoAddress) => Ok(None),
        Err(_) => Err(OutboxError::Database),
    }
}

/// TXT-011, TXT-014: settle an unknown outcome, clear the body,
/// record the portal notice, queue any email copy and raise one Normal alert
/// in one transaction. The vault read must precede that transaction. A safety text's first
/// unknown outcome instead keeps its body and goes once more ([`resend_safety`]).
pub(super) async fn settle_unknown<C, G, P>(
    db: &mut PgConnection,
    s: &OutboxSender<C, G, P>,
    (id, stale_before): (Uuid, Option<Timestamp>),
    now: Timestamp,
) -> Result<(), OutboxError> {
    let copy = if s.postal.is_some() {
        copy_recipient(db, &s.vault, id).await?
    } else {
        None
    };
    let mut tx = db.begin().await.map_err(dberr(OutboxError::Database))?;
    if crate::send_cleanup::known(&mut tx, id).await? {
        return Ok(());
    }
    if resend_safety(&mut tx, (id, stale_before), now).await? {
        return tx.commit().await.map_err(dberr(OutboxError::Database));
    }
    let Some((text, language)) = models::mark_unknown(&mut tx, id, stale_before).await? else {
        return Ok(());
    };
    if IMPORTANT_TEMPLATES.contains(&text.template_id.as_str()) {
        models::insert_portal_notice(&mut tx, id, &text, now).await?;
    }
    if let (Some(recipient), Some(postal)) = (copy, &s.postal) {
        if text.kind != "homeowner" || text.recipient != recipient {
            return Err(OutboxError::RecipientKind);
        }
        let to = email_to(text.recipient, language.as_deref());
        copy_email(&mut tx, (&s.secret, postal), (id, &to, &text.body), now).await?;
    }
    let alert = NewAlert {
        kind: OUTCOME_UNKNOWN_ALERT,
        severity: Severity::Normal,
        subject: Some(("messaging.outbox", id)),
    };
    raise_alert(&mut tx, &alert)
        .await
        .map_err(|_| OutboxError::Database)?;
    tx.commit().await.map_err(dberr(OutboxError::Database))
}

/// TXT-014: queues the email copy `body` of unknown-outcome text `id` to `to`.
async fn copy_email(
    db: &mut PgConnection,
    keys: (&SecretString, &PostalAddress),
    (id, to, body): (Uuid, &Recipient<'_>, &str),
    now: Timestamp,
) -> Result<(), OutboxError> {
    let email = NewEmail {
        template_id: TEXT_FAILED_EMAIL,
        subject: &[id],
        class: EmailClass::Notice,
        notice: Notice::TextFailed(body),
    };
    queue_email(db, keys, to, &email, now)
        .await
        .map(|_| ())
        .map_err(|_| OutboxError::Database)
}

/// TXT-011, INT-004: how long a safety text with an unknown outcome waits before its one more try.
const SAFETY_RESEND_AFTER: SignedDuration = SignedDuration::from_mins(5);

/// TXT-011, TXT-024: the first unknown outcome of a safety text (the send itself, or a row left
/// `sending` past `stale_before`) keeps its body and puts it back in the queue for
/// [`SAFETY_RESEND_AFTER`], with no unknown-outcome alert yet, and raises the critical alert at
/// once. A double is accepted for these two templates only. False for every other row.
async fn resend_safety(
    db: &mut PgConnection,
    (id, stale_before): (Uuid, Option<Timestamp>),
    now: Timestamp,
) -> Result<bool, OutboxError> {
    if !models::requeue_safety(db, id, stale_before, now + SAFETY_RESEND_AFTER).await? {
        return Ok(false);
    }
    crate::safety_timing::alert_not_sent(db, id).await?;
    Ok(true)
}
