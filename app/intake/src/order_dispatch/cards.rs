//! Step 12: the job card built, shown, edited, shown again, and the timer that sends it.
//!
//! Requirements: CARD-007, INT-004, INT-005, INT-017, INT-025, INT-029, INT-030, INT-039, INT-041,
//! INT-043, INT-044, JOB-006, LIC-017, LIC-018, PRIV-008, QH-001, QH-004, TXT-011.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError};
use laftly_jobs::api::JobStatus;
use laftly_messaging::api::Language;
use laftly_quotes::api::{CardParts, Danger, Place as Site, Timing, card_pool};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::consent_guard::{TextKind, may_queue};
use crate::conversation::ADDRESS_CONTACT;
use crate::emergency::{Hazard, Urgency};
use crate::handlers::{PageReply, queue_body};
use crate::matching::trade_label;
use crate::models::{self, IntakeError};
use crate::order::{
    BankTurn, CardIn, TRADE_QUESTION_TEMPLATE, bank_turn, keep_words, show_built_card,
};
use crate::photos::confirmed_photos;
use crate::refusal_inputs::move_states;
use crate::replies::quote_link;
use crate::routing::{Outcome, Request, Routing, route};
use crate::rules::Settings;
use crate::service::{Queued, TextIn, request_language};
use crate::summary_step::{
    AUTO_SEND_AFTER, CardStep, Shown, answer_card, card_reply, card_timer_step, parse as timer_of,
};

use super::coverage::facts;
use super::pairs::final_pairs;
use super::sinks::{PageSink, Seam, TextSink};
use super::timing::{ask_step, open_step, questions, secondary_started, secondary_started_key};
use super::{
    CARD_EDIT, CARD_SENT, CARD_SHOWN, Place, TIMER_BAD_PAYLOAD, TIMER_FAILED, kept_words, locked,
    place,
};

/// The step-marker question holding `job`'s card state, as `summary_step` writes it (INT-041).
pub(super) fn card_question(job: Uuid) -> String {
    format!("card.{}", job.simple())
}

/// Only the digest-bearing state written by summary_step::approve is an approval.
pub(super) fn card_sent(state: Option<&str>) -> bool {
    state
        .and_then(|s| s.strip_prefix(CARD_SENT))
        .is_some_and(|digest| digest.len() == 32 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The first job must finish its own path before another job takes over the order.
async fn first_finished(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
    first: Uuid,
) -> Result<bool, IntakeError> {
    // INT-032. Coverage can retire this job alone. It will never have a
    // card to approve, so continue with the next live linked trade.
    let row = laftly_jobs::api::current(tx, first)
        .await
        .map_err(|_| IntakeError::Job)?;
    if row.status.declined_at_intake() {
        return Ok(true);
    }
    if !models::release_state(tx, conversation).await?.emergency {
        let state = models::latest_answer(tx, conversation, &card_question(first)).await?;
        return Ok(card_sent(state.as_deref()));
    }
    let Some(trade) = place.trades.first() else {
        return Ok(false);
    };
    if models::latest_answer(tx, conversation, ADDRESS_CONTACT)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    crate::photos::stage_complete(tx, conversation, first, trade).await
}

/// Select the next live job only after the first finishes. Its exact link determines the trade.
pub(super) async fn regular_place(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
) -> Result<Option<Place>, IntakeError> {
    let Some(first) = place.job else {
        return Ok(Some(place.clone()));
    };
    if !first_finished(tx, conversation, place, first).await? {
        return Ok(Some(place.clone()));
    }
    for job in models::request_jobs(tx, conversation).await? {
        if job == first {
            continue;
        }
        let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
        if card_sent(state.as_deref()) {
            continue;
        }
        let Some(trade) = linked_live_trade(tx, conversation, job).await? else {
            continue;
        };
        let mut active = place.clone();
        active.job = Some(job);
        active.trades = vec![trade];
        return Ok(Some(active));
    }
    Ok(None)
}

/// INT-044: the job a picture text or the page photo step of request `conversation`
/// binds to now: the job [`regular_place`] makes active (the second live job once the first job's
/// path is done), else `first` (`intake.conversation.job_id`), so a single-job request reads as
/// before.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn photo_job_of(
    db: &mut PgConnection,
    conversation: Uuid,
    first: Uuid,
) -> Result<Uuid, IntakeError> {
    let Some(place) = place(db, conversation).await? else {
        return Ok(first);
    };
    let active = regular_place(db, conversation, &place).await?;
    Ok(active.and_then(|p| p.job).unwrap_or(first))
}

/// The trade of `job`'s link row (`picture_text::job_trade`), only while the job is still in
/// Intake (`jobs::current`), so a job that left Intake (Not covered, closed) is skipped.
async fn linked_live_trade(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<Option<String>, IntakeError> {
    let row = laftly_jobs::api::current(tx, job).await;
    // Only Intake has the arrow to Closed early (JOB-002), so this reads "still in Intake".
    if !row
        .map_err(|_| IntakeError::Job)?
        .status
        .can_move_to(JobStatus::ClosedEarly)
    {
        return Ok(None);
    }
    crate::picture_text::job_trade(tx, (conversation, job)).await
}

/// Do not let a repeated address turn build a card for an unfinished second job.
async fn active_card_place(
    tx: &mut PgConnection,
    conversation: Uuid,
    original: &Place,
) -> Result<Option<Place>, IntakeError> {
    let Some(active) = regular_place(tx, conversation, original).await? else {
        return Ok(None);
    };
    if active.job != original.job {
        let (Some(job), Some(trade)) = (active.job, active.trades.first()) else {
            return Ok(None);
        };
        if !crate::photos::stage_complete(tx, conversation, job, trade).await? {
            return Ok(None);
        }
    }
    Ok(Some(active))
}

/// Only a completed second job may enter its own regular card review.
pub(crate) async fn show_secondary_card(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    job: Uuid,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, request.1).await? else {
        return Ok(Vec::new());
    };
    if place.job == Some(job)
        || !place.told
        || place.waiting_safe
        || !may_queue(tx, request.1, TextKind::Request).await?
        || models::release_state(tx, request.1).await?.emergency
        || models::latest_answer(tx, request.1, ADDRESS_CONTACT)
            .await?
            .is_none()
        || models::latest_answer(tx, request.1, &card_question(job))
            .await?
            .is_some()
    {
        return Ok(Vec::new());
    }
    let active = regular_place(tx, request.1, &place).await?;
    if active.as_ref().and_then(|p| p.job) != Some(job) {
        return Ok(Vec::new());
    }
    show_regular_card(tx, secret, request, &place).await
}

/// At the existing step-11 callback, an emergency skips regular card review but may ask job two.
async fn emergency_after_address(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    original: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(active) = regular_place(tx, request.1, original).await? else {
        return Ok(Vec::new());
    };
    let Some(job) = active.job.filter(|j| Some(*j) != original.job) else {
        return Ok(Vec::new());
    };
    if secondary_started(tx, request.1, job).await? {
        return Ok(Vec::new());
    }
    let settings = Settings {
        spanish_conversations_on: laftly_messaging::api::spanish_switch(tx)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on(),
        ..Settings::default()
    };
    questions(tx, &TextSink(secret), request, original, (settings, false)).await
}

/// Step 12: builds the active job's card from the homeowner's kept words and shows it, which also
/// starts the wait before it goes out as shown (INT-041, INT-043, CARD-007, PRIV-008).
///
/// Skipped, with nothing built or sent, when the request has no job, when the coverage was never
/// told, when the job was chosen as an emergency (its card went at once, INT-029), while a 911
/// text waits for SAFE, or when the consent guard refuses the request. Then the result is empty.
///
/// # Errors
///
/// `order::show_built_card`'s, [`IntakeError::Job`] or [`IntakeError::Database`]; never swallowed.
pub(crate) async fn show_card_step(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, conversation).await?.filter(|p| p.told) else {
        return Ok(Vec::new());
    };
    let emergency = models::release_state(tx, conversation).await?.emergency;
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        return Ok(Vec::new());
    }
    if emergency {
        return emergency_after_address(tx, secret, (msg, conversation), &place).await;
    }
    show_regular_card(tx, secret, (msg, conversation), &place).await
}

/// Regular-only helper: photo completion cannot re-enter the emergency question walker.
async fn show_regular_card(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    original: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = active_card_place(tx, conversation, original).await? else {
        return Ok(Vec::new());
    };
    if let Some(told) = refuse_card(tx, &TextSink(secret), (msg, conversation), &place).await? {
        return Ok(told);
    }
    let soon = open_step(tx, conversation).await?.1;
    let Some(card) = card_in(tx, conversation, &place, soon.as_deref()).await? else {
        return Ok(Vec::new());
    };
    let at = msg.received_at;
    let link = quote_link(tx, secret, card.job, at).await?;
    let shown = show_built_card(tx, secret, &card, (&link, AUTO_SEND_AFTER, at)).await?;
    Ok(match shown {
        Shown::Texted(queued) => vec![queued],
        Shown::Emergency | Shown::NotAllowed | Shown::AlreadySent => Vec::new(),
    })
}

/// The web page's card, ready to show, or the reply that refuses the job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageCard {
    /// The card is stored but not shown yet: `web_dispatch` shows it and names this job.
    Built(Uuid, laftly_quotes::api::JobCard),
    /// The shared routing refusal's reply.
    Replies(Vec<PageReply>),
    /// No regular card is due, or a 911 hold waits for SAFE (INT-004; the page leads with it).
    Skipped,
}

/// INT-041, INT-043: prepare the regular page card after address capture, using the same
/// refusal and card inputs as text. Does not show the card or start its timer; during
/// a 911 hold or on an emergency job it builds nothing.
///
/// # Errors
/// Refused page session/contact or card construction and routing errors.
pub async fn show_card_step_for_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
) -> Result<PageCard, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let (msg, id) = request;
    crate::web_dispatch::lock_page_turn(&mut tx, (session, id), msg.contact).await?;
    let result = prepare_page_card(&mut tx, session, request).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(result)
}

/// INT-041: use the page refusal before building, never a text or an emergency card.
async fn prepare_page_card(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
) -> Result<PageCard, IntakeError> {
    let (msg, id) = request;
    let state = models::release_state(tx, id).await?;
    if state.waiting_safe
        || state.emergency
        || models::latest_answer(tx, id, ADDRESS_CONTACT)
            .await?
            .is_none()
    {
        return Ok(PageCard::Skipped);
    }
    let Some(place) = locked(tx, id).await?.filter(|p| p.told) else {
        return Ok(PageCard::Skipped);
    };
    let Some(place) = active_card_place(tx, id, &place).await? else {
        return Ok(PageCard::Skipped);
    };
    if let Some(replies) = refuse_card(tx, &PageSink(session), request, &place).await? {
        return Ok(PageCard::Replies(replies));
    }
    let soon = open_step(tx, id).await?.1;
    let Some(card) = card_in(tx, id, &place, soon.as_deref()).await? else {
        return Ok(PageCard::Skipped);
    };
    let built =
        crate::order::show_built_card_for_page(tx, (session, msg.contact), &card, msg.received_at)
            .await?;
    Ok(built.map_or(PageCard::Skipped, |built| PageCard::Built(card.job, built)))
}

/// INT-041, PRIV-008: her reply while the active job has a card row. A shown card
/// takes EDIT or SEND (`summary_step::answer_card`; any other reply sends nothing); after EDIT the
/// reply is kept as her words and the new card shown (a SEND or EDIT word there is not kept).
/// `None` when no card waits (never shown, or already sent), so the reply goes on as before.
pub(super) async fn card_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(job) = place.job.filter(|_| place.told) else {
        return Ok(None);
    };
    let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
    match state.as_deref() {
        Some(CARD_EDIT) => {
            if card_reply(msg.inbound.words).is_none() {
                let words = (msg.inbound.words, msg.received_at);
                keep_words(tx, (conversation, job), msg.inbox_id, words).await?;
            }
            let shown = show_card_step(tx, secret, (msg, conversation)).await?;
            Ok(Some(shown))
        }
        Some(shown) if shown.starts_with(CARD_SHOWN) => {
            if let Some(told) =
                refuse_card(tx, &TextSink(secret), (msg, conversation), place).await?
            {
                return Ok(Some(told));
            }
            let step = answer_card(tx, secret, msg, (conversation, job)).await?;
            Ok(Some(match step {
                CardStep::Edit(asked) => vec![asked],
                CardStep::Sent => {
                    // SEND is approval, never an answer to the next job's bank.
                    let request = (msg, conversation);
                    let Some(original) = locked(tx, conversation).await? else {
                        return Ok(Some(Vec::new()));
                    };
                    ask_step(tx, &TextSink(secret), request, &original, settings).await?
                }
                CardStep::Nothing => Vec::new(),
            }))
        }
        _ => Ok(None),
    }
}

/// INT-041, INT-025: the card shown again for [`ask_open_again`] (after SAFE or START):
/// only a card that is shown and waiting (a new show with its own wait); nothing when none was
/// shown, after EDIT or once it is sent.
pub(super) async fn card_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(job) = place.job else {
        return Ok(Vec::new());
    };
    let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
    if !state.is_some_and(|s| s.starts_with(CARD_SHOWN)) {
        return Ok(Vec::new());
    }
    show_card_step(tx, secret, (msg, conversation)).await
}

/// INT-041, INT-043, INT-005: step 12 after SAFE when her name and address were
/// stored while a 911 text waited (the hold skipped [`show_card_step`]): the card shown for the
/// first time, so the job never stalls. Only with an `address_contact` row and no card row of the
/// job; [`show_card_step`]'s own skip rules still hold. Never on START (TD-INT-54).
pub(super) async fn card_first(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<Vec<Queued>, IntakeError> {
    let Some(job) = locked(tx, conversation).await?.and_then(|p| p.job) else {
        return Ok(Vec::new());
    };
    let stored = models::latest_answer_time(tx, conversation, ADDRESS_CONTACT).await?;
    let carded = models::latest_answer_time(tx, conversation, &card_question(job)).await?;
    if stored.is_none() || carded.is_some() {
        return Ok(Vec::new());
    }
    show_card_step(tx, secret, (msg, conversation)).await
}

/// LIC-017, LIC-018, INT-017: the refusal check again on all the kept words of the
/// active job, before its card is built, shown or sent (her EDIT words arrive after
/// [`tell`]): a move leaving Arizona or a property-management request goes through
/// `routing::apply_job` (the INT-017 reply, only this job refused, no recruiting-demand row).
/// `Some` with the reply (none when the request was already closed) when refused, so the caller
/// stores, shows and sends no card; `None` when the card may go on.
pub(super) async fn refuse_card<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (Some(trade), Some(job), Some(town)) =
        (place.trades.first(), place.job, place.town.as_deref())
    else {
        return Ok(None);
    };
    let words = kept_words(tx, job).await?;
    let found = final_pairs(tx, conversation, trade).await?;
    let job_types: Vec<&str> = found.iter().map(|(_, j)| j.as_str()).collect();
    let req = Request {
        town,
        area: &[town],
        trade,
        trade_open: true,
        words: &words,
        move_states: move_states(&words),
        job_types: &job_types,
    };
    let outcome = route(&req);
    if outcome == Outcome::Continue {
        return Ok(None);
    }
    let label = trade_label(trade);
    let routing = Routing {
        conversation,
        msg,
        language: request_language(tx, conversation).await?,
        spanish_on: laftly_messaging::api::spanish_switch(tx)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on(),
        label: &label,
        job_type: None,
    };
    let told = sink.apply(tx, (&req, outcome), &routing, Some(job)).await?;
    Ok(Some(told.into_iter().collect()))
}

/// INT-029, CARD-007, INT-030: the card `order::choose_with_card` stores before the choice can
/// release the request's first job: its trade's and town's display names (`card_pool`), the
/// stored candidates ([`final_pairs`]), the "How soon?" answer `soon` and, when a 911 text was
/// sent, its situation ([`danger`]); the description is hers.
pub(super) async fn card_in(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
    soon: Option<&str>,
) -> Result<Option<CardIn>, IntakeError> {
    let (Some(trade), Some(job), Some(town)) =
        (place.trades.first(), place.job, place.town.as_deref())
    else {
        return Ok(None);
    };
    let facts = facts(trade, &final_pairs(tx, conversation, trade).await?);
    let reached = (town, place.zip.as_deref());
    let pool = card_pool(tx, (reached, &facts), String::new(), None)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let timing = match soon {
        Some(s) if s == Urgency::Today.code() => Timing::Today,
        Some(s) if s == Urgency::NoRush.code() => Timing::NoRush,
        Some(s) if s == Urgency::NotSure.code() => Timing::NotSure,
        _ => Timing::NextFewDays,
    };
    let parts = CardParts {
        category: pool.category_name,
        town: pool.town_name,
        place: Site::House,
        description: String::new(),
        answers: crate::job_answers::card_fields(tx, (conversation, job), trade).await?,
        timing: Some(timing),
        danger: danger(tx, conversation).await?,
        photos: confirmed_photos(tx, job).await?,
        concept: None,
    };
    Ok(Some(CardIn {
        conversation,
        job,
        parts,
        category: trade.clone(),
        candidates: facts.candidates,
    }))
}

/// CARD-007, INT-004: the situation of the request's latest 911 text that was
/// sent, for the card's "911 text sent: ..." line; `None` when no 911 text went out.
async fn danger(tx: &mut PgConnection, conversation: Uuid) -> Result<Option<Danger>, IntakeError> {
    let kinds = [
        (Hazard::Gas, Danger::Gas),
        (Hazard::CoAlarm, Danger::CoAlarm),
        (Hazard::SmokeFire, Danger::SmokeOrFire),
        (Hazard::Electrical, Danger::Electrical),
        (Hazard::PowerLine, Danger::PowerLine),
        (Hazard::PersonHurt, Danger::PersonHurt),
    ];
    let events = models::events(tx, conversation).await?;
    let sent = events.iter().rev().find(|e| e.text_queued_at.is_some());
    Ok(sent.and_then(|e| {
        let kind = kinds.iter().find(|(hazard, _)| hazard.code() == e.matched);
        kind.map(|(_, danger)| *danger)
    }))
}

/// INT-041, JOB-006, QH-001: the `CARD_TIMER_KIND` handler
/// `server` registers on the worker clock in place of `summary_step::run_card_timer_at`. One
/// transaction: the card-timer step runs as a savepoint (it locks the homeowner first, as a reply
/// does), then [`timer_next`] queues the second job's first question from stored rows, so the
/// approval and the question commit together and a rerun queues nothing new.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_card_timer_next_at(
    pool: PgPool,
    secret: SecretString,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let timer = timer_of(&task.payload).ok_or(HandlerError(TIMER_BAD_PAYLOAD))?;
    let failed = |_| HandlerError(TIMER_FAILED);
    let mut tx = pool.begin().await.map_err(failed)?;
    card_timer_step(&mut tx, &timer, now)
        .await
        .map_err(|_| HandlerError(TIMER_FAILED))?;
    if !timer.watch && now >= timer.due {
        timer_next(&mut tx, &secret, timer.conversation, now)
            .await
            .map_err(|_| HandlerError(TIMER_FAILED))?;
    }
    tx.commit().await.map_err(failed)
}

/// INT-039, INT-041, QH-001, JOB-006: after the first job's card is approved (read from its
/// stored `card.<job>` row, not the timer's return), the second live job's first question, once:
/// the `second_asked.<job>` marker (no inbox ID) is written with it, so a rerun or an earlier SEND
/// leaves nothing to do. Not a direct reply: queued without the QH-004 exemption, so the sender
/// holds it to 8 a.m. Its outbox subject is the request and the job (TXT-011's key).
async fn timer_next(
    tx: &mut PgConnection,
    secret: &SecretString,
    conversation: Uuid,
    now: Timestamp,
) -> Result<(), IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(());
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        return Ok(());
    }
    let Some(active) = regular_place(tx, conversation, &place).await? else {
        return Ok(());
    };
    let (Some(trade), Some(job)) = (active.trades.first(), active.job) else {
        return Ok(());
    };
    if active.job == place.job || secondary_started(tx, conversation, job).await? {
        return Ok(());
    }
    let Some((homeowner, _)) = models::recipient(tx, conversation).await? else {
        return Ok(());
    };
    let candidates = facts(trade, &final_pairs(tx, conversation, trade).await?).candidates;
    let switch = laftly_messaging::api::spanish_switch(tx).await;
    let spanish_on = switch.map_err(|_| IntakeError::Database)?.is_on();
    let spanish = spanish_on && request_language(tx, conversation).await? == Language::Es;
    let bank = (trade.as_str(), &candidates[..], (false, spanish));
    let BankTurn::Ask(prompt) = bank_turn(tx, (conversation, job), bank, None).await? else {
        return Ok(());
    };
    let body = format!("{}: {}", trade_label(trade), prompt.render());
    let to = (homeowner, TRADE_QUESTION_TEMPLATE);
    queue_body(tx, secret, to, &[conversation, job], &body).await?;
    let key = secondary_started_key(job);
    models::insert_plain(tx, conversation, (&key, "asked"), now).await
}
