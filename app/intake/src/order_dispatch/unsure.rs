//! Asks what the job is when the job type is still unsure, and records it as demand if no one can.
//!
//! Requirements: INT-019, INT-040, OPS-041, WORD-028.

use jiff::Timestamp;
use laftly_core::api::{NewTask, enqueue as enqueue_task};
use laftly_jobs::api::job_number;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_messaging::api::render;

use laftly_quotes::api::Coverage;

use crate::matching::{Reading, candidates, keyword_reading};
use crate::models::{self, IntakeError};
use crate::photos::picture_request;
use crate::routing::{NOT_COVERED_KIND, Outcome, Request, Routing, route};
use crate::service::TextIn;

use super::coverage::count;
use super::sinks::Seam;
use super::{JOB_UNSURE, Pair, WAITING, demand_month_count};

/// Only a pending clarification treats a marked carrier picture as photo-only.
/// Page turns and captions answering other order questions keep their normal path.
pub(crate) async fn clarification_picture<S: Seam>(
    tx: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    if S::PAGE {
        return Ok(false);
    }
    Ok(picture_request(tx, msg.inbox_id)
        .await?
        .is_some_and(|(owner, _)| owner == id))
}

/// INT-019: only a named own-trade job type answers a pending clarification.
pub(super) fn clarify(trade: &str, words: &str) -> Option<Vec<Pair>> {
    let read = Reading {
        trade,
        job_type: None,
    };
    let mut pairs = candidates(trade, [read, read], &keyword_reading(words)).job_types;
    let placeholder = format!("{trade}_other");
    if !pairs.iter().any(|(t, j)| t == trade && j != &placeholder) {
        return None;
    }
    pairs.retain(|(t, j)| t != trade || j != &placeholder);
    Some(pairs)
}

pub(super) async fn mark_unsure(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let question = format!("fit_unsure.{trade}");
    if models::latest_answer(tx, id, &question).await?.as_deref() != Some("not_certain") {
        models::insert_plain(tx, id, (&question, "not_certain"), at).await?;
    }
    Ok(())
}

pub(crate) async fn waits(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer(tx, id, &format!("{JOB_UNSURE}.{trade}"))
            .await?
            .as_deref()
            == Some(WAITING),
    )
}

pub(super) async fn settle_wait(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if waits(tx, id, trade).await? {
        models::insert_plain(tx, id, (&format!("{JOB_UNSURE}.{trade}"), "resolved"), at).await?;
    }
    Ok(())
}

/// A partial eligible pool, not a total refusal, triggers INT-040.
pub(super) async fn coverage_waits(
    tx: &mut PgConnection,
    routing: &Routing<'_>,
    req: &Request<'_>,
    pairs: &[Pair],
    reached: (&str, Option<&str>),
    coverage: &Coverage,
) -> Result<bool, IntakeError> {
    if !matches!(route(req), Outcome::Continue)
        || !matches!(coverage, Coverage::NotCovered)
        || models::latest_answer(
            tx,
            routing.conversation,
            &format!("fit_unsure.{}", req.trade),
        )
        .await?
        .as_deref()
            != Some("not_certain")
    {
        return Ok(false);
    }
    for pair in pairs.iter().filter(|(t, _)| t == req.trade) {
        let job_types = [pair.1.as_str()];
        let single = Request {
            job_types: &job_types,
            ..*req
        };
        if matches!(route(&single), Outcome::Continue)
            && matches!(count(tx, reached, req.trade, std::slice::from_ref(pair)).await?, Coverage::Send(n) if n > 0)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// INT-040, WORD-028: send via the same guarded text or bound-page transport.
pub(super) async fn unsure_reply<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    routing: &Routing<'_>,
    req: &Request<'_>,
    job: Uuid,
) -> Result<Vec<S::Out>, IntakeError> {
    let id = routing.conversation;
    let at = routing.msg.received_at;
    if !waits(tx, id, req.trade).await? {
        models::insert_plain(
            tx,
            id,
            (&format!("{JOB_UNSURE}.{}", req.trade), WAITING),
            at,
        )
        .await?;
    }
    unsure_demand(tx, routing, req, job).await?;
    let body = render(
        JOB_UNSURE,
        routing.language,
        routing.spanish_on,
        &[("trade", routing.label)],
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    Ok(vec![
        sink.body(tx, (routing.msg, id), JOB_UNSURE, &body).await?,
    ])
}

/// OPS-041: one durable recruiting-demand row and notice per request/trade, no homeowner details.
async fn unsure_demand(
    tx: &mut PgConnection,
    routing: &Routing<'_>,
    req: &Request<'_>,
    job: Uuid,
) -> Result<(), IntakeError> {
    let id = routing.conversation;
    let at = routing.msg.received_at;
    let key = format!("{NOT_COVERED_KIND}.{id}.{}", req.trade);
    let marker = format!("unsure_demand.{}", req.trade);
    if models::latest_answer(tx, id, &marker).await?.is_some() {
        return Ok(());
    }
    models::insert_plain(tx, id, (&marker, "logged"), at).await?;
    models::insert_demand(tx, id, (req.town, req.trade, None), at).await?;
    let number = job_number(tx, job).await.map_err(|_| IntakeError::Job)?;
    let payload = json!({"conversation": id, "trade": req.trade, "label": routing.label,
        "town": req.town, "number": number, "month_count": demand_month_count(tx, at).await?});
    let mut task = NewTask::new(NOT_COVERED_KIND, payload, at);
    task.dedupe_key = Some(key);
    enqueue_task(tx, &task)
        .await
        .map(drop)
        .map_err(|_| IntakeError::Database)
}
