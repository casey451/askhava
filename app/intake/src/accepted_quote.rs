//! Emails the homeowner a copy of the quote they accepted, once the business confirms.
//!
//! The email goes only while the pick is still the job's paid or free one, and only if an email is
//! on file. Anything else ends the task and sends nothing, and a second run stores nothing new.
//! Requirements: JOB-006, PICK-042, PICK-054.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_core::api::{Claimed, HandlerError};
use laftly_jobs::api::job_number;
use laftly_messaging::api::{
    AcceptedQuoteFacts, AcceptedQuoteSender, Language, queue_accepted_quote,
};
use laftly_picks::api::accepted_pick;
use laftly_quotes::api::accepted_quote;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::job_texts::job_homeowner;

const FAILED: HandlerError = HandlerError("the accepted-quote email step failed");

/// The task's pick, job and business, parsed once.
fn parse(payload: &Value) -> Option<(Uuid, Uuid, Uuid)> {
    let id = |name: &str| payload[name].as_str().and_then(|v| Uuid::parse_str(v).ok());
    Some((id("pick")?, id("job")?, id("business")?))
}

/// PICK-042: the `picks.accepted_quote` handler. Stores one accepted-quote email in
/// her language when the pick is still `paid` or `free` and an email is on file; otherwise
/// nothing, and the task is done. `sender` is `None` until the footer postal setting exists:
/// nothing is sent then.
///
/// # Errors
/// A fixed sentence for a malformed payload, or when a read or the store fails (the queue tries
/// again); never a value.
pub async fn run_accepted_quote(
    pool: sqlx::PgPool,
    sender: Option<Arc<AcceptedQuoteSender>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    let (pick, job, business) =
        parse(&task.payload).ok_or(HandlerError("accepted-quote payload is malformed"))?;
    let Some(sender) = sender else {
        return Ok(());
    };
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let accepted = accepted_pick(&mut db, job).await.map_err(|_| FAILED)?;
    if accepted.is_none_or(|a| a.pick != pick || a.business != business) {
        return Ok(());
    }
    let Some(her) = job_homeowner(&mut db, job).await.map_err(|_| FAILED)? else {
        return Ok(());
    };
    send(
        &mut db,
        &sender,
        (pick, job, business),
        (her.contact, her.language),
    )
    .await
}

/// Reads the quote's words and the request number and stores the email (PICK-042).
async fn send(
    db: &mut PgConnection,
    sender: &AcceptedQuoteSender,
    (pick, job, business): (Uuid, Uuid, Uuid),
    to: (Uuid, Language),
) -> Result<(), HandlerError> {
    let quote = accepted_quote(db, (job, business))
        .await
        .map_err(|_| FAILED)?;
    let Some(quote) = quote else {
        return Ok(());
    };
    let job_number = job_number(db, job).await.map_err(|_| FAILED)?;
    let es = to.1 == Language::Es;
    let (amount, visit) = (quote.amount(es), quote.visit(es));
    let facts = AcceptedQuoteFacts {
        pick,
        job_number,
        number: quote.number,
        kind: quote.kind(es),
        amount: &amount,
        visit: visit.as_deref(),
        words: &quote.original,
    };
    queue_accepted_quote(db, sender, to, &facts, Timestamp::now())
        .await
        .map(|_| ())
        .map_err(|_| FAILED)
}
