//! A request's second job: SPLIT, ALSO and TAMBIÉN, and what a reply to its questions does.
//!
//! Requirements: INT-027, INT-032.

use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::conversation::{ADDRESS_CONTACT, name_address_open};
use crate::matching::starts_second;
use crate::models::{self, IntakeError};
use crate::routing::is_split_reply;
use crate::rules::Settings;
use crate::service::{Queued, TextIn};

use super::cards::card_question;
use super::coverage::tell;
use super::pairs::{rebuilt, replace_pairs, stored_pairs};
use super::sinks::{Seam, TextSink};
use super::unsure::{clarification_picture, clarify, waits};
use super::{CARD_EDIT, CARD_SHOWN, HEARD, Place, SPLIT_OFFER, kept_words, open_again, open_job};

/// INT-032, INT-027: whether this reply's turn sent a SPLIT offer (its
/// [`SPLIT_OFFER`] marker carries this reply's time). Step 11 then waits for her next reply, so
/// a SPLIT or DIVIDIR answering the offer reaches [`second_job`], not the name-and-address answer.
pub(super) async fn offered_now(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND answered_at = $3) AS "offered!""#,
        conversation,
        SPLIT_OFFER,
        msg.received_at.to_sqlx() as _
    )
    .fetch_one(tx)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Earlier job's address and card questions have priority over a second job's wait.
pub(super) async fn secondary_answer<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (msg, id) = request;
    let (Some(first), Some(second), Some(town)) =
        (place.job, place.trades.get(1), place.town.as_deref())
    else {
        return Ok(None);
    };
    if !place.told || !place.job_trades.contains(second) || !waits(tx, id, second).await? {
        return Ok(None);
    }
    if models::latest_answer(tx, id, ADDRESS_CONTACT)
        .await?
        .is_none()
    {
        return Ok(None);
    }
    let state = models::latest_answer(tx, id, &card_question(first)).await?;
    if state
        .as_deref()
        .is_some_and(|s| s == CARD_EDIT || s.starts_with(CARD_SHOWN))
    {
        return Ok(None);
    }
    if state.is_none() && !models::release_state(tx, id).await?.emergency {
        return Ok(None);
    }
    if clarification_picture::<S>(tx, request).await? {
        return Ok(Some(Vec::new()));
    }
    let Some(pairs) = clarify(second, msg.inbound.words) else {
        return Ok(Some(Vec::new()));
    };
    let Some(job) = models::request_jobs(tx, id)
        .await?
        .into_iter()
        .find(|j| *j != first)
    else {
        return Ok(None);
    };
    replace_pairs(tx, id, second, &pairs, msg.received_at).await?;
    let words = kept_words(tx, job).await?;
    let reached = (town, place.zip.as_deref());
    let told = (second.as_str(), job, (words.as_str(), pairs.as_slice()));
    tell(tx, sink, request, told, (reached, settings, false))
        .await
        .map(Some)
}

/// Reads SPLIT or ALSO before the open step sees the reply (INT-032). `Some` with the texts queued
/// when it opened the second job, and the open question is then asked again; `None` otherwise.
///
/// SPLIT or DIVIDIR counts only as the first reply after a SPLIT offer. ALSO or TAMBIÉN counts
/// only when the first text named two trades and the second has no job yet, and never while the
/// name-and-address question is open. No words are kept.
pub(super) async fn second_job(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(mut texts) =
        open_second_reply(tx, &TextSink(secret), request, place, settings).await?
    else {
        return Ok(None);
    };
    texts.extend(open_again(tx, secret, request, settings).await?);
    Ok(Some(texts))
}

/// Shared ALSO/SPLIT transition; the caller re-asks its own transport's open question.
pub(super) async fn open_second_reply<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (msg, conversation) = request;
    let ids = (place.homeowner, conversation);
    let at = msg.received_at;
    let mut texts = Vec::new();
    if let Some(trade) = split_trade(tx, request, place, S::PAGE).await? {
        let property = models::latest_property(tx, place.homeowner).await?;
        let job = open_job(tx, ids, (&trade, property), (false, at)).await?;
        // A real split offer names a declared second trade. A legacy offer with no reading
        // only opens the job; it must not invent a coverage candidate set.
        if place.trades.contains(&trade) {
            texts.extend(
                tell_opened_second(tx, sink, request, place, (&trade, job), settings).await?,
            );
        }
    } else if let Some(trade) = also_trade(tx, msg, place).await? {
        let job = open_job(tx, ids, (trade, None), (false, at)).await?;
        texts.extend(tell_opened_second(tx, sink, request, place, (trade, job), settings).await?);
    } else {
        return Ok(None);
    }
    Ok(Some(texts))
}

/// A declared second job opened after coverage uses the same path for ALSO and SPLIT.
async fn tell_opened_second<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    (trade, job): (&str, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let Some(town) = place.town.as_deref().filter(|_| place.told) else {
        return Ok(Vec::new());
    };
    let words = match place.job {
        Some(first) => kept_words(tx, first).await?,
        None => String::new(),
    };
    let pairs = rebuilt(trade, &stored_pairs(tx, request.1, trade).await?).job_types;
    let told = (trade, job, (words.as_str(), &pairs[..]));
    let reached = ((town, place.zip.as_deref()), settings, false);
    tell(tx, sink, request, told, reached).await
}

/// INT-032: only the first reply on either channel can accept the offer.
/// A carrier reply has already written its own `heard` row. The page writes its marker
/// after dispatch. Strictly later timestamps exclude the turn that produced the offer.
async fn split_trade(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    page: bool,
) -> Result<Option<String>, IntakeError> {
    if !is_split_reply(msg.inbound.words) {
        return Ok(None);
    }
    let received = msg.received_at.to_sqlx();
    let offered = sqlx::query_scalar!(
        r#"SELECT o.choice AS "choice!" FROM intake.intake_answer o
           WHERE o.conversation_id = $1 AND o.question_id = $2 AND o.choice IS NOT NULL
             AND o.answered_at < $3
             AND ($5 OR EXISTS (SELECT 1 FROM intake.intake_answer h WHERE h.conversation_id = $1
               AND h.question_id = $4 AND h.inbox_id = $6 AND h.answered_at > o.answered_at))
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer h WHERE h.conversation_id = $1
               AND h.answered_at > o.answered_at
               AND (starts_with(h.question_id, 'page_turn.')
                 OR (h.question_id = $4 AND ($5 OR h.inbox_id IS DISTINCT FROM $6))))
           ORDER BY o.answered_at DESC, o.id DESC LIMIT 1"#,
        conversation,
        SPLIT_OFFER,
        received,
        HEARD,
        page,
        msg.inbox_id
    )
    .fetch_optional(tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(offered.filter(|t| !place.job_trades.contains(t)))
}

/// INT-032, INT-027: the second trade an ALSO or TAMBIÉN reply opens: the request's second
/// `trade_reading` trade when its first one has a job link and the second none, and the
/// name-and-address question is not open; else `None`.
async fn also_trade<'p>(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    place: &'p Place,
) -> Result<Option<&'p str>, IntakeError> {
    let linked = |t: &&String| place.job_trades.contains(t);
    let first_open = place.trades.first().is_some_and(|t| linked(&t));
    let second = place.trades.get(1).filter(|t| first_open && !linked(t));
    let Some(trade) = second.filter(|_| starts_second(msg.inbound.words)) else {
        return Ok(None);
    };
    if name_address_open(tx, msg.contact).await? {
        return Ok(None);
    }
    Ok(Some(trade.as_str()))
}
