//! Walks one text request through the intake steps, in order, after the consent text.
//!
//! `replies` hands it each reply that nothing earlier ended. It reads where the request stands from
//! stored rows only, under the homeowner's lock, and calls the function that owns the step. It
//! never repeats a step's rule. Nothing goes out while a 911 text waits for SAFE, or when the
//! consent guard refuses the request.
//! The steps are in the child files; `sinks` says whether a message goes to the phone or the page.
//! Requirements: AI-028, CARD-013, CON-009, CON-021, CON-031, INT-004, INT-005, INT-006, INT-007,
//! INT-009, INT-010, INT-013, INT-015, INT-029, INT-030, INT-032, INT-033, INT-037, INT-039,
//! INT-040, INT-041, INT-043, INT-044, INT-049, LIC-017, PRIV-008, QH-001, TXT-041.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::arizona;
use laftly_core::api::database_failure;
use laftly_jobs::api::create;
use laftly_ops::api::Actor;
use laftly_quotes::api::description;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_messaging::api::render;

use crate::consent_guard::{TextKind, may_queue};
use crate::handlers::{PageReply, queue_body, schedule_no_reply};
use crate::matching::{keyword_reading, trade_label};
use crate::models::{self, IntakeError};
use crate::order::{keep_words, spanish_line, without_zip};
use crate::rules::{Settings, Then, opens_job};
use crate::service::{Handled, Queued, Screened, TextIn, request_language};
use crate::trade_opinion::{self};
use crate::zip_step::{ZIP_QUESTION_TEMPLATE, zip_body};

mod cards;
mod coverage;
mod follow_up;
mod page;
mod pairs;
mod second_job;
mod sinks;
mod timing;
mod trade_questions;
mod unsure;

pub use cards::{PageCard, run_card_timer_next_at, show_card_step_for_page};
use cards::{card_again, card_answer, card_first, regular_place};
pub(crate) use cards::{photo_job_of, show_card_step, show_secondary_card};
use coverage::{trade_check, zip_answer};
use follow_up::follow_up;
use page::ask_once_told;
pub(crate) use page::{first_for_page, page_preview, page_steps};
use pairs::store_pairs;
pub(crate) use pairs::{label_code, send_pairs, stored_pairs, write_pairs};
use second_job::{second_job, secondary_answer};
pub(crate) use sinks::Seam;
use sinks::{PageSink, TextSink};
pub use timing::hold_911_for_page;
pub(crate) use timing::{Miss, count_miss};
use timing::{ask_step, timing_answer};
use trade_questions::open_question_again;
pub(crate) use trade_questions::send_options;
pub(crate) use unsure::{clarification_picture, waits};

/// One stored candidate: (catalog category ID, job type label).
pub(crate) type Pair = (String, String);

/// The step-marker question holding one trade the keyword reading named (codes only, at most two,
/// first-named first).
pub(crate) const TRADE_READING: &str = "trade_reading";
/// The step-marker question written once the trade check told her the coverage (INT-017).
const TRADE_CHECK: &str = "trade_check";
/// The INT-037 answer row `service::clear_reply` writes, keyed with the answering reply's inbox ID.
const BEEP_ANSWER: &str = "emergency_beep";
/// A first message's trades kept as `trade_reading` rows (INT-032: at most two jobs).
const MAX_TRADES: usize = 2;
/// The INT-032 "That's 2 jobs" text a first message naming two trades gets.
pub(crate) const TWO_JOBS_TEMPLATE: &str = "two_jobs";
/// The step marker written when the trade check sent the SPLIT offer; its choice is the trade
/// SPLIT would open (INT-032).
const SPLIT_OFFER: &str = "split_offer";
/// The row `conversation::hear` writes for each reply heard in a request, keyed with its inbox ID.
const HEARD: &str = "heard";
/// The answer row `service::answer_how_soon` writes: the INT-030 urgency code.
const HOW_SOON: &str = "how_soon";
/// The answer row of the INT-006 choice (`service::answer_choice`, or regular at a night count of 0).
pub(crate) const CHOICE: &str = "emergency_choice";
/// The card state `summary_step::answer_card` stores on EDIT: the next reply says what to change.
const CARD_EDIT: &str = "edit";
const CARD_SENT: &str = "sent.";
/// [`run_card_timer_next_at`]'s fixed error sentences.
const TIMER_BAD_PAYLOAD: &str = "bad intake card timer payload";
const TIMER_FAILED: &str = "the intake card timer failed";
/// The prefix of the card state `summary_step::show_card` stores for a shown card.
const CARD_SHOWN: &str = "shown.";
/// The step-marker question prefix of one stored (trade, job type) pair, `job_type.<trade>`, its
/// choice the folded label.
pub(crate) const JOB_TYPE: &str = "job_type.";
/// INT-040: the clarification wait is separate from the historical confidence marker.
const JOB_UNSURE: &str = "job_unsure";
const WAITING: &str = "waiting";
/// The step marker of "Which fits best?": `asked` at each asking, then `chosen` or `kept`.
pub(crate) const WHICH_FITS: &str = "which_fits";
/// The step marker written at each asking of `trade_ask`.
const TRADE_ASK: &str = "trade_ask";
/// The choice of an asking marker.
pub(crate) const ASKED: &str = "asked";
/// The [`WHICH_FITS`] choice once she chose one job type (INT-014).
pub(crate) const CHOSEN: &str = "chosen";
/// "Which fits best?" with its numbered options (INT-014).
pub const WHICH_FITS_TEMPLATE: &str = "which_fits";
/// The one question asked at step 5 when her words named no trade.
pub const TRADE_ASK_TEMPLATE: &str = "trade_ask";

/// Where request `conversation` is in the order, read from its stored rows.
#[derive(Clone)]
pub(crate) struct Place {
    pub(crate) homeowner: Uuid,
    open: bool,
    pub(crate) job: Option<Uuid>,
    zip_asked: bool,
    pub(crate) town: Option<String>,
    pub(crate) zip: Option<String>,
    pub(crate) trades: Vec<String>,
    pub(crate) told: bool,
    waiting_safe: bool,
    pub(crate) job_trades: Vec<String>,
}

/// Reads [`Place`] for `conversation`; `None` for an unknown request. INT-049: a property
/// timestamp alone cannot establish ZIP completion. For requests predating the property
/// link, keep the old lookup only when this request already reached the trade check.
pub(crate) async fn place(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<Place>, IntakeError> {
    sqlx::query_as!(
        Place,
        r#"SELECT c.homeowner_id AS homeowner, c.closed_at IS NULL AS "open!", c.job_id AS job,
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = 'zip') AS "zip_asked!",
             p.town AS "town?", p.zip AS "zip?",
             ARRAY(SELECT a.choice FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = $2 AND a.choice IS NOT NULL
               ORDER BY a.answered_at, a.id) AS "trades!: Vec<String>",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = $3) AS "told!",
             EXISTS (SELECT 1 FROM intake.emergency_event e WHERE e.conversation_id = c.id
               AND e.text_queued_at IS NOT NULL AND e.safe_at IS NULL) AS "waiting_safe!",
             ARRAY(SELECT split_part(a.question_id, '.', 2) FROM intake.intake_answer a
               WHERE a.conversation_id = c.id AND a.question_id LIKE 'job.%')
               AS "job_trades!: Vec<String>"
           FROM intake.conversation c
           LEFT JOIN LATERAL (SELECT a.choice::uuid AS property_id FROM intake.intake_answer a
             WHERE a.conversation_id = c.id AND a.question_id = 'zip_property'
             ORDER BY a.answered_at DESC, a.id DESC LIMIT 1) z ON true
           LEFT JOIN LATERAL (SELECT q.town, q.zip FROM intake.property q
             WHERE q.homeowner_id = c.homeowner_id AND
               (q.id = z.property_id OR (z.property_id IS NULL AND q.created_at >= c.opened_at
                 AND EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
                   AND (a.question_id IN ($3, 'trade_ask', 'which_fits')
                     OR a.question_id LIKE 'ai_turn.%'))))
             ORDER BY q.created_at DESC, q.id DESC LIMIT 1) p ON true
           WHERE c.id = $1"#,
        conversation,
        TRADE_READING,
        TRADE_CHECK
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Locks the request's homeowner and reads its [`Place`]; `None` for a closed or unknown request.
async fn locked(db: &mut PgConnection, conversation: Uuid) -> Result<Option<Place>, IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Ok(None);
    };
    models::lock_homeowner(db, homeowner).await?;
    Ok(place(db, conversation).await?.filter(|p| p.open))
}

/// The first text of a new request, once the consent text (and any 911 text or alarm question) is
/// queued: stores the trades it names, opens the first one's job, keeps the scrubbed words, then
/// adds the Spanish line once and the ZIP question to `handled`'s texts. The ZIP question waits
/// while a 911 text waits for SAFE (CON-031, INT-043, INT-007, INT-009, PRIV-008, TXT-041).
///
/// # Errors
///
/// `ask_zip`'s, `keep_words`'s, [`IntakeError::Job`] or [`IntakeError::Database`].
pub(crate) async fn first_text(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    handled: &mut Handled,
    settings: Settings,
) -> Result<(), IntakeError> {
    let Some(conversation) = handled
        .conversation
        .filter(|_| handled.then == Then::FirstQuestion)
    else {
        return Ok(());
    };
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(());
    };
    let emergency = matches!(handled.screened, Screened::Matched(_));
    read_first(tx, (msg, conversation), place.homeowner, emergency).await?;
    let line = spanish_line(tx, secret, (msg, conversation), settings).await?;
    handled.texts.extend(line);
    if handled.screened == Screened::Clear {
        let asked = ask_first_zip(tx, &TextSink(secret), (msg, conversation), settings).await?;
        handled.texts.extend(asked);
    }
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(())
}

/// Shared first-message trade reading and description persistence. A text of more than two words
/// that names no trade is held under the request's own ID with any ZIP cut, for step 5's reading
/// (INT-007, INT-049, PRIV-008).
async fn read_first(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    homeowner: Uuid,
    emergency: bool,
) -> Result<(), IntakeError> {
    let (words, at) = (msg.inbound.words, msg.received_at);
    let reading = keyword_reading(words);
    let trades = &reading.trades;
    for (n, trade) in (0_i64..).zip(trades.iter().take(MAX_TRADES)) {
        let when = at + SignedDuration::from_micros(n);
        models::insert_plain(tx, conversation, (TRADE_READING, trade), when).await?;
    }
    store_pairs(tx, conversation, &reading, at).await?;
    if let Some(trade) = trades.first().filter(|_| opens_job(words, emergency)) {
        let ids = (homeowner, conversation);
        let job = open_job(tx, ids, (trade, None), (emergency, at)).await?;
        keep_words(tx, (conversation, job), msg.inbox_id, (words, at)).await?;
    } else if !trades.is_empty() {
        keep_words(tx, (conversation, conversation), msg.inbox_id, (words, at)).await?;
    } else {
        let held = without_zip(words);
        if opens_job(&held, false) {
            keep_words(tx, (conversation, conversation), msg.inbox_id, (&held, at)).await?;
        }
    }
    Ok(())
}

/// INT-049, INT-032, CON-031: the first ZIP question, then, when the request's first text
/// named two trades (two `trade_reading` rows) and opened the first one's job but not yet the
/// second's, the `two_jobs` text right after it, in the same turn; once, as the first ZIP question
/// is asked once.
async fn ask_first_zip<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let mut texts = vec![sink.zip_question(tx, request, settings).await?];
    let Some(place) = place(tx, request.1).await? else {
        return Ok(texts);
    };
    let linked = |t: &String| place.job_trades.contains(t);
    if let [first, second] = place.trades.as_slice()
        && linked(first)
        && !linked(second)
    {
        let pair = (first.as_str(), second.as_str());
        texts.push(tell_two_jobs(tx, sink, request, pair, settings).await?);
    }
    Ok(texts)
}

/// INT-032, TXT-003: queues the `two_jobs` text naming the `(first, second)` trades in the
/// request's language (Spanish only while Spanish conversations are on).
async fn tell_two_jobs<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (first, second): (&str, &str),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let language = request_language(tx, conversation).await?;
    let (first, second) = (trade_label(first), trade_label(second));
    let values = [("trade", first.as_str()), ("business", second.as_str())];
    let spanish_on = settings.spanish_conversations_on;
    let body = render(TWO_JOBS_TEMPLATE, language, spanish_on, &values)
        .map_err(|_| IntakeError::Template)?
        .body;
    let to = (msg.contact, TWO_JOBS_TEMPLATE);
    sink.body(tx, (msg, conversation), to.1, &body).await
}

/// INT-009, INT-019, INT-032: opens a job of request `conversation` for `trade` (its first, or
/// the ALSO or SPLIT second) from `begin_job`'s pieces, keyed with `property` (`none` before the
/// area check and for ALSO) and with no INT-009 lookup and no INT-007 word count, so a new request
/// never joins another request's job.
async fn open_job(
    tx: &mut PgConnection,
    (homeowner, conversation): (Uuid, Uuid),
    (trade, property): (&str, Option<Uuid>),
    (emergency, at): (bool, Timestamp),
) -> Result<Uuid, IntakeError> {
    let job = create(tx, at, emergency, Actor::Homeowner(homeowner))
        .await
        .map_err(|_| IntakeError::Job)?;
    let part = property.map_or_else(
        || "none".to_owned(),
        |p| p.simple().to_string()[..12].to_owned(),
    );
    let kind = format!("job.{trade}.{part}");
    let choice = job.simple().to_string();
    models::insert_plain(tx, conversation, (&kind, &choice), at).await?;
    models::set_first_job(tx, conversation, job).await?;
    schedule_no_reply(tx, (job, conversation)).await?;
    Ok(job)
}

/// Handles one reply inside open request `conversation` and returns the texts it queued, in order.
/// Returns none while a 911 text waits for SAFE, or when the consent guard refuses the request.
///
/// `screened` is clear or SAFE here. SAFE, and a reply that answered the alarm question, are never
/// read as the answer to a step: the open question is asked again, and that repeat does not count
/// as an ask. Any other reply answers the open step. The name-and-address question comes last,
/// once the coverage was told, and not in a turn that offered SPLIT, so that SPLIT can be the next
/// reply (INT-043, INT-049, INT-025, INT-037, INT-016, INT-017, INT-027, CON-009).
///
/// # Errors
///
/// The step functions' errors, [`IntakeError::Quotes`] or [`IntakeError::Database`].
pub(crate) async fn reply_step(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (conversation, screened): (Uuid, Screened),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        crate::request_wait::schedule(tx, conversation).await?;
        return Ok(Vec::new());
    }
    let request = (msg, conversation);
    let mut texts = Vec::new();
    if screened == Screened::Safe || answered_beep(tx, request).await? {
        texts.extend(open_again(tx, secret, request, settings).await?);
        if screened == Screened::Safe && texts.is_empty() {
            texts.extend(card_first(tx, secret, request).await?);
        }
    } else {
        texts.extend(step_answer(tx, secret, request, &place, settings).await?);
    }
    texts.extend(ask_once_told(tx, &TextSink(secret), request, place.told, settings).await?);
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(texts)
}

/// Takes the step that waited for the AI, after the webhook committed, and returns the texts it
/// queued. `ai_turn` calls it with the AI's reading stored, or without one, when the keyword
/// reading counts (AI-029, INT-021, INT-043).
///
/// Returns `None` when it took nothing: the hand-off was already taken or replaced, a 911 text
/// waits for SAFE, or the consent guard refuses the request. In the last two cases the hand-off
/// stays unclaimed, and after SAFE [`open_question_again`] asks the question (INT-005, CON-009).
///
/// # Errors
///
/// The step functions' errors or [`IntakeError::Database`].
pub(crate) async fn ai_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(None);
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        trade_opinion::hold_pick(tx, conversation, &place, msg.received_at).await?;
        crate::request_wait::schedule(tx, conversation).await?;
        return Ok(None);
    }
    if !crate::ai_turn::claim(tx, conversation, msg).await? {
        return Ok(None);
    }
    let request = (msg, conversation);
    let mut texts = match place.town.as_deref() {
        Some(town) if trade_opinion::awaits_reading(tx, conversation, &place).await? => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &TextSink(secret), request, (&place, reached), settings).await?
        }
        _ => Vec::new(),
    };
    texts.extend(ask_once_told(tx, &TextSink(secret), request, place.told, settings).await?);
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(Some(texts))
}

/// AI-029, INT-005, INT-038, INT-043, INT-021: [`ai_answer`] for a page hand-off
/// of chat `session`, run by `ai_turn::apply_page` on the caller's connection: after the
/// homeowner lock it shows nothing new (`None`, the hand-off left unclaimed) while a 911 text
/// waits for SAFE or when `ai_turn::page_stopped` says the session is age-stopped or opted out,
/// nothing when the hand-off is taken or superseded, else claims it and shows step 5 for the page
/// with the pick `ai_turn::read_pick` gives, then the open step as `page_steps` asks it.
///
/// # Errors
///
/// The step functions' errors, [`IntakeError::Vault`] or [`IntakeError::Database`].
pub(crate) async fn ai_page_answer(
    tx: &mut PgConnection,
    (session, vault): (Uuid, &laftly_privacy::api::Vault),
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(None);
    };
    if place.waiting_safe {
        trade_opinion::hold_pick(tx, conversation, &place, msg.received_at).await?;
        return Ok(None);
    }
    if crate::ai_turn::page_stopped(tx, (session, vault), msg, conversation).await?
        || !crate::ai_turn::claim(tx, conversation, msg).await?
    {
        return Ok(None);
    }
    let (sink, request) = (PageSink(session), (msg, conversation));
    let mut replies = match place.town.as_deref() {
        Some(town) if trade_opinion::awaits_reading(tx, conversation, &place).await? => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &sink, request, (&place, reached), settings).await?
        }
        _ => Vec::new(),
    };
    replies.extend(ask_once_told(tx, &sink, request, place.told, settings).await?);
    Ok(Some(replies))
}

/// INT-043, INT-049, INT-032: her clear reply read as the open step's answer: ALSO or SPLIT, the
/// trade check once her town is stored, the first ZIP question, or the ZIP answer.
async fn step_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    if let Some(active) = regular_place(tx, request.1, place).await?
        && let Some(texts) = card_answer(tx, secret, request, &active, settings).await?
    {
        return Ok(texts);
    }
    if let Some(texts) = second_job(tx, secret, request, place, settings).await? {
        return Ok(texts);
    }
    // A clarification turn returns coverage only, never a timing or bank question.
    if let Some(texts) = secondary_answer(tx, &TextSink(secret), request, place, settings).await? {
        return Ok(texts);
    }
    if let Some(texts) = follow_up(tx, secret, request, place, settings).await? {
        return Ok(texts);
    }
    Ok(match (place.zip_asked, place.town.as_deref()) {
        (_, Some(town)) if !place.told => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &TextSink(secret), request, (place, reached), settings).await?
        }
        (_, Some(_)) => timing_answer(tx, &TextSink(secret), request, place, settings).await?,
        (false, None) => ask_first_zip(tx, &TextSink(secret), request, settings).await?,
        (true, None) => zip_answer(tx, &TextSink(secret), request, place, settings).await?,
    })
}

/// INT-037: whether this reply answered an open INT-037 question (its
/// `emergency_beep` answer row, written by `service::clear_reply`, carries the reply's inbox ID).
async fn answered_beep(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND inbox_id = $3) AS "answered!""#,
        conversation,
        BEEP_ANSWER,
        msg.inbox_id
    )
    .fetch_one(tx)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Asks the open question again after SAFE, an answer to the alarm question, or START.
///
/// A question that was already asked is repeated with no row written, so the repeat does not use
/// up the one re-ask it is allowed. A ZIP question that was never asked is asked now, through
/// [`ask_first_zip`]. A shown card that still waits is shown again. Nothing goes while a 911 text
/// waits for SAFE, when nothing is open, when the request is closed, or when the consent guard
/// refuses it (INT-049, INT-014, INT-025, INT-032, INT-037, CON-009).
///
/// # Errors
///
/// `ask_zip`'s, [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub(crate) async fn ask_open_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let told = place(tx, request.1).await?.is_some_and(|p| p.told);
    let mut texts = open_again(tx, secret, request, settings).await?;
    texts.extend(ask_once_told(tx, &TextSink(secret), request, told, settings).await?);
    Ok(texts)
}

/// [`ask_open_again`] inside a reply's turn, whose caller ([`reply_step`]) asks the step after a
/// coverage line told here.
async fn open_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, request.1).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe || !may_queue(tx, request.1, TextKind::Request).await? {
        return Ok(Vec::new());
    }
    let (msg, conversation) = request;
    if place.town.is_some() {
        if !place.told {
            return open_question_again(tx, &TextSink(secret), request, &place, settings).await;
        }
        let mut texts = ask_step(tx, &TextSink(secret), request, &place, settings).await?;
        if texts.is_empty()
            && let Some(active) = regular_place(tx, conversation, &place).await?
        {
            texts.extend(card_again(tx, secret, request, &active).await?);
        }
        return Ok(texts);
    }
    if !place.zip_asked {
        return ask_first_zip(tx, &TextSink(secret), request, settings).await;
    }
    let language = request_language(tx, conversation).await?;
    let template = ZIP_QUESTION_TEMPLATE;
    let body = zip_body(template, language, settings.spanish_conversations_on);
    let subject = [conversation, msg.inbox_id];
    let queued = queue_body(tx, secret, (msg.contact, template), &subject, &body).await?;
    Ok(vec![queued])
}

/// Job `job`'s kept words (its scrubbed description), which the coverage count reads; empty when
/// none were kept.
pub(crate) async fn kept_words(tx: &mut PgConnection, job: Uuid) -> Result<String, IntakeError> {
    let kept = description(tx, job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(kept.map(|d| d.text()).unwrap_or_default())
}

/// How many times step-marker question `question` was asked in `conversation`.
pub(crate) async fn asked(
    tx: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<i64, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND choice = $3"#,
        conversation,
        question,
        ASKED
    )
    .fetch_one(tx)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// How many requests nobody could cover so far this Arizona month, this one included (OPS-041).
pub(crate) async fn demand_month_count(
    db: &mut PgConnection,
    at: Timestamp,
) -> Result<i64, IntakeError> {
    let first = at.to_zoned(arizona()).date().first_of_month();
    let start = first
        .to_zoned(arizona())
        .map_err(|_| IntakeError::Database)?
        .timestamp();
    let (start, at) = (start.to_sqlx(), at.to_sqlx());
    sqlx::query_scalar!(
        r#"SELECT count(DISTINCT conversation_id) AS "count!" FROM intake.recruiting_demand
           WHERE created_at >= $1 AND created_at <= $2"#,
        start,
        at
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

#[cfg(test)]
mod tests;
