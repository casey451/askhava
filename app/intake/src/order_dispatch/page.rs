//! The walker's page path: the first description, each later step, an open question again.
//!
//! Requirements: INT-021, INT-032, INT-043, INT-049.

use laftly_core::api::database_failure;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::ai_turn;
use crate::handlers::PageReply;
use crate::models::{self, IntakeError};
use crate::rules::Settings;
use crate::service::{TextIn, request_language};
use crate::trade_opinion::{self};
use crate::zip_step::{ZIP_AGAIN_TEMPLATE, ZIP_QUESTION_TEMPLATE, zip_body};

use super::coverage::{trade_check, zip_answer};
use super::second_job::{offered_now, open_second_reply, secondary_answer};
use super::sinks::{PageSink, Seam, TimingSink};
use super::timing::{ask_step, timing_answer};
use super::trade_questions::open_question_again;
use super::{Place, answered_beep, ask_first_zip, locked, place, read_first};

/// INT-043: first verified page description; no SMS dispatch.
pub(crate) async fn first_for_page(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let place = locked(tx, r.1).await?.ok_or(IntakeError::UnknownRequest)?;
    read_first(tx, r, place.homeowner, false).await?;
    let replies = ask_first_zip(tx, &PageSink(session), r, settings).await?;
    crate::request_wait::schedule(tx, r.1).await?;
    Ok(replies)
}

/// INT-043: continue after coverage, or re-show an open question without hearing an answer.
pub(crate) async fn page_steps(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
    again: bool,
) -> Result<Vec<PageReply>, IntakeError> {
    let Some(place) = locked(tx, r.1).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe {
        return Ok(Vec::new());
    }
    let sink = PageSink(session);
    let again = again || answered_beep(tx, r).await?;
    if again {
        let mut replies = page_open_again(tx, &sink, r, &place, settings).await?;
        replies.extend(ask_once_told(tx, &sink, r, place.told, settings).await?);
        return Ok(replies);
    }
    if let Some(mut replies) = open_second_reply(tx, &sink, r, &place, settings).await? {
        let now = locked(tx, r.1).await?.ok_or(IntakeError::UnknownRequest)?;
        replies.extend(page_open_again(tx, &sink, r, &now, settings).await?);
        replies.extend(ask_once_told(tx, &sink, r, now.told, settings).await?);
        return Ok(replies);
    }
    if let Some(replies) = secondary_answer(tx, &sink, r, &place, settings).await? {
        return Ok(replies);
    }
    if place.told {
        return timing_answer(tx, &sink, r, &place, settings).await;
    }
    let mut replies = match (place.zip_asked, place.town.as_deref()) {
        (_, Some(town)) => {
            trade_check(
                tx,
                &sink,
                r,
                (&place, (town, place.zip.as_deref())),
                settings,
            )
            .await?
        }
        (false, None) => first_for_page(tx, session, r, settings).await?,
        (true, None) => zip_answer(tx, &sink, r, &place, settings).await?,
    };
    replies.extend(ask_once_told(tx, &sink, r, false, settings).await?);
    Ok(replies)
}

/// INT-043, INT-021: the open question for LIST and a retried post: [`page_steps`]
/// with `again` in a savepoint rolled back, so nothing is applied; nothing while the reading of her
/// description is still out. Once that hand-off is overdue (its process stopped) the step it left is
/// taken for good, on the AI-off path; a request already past that step only previews.
pub(crate) async fn page_preview(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if let Some(place) = place(tx, r.1).await?.filter(|p| p.town.is_some()) {
        let since = ai_turn::pending_since(tx, r.1).await?;
        let awaits = trade_opinion::awaits_reading(tx, r.1, &place).await?;
        if awaits && since.is_some_and(|since| ai_turn::overdue(since, r.0.received_at)) {
            return page_steps(tx, session, r, settings, true).await;
        }
        if awaits && !place.trades.is_empty() {
            return Ok(Vec::new());
        }
    }
    let mut point = tx
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let replies = page_steps(&mut point, session, r, settings, true).await;
    point
        .rollback()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    replies
}

/// INT-043, INT-032: asks the open step's question in the turn step 5 told the coverage: nothing
/// when it `was_told` before this turn, is not told yet, or this turn sent a SPLIT offer.
pub(super) async fn ask_once_told<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    was_told: bool,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    if was_told || offered_now(tx, request).await? {
        return Ok(Vec::new());
    }
    match locked(tx, request.1).await?.filter(|p| p.told) {
        Some(now) => ask_step(tx, sink, request, &now, settings).await,
        None => Ok(Vec::new()),
    }
}

/// Re-ask without treating the command or SAFE as an answer to an open question.
async fn page_open_again(
    tx: &mut PgConnection,
    sink: &PageSink,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if place.told {
        return ask_step(tx, sink, request, place, settings).await;
    }
    if place.town.is_some() {
        return open_question_again(tx, sink, request, place, settings).await;
    }
    Ok(vec![
        page_zip_again(tx, sink, request, settings, place.zip_asked).await?,
    ])
}

/// INT-049: re-show the open ZIP prompt without resetting its single re-ask.
async fn page_zip_again(
    tx: &mut PgConnection,
    sink: &PageSink,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    asked: bool,
) -> Result<PageReply, IntakeError> {
    if !asked {
        return sink.zip_question(tx, request, settings).await;
    }
    let latest = models::latest_answer(tx, request.1, "zip").await?;
    let template = if latest.as_deref() == Some("again") {
        ZIP_AGAIN_TEMPLATE
    } else {
        ZIP_QUESTION_TEMPLATE
    };
    let language = request_language(tx, request.1).await?;
    let body = zip_body(template, language, settings.spanish_conversations_on);
    sink.body(tx, request, template, &body).await
}
