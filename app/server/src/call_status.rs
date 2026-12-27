//! Takes Twilio's reports on the second leg of a masked call: when it started and how it ended.
//!
//! A finished call becomes one row in the call log. When the business placed it, that row also
//! starts a check on whether the homeowner could be reached, which can lead to a refund. Twilio may
//! repeat a report or send it out of order, so the first one wins and the rest change nothing. Only
//! a delivery with a valid Twilio signature is read. A database failure is a 500, so Twilio sends
//! it again. Never log a number.
//! Requirements: CALL-007, CALL-008, FEE-022, PRIV-016, SEC-016, SEC-017, SEC-048, TXT-030.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use jiff::Timestamp;
use laftly_calls::api::{
    Caller, CallsError, HOMEOWNER_CALL_QUERY, call_start, call_start_confirmed, dialed_line,
    finished_call, line_parties, log_finished_call,
};
use laftly_core::api::database_failure;
use laftly_core::api::enqueue;
use laftly_picks::api::{Step, accepted_pick, step_task};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::inbound_text::Webhooks;
use crate::inbound_text::verified;
use crate::webhook_refusals::{self, RefusalLog};

/// Where Twilio posts the dialed leg's status callbacks: `calls`' `DIALED_STATUS_PATH`, written
/// out so the route-table scan reads it (TD-SEC-01).
pub const STATUS_PATH: &str = "/webhooks/twilio/voice/dialed-status";

/// The status-callback route over the shared Twilio webhook state, under the refusal layer that
/// records each signature refusal in `refusals` (SEC-016, SEC-048).
pub fn routes(h: Arc<Webhooks>, refusals: RefusalLog) -> Router {
    let router = Router::new().route(STATUS_PATH, post(status)).with_state(h);
    webhook_refusals::layer(router, refusals)
}

/// Which callback a delivery is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    /// The dialed leg was placed.
    Initiated,
    /// The dialed leg ended: completed, busy, no answer, failed or canceled.
    Final,
}

impl Event {
    /// The event a `CallStatus` names; `None` for one this route does not act on.
    fn parse(word: &str) -> Option<Self> {
        match word {
            "queued" | "initiated" => Some(Self::Initiated),
            "completed" | "busy" | "no-answer" | "failed" | "canceled" => Some(Self::Final),
            _ => None,
        }
    }
}

/// Why a callback was not applied; logged by variant only (PRIV-016).
#[derive(Debug)]
enum Failed {
    /// A `calls` step or the database failed.
    Calls,
    /// Reading the pick failed.
    Picks,
    /// Queuing the check failed.
    Queue,
}

impl From<CallsError> for Failed {
    fn from(_: CallsError) -> Self {
        Self::Calls
    }
}

/// One dialed-leg status callback (SEC-016, SEC-017).
async fn status(
    State(h): State<Arc<Webhooks>>,
    uri: Uri,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let hook = match verified(&h, &uri, &head, &body) {
        Ok(hook) => hook,
        Err(code) => return code.into_response(),
    };
    let hers = uri.query() == Some(HOMEOWNER_CALL_QUERY);
    let caller = if hers {
        Caller::Homeowner
    } else {
        Caller::Business
    };
    match apply(&h, caller, hook.params()).await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(e) => {
            tracing::error!(error = ?e, "twilio dialed-leg status step failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Whether `sid` is a Twilio call SID: `CA` and 32 letters or digits.
fn is_call_sid(sid: &str) -> bool {
    sid.strip_prefix("CA")
        .is_some_and(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Records the dialed leg on its start and, for a final event, logs the call as `caller`'s and
/// queues its check, all in one transaction; a callback naming no known line, no valid SIDs or an
/// event this route does not act on changes nothing (CALL-008, FEE-022, SEC-017).
async fn apply(h: &Webhooks, caller: Caller, params: &[(String, String)]) -> Result<(), Failed> {
    let get = |key: &str| {
        params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let (Some(sid), Some(parent)) = (get("CallSid"), get("ParentCallSid")) else {
        return Ok(());
    };
    let event = get("CallStatus").and_then(Event::parse);
    let Some(event) = event.filter(|_| is_call_sid(sid) && is_call_sid(parent)) else {
        return Ok(());
    };
    let mut db = h
        .pool
        .acquire()
        .await
        .map_err(database_failure(CallsError::Database))?;
    // Only a business's call dials her number, so only its line can be found from the leg's ends.
    let ends = match caller {
        Caller::Business => (get("From"), get("To")),
        Caller::Homeowner => (None, None),
    };
    let Some(line) = line_of(&mut db, h, parent, ends).await? else {
        tracing::warn!("twilio dialed-leg status names no known line; nothing was logged");
        return Ok(());
    };
    let now = h.clock.now();
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    call_start_confirmed(&mut tx, line, parent, sid, now).await?;
    if event == Event::Final {
        log_and_check(&mut tx, (line, caller), params, now).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(())
}

/// The line of the call with parent CallSid `parent`: the one its stored start names, else, when
/// that write was lost, the one `dialed_line` finds from the leg's `From` (the pool number) and
/// `To` (her number, used for the vault lookup only).
async fn line_of(
    db: &mut PgConnection,
    h: &Webhooks,
    parent: &str,
    (from, to): (Option<&str>, Option<&str>),
) -> Result<Option<Uuid>, CallsError> {
    if let Some((line, _)) = call_start(db, parent).await? {
        return Ok(Some(line));
    }
    let (Some(from), Some(to)) = (from, to) else {
        return Ok(None);
    };
    dialed_line(db, &h.vault, from, &SecretString::from(to.to_owned())).await
}

/// Logs the finished call once per CallSid as `caller`'s and, only when it was newly logged and the
/// business placed it, queues one `business_call` check for the job's paid or free pick of the
/// line's business (CALL-007, CALL-008, TXT-030).
async fn log_and_check(
    tx: &mut PgConnection,
    (line, caller): (Uuid, Caller),
    params: &[(String, String)],
    now: Timestamp,
) -> Result<(), Failed> {
    let Some(call) = finished_call(line, caller, params, now) else {
        return Ok(());
    };
    if !log_finished_call(tx, &call).await? || caller == Caller::Homeowner {
        return Ok(());
    }
    let Some((job, business)) = line_parties(tx, line).await? else {
        return Ok(());
    };
    let pick = accepted_pick(tx, job).await.map_err(|_| Failed::Picks)?;
    let Some(pick) = pick.filter(|p| p.business == business) else {
        return Ok(());
    };
    let task = step_task(pick.pick, Step::BusinessCall, now);
    enqueue(tx, &task).await.map_err(|_| Failed::Queue)?;
    Ok(())
}
