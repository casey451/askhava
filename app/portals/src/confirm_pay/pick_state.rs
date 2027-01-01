//! Where the pick and its last payment attempt stand right now.
//!
//! The page and the press both ask here first. The script also reads it as JSON.
//! Never break: "Nothing was charged" is said only while no attempt can still succeed.
//! Requirements: CON-029, FEE-016, FEE-017, PICK-022.

use axum::http::HeaderMap;
use axum::http::header::ACCEPT;
use axum::response::{IntoResponse, Json, Response};
use jiff::Timestamp;
use laftly_intake::api::paused_by_homeowner;
use laftly_payments::api::{ChargeOutcome, end_intent_unless_charging};
use laftly_picks::api::{ConfirmedAs, cant_take_job, confirmed_as};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::access::Mine;
use super::press_reply::{PORTAL_LINK, PressReply, press_reply, said};
use super::wording::{CONFIRMED_LINE, NOT_CHARGED_LINE, PAUSED_LINE};
use super::{ConfirmFailure, database};

/// FEE-017, CON-029: in `tx`, the pick's job while it waits for Confirm (row locked) and whether
/// the homeowner paused it; `None` once it moved on.
pub(super) async fn waiting(
    tx: &mut PgConnection,
    mine: &Mine,
) -> Result<Option<(Uuid, bool)>, ConfirmFailure> {
    let job = cant_take_job(tx, mine.pick, mine.fee.business.0).await;
    let Some(job) = job.map_err(|_| ConfirmFailure::Pick)? else {
        return Ok(None);
    };
    let paused = paused_by_homeowner(tx, job)
        .await
        .map_err(|_| ConfirmFailure::Pick)?;
    Ok(Some((job, paused)))
}

/// Where the last attempt stands, with no new attempt. The caller rolls `tx` back:
/// `end_intent_unless_charging` locks the pick's PaymentIntent and re-reads its attempts, so
/// "Nothing was charged" is said only while no attempt can still succeed (FEE-016, CON-029). A pick
/// already confirmed with no fee says so (PICK-022).
pub(super) async fn attempt_state(
    tx: &mut PgConnection,
    pick: Uuid,
    at: (Option<(Uuid, bool)>, Timestamp),
) -> Result<PressReply, ConfirmFailure> {
    if at.0.is_none()
        && confirmed_as(tx, pick)
            .await
            .map_err(|_| ConfirmFailure::Pick)?
            == Some(ConfirmedAs::Free)
    {
        return Ok(said("ended", CONFIRMED_LINE, Some(PORTAL_LINK)));
    }
    let idle = end_intent_unless_charging(tx, pick, at.1).await;
    let fresh = Uuid::new_v4();
    Ok(match (idle.map_err(|_| ConfirmFailure::Pick)?, at.0) {
        (false, _) => press_reply(&ChargeOutcome::Pending, fresh, None),
        (true, Some((_, true))) => said("ended", PAUSED_LINE, None),
        (true, Some((_, false))) => PressReply {
            next_press: Some(fresh),
            ..said("declined", NOT_CHARGED_LINE, None)
        },
        (true, None) => press_reply(&ChargeOutcome::MovedOn, fresh, None),
    })
}

/// PICK-021, PICK-022: what the page says once the pick no longer waits: it is paid, it was
/// confirmed with no fee, or the last attempt's state. The caller rolls `tx` back.
pub(super) async fn moved_on_line(
    tx: &mut PgConnection,
    pick: Uuid,
    now: Timestamp,
) -> Result<&'static str, ConfirmFailure> {
    let reply = match confirmed_as(tx, pick)
        .await
        .map_err(|_| ConfirmFailure::Pick)?
    {
        Some(ConfirmedAs::Paid) => press_reply(&ChargeOutcome::AlreadyPaid, Uuid::nil(), None),
        _ => attempt_state(tx, pick, (None, now)).await?,
    };
    Ok(reply.message)
}

/// The attempt's state in the press reply's shape, never a client secret; every write
/// of the read is rolled back.
pub(super) async fn state_json(
    pool: &PgPool,
    mine: &Mine,
    now: Timestamp,
) -> Result<Response, ConfirmFailure> {
    let mut tx = pool.begin().await.map_err(database())?;
    let at = waiting(&mut tx, mine).await?;
    let reply = attempt_state(&mut tx, mine.pick, (at, now)).await?;
    tx.rollback().await.map_err(database())?;
    Ok(Json(reply).into_response())
}

/// Whether the request asks for the attempt's state as JSON.
pub(super) fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("application/json"))
}
