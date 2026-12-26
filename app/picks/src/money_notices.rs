//! Sends the business its card-problem notice and its receipt.
//!
//! `payments` can't call `businesses` or `messaging`, so it raises events and this file
//! turns them into notices for the owner and "Confirm and billing" members.
//! [`run_card_fix_notice`] first asks whether the pick still needs a fix, so a pick paid or
//! ended since gets nothing. [`run_receipt_notice`] sends one receipt per pick that was
//! charged.
//!
//! Both are safe to run twice: each queued notice has a dedupe key. Payloads carry address
//! IDs, never addresses.
//!
//! Requirements: BIZ-019, BIZ-037, FEE-020, FEE-031, FEE-053, JOB-006.

// Why the notices start here: a decline or a bank approval in `payments` queues a task with IDs,
// the attempt number and whether the bank must approve. The recipients come from `businesses`, and
// `messaging` sends by the channels the business chose. A declined card and one waiting on the
// bank have different words, and both carry the Confirm link and the window's current end.
//
// The receipt event works the same way. Its charge is read back from `payments` first, and a pick
// that business was not charged for gets no receipt. The email then names the fee, the job number
// and "Laftly introduction service".

use jiff::Timestamp;
use laftly_businesses::api::{NoticePurpose, notice_addresses};
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue};
use laftly_jobs::api::job_number;
use laftly_messaging::api::RECEIPT_EMAIL_KIND;
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use laftly_payments::api::{CardFixWindow, IntentText, card_fix_window, receipt_for};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::types::Uuid;

/// The `core.task` kind through which `picks` asks `messaging` for a business notice.
pub const BUSINESS_NOTICE_KIND: &str = "messaging.business_notice";
/// The template of the FEE-020 notice for a declined card, in `app/messaging/templates/` (en, es).
pub const CARD_FIX_TEMPLATE: &str = "card_fix_notice";
/// The template of the FEE-020 notice for a card the bank must approve (3-D Secure, en, es).
pub const CARD_APPROVAL_TEMPLATE: &str = "card_approval_notice";

const DB_FAILED: HandlerError = HandlerError("money notice database statement failed");
/// The High alert raised when a charge's business has no money recipient for its receipt.
pub const RECEIPT_NO_RECIPIENT_ALERT: &str = "picks.receipt_no_recipient";

fn id(payload: &Value, name: &str) -> Result<Uuid, HandlerError> {
    payload[name]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(HandlerError("money event is missing an ID"))
}

/// The `payments.card_needs_fix` handler (FEE-020): while the pick still needs a fix,
/// queues the card-fix or card-approval notice to the business's money recipients, with the
/// window's deadline (1 business hour, or 60 clock minutes on an emergency job, PICK-044), none
/// while charges are paused; a pick paid or ended since gets nothing.
///
/// # Errors
/// A fixed sentence for a malformed event or a failed statement; the queue tries again.
pub async fn run_card_fix_notice(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    let (pick, business, job) = (
        id(&task.payload, "pick")?,
        id(&task.payload, "business")?,
        id(&task.payload, "job")?,
    );
    let try_no = task.payload["try"].as_i64().unwrap_or(0);
    let mut tx = pool.begin().await.map_err(|_| DB_FAILED)?;
    let fix_by = match card_fix_window(&mut tx, pick)
        .await
        .map_err(|_| DB_FAILED)?
    {
        CardFixWindow::Closed => return Ok(()),
        CardFixWindow::Running(due) => Some(due.as_second()),
        CardFixWindow::Stopped => None,
    };
    let to = notice_addresses(&mut tx, business, NoticePurpose::Money)
        .await
        .map_err(|_| DB_FAILED)?;
    let number = job_number(&mut tx, job).await.map_err(|_| DB_FAILED)?;
    let template = if task.payload["approval"].as_bool() == Some(true) {
        CARD_APPROVAL_TEMPLATE
    } else {
        CARD_FIX_TEMPLATE
    };
    let payload = json!({
        "template": template, "business": business, "pick": pick, "to": to,
        "values": {"job": number, "time": fix_by},
    });
    let mut notice = NewTask::new(BUSINESS_NOTICE_KIND, payload, Timestamp::now());
    notice.dedupe_key = Some(format!("{BUSINESS_NOTICE_KIND}.{template}.{pick}.{try_no}"));
    enqueue(&mut tx, &notice).await.map_err(|_| DB_FAILED)?;
    tx.commit().await.map_err(|_| DB_FAILED)
}

/// FEE-031: a charge whose business has no money recipient raises one High
/// [`RECEIPT_NO_RECIPIENT_ALERT`] about the pick and queues no email, so no receipt is lost quietly.
async fn no_recipient(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    pick: Uuid,
) -> Result<(), HandlerError> {
    let alert = NewAlert {
        kind: RECEIPT_NO_RECIPIENT_ALERT,
        severity: Severity::High,
        subject: Some(("pick", pick)),
    };
    raise_alert(&mut tx, &alert).await.map_err(|_| DB_FAILED)?;
    tx.commit().await.map_err(|_| DB_FAILED)
}

/// The `payments.receipt` handler (FEE-031, FEE-053): queues the receipt email of the
/// pick's one charge to the business's money recipients, once per pick; a pick with no charge for
/// that business gets nothing, and a business with no money recipient an alert.
///
/// # Errors
/// A fixed sentence for a malformed event or a failed statement; the queue tries again.
pub async fn run_receipt_notice(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    let (pick, business) = (id(&task.payload, "pick")?, id(&task.payload, "business")?);
    let mut tx = pool.begin().await.map_err(|_| DB_FAILED)?;
    let Some(charge) = receipt_for(&mut tx, pick, business)
        .await
        .map_err(|_| DB_FAILED)?
    else {
        return Ok(());
    };
    let to = notice_addresses(&mut tx, business, NoticePurpose::Money)
        .await
        .map_err(|_| DB_FAILED)?;
    if to.is_empty() {
        return no_recipient(tx, pick).await;
    }
    let number = job_number(&mut tx, charge.job)
        .await
        .map_err(|_| DB_FAILED)?;
    let line = IntentText::for_job(number)
        .map_err(|_| HandlerError("job number does not fit the charge description"))?
        .description();
    let payload = json!({
        "business": business, "pick": pick, "to": to,
        "values": {"job": number, "fee_cents": charge.fee_cents, "line": line},
    });
    let mut email = NewTask::new(RECEIPT_EMAIL_KIND, payload, Timestamp::now());
    email.dedupe_key = Some(format!("{RECEIPT_EMAIL_KIND}.{pick}"));
    enqueue(&mut tx, &email).await.map_err(|_| DB_FAILED)?;
    tx.commit().await.map_err(|_| DB_FAILED)
}
