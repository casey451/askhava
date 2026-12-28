//! Handles CLOSE and questions after HELP in the verified chat, without sending a text.
//!
//! Requirements: CON-034, INT-002, INT-027, JOB-019 to JOB-023, OPS-036, TXT-034.

use super::{
    IntakeError, PageReply, PgConnection, SecretString, Settings, TextIn, Uuid, models, page_reply,
    render, request_language,
};
use crate::closing::{Closing, answer_close_for_page, still_waiting};
use crate::handlers::help_follow_up;
use crate::replies::{auto_answer_for_page, command, rescrubbed};
use crate::rules::{CloseReading, close_reading};
use laftly_messaging::api::{ANSWER_WINDOW, Keyword, Language, help_question, keyword};

// Web sessions have no carrier inbox or SMS outbox. Record only the stage and
// time in the request itself. Never let a page HELP change a later SMS turn.
const HELP: &str = "page_help";
const ANSWERED: &str = "page_help_answered";

async fn recent(
    db: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
    key: &str,
) -> Result<bool, IntakeError> {
    let at = msg.received_at;
    Ok(models::latest_answer_time(db, id, key)
        .await?
        .is_some_and(|t| t <= at && at.duration_since(t) <= ANSWER_WINDOW))
}

/// Avoid treating a clear command as a name. Leave the raw address path in
/// charge of actual address replies, even when the street names a help topic.
pub(super) async fn interrupts_address(
    db: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
    raw: &str,
) -> Result<bool, IntakeError> {
    let words = msg.inbound.words;
    if matches!(close_reading(words, &[]), CloseReading::Close(_)) {
        return Ok(true);
    }
    if crate::replies::reads_as_address(raw) {
        return Ok(false);
    }
    Ok(keyword(words).is_some()
        || matches!(close_reading(words, &[]), CloseReading::Intent)
        || (command(words) && still_waiting(db, id, msg.received_at).await?)
        || (help_question(words).is_some() && recent(db, (msg, id), HELP).await?))
}

/// A how-to-close question after HELP is a question. An explicit close or a
/// number answering "Close which?" always goes to the close handler first.
pub(super) async fn answer(
    db: &mut PgConnection,
    session: Uuid,
    (msg, id): (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    lines: &mut Vec<PageReply>,
) -> Result<bool, IntakeError> {
    let words = msg.inbound.words;
    let reading = close_reading(words, &[]);
    if reading != CloseReading::Other || still_waiting(db, id, msg.received_at).await? {
        let (closing, line) = answer_close_for_page(db, session, msg).await?;
        lines.extend(line);
        match closing {
            Closing::Nothing => {}
            Closing::Explained(_) => return Ok(matches!(reading, CloseReading::Close(_))),
            _ => return Ok(true),
        }
    }
    if let Some(Keyword::Help(lang)) = keyword(words) {
        models::insert_plain(db, id, (HELP, "asked"), msg.received_at).await?;
        lines.push(line(db, (id, session), "web_help", lang, true).await?);
        return Ok(true);
    }
    if command(words) {
        return Ok(false);
    }
    let answered = recent(db, (msg, id), ANSWERED).await?;
    if !answered && !recent(db, (msg, id), HELP).await? {
        return Ok(false);
    }
    let Some(secret) = secret else {
        return Err(IntakeError::UnknownRequest);
    };
    let on = settings.spanish_conversations_on;
    if !answered
        && let Some(asked) = help_question(words)
        && let Some(reply) =
            auto_answer_for_page(db, (secret, session), msg, (id, on), asked).await?
    {
        models::insert_plain(db, id, (ANSWERED, "yes"), msg.received_at).await?;
        lines.push(reply);
    } else {
        let pair = (msg.inbox_id, msg.contact);
        help_follow_up(db, pair, &rescrubbed(words), msg.received_at).await?;
        let lang = request_language(db, id).await?;
        lines.push(line(db, (id, session), "web_help_sent", lang, on).await?);
    }
    Ok(true)
}

async fn line(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    template: &'static str,
    lang: Language,
    on: bool,
) -> Result<PageReply, IntakeError> {
    let text = render(template, lang, on, &[]).map_err(|_| IntakeError::Template)?;
    page_reply(db, ids, (template, text.body)).await
}
