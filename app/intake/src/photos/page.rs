//! Steps 9 and 10 on the web page: shows the open question and takes her answer.
//! Requirements: INT-044, INT-045, INT-027.
//!
//! The page uses the same stages as the texts but never sends one. A photo waiting for her answer
//! needs its own button press ([`page_photo_steps`]).

use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::{
    DESCRIBE_ASKED, DESCRIBED, LOOK_ASKED, LOOK_DONE, PHOTO_ASKED, PHOTO_DONE, PhotoJob, PhotoText,
    SKIP_WORDS, Stage, mark_stage, page_photo_body, photo_body, photo_queue, stage,
};
use crate::models::IntakeError;
use crate::service::TextIn;

/// INT-044, INT-045, INT-027: the page re-shows a question without changing its markers.
pub(crate) async fn reshow(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    about: &PhotoJob<'_>,
) -> Result<Vec<crate::handlers::PageReply>, IntakeError> {
    let (_, id) = request;
    let language = crate::service::request_language(db, id).await?;
    let now = stage(db, id, about).await?;
    let (template, body) = match now {
        Stage::Ask | Stage::Photos => page_photo_body(about, language),
        Stage::AskLook | Stage::Look => photo_body(PhotoText::LookAsk, language, about.spanish_on),
        Stage::AskDescribe | Stage::Describe => {
            photo_body(PhotoText::DescribeLook, language, about.spanish_on)
        }
        Stage::Done => {
            if !crate::conversation::name_address_open_for_request(db, id).await? {
                return Ok(Vec::new());
            }
            let template = crate::rules::NAME_ADDRESS_TEMPLATE;
            let body = laftly_messaging::api::render(template, language, about.spanish_on, &[])
                .map_err(|_| IntakeError::Template)?
                .body;
            (template, body)
        }
    };
    Ok(vec![
        crate::handlers::page_reply(db, (id, session), (template, body)).await?,
    ])
}

/// INT-044, INT-045: advance an open page question only for a nonblank answer.
async fn page_photo_answer(
    db: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
    about: &PhotoJob<'_>,
    now: Stage,
) -> Result<Stage, IntakeError> {
    let marker = match now {
        Stage::Photos if photo_queue(db, id, about.job).await?.0.is_none() => Some(PHOTO_DONE),
        Stage::Photos => None,
        Stage::Look => Some(LOOK_DONE),
        Stage::Describe => {
            let word = crate::rules::fold(msg.inbound.words.trim());
            if !SKIP_WORDS.contains(&word.as_str()) {
                crate::order::keep_words(
                    db,
                    (id, about.job),
                    msg.inbox_id,
                    (msg.inbound.words, msg.received_at),
                )
                .await?;
            }
            Some(DESCRIBED)
        }
        _ => None,
    };
    if let Some(marker) = marker {
        mark_stage(db, (id, about.job), marker, msg.received_at).await?;
        return stage(db, id, about).await;
    }
    Ok(now)
}

/// INT-044, INT-045: page asks and skips; a waiting preview requires its explicit photo-bound press.
pub(crate) async fn page_photo_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    hear: bool,
) -> Result<Vec<crate::handlers::PageReply>, IntakeError> {
    let (msg, id) = request;
    let mut now = stage(db, id, &about).await?;
    if hear && !msg.inbound.words.trim().is_empty() {
        now = page_photo_answer(db, request, &about, now).await?;
    }
    if now == Stage::Done && !crate::conversation::name_address_open_for_request(db, id).await? {
        return Ok(crate::order::ask_last_question_for_page(
            db,
            session,
            request,
            about.spanish_on,
        )
        .await?
        .into_iter()
        .collect());
    }
    let replies = reshow(db, session, request, &about).await?;
    let marker = match now {
        Stage::Ask => Some(PHOTO_ASKED),
        Stage::AskLook => Some(LOOK_ASKED),
        Stage::AskDescribe => Some(DESCRIBE_ASKED),
        _ => None,
    };
    if let Some(marker) = marker.filter(|_| !replies.is_empty()) {
        mark_stage(db, (id, about.job), marker, msg.received_at).await?;
    }
    Ok(replies)
}
