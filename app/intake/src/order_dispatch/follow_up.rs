//! A description sent after the card: more about the same job, or a new one.
//!
//! Requirements: INT-010, INT-022, INT-032, INT-043, PRIV-008, PRIV-028.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_jobs::api::current;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::matching::{KeywordReading, Reading, candidates, keyword_reading};
use crate::models::{self, IntakeError};
use crate::order::keep_words;
use crate::rules::{JOIN_SHARE_PERCENT, JOIN_WINDOW, Settings, follow_up_joins, opens_job};
use crate::service::{Queued, TextIn};
use crate::trade_opinion::{self};

use super::cards::{card_question, card_sent};
use super::coverage::tell;
use super::sinks::TextSink;
use super::{Place, kept_words, open_again, open_job};

/// INT-010, INT-043: do not interpret a reply as a follow-up while any linked job
/// still needs its card approved. Final jobs do not keep a question open.
async fn cards_finished(tx: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    for job in models::request_jobs(tx, conversation).await? {
        let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
        if card_sent(state.as_deref()) {
            continue;
        }
        if !current(tx, job)
            .await
            .map_err(|_| IntakeError::Job)?
            .status
            .is_final()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// INT-010, INT-022: the newest job of this request that is not final, its trade and
/// the last prior message. The current inbox row is already in `heard`, so it must not start
/// its own window; a final job (not covered, cancelled, closed early) is never joined.
async fn prior_job(
    tx: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
) -> Result<Option<(Uuid, String, Timestamp)>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT a.choice AS "job!", split_part(a.question_id, '.', 2) AS "trade!",
           GREATEST(a.answered_at, COALESCE((SELECT max(h.answered_at)
             FROM intake.intake_answer h WHERE h.conversation_id = a.conversation_id
             AND h.question_id = 'heard' AND h.inbox_id <> $2), a.answered_at)) AS "last!"
           FROM intake.intake_answer a WHERE a.conversation_id = $1
             AND a.question_id LIKE 'job.%' AND a.choice IS NOT NULL
           ORDER BY a.answered_at DESC, a.id DESC"#,
        conversation,
        inbox
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    for row in rows {
        let Ok(job) = Uuid::parse_str(&row.job) else {
            continue;
        };
        let status = current(tx, job).await.map_err(|_| IntakeError::Job)?.status;
        if !status.is_final() {
            return Ok(Some((job, row.trade, row.last.to_jiff())));
        }
    }
    Ok(None)
}

/// INT-010, INT-022, INT-043: decide only clear descriptive follow-ups after the card,
/// using the current text's keyword reading, never an AI or the earlier trade reading.
pub(super) async fn follow_up(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let (msg, conversation) = request;
    let words = msg.inbound.words;
    let marker = format!("follow_up.{}", msg.inbox_id.simple());
    if models::latest_answer(tx, conversation, &marker)
        .await?
        .is_some()
    {
        return Ok(Some(Vec::new()));
    }
    if !place.told || !opens_job(words, false) || !cards_finished(tx, conversation).await? {
        return Ok(None);
    }
    let prior = prior_job(tx, (conversation, msg.inbox_id)).await?;
    let reading = keyword_reading(words);
    let result = follow_up_action(tx, secret, request, place, prior, settings, &reading).await?;
    let Some((target, texts)) = result else {
        return Ok(None);
    };
    record_follow_up(tx, request, (&marker, target), &reading).await?;
    Ok(Some(texts))
}

/// INT-010: retain words on the request's open job or, with none open or no join, open a job.
async fn follow_up_action(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    prior: Option<(Uuid, String, Timestamp)>,
    settings: Settings,
    reading: &KeywordReading,
) -> Result<Option<(Uuid, Vec<Queued>)>, IntakeError> {
    let (msg, conversation) = request;
    if let Some((job, trade, last)) = prior
        && joins_prior_job(tx, request, job, (&trade, last), reading).await?
    {
        keep_words(
            tx,
            (conversation, job),
            msg.inbox_id,
            (msg.inbound.words, msg.received_at),
        )
        .await?;
        return Ok(Some((job, Vec::new())));
    }
    let Some(&trade) = reading.trades.first() else {
        return Ok(None);
    };
    open_follow_up(tx, secret, request, (place, trade, reading), settings)
        .await
        .map(Some)
}

/// INT-010: compare the current reading with the stored job description. A job the trade
/// question moved also counts as the trade her words read as before.
async fn joins_prior_job(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    job: Uuid,
    (trade, last): (&str, Timestamp),
    reading: &KeywordReading,
) -> Result<bool, IntakeError> {
    let description = kept_words(tx, job).await?;
    let was = trade_opinion::was_read_as(tx, conversation, trade).await?;
    let same_trade = reading
        .trades
        .iter()
        .any(|t| *t == trade || Some(*t) == was.as_deref());
    Ok(follow_up_joins(
        last,
        msg.received_at,
        JOIN_WINDOW,
        same_trade,
        msg.inbound.words,
        &description,
        JOIN_SHARE_PERCENT,
    ))
}

/// INT-010, PRIV-028: retain codes and the target ID, not raw homeowner text.
async fn record_follow_up(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (marker, target): (&str, Uuid),
    reading: &KeywordReading,
) -> Result<(), IntakeError> {
    for code in &reading.trades {
        models::insert_answer(
            tx,
            (conversation, msg.inbox_id),
            ("follow_up_trade", code),
            msg.received_at,
        )
        .await?;
    }
    models::insert_plain(
        tx,
        conversation,
        (marker, &target.simple().to_string()),
        msg.received_at,
    )
    .await?;
    Ok(())
}

/// INT-010, INT-032, PRIV-008: open a separate job via the walker's own link path and
/// retain the scrubbed describing text on that job; count only its keyword candidates.
async fn open_follow_up(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (place, trade, reading): (&Place, &str, &KeywordReading),
    settings: Settings,
) -> Result<(Uuid, Vec<Queued>), IntakeError> {
    let at = msg.received_at;
    let job = open_job(
        tx,
        (place.homeowner, conversation),
        (trade, None),
        (false, at),
    )
    .await?;
    keep_words(
        tx,
        (conversation, job),
        msg.inbox_id,
        (msg.inbound.words, at),
    )
    .await?;
    let read = Reading {
        trade,
        job_type: None,
    };
    let pairs = candidates(trade, [read, read], reading).job_types;
    let words = kept_words(tx, job).await?;
    let mut texts = Vec::new();
    if let Some(town) = place.town.as_deref() {
        let reached = ((town, place.zip.as_deref()), settings, false);
        let told = (trade, job, (words.as_str(), &pairs[..]));
        texts.extend(tell(tx, &TextSink(secret), (msg, conversation), told, reached).await?);
    }
    if texts.iter().any(|q| {
        matches!(
            q.template,
            crate::routing::COUNT_ONE_TEMPLATE | crate::routing::COUNT_MANY_TEMPLATE
        )
    }) {
        texts.extend(open_again(tx, secret, (msg, conversation), settings).await?);
    }
    Ok((job, texts))
}
