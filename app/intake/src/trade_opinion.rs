//! The second opinion on a keyword trade at step 5, and the numbered trade question.
//! Requirements: INT-013, INT-015, INT-012, INT-040, INT-021, INT-032, AI-011, AI-028, AI-029.
//! Decisions: D-7602, D-7609, D-7614, D-103, D-104, D-105, D-7596.
//!
//! `order_dispatch::trade_check` calls [`gate`] first, before any job type question, coverage
//! line, card or release. Once per request it hands her kept words, scrubbed and then with any
//! ZIP cut (`order::without_zip`, D-7601), to the AI turn (`ai_turn::hand_off`). When the AI reads
//! another trade than the request's first, `gate` asks `trade_question`: the AI's trade first, then
//! the keyword trades, at most three, asked at most twice, with INT-015's fallback; one she refused
//! by name gives way to the first option she did not (D-7609). A trade the AI is only fairly sure of
//! (0.5 to under 0.8) comes last, with no job type, and only she can choose it (D-7614).
//! No reading, or the same trade, goes on as before.
//!
//! The state is `intake.intake_answer` rows holding catalog codes only, never her words:
//! `trade_opinion` (`asked` at each asking, then one of `none`, `agreed`, `named`, `chosen` or
//! `fallback`), `trade_option`, `trade_fallback`, `trade_refused`, `trade_ai_job`,
//! `trade_ai_unsure`, `trade_held` and `trade_was`. Another trade chosen moves the same job ([`retrade`]): before the coverage line only
//! answer rows name a job's trade, so its number, its emergency flag and its kept words stay.

use jiff::{SignedDuration, Timestamp};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::ai_turn::{AiPick, claim_pending, hand_off, overdue, pending_since, read_pick};
use crate::matching::{PairKind, TradeAnswer, TradeQuestion, TradeStep, pair_kind, trade_label};
use crate::models::{self, IntakeError};
use crate::order::without_zip;
use crate::order_dispatch::{
    ASKED, CHOICE, CHOSEN, JOB_TYPE, Pair, Place, Seam, TRADE_READING, WHICH_FITS,
    clarification_picture, kept_words, place, send_options, stored_pairs, waits, write_pairs,
};
use crate::rules::Settings;
use crate::service::TextIn;

/// The numbered trade question (INT-013).
pub(crate) const TRADE_QUESTION: &str = "trade_question";
/// The step marker of the second opinion.
const OPINION: &str = "trade_opinion";
/// No opinion was taken: AI off, silent, failed or unsure, or none was needed.
const NONE: &str = "none";
/// The AI read the keyword trade too.
const AGREED: &str = "agreed";
/// She, or the AI from her own words, named the trade at step 5.
const NAMED: &str = "named";
/// INT-015's fallback trade was applied.
const FALLBACK: &str = "fallback";
/// One trade the question offers, in order.
const OPTION: &str = "trade_option";
/// The trade INT-015's fallback applies.
const FALLBACK_TRADE: &str = "trade_fallback";
/// An option a reply that chose none refused (D-7609).
const REFUSED: &str = "trade_refused";
/// The job type the AI was sure of, folded as `order_dispatch::write_pairs` folds a label.
const AI_JOB: &str = "trade_ai_job";
/// The AI's trade when it was only fairly sure of it (D-7614).
const UNSURE: &str = "trade_ai_unsure";
/// The trade of a reading that came back during a 911 hold, or [`NONE`].
const HELD: &str = "trade_held";
/// The one trade her words named before a re-trade to another (D-7609).
const WAS: &str = "trade_was";

/// What step 5 does after the second opinion.
pub(crate) enum Gate<T> {
    /// The AI turn takes the step after the commit (AI-029).
    HandedOff,
    /// The step waits for her answer; the texts queued, if any.
    Asked(Vec<T>),
    /// Go on with this place, re-read when its trade changed.
    Go(Place),
}

/// Where the second opinion of a request stands.
struct Opinion {
    /// How many times the trade question was asked.
    asked: i64,
    /// Whether it is settled, so no reading or question follows.
    settled: bool,
}

async fn opinion(tx: &mut PgConnection, conversation: Uuid) -> Result<Opinion, IntakeError> {
    sqlx::query_as!(
        Opinion,
        r#"SELECT count(*) FILTER (WHERE choice = $3) AS "asked!",
             count(*) FILTER (WHERE choice <> $3) > 0 AS "settled!"
           FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2"#,
        conversation,
        OPINION,
        ASKED
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// AI-029, D-7602: whether step 5 of `conversation` at `place` still waits for the AI turn's
/// reading: her trade is unread, or its second opinion was neither taken nor asked. A request
/// already past it (asked "Which fits best?" or its job type before this rule) waits for none.
pub(crate) async fn awaits_reading(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
) -> Result<bool, IntakeError> {
    let Some(trade) = place.trades.first().filter(|_| !place.told) else {
        return Ok(!place.told);
    };
    let state = opinion(tx, conversation).await?;
    Ok(!state.settled
        && state.asked == 0
        && models::latest_answer(tx, conversation, WHICH_FITS)
            .await?
            .is_none()
        && !waits(tx, conversation, trade).await?)
}

/// INT-013, INT-040, INT-021, AI-011, AI-028, AI-029, D-7602: the second opinion on the first
/// trade of `place`, as the module comment says; none when [`none_needed`].
pub(crate) async fn gate<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Gate<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let Some(first) = place.trades.first() else {
        return Ok(Gate::Go(place.clone()));
    };
    let state = opinion(tx, conversation).await?;
    if state.settled {
        return Ok(Gate::Go(place.clone()));
    }
    if state.asked > 0 {
        return answer(tx, sink, request, (place, state.asked), settings).await;
    }
    let Look::Now(pick) = look(tx, sink, request, place).await? else {
        return Ok(Gate::HandedOff);
    };
    let at = msg.received_at;
    let mark = match pick {
        None => NONE,
        Some(pick) if pick.trade == *first => {
            agree(tx, conversation, (place, &pick), at).await?;
            AGREED
        }
        Some(pick) => {
            store_question(tx, conversation, (place, &pick), at).await?;
            return Ok(Gate::Asked(vec![ask(tx, sink, request, settings).await?]));
        }
    };
    models::insert_plain(tx, conversation, (OPINION, mark), at).await?;
    Ok(Gate::Go(place.clone()))
}

/// What [`look`] found.
enum Look {
    /// A reading is out, or handed off now: the AI turn takes the step.
    Later,
    /// The reading to use now, if any.
    Now(Option<AiPick>),
}

/// AI-028, AI-029, INT-021, INT-005, D-7602: the one reading of her description: this turn's, one a
/// 911 hold kept ([`hold_pick`]), one still out, or, when none was made yet, one handed off now.
/// A hand-off past its backstop is not made again: the step goes on with none (AI off).
async fn look<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Look, IntakeError> {
    let at = msg.received_at;
    if none_needed(tx, conversation, place).await? {
        claim_pending(tx, conversation, at).await?;
        return Ok(Look::Now(None));
    }
    if let Some(pick) = read_pick() {
        return Ok(Look::Now(Some(pick)));
    }
    if let Some(trade) = models::latest_answer(tx, conversation, HELD).await? {
        claim_pending(tx, conversation, at).await?;
        let job_type = models::latest_answer(tx, conversation, AI_JOB).await?;
        let sure = unsure_trade(tx, conversation).await?.is_none();
        let pick = (trade != NONE).then_some(AiPick {
            trade,
            job_type,
            sure,
        });
        return Ok(Look::Now(pick));
    }
    if let Some(since) = pending_since(tx, conversation).await? {
        if !overdue(since, at) {
            return Ok(Look::Later);
        }
        claim_pending(tx, conversation, at).await?;
        return Ok(Look::Now(None));
    }
    let words = kept_words(tx, place.job.unwrap_or(conversation)).await?;
    let about = (conversation, sink.page_session());
    let handed = hand_off(tx, msg, about, &without_zip(&words)).await?;
    Ok(if handed { Look::Later } else { Look::Now(None) })
}

/// D-7602: whether no opinion is taken: an ALSO already opened the second trade's job, step 5 was
/// past its first question before this rule, or she already chose an emergency.
async fn none_needed(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
) -> Result<bool, IntakeError> {
    let second = place.trades.get(1);
    Ok(second.is_some_and(|t| place.job_trades.contains(t))
        || !awaits_reading(tx, conversation, place).await?
        || models::latest_answer(tx, conversation, CHOICE)
            .await?
            .is_some())
}

/// INT-005, D-7288, D-7602: keeps the reading of a turn a 911 hold stopped, codes only and once
/// (`none` for no sure trade), so SAFE goes on with it and makes no second call (AI-028).
pub(crate) async fn hold_pick(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if place.trades.is_empty()
        || !awaits_reading(tx, conversation, place).await?
        || models::latest_answer(tx, conversation, HELD)
            .await?
            .is_some()
    {
        return Ok(());
    }
    let pick = read_pick();
    let trade = pick.as_ref().map_or(NONE, |p| p.trade.as_str());
    models::insert_plain(tx, conversation, (HELD, trade), at).await?;
    match pick {
        Some(pick) => keep_sureness(tx, conversation, &pick, at).await,
        None => Ok(()),
    }
}

/// D-7614: the AI's trade, when its reading was only fairly sure of it.
async fn unsure_trade(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<String>, IntakeError> {
    models::latest_answer(tx, conversation, UNSURE).await
}

/// D-7614: stores that the AI was only fairly sure of the trade, or else the job type it was sure of,
/// folded, if any.
async fn keep_sureness(
    tx: &mut PgConnection,
    conversation: Uuid,
    pick: &AiPick,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if !pick.sure {
        return models::insert_plain(tx, conversation, (UNSURE, &pick.trade), at).await;
    }
    let Some(job) = pick.job_type.as_deref() else {
        return Ok(());
    };
    let code = crate::order_dispatch::label_code(job);
    models::insert_plain(tx, conversation, (AI_JOB, &code), at).await
}

/// INT-016, D-7602: records that her trade answer (or the AI's reading with none) named the
/// trade, so no second opinion follows.
pub(crate) async fn named(
    tx: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    models::insert_plain(tx, conversation, (OPINION, NAMED), at).await
}

/// INT-015, INT-005: the open trade question again with no row written; `None` when none is open.
pub(crate) async fn again<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Option<S::Out>, IntakeError> {
    let state = opinion(tx, request.1).await?;
    if state.settled || state.asked == 0 {
        return Ok(None);
    }
    send(tx, sink, request, settings).await.map(Some)
}

/// D-7596, INT-040: the AI read the keyword trade too: its job type joins the stored pairs when her
/// words named none of that trade.
async fn agree(
    tx: &mut PgConnection,
    conversation: Uuid,
    (place, pick): (&Place, &AiPick),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let mut pairs = every_pair(tx, conversation, place).await?;
    if !add_ai_job(&mut pairs, &pick.trade, pick.job_type.as_deref()) {
        return Ok(());
    }
    replace_reading(tx, conversation, (&place.trades, &pairs), at).await
}

/// INT-013, D-103, D-104, D-7614: stores the question's options, fallback and how sure the AI was,
/// codes only, so every asking and reading uses the same ones.
async fn store_question(
    tx: &mut PgConnection,
    conversation: Uuid,
    (place, pick): (&Place, &AiPick),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let question = if pick.sure {
        TradeQuestion::offering(&[&pick.trade], &place.trades)
    } else {
        TradeQuestion::offering_unsure(&pick.trade, &place.trades)
    };
    insert_in_order(tx, conversation, (OPTION, &question.options), at).await?;
    let fallback = (FALLBACK_TRADE, question.fallback.as_str());
    models::insert_plain(tx, conversation, fallback, at).await?;
    keep_sureness(tx, conversation, pick, at).await
}

/// Every code stored under `question`, in order.
async fn codes(
    tx: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<Vec<String>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT choice AS "choice!" FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND choice IS NOT NULL ORDER BY answered_at, id"#,
        conversation,
        question
    )
    .fetch_all(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// The stored question (D-103).
async fn stored_question(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<TradeQuestion, IntakeError> {
    let options = codes(tx, conversation, OPTION).await?;
    let fallback = models::latest_answer(tx, conversation, FALLBACK_TRADE)
        .await?
        .ok_or(IntakeError::Database)?;
    Ok(TradeQuestion { options, fallback })
}

/// Marks one asking and sends the question.
async fn ask<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    models::insert_plain(tx, request.1, (OPINION, ASKED), request.0.received_at).await?;
    send(tx, sink, request, settings).await
}

/// INT-013, INT-012: queues the stored question with its options' names numbered from 1.
async fn send<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let question = stored_question(tx, request.1).await?;
    let names: Vec<String> = question.options.iter().map(|t| trade_label(t)).collect();
    send_options(tx, sink, request, (TRADE_QUESTION, &names), settings).await
}

/// INT-015, INT-012, D-103, D-7602: her reply to the question asked `asked` times: an option moves
/// the job to it, an unusable one asks once more, a second one or "Not sure" applies the fallback,
/// but never a trade she refused in either reply while another is left (D-7609).
/// A picture or an empty reply that names no option is no answer and does not count.
async fn answer<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (place, asked): (&Place, i64),
    settings: Settings,
) -> Result<Gate<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let question = stored_question(tx, conversation).await?;
    let read = question.read(msg.inbound.words);
    if !matches!(read, TradeAnswer::Trade(_))
        && (msg.inbound.words.trim().is_empty() || clarification_picture::<S>(tx, request).await?)
    {
        return Ok(Gate::Asked(Vec::new()));
    }
    if !matches!(read, TradeAnswer::Trade(_)) {
        let refused = question.refused(msg.inbound.words);
        insert_in_order(tx, conversation, (REFUSED, &refused), msg.received_at).await?;
    }
    let (mark, trade) = match question.step(read, u8::try_from(asked).unwrap_or(2)) {
        TradeStep::AskAgain(_) => {
            return Ok(Gate::Asked(vec![ask(tx, sink, request, settings).await?]));
        }
        TradeStep::Chosen(trade) => (CHOSEN, trade),
        TradeStep::Fallback(_) => {
            let refused = codes(tx, conversation, REFUSED).await?;
            // A trade her own words named too is hers to fall back to (D-7614).
            let unsure = unsure_trade(tx, conversation).await?;
            let never = unsure.filter(|trade| !place.trades.contains(trade));
            (
                FALLBACK,
                question.fallback_without(&refused, never.as_deref()),
            )
        }
    };
    models::insert_plain(tx, conversation, (OPINION, mark), msg.received_at).await?;
    retrade(tx, conversation, (place, &trade), msg.received_at)
        .await
        .map(Gate::Go)
}

/// INT-013, INT-015, INT-032, D-105, D-7602: makes `trade` the request's first trade and returns
/// the place re-read. The same job goes on, its link row renamed. Nothing changes when it is first
/// already, or when it has its own job (an ALSO sent while the question was open confirmed both).
async fn retrade(
    tx: &mut PgConnection,
    conversation: Uuid,
    (old, trade): (&Place, &str),
    at: Timestamp,
) -> Result<Place, IntakeError> {
    let was = old.trades.first().filter(|t| *t != trade);
    let Some(was) = was.filter(|_| !old.job_trades.iter().any(|t| t == trade)) else {
        return Ok(old.clone());
    };
    let mut pairs = every_pair(tx, conversation, old).await?;
    let behind_license = pairs.iter().any(|(t, j)| t == was && licensed(t, j));
    let trades = moved(&old.trades, trade, behind_license);
    pairs.retain(|(t, j)| trades.contains(t) || licensed(t, j));
    let offered = stored_question(tx, conversation).await?.options;
    let sure = unsure_trade(tx, conversation).await?.is_none();
    if sure && offered.first().is_some_and(|ai| ai == trade) {
        let job = models::latest_answer(tx, conversation, AI_JOB).await?;
        add_ai_job(&mut pairs, trade, job.as_deref());
    }
    replace_reading(tx, conversation, (&trades, &pairs), at).await?;
    if let Some(job) = old.job {
        rename_link(tx, conversation, (job, trade)).await?;
    }
    // Of two trades she named, the one left may be a job of its own (INT-010, D-7609).
    if old.trades.len() == 1 {
        models::insert_plain(tx, conversation, (WAS, was), at).await?;
    }
    place(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)
}

/// INT-010, D-7609: the trade the keyword rules read before a re-trade gave the request's job
/// `trade`; `None` when `trade` is not the request's first, was never moved, or her words had named
/// two trades. Her later words about the same work still read as that one trade.
pub(crate) async fn was_read_as(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Option<String>, IntakeError> {
    let trades = codes(tx, conversation, TRADE_READING).await?;
    if trades.first().is_none_or(|first| first != trade) {
        return Ok(None);
    }
    models::latest_answer(tx, conversation, WAS).await
}

/// D-7602, INT-032, D-105: the request's trades with `trade` first. A second keyword trade she did
/// not choose stays, so ALSO still starts it as `two_jobs` told her. The first goes, except that it
/// changes places with a chosen second one, unless it named a job type `behind_license`: a trade
/// that stays keeps its pairs to itself (`order_dispatch::legacy_rows`), and that one must stay a
/// candidate of this job, so "Which fits best?" asks about it.
fn moved(old: &[String], trade: &str, behind_license: bool) -> Vec<String> {
    let mut trades = vec![trade.to_owned()];
    let swapped = !behind_license && old.iter().any(|t| t == trade);
    let rest = old.iter().skip(usize::from(!swapped));
    trades.extend(rest.filter(|t| *t != trade).cloned());
    trades
}

/// D-105: whether the stored pair sits behind a license, so it stays a candidate.
fn licensed(trade: &str, label: &str) -> bool {
    matches!(
        pair_kind(trade, label),
        PairKind::Boundary(_) | PairKind::LicensedOnly(_)
    )
}

/// D-7596: adds the AI's job type of `trade` unless `pairs` already name one of it; whether it did.
fn add_ai_job(pairs: &mut Vec<Pair>, trade: &str, job_type: Option<&str>) -> bool {
    let Some(job_type) = job_type.filter(|_| !pairs.iter().any(|(t, _)| t == trade)) else {
        return false;
    };
    pairs.push((trade.to_owned(), job_type.to_owned()));
    true
}

/// D-4602: every stored pair of the request, whichever of its trades reads it back.
async fn every_pair(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
) -> Result<Vec<Pair>, IntakeError> {
    let mut all = Vec::new();
    for trade in &place.trades {
        for pair in stored_pairs(tx, conversation, trade).await? {
            if !all.contains(&pair) {
                all.push(pair);
            }
        }
    }
    Ok(all)
}

/// D-4602, D-7602: replaces the request's `trade_reading` rows and its pair set, whole, since the
/// readers take only the newest set. Runs before step 5's first question, so no `job_set` exists.
async fn replace_reading(
    tx: &mut PgConnection,
    conversation: Uuid,
    (trades, pairs): (&[String], &[Pair]),
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 \
         AND (question_id = $2 OR starts_with(question_id, $3))",
        conversation,
        TRADE_READING,
        JOB_TYPE
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    insert_in_order(tx, conversation, (TRADE_READING, trades), at).await?;
    write_pairs(tx, conversation, pairs, at).await
}

/// One `question` row per code, a microsecond apart from `at`, so they read back in order.
async fn insert_in_order(
    tx: &mut PgConnection,
    conversation: Uuid,
    (question, codes): (&str, &[String]),
    at: Timestamp,
) -> Result<(), IntakeError> {
    for (n, code) in (0_i64..).zip(codes) {
        let when = at + SignedDuration::from_micros(n);
        models::insert_plain(tx, conversation, (question, code), when).await?;
    }
    Ok(())
}

/// D-7602: `job`'s link row (`job.<trade>.<part>`) names `trade`; its part, job and time stay.
async fn rename_link(
    tx: &mut PgConnection,
    conversation: Uuid,
    (job, trade): (Uuid, &str),
) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.intake_answer \
         SET question_id = 'job.' || $3 || '.' || split_part(question_id, '.', 3) \
         WHERE conversation_id = $1 AND question_id LIKE 'job.%' AND choice = $2",
        conversation,
        job.simple().to_string(),
        trade
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(|_| IntakeError::Database)
}

#[cfg(test)]
mod tests {
    //! The pure parts of a re-trade (TD-INT-22; INT-013, INT-032, D-105, D-7596, D-7602).
    use super::*;
    use crate::matching::keyword_reading;

    fn owned(trades: &[&str]) -> Vec<String> {
        trades.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn td_int_22_the_chosen_trade_comes_first() {
        for (old, chosen, licensed, new) in [
            (&["a"][..], "c", false, &["c"][..]),
            (&["a", "b"], "c", false, &["c", "b"]),
            (&["a", "b"], "c", true, &["c", "b"]),
            (&["a", "b"], "b", false, &["b", "a"]),
            (&["a", "b"], "b", true, &["b"]),
        ] {
            let got = moved(&owned(old), chosen, licensed);
            assert_eq!(got, owned(new), "{old:?} + {chosen}, {licensed}");
        }
    }

    /// Every license-boundary and licensed-only pair the keyword rules read stays a candidate.
    #[test]
    fn td_int_22_licensed_pairs_are_kept() {
        for words in ["the pipe is leaking", "my water heater died", "pool heater"] {
            let read = keyword_reading(words);
            let pairs: Vec<_> = read.boundary.iter().chain(&read.licensed_only).collect();
            assert!(!pairs.is_empty(), "{words}");
            for (trade, label) in pairs {
                assert!(licensed(trade, label), "{trade}: {label}");
            }
        }
        assert!(!licensed("handyman", "no such job type"));
    }

    #[test]
    fn td_int_22_the_ai_job_type_never_joins_her_own() {
        let mut pairs = vec![("a".to_owned(), "x".to_owned())];
        assert!(!add_ai_job(&mut pairs, "a", Some("y")));
        assert!(!add_ai_job(&mut pairs, "b", None));
        assert!(add_ai_job(&mut pairs, "b", Some("y")));
        assert_eq!(pairs.len(), 2);
    }
}
