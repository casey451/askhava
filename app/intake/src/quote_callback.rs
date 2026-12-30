//! Check an unreachable text request at intake, card approval and first quote (INT-023, CON-016, QH-003).
//! Only raise an internal alert. The task never sends a message or starts a call.
use crate::handlers::{CALL_BACK_DAYS, queue_call_back};
use crate::models::{self, IntakeError};
use jiff::Timestamp;
use laftly_messaging::api::{homeowner_has_email, outside_text_area};
use laftly_privacy::api::Vault;
use sqlx::{PgConnection, types::Uuid};

/// Called only after the request passes its consent gate and fails the area check.
/// Recheck suppression after the email lookup. Never infer consent from a missing address.
pub(crate) async fn check(
    db: &mut PgConnection,
    vault: &Vault,
    (conversation, contact): (Uuid, Uuid),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let Some(request) = models::conversation(db, conversation).await? else {
        return Ok(());
    };
    if request.closed_at.is_some()
        || homeowner_has_email(db, vault, contact)
            .await
            .map_err(|_| IntakeError::Outbox)?
        || !outside_text_area(db, vault, contact, now)
            .await
            .map_err(|_| IntakeError::Outbox)?
    {
        return Ok(());
    }
    queue_call_back(db, conversation, request.opened_at, CALL_BACK_DAYS).await?;
    Ok(())
}

/// Record a timing answer and promote an open call-back in the same transaction.
/// Serialize with the first alert so either that alert reads this answer or we promote it.
pub(crate) async fn timing(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    answer: (&str, &str),
    at: Timestamp,
) -> Result<(), IntakeError> {
    models::insert_answer(db, ids, answer, at).await?;
    if !matches!(
        answer,
        ("how_soon", "today") | ("emergency_choice", "emergency")
    ) {
        return Ok(());
    }
    promote(db, ids.0, at).await
}

/// Emergency matches before the timing answer count too. Beep questions take a separate path.
pub(crate) async fn hazard(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    matched: &str,
    hold: Option<(Timestamp, models::Warned)>,
    at: Timestamp,
) -> Result<(), IntakeError> {
    models::insert_event(db, ids, matched, hold, at).await?;
    promote(db, ids.0, at).await
}

/// The initial check also locks the conversation. Never take the homeowner lock after it.
async fn promote(db: &mut PgConnection, id: Uuid, at: Timestamp) -> Result<(), IntakeError> {
    use crate::handlers::{CALL_BACK_QUESTION, request_urgent};
    if !models::lock_conversation(db, id).await? {
        return Ok(());
    }
    if models::latest_answer(db, id, CALL_BACK_QUESTION)
        .await?
        .as_deref()
        == Some("regular")
        && request_urgent(db, id).await?
        && laftly_ops::api::promote_call_back(db, id)
            .await
            .map_err(|_| IntakeError::Alert)?
    {
        models::insert_plain(db, id, (CALL_BACK_QUESTION, "urgent"), at).await?;
    }
    Ok(())
}

/// INT-023: check reachability after the first inbound text commits.
pub const CALLBACK_CHECK_KIND: &str = "intake.check_callback";

/// Only a newly opened SMS request outside the known area table needs this check.
/// Store the request ID in the inbound transaction. No phone or message leaves that transaction.
///
/// # Errors
/// [`IntakeError::Database`] if the task cannot be queued.
pub async fn schedule_callback_check(
    db: &mut PgConnection,
    reply: &crate::replies::Reply,
    phone: &str,
    now: Timestamp,
) -> Result<(), IntakeError> {
    use laftly_core::api::{NewTask, enqueue};
    use laftly_messaging::api::{AreaCodes, QuietHoursError};
    let crate::replies::Reply::Handled(handled) = reply else {
        return Ok(());
    };
    let Some(request) = handled.conversation else {
        return Ok(());
    };
    let Ok(phone) = laftly_privacy::api::normalize_phone(phone) else {
        return Ok(());
    };
    let table = AreaCodes::embedded().map_err(|_| IntakeError::Template)?;
    if matches!(
        table.zones_for(&phone),
        Err(QuietHoursError::UnknownAreaCode)
    ) {
        let mut task = NewTask::new(
            CALLBACK_CHECK_KIND,
            serde_json::json!({"request":request}),
            now,
        );
        task.dedupe_key = Some(format!("{CALLBACK_CHECK_KIND}.{request}"));
        enqueue(db, &task)
            .await
            .map_err(|_| IntakeError::Database)?;
    }
    Ok(())
}

/// Recheck the open request, its own consent, email and current suppression after commit.
/// Only the worker can read the vault outside the inbound transaction.
///
/// # Errors
/// A malformed payload or an unreadable input fails the task for the worker to retry.
pub async fn run_callback_check(
    pool: sqlx::PgPool,
    keys: std::sync::Arc<crate::job_texts::JobTextKeys>,
    task: laftly_core::api::Claimed,
    now: Timestamp,
) -> Result<(), laftly_core::api::HandlerError> {
    use laftly_core::api::HandlerError;
    const FAILED: HandlerError = HandlerError("request reachability check failed");
    let id = task.payload["request"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(HandlerError("invalid request for reachability check"))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    if !crate::service::may_text_request(&mut db, id)
        .await
        .map_err(|_| FAILED)?
    {
        return Ok(());
    }
    let Some((contact, _)) = models::recipient(&mut db, id).await.map_err(|_| FAILED)? else {
        return Ok(());
    };
    check(&mut db, &keys.vault, (id, contact), now)
        .await
        .map_err(|_| FAILED)
}
