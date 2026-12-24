//! The one walker of INT-043's order on the text paths after the consent text (D-4360, T671).
//!
//! The steps are in the child files (D-7626): `coverage` and `trade_questions` (step 5), `unsure`
//! (INT-040), `timing` (steps 6 to 8 and 11; INT-030, INT-039), `cards` (step 12 and its timer;
//! INT-041, QH-001), `second_job` (INT-032) and `follow_up` (INT-010). `sinks` says where a message
//! goes, `page` is the web page's path and `pairs` the stored job types.
//!
//! `replies::reply_in` calls it last, inside the reply's transaction, only for a text that nothing
//! earlier ended and that moves on (no 911 text or alarm question opened, INT-004, INT-037).
//! Under `models::lock_homeowner` it reads where the request is from stored rows only ([`Place`]:
//! the `zip` asked rows, the property's `zip_property` link, the `trade_reading` rows,
//! the `trade_check` marker, the request's first job and a 911 text waiting for SAFE), and calls
//! the existing step functions; it never re-implements a step's rule.
//!
//! [`first_text`] stores up to two `trade_reading` rows, opens her first job at once ([`open_job`],
//! property `none`, no INT-009 lookup) when the text names a trade and opens a job (INT-007), keeps
//! its scrubbed words once through `order::keep_words` (PRIV-008), and asks the ZIP after the
//! consent text (CON-031). [`reply_step`] sends nothing for a request T856's guard refuses
//! (`consent_guard::may_queue`, CON-021, D-5848; CON-009) or while a 911 text waits for SAFE (INT-005). SAFE, and a reply that answered an open
//! INT-037 question (its `emergency_beep` row carries the reply's inbox ID), are never a step
//! answer: they go to the open step ([`ask_open_again`]: the ZIP question when never asked, its
//! text again with no row written when asked and her town is not stored, else nothing), so the one
//! ZIP re-ask is neither used nor renewed (D-4441). Any other reply asks the ZIP when it never was,
//! else is read by `zip_step::answer_zip`; once her town is stored the trade check tells the
//! coverage (`routing::apply` for a closed category, else `routing::tell_coverage` with
//! `quotes::api::pair_coverage`'s count). With no trade read, each later reply is the trade
//! answer (the ZIP reply itself too, "86403 my sink leaks"); its job opens through [`open_job`]
//! keyed with her new property, never `begin_job`; a reply naming no trade gets `trade_ask`,
//! asked twice at most, then nothing (D-4441). Step 11 (`order::ask_last_question`, once per request) is called last, only once step 5
//! told the coverage (the `trade_check` marker; D-3702, D-4441), and not in a turn that sent a
//! SPLIT offer ([`offered_now`]): it waits for her next reply, so SPLIT reaches [`second_job`].
//!
//! Steps 6 to 8 (T672, D-4360, D-4822): once step 5 told the coverage, [`open_step`] reads the
//! open step from the stored rows and [`ask_step`] asks it in the same turn (not in a SPLIT
//! offer's): "How soon?" (`service::ask_how_soon`), the day after answer 4, the emergency-or-regular
//! choice (`service::offer_emergency_choice`: at night the INT-033 count first, none offered at N
//! of 0), then the trade questions ([`questions`], `order::bank_turn`) and, when they are done,
//! step 11. Each later reply answers the open step ([`timing_answer`]: `service::answer_how_soon`,
//! `order::answer_day`, `order::choose_with_card` with the card it stores first, INT-029); an
//! unreadable one gets the question again. The choice is due after answer 1, or after any answer
//! but 4 when a 911 text was queued before it (INT-006); a 911 text queued later (a smell answer,
//! [`hold_911`]) holds the order until SAFE, which resumes at the open step ([`ask_open_again`]).
//! An Emergency choice stored before her town is released when the ZIP comes in ([`zip_answer`]).
//! TXT-041's Spanish line follows the first reply ([`first_text`]).
//!
//! Steps 9 and 10 (T675, D-4360, D-5251): when the trade questions are done, [`questions`] hands
//! the turn to `photos::photo_steps` (the photo ask, her YES or REMOVE for each stored photo, the
//! look questions of a `design: true` category), which calls step 11 once they end. A picture
//! text (its `photo_pending` marker, written by the inbound route) never moves them on; the
//! `intake.picture_text` task's photo step does (`picture_text.rs`). Her card carries only the
//! photos she confirmed (`photos::confirmed_photos`, INT-044, CARD-013).
//!
//! INT-032's two jobs (T711, D-4439, corrected by T717, D-4441): a first text whose two
//! `trade_reading` rows opened the first trade's job gets the `two_jobs` text once, right after
//! the first ZIP question in the same turn ([`ask_first_zip`]): at the first text on the clear
//! path, after SAFE or the INT-037 answer on the 911 and alarm paths, never during a SAFE hold.
//! [`second_job`] runs before the step's answer: SPLIT or DIVIDIR (`routing::is_split_reply`)
//! counts only as the first page or carrier reply after the turn that sent a SPLIT offer (its
//! [`SPLIT_OFFER`] marker, written beside the `trade_check` marker) and opens the offer's other
//! trade; ALSO or TAMBIÉN (`matching::starts_second`), never while the name-and-address question
//! is open, in a request whose two `trade_reading` rows came from its first text and whose second
//! trade has no job link yet, opens the second trade's job. Both open through [`open_job`] (ALSO
//! with property `none`, SPLIT keyed with her newest property; no INT-009 lookup, no INT-007 word
//! count), never `begin_job` (which refuses a one-word reply) or `routing::split_request`, answer
//! no step and get the open question again ([`ask_open_again`]); an ALSO's coverage line goes
//! through `routing::tell_coverage` at once when step 5 is done, else right after the first job's.
//! Any other ALSO or SPLIT goes on as any other reply; no step sends during a SAFE hold (`safe_again` does).
//!
//! Step 12 (T673, D-4360, D-4880, D-5039): `replies::answer_name_address` calls
//! [`show_card_step`] once her name and address are stored. It builds the card from her kept words
//! ([`card_in`]) and shows it through `order::show_built_card` (INT-041: the card text when it
//! fits 2 segments, else her page link), which queues the 30-minute `intake.card_timer`. It is
//! skipped, with nothing built, stored or sent, when the request has no job, step 5 never told
//! the coverage, the job was chosen as an emergency (its card went at the choice, INT-029), a 911
//! text waits for SAFE or T856's guard refuses the request; any failure after that is an error. While a
//! card row exists the next reply goes to [`card_answer`] before any other step: a shown card to
//! `summary_step::answer_card` (EDIT or SEND; any other reply sends nothing and the timer goes
//! on), and the reply after EDIT is kept through `order::keep_words` (PRIV-008) and the new card
//! shown. [`ask_open_again`] shows a shown, waiting card again ([`card_again`]).
//! When her name and address were stored during a SAFE hold, so no card was shown, SAFE shows it
//! for the first time ([`card_first`], D-5041); START never does.
//!
//! The trade questions (T716, D-4441, D-4602, D-4777): every keyword pair of the first text (or of
//! a trade answer) is stored as one set of `job_type.<trade>` step markers, codes only
//! ([`store_pairs`]), and step 5, the card and the trade questions read the newest set back
//! ([`stored_pairs`], [`rebuilt`], [`final_pairs`]); "Which fits best?" ([`fit_turn`]) comes
//! before the coverage line when `matching::candidates` calls for it, and the count carries the
//! pairs, each under its own trade's license. A two-word first text naming a trade has its
//! scrubbed words held under the request's own ID until the ZIP's turn keeps them for its job
//! ([`keep_held_words`], D-5400).
//!
//! What the AI reads at step 5 (D-7601; INT-049, AI-028): a first text of more than two words
//! naming no keyword trade is held the same way, any ZIP cut ([`read_first`]). The hand-off holds
//! that description and the reply's words less any ZIP ([`named_trade`]), so a bare ZIP with
//! nothing held makes no call. The hold becomes the job's kept words when the trade answer opens
//! the job (LIC-017 reads them), and `models::close_request` deletes the hold
//! of a request that opened no job.
//!
//! The second opinion (D-7602; INT-013, INT-015, INT-040): with a keyword trade read, step 5 first
//! passes `trade_opinion::gate`, which hands her kept words to the AI once per request and asks the
//! numbered trade question when the AI is sure of another trade, before any job type question,
//! coverage line, card or release.
//!
//! A ZIP reply, a trade answer, a trade question's reply, a "Which fits best?" reply, ALSO or SPLIT is never kept as words
//! (INT-049). No words or ZIP are logged.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::arizona;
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

/// One stored candidate: (catalog category ID, job type label) (D-4602).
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
/// The INT-032 "That's 2 jobs" text a first message naming two trades gets (T711).
pub(crate) const TWO_JOBS_TEMPLATE: &str = "two_jobs";
/// The step marker written when the trade check sent the SPLIT offer; its choice is the trade
/// SPLIT would open (INT-032, D-1020).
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
/// choice the folded label (D-4602, D-4618).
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
/// "Which fits best?" with its numbered options (INT-014, T716).
pub const WHICH_FITS_TEMPLATE: &str = "which_fits";
/// The one question asked at step 5 when her words named no trade (D-4441, T716).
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
    .map_err(|_| IntakeError::Database)
}

/// Locks the request's homeowner and reads its [`Place`]; `None` for a closed or unknown request.
async fn locked(db: &mut PgConnection, conversation: Uuid) -> Result<Option<Place>, IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Ok(None);
    };
    models::lock_homeowner(db, homeowner).await?;
    Ok(place(db, conversation).await?.filter(|p| p.open))
}

/// CON-031, INT-043, PRIV-008, INT-007, INT-009, TXT-041: the first text of a new request, after
/// the consent text (and the 911 text or alarm question), as the module comment says: TXT-041's
/// Spanish line once, then the ZIP question. Its texts join `handled`'s.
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
/// (INT-007, INT-049, PRIV-008, D-7601).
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

/// INT-049, INT-032, CON-031, D-4441: the first ZIP question, then, when the request's first text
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
/// never joins another request's job (D-4360, D-4439, D-4441).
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

/// INT-043, INT-049, INT-025, INT-037, INT-016, INT-017, INT-027, CON-009, D-3702, D-4441: one
/// reply in open request `conversation` that moved on (`screened` is clear or SAFE), as the module
/// comment says. Returns the texts queued, in order; none for a request `consent_guard::may_queue` refuses (D-5848).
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

/// AI-029, INT-005, INT-043, INT-021, CON-009 (T299, D-2065): the handed-off reading step of
/// `msg` in request `conversation`, run by `ai_turn` after the webhook committed, with the pick
/// `ai_turn::read_pick` gives (the AI's) or the keyword reading. Like every entry outside the
/// webhook's transaction, after taking the lock it queues nothing, leaves the hand-off
/// unclaimed and schedules the wait while a 911 text waits for SAFE or T856's guard refuses the
/// request (as [`reply_step`]; after SAFE [`open_question_again`] asks it, D-7288); `None` when it took nothing (also when the hand-off was taken or
/// superseded), else the texts queued: step 5 while it awaits the reading and her town is stored,
/// then the open step as [`reply_step`] asks it.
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

/// AI-029, INT-005, INT-038, INT-043, INT-021 (T1006, D-7308): [`ai_answer`] for a page hand-off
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
    // T723: a clarification turn returns coverage only, never a timing or bank question.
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

/// INT-037, D-361, D-4441: whether this reply answered an open INT-037 question (its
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
    .map_err(|_| IntakeError::Database)
}

/// INT-049, INT-025, INT-037, CON-009, D-4441: the open question asked again after SAFE, an
/// INT-037 answer (or, for T691, START), as the module comment says: the ZIP question when it was
/// never asked (`ask_zip`), its text again with no row written when it was asked and her town is
/// not stored, so the one re-ask is neither used nor renewed; at step 5 an asked `trade_ask` or
/// "Which fits best?" again, with no row written ([`open_question_again`], INT-014); nothing
/// while a SAFE hold waits, nothing is open, the request is closed or `consent_guard::may_queue` refuses the
/// request (D-5848). A first ZIP
/// question goes through [`ask_first_zip`] (INT-032's `two_jobs` after it, D-4441).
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
    .map_err(|_| IntakeError::Database)
}

/// OPS-041: distinct requests in the Arizona month through this turn; T704 reuses this helper.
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
    .map_err(|_| IntakeError::Database)
}

#[cfg(test)]
mod tests;
