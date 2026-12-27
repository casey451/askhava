//! Step 5: the town, the trade, and the coverage line for each job of the request.
//!
//! Requirements: CARD-001, INT-007, INT-009, INT-013, INT-014, INT-016, INT-017, INT-022, INT-029,
//! INT-032, INT-049, LIC-017, LIC-018, LIC-043, LIC-046, PRIV-008.

use laftly_jobs::api::current;
use laftly_quotes::api::{CardFacts, pair_coverage};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_quotes::api::Coverage;

use crate::matching::{Reading, candidates, keyword_reading, trade_label};
use crate::models::{self, IntakeError};
use crate::refusal_inputs::move_states;
use crate::routing::{Outcome, Request, Routing, SPLIT_TEMPLATE, route, trade_is_open};
use crate::rules::Settings;
use crate::service::{TextIn, release_emergency, request_language};
use crate::trade_opinion::{self, Gate};
use crate::zip_step::{ZipPlace, ZipStep, read_zip};

use super::pairs::{expanded_pairs, rebuilt, replace_pairs, stored_pairs};
use super::sinks::{Seam, Templated};
use super::trade_questions::{Fit, Named, ask_trade, fit_turn, keep_held_words, named_trade};
use super::unsure::{
    clarification_picture, clarify, coverage_waits, mark_unsure, settle_wait, unsure_reply, waits,
};
use super::{
    JOB_UNSURE, Pair, Place, SPLIT_OFFER, TRADE_CHECK, TWO_JOBS_TEMPLATE, kept_words, open_job,
};

/// INT-049, INT-022, INT-029: `answer_zip` on her reply; a stored town releases a job already
/// chosen as an emergency (`service::release_emergency`) and goes straight on to the trade check.
pub(super) async fn zip_answer<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    Ok(
        match sink.zip_reply(tx, (msg, conversation), settings).await? {
            ZipStep::Stored(ZipPlace::Town { town, .. }) => {
                release_emergency(tx, conversation, msg.received_at).await?;
                let reached = (town.as_str(), read_zip(msg.inbound.words));
                trade_check(tx, sink, (msg, conversation), (place, reached), settings).await?
            }
            ZipStep::OutOfArea(queued) => queued.into_iter().collect(),
            ZipStep::AskedAgain(queued) => vec![queued],
            ZipStep::Stored(_) | ZipStep::Waiting => Vec::new(),
        },
    )
}

/// INT-016, INT-017, INT-009, INT-032, INT-014, INT-013, PRIV-008: step 5 once her town is stored.
/// First, with a trade read, the second opinion on it ([`trade_opinion::gate`]): handed to
/// the AI turn, asked as the trade question, or settled, perhaps on another trade. Then the
/// request's own first job and trade ([`trade_job`]); "Which fits best?" comes next when the
/// candidates call for it ([`fit_turn`]); then the coverage is told, and an ALSO second job's right
/// after it ([`tell_also`]); empty when nothing went.
pub(super) async fn trade_check<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (place, reached): (&Place, (&str, Option<&str>)),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let request = (msg, conversation);
    let place = &match trade_opinion::gate(tx, sink, request, place, settings).await? {
        Gate::HandedOff => return Ok(Vec::new()),
        Gate::Asked(texts) => return Ok(texts),
        Gate::Go(place) => place,
    };
    let (trade, job, words) = match trade_job(tx, sink, request, place).await? {
        Named::HandedOff => return Ok(Vec::new()),
        Named::Trade(trade, job, words) => (trade, job, words),
        Named::Nothing => return ask_trade(tx, sink, request, settings).await,
    };
    let pairs = if waits(tx, conversation, &trade).await? {
        if clarification_picture::<S>(tx, request).await? {
            return Ok(Vec::new());
        }
        let Some(pairs) = clarify(&trade, msg.inbound.words) else {
            return Ok(Vec::new());
        };
        replace_pairs(tx, conversation, &trade, &pairs, msg.received_at).await?;
        pairs
    } else {
        match fit_turn(tx, sink, request, &trade, settings).await? {
            Fit::Asked(queued) => return Ok(vec![queued]),
            Fit::Go(pairs) => pairs,
        }
    };
    let told = (trade, job, words, pairs);
    finish_trade_check(tx, sink, request, (place, reached), told, settings).await
}

/// INT-016, INT-007, INT-009, PRIV-008: step 5's trade, its job and the words the coverage step
/// reads. A short first text that read a trade but opened no job opens it now, keyed with her new
/// property, its held words kept as the job's ([`keep_held_words`]); with no trade read,
/// this reply is read as the trade answer ([`named_trade`]), whose trade is her own word or the
/// AI's, so it gets no second opinion.
async fn trade_job<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Named, IntakeError> {
    let at = msg.received_at;
    let ids = (place.homeowner, conversation);
    let Some(trade) = place.trades.first() else {
        let named = named_trade(tx, msg, ids, sink.page_session()).await?;
        if matches!(named, Named::Trade(..)) {
            trade_opinion::named(tx, conversation, at).await?;
        }
        return Ok(named);
    };
    let (job, words) = if let Some(job) = place.job {
        (job, kept_words(tx, job).await?)
    } else {
        let property = models::latest_property(tx, place.homeowner).await?;
        let job = open_job(tx, ids, (trade, property), (false, at)).await?;
        (job, keep_held_words(tx, (conversation, job), at).await?)
    };
    Ok(Named::Trade(trade.clone(), job, words))
}

/// Preserve first-job coverage and the SPLIT offer before checking linked jobs.
async fn finish_trade_check<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (place, reached): (&Place, (&str, Option<&str>)),
    (trade, job, words, pairs): (String, Uuid, String, Vec<Pair>),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let told = (trade.as_str(), job, (words.as_str(), &pairs[..]));
    let mut texts = tell(tx, sink, request, told, (reached, settings, true)).await?;
    let other = place.trades.iter().find(|t| **t != trade);
    if let Some(other) = other.filter(|_| texts.iter().any(|q| q.template() == SPLIT_TEMPLATE)) {
        models::insert_plain(tx, conversation, (SPLIT_OFFER, other), msg.received_at).await?;
    }
    if coverage_paused(&texts)
        || !models::conversation_state(tx, conversation)
            .await?
            .is_some_and(|(_, open)| open)
    {
        return Ok(texts);
    }
    let also = (job, words.as_str());
    let (next, checked) = tell_also(tx, sink, request, (place, also), (reached, settings)).await?;
    let paused = coverage_paused(&next);
    texts.extend(next);
    if !paused {
        texts.extend(tell_remaining(tx, sink, request, (job, checked), (reached, settings)).await?);
    }
    Ok(texts)
}

/// A clarification or job offer takes precedence over further coverage.
fn coverage_paused<T: Templated>(texts: &[T]) -> bool {
    texts.iter().any(|q| {
        matches!(
            q.template(),
            JOB_UNSURE | TWO_JOBS_TEMPLATE | SPLIT_TEMPLATE
        )
    })
}

/// INT-032, INT-017: after the first job's coverage line, the coverage line of the second
/// job an ALSO opened before step 5 (the request's other job), through `routing::tell_coverage`;
/// nothing when step 5 told nothing (no `trade_check` marker) or no ALSO job is open.
async fn tell_also<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (place, (first, words)): (&Place, (Uuid, &str)),
    (reached, settings): ((&str, Option<&str>), Settings),
) -> Result<(Vec<S::Out>, Option<Uuid>), IntakeError> {
    let Some(second) = place.trades.get(1).filter(|t| place.job_trades.contains(t)) else {
        return Ok((Vec::new(), None));
    };
    let conversation = request.1;
    if models::latest_answer(tx, conversation, TRADE_CHECK)
        .await?
        .is_none()
        || models::latest_answer(tx, conversation, &format!("coverage_done.{second}"))
            .await?
            .is_some()
        || waits(tx, conversation, second).await?
    {
        return Ok((Vec::new(), None));
    }
    for job in models::request_jobs(tx, conversation).await? {
        if job == first || !needs_coverage(tx, conversation, job).await? {
            continue;
        }
        let link = crate::picture_text::job_trade(tx, (conversation, job)).await?;
        if link.is_some_and(|trade| trade == *second) {
            let kept = kept_words(tx, job).await?;
            let words = if kept.is_empty() { words } else { &kept };
            let pairs = rebuilt(second, &stored_pairs(tx, conversation, second).await?).job_types;
            let told = (second.as_str(), job, (words, &pairs[..]));
            let texts = tell(tx, sink, request, told, (reached, settings, false)).await?;
            return Ok((texts, Some(job)));
        }
    }
    Ok((Vec::new(), None))
}

/// INT-017, INT-032: a distinct durable coverage marker for a linked job.
fn coverage_marker(job: Uuid) -> String {
    format!("trade_check.{}", job.simple())
}

/// INT-017: final jobs or jobs already told coverage must not receive another line.
async fn needs_coverage(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    if models::latest_answer(tx, conversation, &coverage_marker(job))
        .await?
        .is_some()
    {
        return Ok(false);
    }
    Ok(!current(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .status
        .is_final())
}

/// INT-017, INT-032: after the existing ALSO line, check any other pre-ZIP job once.
async fn tell_remaining<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (first, checked): (Uuid, Option<Uuid>),
    (reached, settings): ((&str, Option<&str>), Settings),
) -> Result<Vec<S::Out>, IntakeError> {
    let conversation = request.1;
    let mut texts = Vec::new();
    for job in models::request_jobs(tx, conversation).await? {
        if !models::conversation_state(tx, conversation)
            .await?
            .is_some_and(|(_, open)| open)
        {
            break;
        }
        if job == first || Some(job) == checked || !needs_coverage(tx, conversation, job).await? {
            continue;
        }
        let Some(trade) = crate::picture_text::job_trade(tx, (conversation, job)).await? else {
            continue;
        };
        if waits(tx, conversation, &trade).await? {
            continue;
        }
        let words = kept_words(tx, job).await?;
        let pairs = linked_pairs(tx, conversation, &trade, &words).await?;
        let told = (trade.as_str(), job, (words.as_str(), &pairs[..]));
        let next = tell(tx, sink, request, told, (reached, settings, false)).await?;
        let paused = coverage_paused(&next);
        texts.extend(next);
        if paused {
            break;
        }
    }
    Ok(texts)
}

/// CARD-001, LIC-043: use the linked job's own description and its own trade's stored
/// candidates, not a different job's description or candidate labels.
async fn linked_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
    words: &str,
) -> Result<Vec<Pair>, IntakeError> {
    let reading = keyword_reading(words);
    let read = Reading {
        trade,
        job_type: None,
    };
    if !words.is_empty() {
        return Ok(candidates(trade, [read, read], &reading).job_types);
    }
    let pairs = stored_pairs(tx, conversation, trade).await?;
    let own: Vec<_> = pairs.into_iter().filter(|(t, _)| t == trade).collect();
    Ok(rebuilt(trade, &own).job_types)
}

/// INT-016, INT-017, LIC-046: `job`'s coverage line. Each job keeps its own
/// refusal reason. The first reply marks the trade check so linked jobs can proceed. Otherwise the
/// count, by `quotes::api::pair_coverage` for the stored candidate `pairs`, goes through
/// `routing::tell_coverage`. LIC-017, LIC-018: `route` reads `words`, the
/// move reading of `refusal_inputs::move_states` and the candidate job types, so a move leaving
/// Arizona or a property-management request is refused here ([`refuse_card`] checks again later).
pub(super) async fn tell<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (trade, job, (words, pairs)): (&str, Uuid, (&str, &[Pair])),
    ((town, zip), settings, first): ((&str, Option<&str>), Settings, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let normalized = expanded_pairs(tx, trade, pairs).await?;
    let job_types: Vec<&str> = normalized.iter().map(|(_, j)| j.as_str()).collect();
    let area = [town];
    let req = Request {
        town,
        area: &area,
        trade,
        trade_open: trade_is_open(tx, trade).await?,
        words,
        move_states: move_states(words),
        job_types: &job_types,
    };
    let label = trade_label(trade);
    let routing = Routing {
        conversation,
        msg,
        language: request_language(tx, conversation).await?,
        spanish_on: settings.spanish_conversations_on,
        label: &label,
        job_type: None,
    };
    tell_routed(
        tx,
        sink,
        &routing,
        &req,
        (job, pairs, &normalized),
        ((town, zip), first),
    )
    .await
}

/// Route the normalized candidates, then write coverage markers only for an actual answer.
async fn tell_routed<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    routing: &Routing<'_>,
    req: &Request<'_>,
    (job, original, normalized): (Uuid, &[Pair], &[Pair]),
    (reached, first): ((&str, Option<&str>), bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (conversation, at, trade) = (routing.conversation, routing.msg.received_at, req.trade);
    let (told, split) = match route(req) {
        Outcome::Continue => {
            if normalized != original {
                replace_pairs(tx, conversation, trade, normalized, at).await?;
                mark_unsure(tx, conversation, trade, at).await?;
            }
            let coverage = count(tx, reached, trade, normalized).await?;
            if coverage_waits(tx, routing, req, normalized, reached, &coverage).await? {
                return unsure_reply(tx, sink, routing, req, job).await;
            }
            settle_wait(tx, conversation, trade, at).await?;
            if first {
                models::insert_plain(tx, conversation, (TRADE_CHECK, "told"), at).await?;
            }
            let split = matches!(coverage, Coverage::Split);
            let told = sink
                .coverage(tx, (req, coverage, job), routing, !first)
                .await?;
            (told, split)
        }
        outcome => {
            let target = matches!(outcome, Outcome::NotCovered(_)).then_some(job);
            let told = sink.apply(tx, (req, outcome), routing, target).await?;
            if first
                && target.is_some()
                && told.is_some()
                && models::lock_conversation(tx, conversation).await?
            {
                models::insert_plain(tx, conversation, (TRADE_CHECK, "told"), at).await?;
            } else if first {
                return Ok(told.into_iter().collect());
            }
            (told, false)
        }
    };
    if told.is_some() && !split {
        let marker = format!("coverage_done.{trade}");
        models::insert_plain(tx, conversation, (&marker, "told"), at).await?;
        models::insert_plain(tx, conversation, (&coverage_marker(job), "told"), at).await?;
    }
    Ok(told.into_iter().collect())
}

/// CARD-001, INT-017, LIC-043: the coverage `quotes::api::pair_coverage` counts in
/// `(town, zip)` for `trade`'s stored candidate `pairs`, each under its own trade's license.
pub(super) async fn count(
    tx: &mut PgConnection,
    (town, zip): (&str, Option<&str>),
    trade: &str,
    pairs: &[(String, String)],
) -> Result<Coverage, IntakeError> {
    pair_coverage(tx, ((town, zip), &facts(trade, pairs)), pairs)
        .await
        .map_err(|_| IntakeError::Quotes)
}

/// CARD-001: the card facts of `trade`'s job: every candidate pair's job type.
pub(super) fn facts(trade: &str, pairs: &[(String, String)]) -> CardFacts {
    CardFacts {
        category: trade.to_owned(),
        candidates: pairs.iter().map(|(_, j)| j.clone()).collect(),
        emergency: false,
    }
}
