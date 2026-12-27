//! FEE-023 to FEE-026: check a cancelled job for a charge before a conversation.
//! The task keeps only the job ID and the time of cancellation. A later success
//! on an already cancelled job uses the same per-pick refund claim.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::PaymentsAdapter;
use laftly_calls::api::{call_log, job_line};
use laftly_core::api::{Claimed, HandlerError, NewTask, TaskError, database_failure, enqueue};
use laftly_payments::api::{
    CallRecord, CancelFacts, PickRefundState, RefundDecision, RefundTrigger, charged_at,
    decide_cancel, refund_state, request_refund,
};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::status::PickStatus;
use crate::unreachable_refund::call_record;
use crate::unreachable_steps::StepParts;

/// Check a cancelled job for a refundable charge.
pub const CANCEL_REFUND_KIND: &str = "picks.cancel_refund";
const FAILED: HandlerError = HandlerError("the cancellation refund could not be checked");
const MALFORMED: HandlerError = HandlerError("the cancellation task is malformed");

/// Queue the refund check in the transaction cancelling the job, once per job.
///
/// # Errors
/// [`TaskError`] when the queue write fails.
pub async fn queue_cancel_refund(
    db: &mut PgConnection,
    job: Uuid,
    at: Timestamp,
) -> Result<(), TaskError> {
    let payload = json!({"job": job, "cancelled_at": at.to_string()});
    let mut task = NewTask::new(CANCEL_REFUND_KIND, payload, at);
    task.dedupe_key = Some(format!("{CANCEL_REFUND_KIND}.{job}"));
    enqueue(db, &task).await.map(drop)
}

/// Read only the released pick's own line, including after the cancellation closed it.
async fn calls(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
    contact: Option<Uuid>,
) -> Result<Vec<CallRecord>, HandlerError> {
    let Some(contact) = contact else {
        return Ok(Vec::new());
    };
    let line = job_line(db, (job, business, contact))
        .await
        .map_err(|_| FAILED)?;
    let Some((line, _)) = line else {
        return Ok(Vec::new());
    };
    let log = call_log(db, line).await.map_err(|_| FAILED)?;
    Ok(log.iter().map(call_record).collect())
}

/// Decide using the call log in both directions and the original cancellation time.
/// Free picks and picks with no successful charge require no Stripe client.
///
/// # Errors
/// A fixed message on a malformed task, unavailable data or an unsent refund request.
pub async fn run_cancel_refund<P: PaymentsAdapter>(
    pool: PgPool,
    parts: Arc<StepParts<P>>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let job: Uuid = task.payload["job"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or(MALFORMED)?;
    let cancelled_at: Timestamp = task.payload["cancelled_at"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or(MALFORMED)?;
    let mut db = pool.acquire().await.map_err(database_failure(FAILED))?;
    let row = sqlx::query!(
        r#"SELECT p.id, p.business_id, r.contact_id AS "contact?"
             FROM picks.pick p LEFT JOIN picks.release r ON r.pick_id = p.id
            WHERE p.job_id = $1 AND p.status IN ($2, $3) AND p.ended_at IS NULL
            ORDER BY p.picked_at DESC LIMIT 1"#,
        job,
        PickStatus::Paid.code(),
        PickStatus::AwaitingConfirm.code(),
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(FAILED))?;
    let Some(row) = row else {
        return Ok(());
    };
    let Some(at) = charged_at(&mut db, row.id).await.map_err(|_| FAILED)? else {
        return Ok(());
    };
    let log = calls(&mut db, job, row.business_id, row.contact).await?;
    let state = refund_state(&mut db, row.id).await.map_err(|_| FAILED)?;
    drop(db);
    let facts = CancelFacts {
        cancelled_at,
        charged_at: Some(at),
        calls: &log,
        refunded_before: state == PickRefundState::Succeeded,
    };
    if let RefundDecision::Refund(reason) = decide_cancel(&facts) {
        let stripe = parts.stripe.as_ref().ok_or(FAILED)?;
        let trigger = (row.id, RefundTrigger::Rule(reason));
        request_refund(&pool, stripe, &parts.secret, trigger, now)
            .await
            .map_err(|_| FAILED)?;
    }
    Ok(())
}
