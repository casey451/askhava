//! Step 5's questions when her words leave the trade or the job type open.
//!
//! Requirements: AI-028, AI-029, INT-005, INT-007, INT-009, INT-012, INT-013, INT-014, INT-015,
//! INT-016, INT-017, INT-040, INT-043, INT-049, LIC-017, PRIV-008, TXT-003.

use jiff::Timestamp;
use laftly_quotes::api::purge_job_text;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_messaging::api::render;

use crate::ai_turn;
use crate::matching::{FitStep, keyword_reading, trade_label};
use crate::models::{self, IntakeError};
use crate::order::{keep_words, without_zip};
use crate::routing_confidence::after_fit;
use crate::rules::Settings;
use crate::service::{TextIn, request_language};
use crate::trade_opinion::{self};

use super::coverage::trade_check;
use super::pairs::{final_pairs, rebuilt, replace_pairs, store_pairs, stored_pairs, write_pairs};
use super::sinks::Seam;
use super::unsure::{mark_unsure, waits};
use super::{
    ASKED, CHOSEN, JOB_UNSURE, Place, TRADE_ASK, TRADE_ASK_TEMPLATE, TRADE_READING, WHICH_FITS,
    WHICH_FITS_TEMPLATE, asked, kept_words, open_job,
};

/// INT-014, INT-015, D-4441, INT-005 (D-7288): the open step-5 question again with no row
/// written: `trade_ask` once asked while no trade is read, else the trade question
/// ([`trade_opinion::again`]) or "Which fits best?" while asked and not answered; else nothing. An
/// AI-turn hand-off a 911 hold kept pending has its step taken here (no later turn or backstop sends
/// it): with no trade read the trade question, never asked, is asked as [`ask_trade`] asks it; with
/// one, step 5 runs on the reading the hold kept, or waits for one still out
/// ([`trade_opinion::gate`], D-7602).
pub(super) async fn open_question_again<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let conversation = request.1;
    let Some(trade) = place.trades.first() else {
        let at = request.0.received_at;
        let pending = crate::ai_turn::claim_pending(tx, conversation, at).await?;
        if asked(tx, conversation, TRADE_ASK).await? == 0 {
            if pending {
                return ask_trade(tx, sink, request, settings).await;
            }
            return Ok(Vec::new());
        }
        return Ok(vec![send_trade_ask(tx, sink, request, settings).await?]);
    };
    if let Some(town) = place.town.as_deref()
        && ai_turn::pending_since(tx, conversation).await?.is_some()
        && trade_opinion::awaits_reading(tx, conversation, place).await?
    {
        let reached = (town, place.zip.as_deref());
        return trade_check(tx, sink, request, (place, reached), settings).await;
    }
    if let Some(question) = trade_opinion::again(tx, sink, request, settings).await? {
        return Ok(vec![question]);
    }
    if waits(tx, conversation, trade).await? {
        let label = trade_label(trade);
        let body = render(
            JOB_UNSURE,
            request_language(tx, conversation).await?,
            settings.spanish_conversations_on,
            &[("trade", &label)],
        )
        .map_err(|_| IntakeError::Template)?
        .body;
        return Ok(vec![sink.body(tx, request, JOB_UNSURE, &body).await?]);
    }
    let latest = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    if latest.as_deref() != Some(ASKED) {
        return Ok(Vec::new());
    }
    let found = rebuilt(trade, &stored_pairs(tx, conversation, trade).await?);
    let Some(options) = found.which_fits else {
        return Ok(Vec::new());
    };
    Ok(vec![ask_fit(tx, sink, request, &options, settings).await?])
}

/// INT-016, INT-015, D-4441: no trade is read and this reply named none: `trade_ask` while it was
/// asked fewer than twice (a [`TRADE_ASK`] marker each time), else nothing and the request waits;
/// each later reply is still read as the trade answer. Never the INT-017 reply for want of a trade.
pub(super) async fn ask_trade<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    if asked(tx, conversation, TRADE_ASK).await? >= 2 {
        return Ok(Vec::new());
    }
    models::insert_plain(tx, conversation, (TRADE_ASK, ASKED), msg.received_at).await?;
    Ok(vec![send_trade_ask(tx, sink, request, settings).await?])
}

/// D-4441, TXT-003: queues `trade_ask` in the request's language (Spanish only while on).
async fn send_trade_ask<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let template = (
        TRADE_ASK_TEMPLATE,
        request_language(tx, conversation).await?,
    );
    let on = settings.spanish_conversations_on;
    sink.template(tx, (msg, conversation), template, on).await
}

/// INT-014, INT-012, TXT-003: queues "Which fits best?" in the request's language (Spanish only
/// while on), `options` numbered from 1 after it (the job type labels as `matching` reads them
/// back, D-103); writes no row.
async fn ask_fit<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    options: &[String],
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let options: Vec<String> = options
        .iter()
        .map(|o| match o.strip_suffix("_other") {
            Some(t) => format!("other {}", trade_label(t)),
            None => o.clone(),
        })
        .collect();
    send_options(tx, sink, request, (WHICH_FITS_TEMPLATE, &options), settings).await
}

/// INT-012, INT-013, INT-014, TXT-003: queues numbered question `template` in the request's language
/// (Spanish only while on) with `options` numbered from 1 after it; writes no row.
pub(crate) async fn send_options<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (template, options): (&'static str, &[String]),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let language = request_language(tx, request.1).await?;
    let on = settings.spanish_conversations_on;
    let mut body = render(template, language, on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    for (n, option) in (1..).zip(options) {
        body.push_str(&format!(" {n}) {option}"));
    }
    sink.body(tx, request, template, &body).await
}

/// What step 5 does before the coverage line (INT-014).
pub(super) enum Fit<T> {
    /// "Which fits best?" was asked; the coverage line waits for her reply.
    Asked(T),
    /// Go on to the coverage line with these candidate pairs.
    Go(Vec<(String, String)>),
}

/// INT-014, INT-015, INT-012, INT-040, D-103, D-105: "Which fits best?" before the coverage line
/// when the stored candidates call for it ([`rebuilt`]): asked once (an `asked` marker), its
/// reply read by `Candidates::fit_step`: a chosen job type is stored as the request's one pair
/// ([`store_pairs`], marker `chosen`), an unusable reply asks once more with the same options in
/// the same order, a second one or "Not sure" keeps every candidate (marker `kept`, or
/// `kept_unsure` when `routing_confidence::after_fit` marks the card, INT-040). Her reply is never
/// kept as words.
pub(super) async fn fit_turn<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    trade: &str,
    settings: Settings,
) -> Result<Fit<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let latest = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    if latest.as_deref().is_some_and(|l| l != ASKED) {
        return Ok(Fit::Go(final_pairs(tx, conversation, trade).await?));
    }
    let found = rebuilt(trade, &stored_pairs(tx, conversation, trade).await?);
    let Some(options) = found.which_fits.clone() else {
        return Ok(Fit::Go(found.job_types));
    };
    let times = asked(tx, conversation, WHICH_FITS).await?;
    let step = match times {
        0 => FitStep::AskAgain(options),
        n => found.fit_step(msg.inbound.words, u8::try_from(n).unwrap_or(2)),
    };
    let at = msg.received_at;
    let mark = match (&step, after_fit(&step)) {
        (FitStep::AskAgain(options), _) => {
            models::insert_plain(tx, conversation, (WHICH_FITS, ASKED), at).await?;
            let queued = ask_fit(tx, sink, request, options, settings).await?;
            return Ok(Fit::Asked(queued));
        }
        (FitStep::Chosen(_), _) => CHOSEN,
        (_, Some(out)) if out.not_certain => "kept_unsure",
        _ => "kept",
    };
    let (FitStep::Chosen(kept) | FitStep::KeepAll(kept)) = step else {
        return Ok(Fit::Go(found.job_types));
    };
    if mark == CHOSEN {
        replace_pairs(tx, conversation, trade, &kept.job_types, at).await?;
    } else if mark == "kept_unsure" {
        mark_unsure(tx, conversation, trade, at).await?;
    }
    models::insert_plain(tx, conversation, (WHICH_FITS, mark), at).await?;
    Ok(Fit::Go(kept.job_types))
}

/// D-5400, D-7601, PRIV-008, INT-007: on the turn that opens the request's first `job`, keeps the
/// scrubbed words [`read_first`] held under the request's own ID as the job's description, keyed
/// with the request's first message (scrubbed again, as `order::keep_words` always does), and
/// deletes the held row, in the same transaction. Returns the words; empty when none were held.
pub(super) async fn keep_held_words(
    tx: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    at: Timestamp,
) -> Result<String, IntakeError> {
    let held = kept_words(tx, conversation).await?;
    if held.is_empty() {
        return Ok(held);
    }
    let first = sqlx::query_scalar!(
        "SELECT first_inbox_id FROM intake.conversation WHERE id = $1",
        conversation
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    keep_words(tx, (conversation, job), first, (&held, at)).await?;
    purge_job_text(tx, conversation)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(held)
}

/// What step 5's reading of a request with no trade came to ([`named_trade`]).
pub(super) enum Named {
    /// The AI turn takes the step after the commit (AI-029).
    HandedOff,
    /// The trade, its new job and the words the coverage step reads.
    Trade(String, Uuid, String),
    /// No trade was named.
    Nothing,
}

/// AI-029, AI-028, INT-049, LIC-017, PRIV-008 (D-5178, D-7601): step 5 with no trade read. The AI
/// turn gets her held description and this reply, each with any ZIP cut; else the reply is read as
/// the trade answer ([`trade_answer`]). When that opens the job, the held description becomes the
/// job's kept words and the coverage step reads it with the reply, which is still never kept.
pub(super) async fn named_trade(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (homeowner, conversation): (Uuid, Uuid),
    session: Option<Uuid>,
) -> Result<Named, IntakeError> {
    let held = kept_words(tx, conversation).await?;
    let text = step_words(&without_zip(&held), &without_zip(msg.inbound.words));
    if crate::ai_turn::hand_off(tx, msg, (conversation, session), &text).await? {
        return Ok(Named::HandedOff);
    }
    let Some((trade, job)) = trade_answer(tx, msg, (homeowner, conversation)).await? else {
        return Ok(Named::Nothing);
    };
    let held = keep_held_words(tx, (conversation, job), msg.received_at).await?;
    let words = step_words(&held, msg.inbound.words);
    Ok(Named::Trade(trade, job, words))
}

/// D-7601: her `held` description and this turn's `reply` as one text: the reply alone when nothing
/// is held or it already holds the description (the AI turn's text does), the description alone
/// when the reply has no letter (a bare ZIP).
pub(super) fn step_words(held: &str, reply: &str) -> String {
    if held.is_empty() || reply.contains(held) {
        reply.to_owned()
    } else if crate::ai_turn::has_letter(reply) {
        format!("{held} {reply}")
    } else {
        held.to_owned()
    }
}

/// INT-016, INT-043, INT-009, D-4441: her reply read as the trade answer; its first keyword trade
/// opens the request's first job through [`open_job`], keyed with her newest property and with no
/// INT-009 lookup (INT-007 governs a message's own words, not the order opening the job her answer
/// named, so a one-word "plumbing" opens it too), then its `trade_reading` row and its keyword
/// pairs ([`store_pairs`], codes only) are written; her words are never kept (D-4360, D-4441).
/// INT-040, D-105, D-7596, D-7614: a trade the AI is sure of (never a less sure one) comes before the keyword one, and its job type
/// joins the stored pairs (`AiPick::pair`); the keyword pairs all stay.
async fn trade_answer(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (homeowner, conversation): (Uuid, Uuid),
) -> Result<Option<(String, Uuid)>, IntakeError> {
    let reading = keyword_reading(msg.inbound.words);
    let ai = crate::ai_turn::read_pick().filter(|pick| pick.sure);
    let read = ai.as_ref().map(|pick| pick.trade.as_str());
    let Some(trade) = read.or_else(|| reading.trades.first().copied()) else {
        return Ok(None);
    };
    let at = msg.received_at;
    let property = models::latest_property(tx, homeowner).await?;
    let job = open_job(
        tx,
        (homeowner, conversation),
        (trade, property),
        (false, at),
    )
    .await?;
    models::insert_plain(tx, conversation, (TRADE_READING, trade), at).await?;
    store_pairs(tx, conversation, &reading, at).await?;
    if let Some(pair) = ai.as_ref().and_then(|pick| pick.pair(&reading)) {
        write_pairs(tx, conversation, &[pair], at).await?;
    }
    Ok(Some((trade.to_owned(), job)))
}
