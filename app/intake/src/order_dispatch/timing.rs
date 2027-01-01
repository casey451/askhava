//! Steps 6 to 8 and 11: how soon, the emergency choice, the trade questions and a smell answer.
//!
//! Requirements: INT-004, INT-005, INT-006, INT-015, INT-027, INT-029, INT-030, INT-033, INT-039,
//! INT-043, INT-044, INT-045, PRIV-008, TXT-034.

use laftly_core::api::database_failure;
use laftly_messaging::api::Language;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_messaging::api::render;

use crate::consent_guard::TextKind;
use crate::conversation::queue_text;
use crate::emergency::{self, Hazard, Urgency};
use crate::handlers::{PageReply, page_reply};
use crate::matching::trade_label;
use crate::models::{self, IntakeError, Warned};
use crate::order::{
    BankTurn, NEEDED_BY, TRADE_QUESTION_TEMPLATE, answer_day, bank_turn, choose_with_card,
};
use crate::photos::PhotoJob;
use crate::question_bank::starts_now;
use crate::rules::{SAFETY_TEMPLATE, Settings};
use crate::service::{
    NEEDED_BY_TEMPLATE, Queued, TextIn, Trade, request_language, start_hold, warning,
};

use super::cards::{card_in, refuse_card, regular_place};
use super::coverage::facts;
use super::pairs::final_pairs;
use super::sinks::TimingSink;
use super::trade_questions::open_question_again;
use super::unsure::waits;
use super::{CHOICE, HOW_SOON, Place};

/// The open step after step 5, read from the stored rows (INT-043).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Open {
    /// Step 6: "How soon?" has no answer.
    HowSoon,
    /// Step 6, answer 4: the day has no answer.
    Day,
    /// Step 7: the choice is due and not made.
    Choice,
    /// Step 8 and after: the trade questions, then step 11.
    Questions,
}

/// INT-030, INT-006: the open step of `conversation` and its "How soon?" code. The choice
/// is due with no `emergency_choice` row after answer 1, or after any answer but 4 when a 911 text
/// was queued before that answer (as `service::answer_how_soon` reads it).
pub(super) async fn open_step(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<(Open, Option<String>), IntakeError> {
    let r = sqlx::query!(
        r#"SELECT h.choice AS "soon?",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = $1
               AND a.question_id = $3) AS "day!",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = $1
               AND a.question_id = $4) AS "chosen!",
             EXISTS (SELECT 1 FROM intake.emergency_event e WHERE e.conversation_id = $1
               AND e.text_queued_at IS NOT NULL AND e.created_at <= h.answered_at) AS "listed!"
           FROM (VALUES (1)) one(n) LEFT JOIN LATERAL (SELECT a.choice, a.answered_at
             FROM intake.intake_answer a WHERE a.conversation_id = $1 AND a.question_id = $2
             ORDER BY a.answered_at DESC, a.id DESC LIMIT 1) h ON true"#,
        conversation,
        HOW_SOON,
        NEEDED_BY,
        CHOICE
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let open = match r.soon.as_deref() {
        None => Open::HowSoon,
        Some(s) if s == Urgency::ByDay.code() && !r.day => Open::Day,
        Some(s) if s == Urgency::ByDay.code() => Open::Questions,
        Some(s) if !r.chosen && (s == Urgency::Today.code() || r.listed) => Open::Choice,
        Some(_) => Open::Questions,
    };
    Ok((open, r.soon))
}

/// INT-043, INT-030, INT-006, INT-033, INT-039, INT-027: asks the open step's question of a
/// request step 5 told the coverage: "How soon?", the day, the choice (the night count first,
/// INT-033; nothing while a SAFE hold waits, INT-005), else the next trade question or step 11.
pub(super) async fn ask_step<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    if place.trades.is_empty() || place.town.is_none() {
        return Ok(Vec::new());
    }
    let open = open_step(tx, request.1).await?.0;
    ask_open(tx, sink, request, place, (settings, open)).await
}

/// [`ask_step`] of the step `open`, already read ([`open_step`]).
async fn ask_open<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    (settings, open): (Settings, Open),
) -> Result<Vec<S::Out>, IntakeError> {
    let (_, conversation) = request;
    let Some(active) = regular_place(tx, conversation, place).await? else {
        return Ok(Vec::new());
    };
    let (Some(trade), Some(town)) = (active.trades.first(), active.town.as_deref()) else {
        return Ok(Vec::new());
    };
    let label = trade_label(trade);
    let within = Trade {
        category: trade,
        town,
        label: &label,
    };
    Ok(match open {
        Open::HowSoon => vec![sink.soon(tx, request, settings).await?],
        Open::Day => {
            let template = (
                NEEDED_BY_TEMPLATE,
                request_language(tx, conversation).await?,
            );
            vec![
                sink.template(tx, request, template, settings.spanish_conversations_on)
                    .await?,
            ]
        }
        Open::Choice => sink.choice(tx, request, &within, settings).await?,
        Open::Questions => questions(tx, sink, request, place, (settings, false)).await?,
    })
}

/// INT-015: the result of counting a screened, unusable reply.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Miss {
    /// The one permitted re-ask.
    First,
    /// The second distinct miss; apply the step's fallback.
    Second,
    /// A replay or an address miss after the second; do not re-ask.
    Later,
}

/// INT-015, PRIV-008: lock the homeowner and store at most two misses per question.
/// The only values are fixed codes and opaque inbox IDs in the marker keys, never reply words.
pub(crate) async fn count_miss(
    tx: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
    question: &str,
) -> Result<Miss, IntakeError> {
    let (homeowner, _) = models::conversation_state(tx, id)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(tx, homeowner).await?;
    let first = format!("{question}_miss_first");
    let second = format!("{question}_miss_second");
    let seen = format!("{question}_miss.{}", msg.inbox_id.simple());
    if models::latest_answer(tx, id, &seen).await?.is_some()
        || models::latest_answer(tx, id, &second).await?.is_some()
    {
        return Ok(Miss::Later);
    }
    let (key, result) = if models::latest_answer(tx, id, &first).await?.is_some() {
        (&second, Miss::Second)
    } else {
        (&first, Miss::First)
    };
    models::insert_plain(tx, id, (key, "miss"), msg.received_at).await?;
    models::insert_plain(tx, id, (&seen, "miss"), msg.received_at).await?;
    Ok(result)
}

/// INT-030, INT-006: feed the existing answer handlers their canonical fallback on
/// the second miss. Preserve the original inbox ID and time; no synthetic text is retained.
async fn bounded_answer<'a>(
    tx: &mut PgConnection,
    request: (&TextIn<'a>, Uuid),
    open: Open,
) -> Result<Option<TextIn<'a>>, IntakeError> {
    let (msg, _) = request;
    let (question, fallback, usable) = match open {
        Open::HowSoon => (
            HOW_SOON,
            "not sure",
            emergency::urgency(msg.inbound.words).is_some(),
        ),
        Open::Choice => (CHOICE, "2", emergency::choice(msg.inbound.words).is_some()),
        _ => return Ok(Some(*msg)),
    };
    let mut answer = *msg;
    if !usable {
        match count_miss(tx, request, question).await? {
            Miss::First => {}
            Miss::Second => answer.inbound.words = fallback,
            Miss::Later => return Ok(None),
        }
    }
    Ok(Some(answer))
}

/// INT-043, INT-030, INT-006, INT-029, INT-039: her reply read as the open step's answer after
/// step 5, through the step's own function. An unreadable answer gets the question again; an
/// answer that leaves no question open (2 or 3, the day, the choice, a night count of 0) goes on
/// to the trade questions in the same turn, after the cards on the emergency path.
pub(super) async fn timing_answer<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (_, conversation) = request;
    let Some(active) = regular_place(tx, conversation, place).await? else {
        return Ok(Vec::new());
    };
    let (Some(trade), Some(town)) = (active.trades.first(), active.town.as_deref()) else {
        return Ok(Vec::new());
    };
    let label = trade_label(trade);
    let within = Trade {
        category: trade,
        town,
        label: &label,
    };
    let (mut texts, read) = match open_step(tx, conversation).await? {
        (Open::HowSoon, _) => {
            let Some(answer) = bounded_answer(tx, request, Open::HowSoon).await? else {
                return Ok(Vec::new());
            };
            sink.answer_soon(tx, (&answer, conversation), &within, settings)
                .await?
        }
        (Open::Day, _) => (Vec::new(), answer_day(tx, request).await?),
        (Open::Choice, soon) => {
            if let Some(told) = refuse_card(tx, sink, request, &active).await? {
                return Ok(told);
            }
            let Some(card) = card_in(tx, conversation, &active, soon.as_deref()).await? else {
                return Ok(Vec::new());
            };
            let Some(answer) = bounded_answer(tx, request, Open::Choice).await? else {
                return Ok(Vec::new());
            };
            let answered = choose_with_card(tx, &answer, &card).await?;
            (Vec::new(), answered.read.is_some())
        }
        (Open::Questions, _) => {
            return questions(tx, sink, request, place, (settings, true)).await;
        }
    };
    let open = open_step(tx, conversation).await?.0;
    if !read || open == Open::Questions {
        texts.extend(ask_open(tx, sink, request, place, (settings, open)).await?);
    }
    Ok(texts)
}

/// INT-039, INT-029, INT-004, INT-027, INT-044, INT-045: step 8 for the request's first job,
/// through `order::bank_turn` (`hear`: this text answers the open question). Nothing while a job
/// chosen as an emergency is not released (`question_bank::starts_now`). The next question goes as
/// [`TRADE_QUESTION_TEMPLATE`]; a gas or burning smell answer holds the order ([`hold_911`]); when
/// the set is done, steps 9 and 10 (`photos::photo_steps`: the photo ask, her answers to shown
/// photos, the look questions of a design category) and then step 11 (`order::ask_last_question`,
/// once per request).
pub(super) async fn questions<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    (settings, hear): (Settings, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let Some(active) = regular_place(tx, conversation, place).await? else {
        return Ok(Vec::new());
    };
    let (Some(trade), Some(job)) = (active.trades.first(), active.job) else {
        return Ok(Vec::new());
    };
    if waits(tx, conversation, trade).await? {
        return open_question_again(tx, sink, request, &active, settings).await;
    }
    let state = models::release_state(tx, conversation).await?;
    if !starts_now(state.emergency, state.consented && state.property.is_some()) {
        return Ok(Vec::new());
    }
    let secondary = active.job != place.job;
    let started = !secondary || secondary_started(tx, conversation, job).await?;
    let about = PhotoJob {
        trade,
        job,
        spanish_on: settings.spanish_conversations_on,
    };
    let texts = question_turn(
        tx,
        sink,
        request,
        about,
        (settings, state.emergency, secondary, hear && started),
    )
    .await?;
    if !started && !texts.is_empty() {
        let key = secondary_started_key(job);
        models::insert_plain(tx, conversation, (&key, "asked"), msg.received_at).await?;
    }
    Ok(texts)
}

/// A separate marker, not a bank answer: a coverage-only reply cannot answer an unseen question.
pub(super) fn secondary_started_key(job: Uuid) -> String {
    format!("second_asked.{}", job.simple())
}

pub(super) async fn secondary_started(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer_time(tx, conversation, &secondary_started_key(job))
            .await?
            .is_some(),
    )
}

async fn question_turn<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    (settings, emergency, secondary, hear): (Settings, bool, bool, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let trade = about.trade;
    let candidates = facts(trade, &final_pairs(tx, conversation, trade).await?).candidates;
    let spanish = about.spanish_on && request_language(tx, conversation).await? == Language::Es;
    let bank = (trade, &candidates[..], (emergency, spanish));
    let turn = bank_turn(tx, (conversation, about.job), bank, hear.then_some(msg)).await?;
    Ok(match turn {
        BankTurn::Ask(prompt) => {
            let mut body = prompt.render();
            if secondary {
                body = format!("{}: {body}", trade_label(trade));
            }
            vec![
                sink.body(tx, request, TRADE_QUESTION_TEMPLATE, &body)
                    .await?,
            ]
        }
        BankTurn::Safety(kind) => sink.hold(tx, request, settings, kind).await?,
        BankTurn::Done => sink.photos(tx, request, about, hear).await?,
    })
}

/// INT-039, INT-004, INT-005: a smell answer of gas (`kind` 1) or burning (2) holds the order as a
/// 911-list match does (`service::start_hold`): the INT-004 text in the request's language (its
/// Spanish stays on) when the consent guard lets a `Request` text go, the SAFE hold keyed with
/// this reply's inbox ID and the `intake.emergency_matched` audit row. A refused text is a value,
/// not an error: the hold and audit are kept with `warned_by` 'none', no text, and
/// the High call-back alert is raised. SAFE then resumes at the next question.
pub(super) async fn hold_911(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    kind: u32,
) -> Result<Option<Queued>, IntakeError> {
    let warned = warning(tx, conversation, TextKind::Request).await?;
    let queued = if warned == Warned::Text {
        let template = (SAFETY_TEMPLATE, request_language(tx, conversation).await?);
        let subject = [conversation, msg.inbox_id];
        Some(queue_text(tx, secret, msg.contact, template, &subject, true).await?)
    } else {
        None
    };
    let hold = (conversation, msg.inbox_id, msg.contact);
    let matched = smell_hazard(kind).code();
    start_hold(tx, hold, (matched, warned), msg.received_at).await?;
    Ok(queued)
}

/// [`hold_911`] on the web chat page of chat session `session` (INT-039, INT-004, INT-005,
/// TXT-034), in the caller's transaction: the INT-004 words in the request's language
/// for the page and the hold stamped `warned_by` 'page'; no outbox or email row.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for another session or a request that is not a web request,
/// [`IntakeError::Database`], [`IntakeError::Template`] or [`IntakeError::Audit`].
pub async fn hold_911_for_page(
    tx: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    kind: u32,
) -> Result<PageReply, IntakeError> {
    let language = request_language(tx, conversation).await?;
    let body = render(SAFETY_TEMPLATE, language, true, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let reply = page_reply(tx, (conversation, session), (SAFETY_TEMPLATE, body)).await?;
    let hold = (conversation, msg.inbox_id, msg.contact);
    let matched = smell_hazard(kind).code();
    start_hold(tx, hold, (matched, Warned::Page), msg.received_at).await?;
    Ok(reply)
}

/// The 911-list code of a smell answer: gas (1), else burning (smoke or fire).
fn smell_hazard(kind: u32) -> Hazard {
    if kind == 1 {
        Hazard::Gas
    } else {
        Hazard::SmokeFire
    }
}
