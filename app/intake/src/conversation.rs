//! What opens a job, duplicates, exact answers, the name and address, and the under-18 reply
//! (INT-007 to INT-012, INT-027, INT-032, INT-038; rust brain R5, R6, R11).
//!
//! A request's jobs are kept as `intake.intake_answer` rows named `job.<trade>.<property>` whose
//! choice is the job ID (D-993): no table of its own, so a job link holds IDs and codes only. The
//! rules are in [`crate::rules`]; this file is the database side. [`begin_job`] is the one
//! job-opening path: the first job of a request, and the second job after an ALSO reply (INT-032;
//! the two-trade detection and the reply are T042's). [`stop_if_under_18`] sends the one INT-038
//! reply and closes the request, even one already closed, and cancels her jobs sender-wide
//! (D-6047; a refused reply still commits, D-5982). The name-and-address answer goes to the
//! vault and nowhere else
//! (INT-027, D-146): nothing in this file touches an AI. A new job's no-reply wait and each
//! reply's restart of it are `handlers`' (INT-019).
//!
//! T212 places the photo and design steps in INT-043's order ([`after_questions`], which T162
//! reads from `order.rs`, the one order): after the
//! trade questions come the photos (INT-044, `photos.rs`), then in a `design: true` category the
//! look pictures or, before the AI may read photos, a few words on the look, then the concept image
//! while its switch is on (INT-045, INT-046, `design.rs`), then the name and address (INT-027).

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::Guarded;
use laftly_jobs::api::{JobStatus, LineCloseReason, create, current, move_to, queue_line_close};
use laftly_messaging::api::{Language, render};
use laftly_ops::api::{Actor, AuditEntry, Change, Severity, audit, raise_alert_once};
use laftly_privacy::api::{Vault, set_name_address};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::address_wait::address_arrived;
use crate::handlers::{PageReply, page_reply, queue_body, restart_no_reply, schedule_no_reply};
use crate::models::{self, IntakeError};
use crate::order::{Path, Step, order};
use crate::reply_words;
use crate::rules::{
    AgeStop, NAME_ADDRESS_TEMPLATE, UNDER_18_TEMPLATE, accepts_word_answer, age_stop,
    joins_open_job, opens_job, pick_option, split_name_address, wanted_language,
};
use crate::service::{Queued, TextIn};

/// The stored question of a message the homeowner sent to the request (INT-010's clock).
const HEARD: &str = "heard";
/// The stored question holding the vault contact of the name-and-address answer (INT-027).
pub(crate) const ADDRESS_CONTACT: &str = "address_contact";
/// The stored question marking each name-and-address ask, with no words: the question is open
/// while its latest row is newer than the latest [`ADDRESS_CONTACT`] answer (INT-027, D-3701).
pub(crate) const NAME_ADDRESS_ASKED: &str = "name_address_asked";

/// What a message asks [`begin_job`] to open (INT-007 to INT-009).
#[derive(Debug, Clone, Copy)]
pub struct JobStart<'a> {
    /// The request the message belongs to.
    pub conversation: Uuid,
    /// The scrubbed words of the message (the length and cancel checks read them).
    pub words: &'a str,
    /// The message holds a 911-list keyword (INT-007, D-138).
    pub emergency: bool,
    /// The catalog trade code of the job, such as `plumbing`.
    pub trade: &'a str,
    /// When the message arrived.
    pub at: Timestamp,
}

/// One step of INT-043's order after the trade questions (steps 9 to 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterQuestions {
    /// The photo asks (INT-044).
    Photos,
    /// "Have any pictures of the look you want?" (INT-045).
    LookPictures,
    /// Before the AI may read photos: the look in a few words, for the project file (INT-045).
    DescribeLook,
    /// One labeled concept image from the project file, while "Concept images" is on (INT-046).
    ConceptImage,
    /// The first name and street address (INT-027).
    NameAddress,
}

/// INT-043, INT-044 to INT-046, D-433, D-446: the steps after the trade questions for a job in
/// `category`, read from [`crate::order::order`]'s steps 9 to 11. No photo ask and no
/// look-pictures ask while a 911 text waits for SAFE (`safe_hold`, INT-044): the steps start again
/// once she answers SAFE. The look steps come only in a `design: true` range category; the look
/// in a few words only until the AI may read photos (`ai_reads_photos`, AI-016); the concept image
/// only while `concept_on`.
#[must_use]
pub fn after_questions(
    category: &str,
    safe_hold: bool,
    (ai_reads_photos, concept_on): (bool, bool),
) -> Vec<AfterQuestions> {
    let design = crate::design::is_design_category(category);
    let mut steps = Vec::new();
    for step in order(Path::Regular, false) {
        if step == Step::Photos && !safe_hold {
            steps.push(AfterQuestions::Photos);
        } else if step == Step::Design && design {
            if !safe_hold {
                steps.push(AfterQuestions::LookPictures);
            }
            if !ai_reads_photos {
                steps.push(AfterQuestions::DescribeLook);
            }
            if concept_on {
                steps.push(AfterQuestions::ConceptImage);
            }
        } else if step == Step::NameAddress {
            steps.push(AfterQuestions::NameAddress);
        }
    }
    steps
}

/// What [`begin_job`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// A new job, created now.
    Created(Uuid),
    /// The homeowner already has an active job for this property and trade (INT-009).
    Existing(Uuid),
    /// The message opens no job (INT-007, INT-008), or the request is closed or unknown.
    Refused,
}

/// Opens the job for `start`, unless the message cannot open one (INT-007, INT-008, D-138) or the
/// homeowner already has an active job for the same property and trade (INT-009). One transaction
/// holds the homeowner's row, so two messages at once open one job. The ALSO reply's second job
/// comes through here too, with the second trade (INT-032).
///
/// # Errors
///
/// [`IntakeError::BadTrade`], [`IntakeError::Job`], [`IntakeError::Audit`] or
/// [`IntakeError::Database`]; nothing is kept on an error.
pub async fn begin_job(db: &mut PgConnection, start: &JobStart<'_>) -> Result<Opened, IntakeError> {
    if !opens_job(start.words, start.emergency) {
        return Ok(Opened::Refused);
    }
    let Some((homeowner, true)) = models::conversation_state(db, start.conversation).await? else {
        return Ok(Opened::Refused);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    // INT-038, D-6062: a stop may have closed the request while we waited.
    if !models::lock_conversation(&mut tx, start.conversation).await? {
        return Ok(Opened::Refused);
    }
    let property = models::latest_property(&mut tx, homeowner).await?;
    let kind = job_kind(start.trade, property)?;
    let earlier = job_kind(start.trade, None)?;
    if let Some(job) = models::active_job(&mut tx, homeowner, &[kind.clone(), earlier]).await? {
        tx.commit().await.map_err(|_| IntakeError::Database)?;
        return Ok(Opened::Existing(job));
    }
    let job = create(
        &mut tx,
        start.at,
        start.emergency,
        Actor::Homeowner(homeowner),
    )
    .await
    .map_err(|_| IntakeError::Job)?;
    let choice = job.simple().to_string();
    models::insert_plain(&mut tx, start.conversation, (&kind, &choice), start.at).await?;
    models::set_first_job(&mut tx, start.conversation, job).await?;
    schedule_no_reply(&mut tx, (job, start.conversation)).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Opened::Created(job))
}

/// The stored name of a job link: trade and the first 12 hex digits of the property ID, or `none`
/// before the ZIP and area check (INT-009).
fn job_kind(trade: &str, property: Option<Uuid>) -> Result<String, IntakeError> {
    let valid = !trade.is_empty()
        && trade.len() <= 40
        && trade.starts_with(|c: char| c.is_ascii_lowercase())
        && trade
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid {
        return Err(IntakeError::BadTrade);
    }
    let part = property.map_or_else(
        || "none".to_owned(),
        |p| p.simple().to_string()[..12].to_owned(),
    );
    Ok(format!("job.{trade}.{part}"))
}

/// Atomically records the homeowner's message time for INT-010 and restarts every
/// Intake job's no-reply wait with its reminder and close (INT-019, D-807).
///
/// # Errors
///
/// [`IntakeError::Job`] or [`IntakeError::Database`].
pub async fn hear(
    db: &mut PgConnection,
    conversation: Uuid,
    msg: &TextIn<'_>,
) -> Result<(), IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let ids = (conversation, msg.inbox_id);
    models::insert_answer(&mut tx, ids, (HEARD, "msg"), msg.received_at).await?;
    for job in models::request_jobs(&mut tx, conversation).await? {
        restart_no_reply(&mut tx, (job, conversation), msg.received_at).await?;
    }
    tx.commit().await.map_err(|_| IntakeError::Database)
}

/// The job a message at `now` joins even if it is read as another trade: the homeowner's newest
/// job when `now` is inside `window` of the last homeowner message to it (INT-010). After the
/// window, a message of the same trade is T042's word-overlap rule.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] or [`IntakeError::Database`].
pub async fn joining_job(
    db: &mut PgConnection,
    conversation: Uuid,
    now: Timestamp,
    window: SignedDuration,
) -> Result<Option<Uuid>, IntakeError> {
    let (homeowner, _) = models::conversation_state(db, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let newest = models::newest_job(db, homeowner).await?;
    Ok(newest.and_then(|(job, last)| joins_open_job(last, now, window).then_some(job)))
}

/// What [`record_answer`] did with a reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recorded {
    /// Stored, with this choice code.
    Stored(String),
    /// The request is closed or unknown: the answer counts for nothing (INT-011).
    Closed,
    /// No option matched exactly: ask again (INT-011).
    Unclear,
}

/// One answer to one intake question.
#[derive(Debug, Clone, Copy)]
pub struct Answer<'a> {
    /// The request.
    pub conversation: Uuid,
    /// The question bank ID (lower case letters, digits, `_` and `.`).
    pub question: &'a str,
    /// The options as (code, phrase), or `None` for a free-answer question.
    pub options: Option<&'a [(&'a str, &'a str)]>,
    /// The scrubbed words of the reply.
    pub words: &'a str,
    /// The inbound text that answered, and when.
    pub reply: (Uuid, Timestamp),
}

/// Stores a reply as the answer to a question, only for a request that is still open and only on
/// an exact word match (INT-011): "ok" inside "broke" is not an answer. A free-answer question
/// accepts any words, such as "the AC one", "Yes!" or "my email is ..." (INT-012); the words
/// themselves are not stored, only the code `text`.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn record_answer(
    db: &mut PgConnection,
    answer: &Answer<'_>,
) -> Result<Recorded, IntakeError> {
    let open = models::conversation_state(db, answer.conversation).await?;
    if !matches!(open, Some((_, true))) {
        return Ok(Recorded::Closed);
    }
    let choice = match answer.options {
        Some(options) => pick_option(answer.words, options),
        None => accepts_word_answer(answer.words).then_some("text"),
    };
    let Some(choice) = choice else {
        return Ok(Recorded::Unclear);
    };
    let ids = (answer.conversation, answer.reply.0);
    models::insert_answer(db, ids, (answer.question, choice), answer.reply.1).await?;
    Ok(Recorded::Stored(choice.to_owned()))
}

/// The INT-038 reply, if the sender stated an age under 18 or said they are in school; the stop
/// holds whoever closed the request first (D-6047 B): closed or not, it closes her open requests,
/// cancels the request's own jobs and, on her other requests, every non-final job but Payment
/// pending and Connected (D-6062), replies once per inbound (subject `[conversation, inbox]`) and
/// answers `Some`. Under 13, every request of hers and its data are deleted except the consent and
/// opt-out record, and `purge_contact` clears her vault contact (phone kept), in this transaction
/// (PRIV-007, D-4142, `age_purge`). `msg.contact` must be the request's homeowner. The caller
/// screens for an emergency first (INT-002), so its 911 text is already queued before this one.
///
/// D-5982 (child safety): the text is `None` only when the consent guard refused it with
/// [`IntakeError::NoConsent`] (mapped by `text_unless_refused`); the close, the job cancels, the
/// under-13 purge and the audit row then commit all the same. It never answers `Ok(None)` for a
/// stated age under 18 because of a refusal, never makes a [`Queued`] and never skips the guard.
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`], [`IntakeError::Audit`], [`IntakeError::Job`],
/// [`IntakeError::Vault`], [`IntakeError::Quotes`], [`IntakeError::UnknownRequest`] or
/// [`IntakeError::Database`]; nothing is kept. Never [`IntakeError::NoConsent`].
pub async fn stop_if_under_18(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<(AgeStop, Option<Queued>)>, IntakeError> {
    stop_with(
        db,
        &crate::routing::ToOutbox(secret),
        (msg, conversation, None),
        spanish_on,
        text_unless_refused,
    )
    .await
}

/// INT-038: close or purge the verified request, returning a page reply, never an SMS.
/// Under the request lock it first checks that `session` is this request's verified page
/// session and `msg.contact` its homeowner; otherwise it closes, cancels, purges and audits
/// nothing (D-5997, D-6464).
///
/// # Errors
/// As [`stop_if_under_18`], or [`IntakeError::UnknownRequest`] for another session or contact.
pub async fn stop_if_under_18_for_page(
    db: &mut PgConnection,
    session: Uuid,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<(AgeStop, Option<PageReply>)>, IntakeError> {
    stop_with(
        db,
        &crate::routing::ToPage(session),
        (msg, conversation, Some(session)),
        spanish_on,
        page_kept,
    )
    .await
}

type Kept<T> = Result<Option<T>, IntakeError>;

/// How a sink's delivery result is kept: a refused text is `None`, a page reply always shows.
type Keep<T> = fn(Result<T, IntakeError>) -> Kept<T>;

/// Why a shared step ends early: nothing to do (`Skip`, the caller sees `None`) or a failure.
/// D-6514: the generic sink bodies carry no `if`, `let ... else` or `match`; every check lives in
/// a non-generic helper that returns `Halt`, so each branch is measured once.
enum Halt {
    Skip,
    Fail(IntakeError),
}

impl From<IntakeError> for Halt {
    fn from(error: IntakeError) -> Self {
        Halt::Fail(error)
    }
}

/// A `Skip` is no error; a `Fail` keeps its error.
fn unless_failed(halt: Halt) -> Result<(), IntakeError> {
    match halt {
        Halt::Skip => Ok(()),
        Halt::Fail(error) => Err(error),
    }
}

/// A finished step is `Some`, a skipped one `None`, a failed one its error (no branch here).
fn kept<T>(done: Result<T, Halt>) -> Kept<T> {
    done.map(Some)
        .or_else(|halt| unless_failed(halt).map(|()| None))
}

/// An age stop after its close and job cancels, before its reply, purge and audit.
struct OpenStop<'c> {
    tx: sqlx::Transaction<'c, sqlx::Postgres>,
    stop: AgeStop,
    homeowner: Uuid,
}

/// INT-038, PRIV-007: one close/cancel/purge transaction for both sinks; a page stop
/// (`request.2`, its session) is authorized under the homeowner lock before anything changes.
async fn stop_with<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid, Option<Uuid>),
    spanish_on: bool,
    keep: Keep<S::Out>,
) -> Result<Option<(AgeStop, Option<S::Out>)>, IntakeError> {
    kept(stop_steps(db, sink, request, spanish_on, keep).await)
}

/// INT-038: open the stop, hand its reply to `sink`, then purge, audit and commit.
async fn stop_steps<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation, page): (&TextIn<'_>, Uuid, Option<Uuid>),
    spanish_on: bool,
    keep: Keep<S::Out>,
) -> Result<(AgeStop, Option<S::Out>), Halt> {
    let mut open = open_stop(db, (msg, conversation), page).await?;
    let queued = keep(age_reply(&mut open.tx, sink, msg, conversation, spanish_on).await)?;
    let stop = finish_stop(open, msg, conversation).await?;
    Ok((stop, queued))
}

/// INT-038, D-6464, D-6047 B: `Skip` without an age stop; otherwise, under the homeowner lock
/// and after the sender check, her requests closed ([`close_requests`], whoever closed the stopped
/// one) and her jobs cancelled sender-wide ([`cancel_sender_jobs`]).
async fn open_stop<'c>(
    db: &'c mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    page: Option<Uuid>,
) -> Result<OpenStop<'c>, Halt> {
    let Some(stop) = age_stop(msg.inbound.words) else {
        return Err(Halt::Skip);
    };
    let Some((homeowner, _)) = models::conversation_state(db, conversation).await? else {
        return Err(Halt::Fail(IntakeError::UnknownRequest));
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    authorize_page(&mut tx, (conversation, msg.contact), page).await?;
    close_requests(&mut tx, (conversation, msg.contact), msg.received_at).await?;
    cancel_sender_jobs(&mut tx, (conversation, msg.contact), msg.received_at).await?;
    Ok(OpenStop {
        tx,
        stop,
        homeowner,
    })
}

/// INT-038, D-6047 B: closes the stopped request if still open (one already closed by
/// `close_if_done`, `closing` or `routing` stays closed and the stop goes on), then her other open
/// request if any: a stop on a closed request can leave a newer one open.
async fn close_requests(
    tx: &mut PgConnection,
    (conversation, contact): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    models::close_request(tx, conversation, at).await?;
    if let Some(other) = models::open_conversation(tx, contact).await?
        && other != conversation
    {
        models::close_request(tx, other, at).await?;
    }
    Ok(())
}

/// INT-038, SEC-029, D-6062, D-6087: both tiers cancel the stopped request's own jobs (its
/// `intake.request_job` rows and `conversation.job_id`, never the `job.*` answers `close_request`
/// deletes) at any non-final status; on her other requests every non-final job except Payment
/// pending and Connected ones (a pick there may be paid; T680 settles those). The status is read
/// through `jobs::current`, never `picks.pick`.
async fn cancel_sender_jobs(
    tx: &mut PgConnection,
    (conversation, contact): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let own = crate::age_purge::own_jobs(tx, conversation).await?;
    for &job in &own {
        cancel_job(tx, job, at, JobOf::Stopped).await?;
    }
    for job in crate::purge::jobs_of_contact(tx, contact).await? {
        if own.contains(&job) {
            continue;
        }
        cancel_job(tx, job, at, JobOf::Other).await?;
    }
    Ok(())
}

/// INT-038, D-6062: the status codes of Payment pending and Connected, the stages where a pick on
/// her other request may be paid, so the age stop leaves that job as it is (SEC-031: compared by
/// code, as `jobs::status` owns the enum).
const PAID_STAGES: [&str; 2] = ["payment_pending", "connected"];

/// INT-038, PRIV-007, D-6047: under 13 purge every request of the sender
/// ([`crate::age_purge::purge_sender`]); then audit and commit the stop.
async fn finish_stop(
    open: OpenStop<'_>,
    msg: &TextIn<'_>,
    conversation: Uuid,
) -> Result<AgeStop, IntakeError> {
    let OpenStop {
        mut tx,
        stop,
        homeowner,
    } = open;
    if stop == AgeStop::Under13 {
        let sender = (homeowner, msg.contact);
        crate::age_purge::purge_sender(&mut tx, sender, msg.received_at).await?;
    }
    audit_stop(&mut tx, conversation).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(stop)
}

/// INT-038, D-6038, D-6464: a page stop (`page`, its session) passes only for this request's
/// verified page session (the web request check alone, no `sms` record) and its homeowner;
/// a text stop (`None`) passes only for the request's homeowner, since the stop now closes,
/// cancels and purges sender-wide by `contact` (D-6047). Kept out of the generic [`stop_steps`]
/// so each branch is one path.
async fn authorize_page(
    tx: &mut PgConnection,
    (conversation, contact): (Uuid, Uuid),
    page: Option<Uuid>,
) -> Result<(), IntakeError> {
    let Some(session) = page else {
        return same_recipient(tx, conversation, contact).await;
    };
    page_reply(
        tx,
        (conversation, session),
        (UNDER_18_TEMPLATE, String::new()),
    )
    .await?;
    same_recipient(tx, conversation, contact).await
}

/// INT-027, INT-038, D-6464: `contact` is `conversation`'s homeowner, else
/// [`IntakeError::UnknownRequest`].
async fn same_recipient(
    tx: &mut PgConnection,
    conversation: Uuid,
    contact: Uuid,
) -> Result<(), IntakeError> {
    let owner = models::recipient(tx, conversation).await?.map(|r| r.0);
    if owner == Some(contact) {
        Ok(())
    } else {
        Err(IntakeError::UnknownRequest)
    }
}

/// INT-038: render the existing age-stop template through the selected sink.
async fn age_reply<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<S::Out, IntakeError> {
    let language = wanted_language(msg.inbound.words, msg.inbound.ai_spanish);
    let subject = [conversation, msg.inbox_id];
    let body = render(UNDER_18_TEMPLATE, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    sink.deliver(
        db,
        (conversation, msg.contact),
        (UNDER_18_TEMPLATE, &subject, body),
    )
    .await
}

/// INT-038: audit a durable close, without the child's words.
async fn audit_stop(tx: &mut PgConnection, conversation: Uuid) -> Result<(), IntakeError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: "intake.under_18_closed",
        subject_kind: "intake.conversation",
        subject_id: conversation,
        change: Change::Action,
    };
    audit(tx, &entry)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Audit)
}

/// INT-038, D-6464: the page stop authorized its session first, so its reply always shows.
fn page_kept(sent: Result<PageReply, IntakeError>) -> Kept<PageReply> {
    sent.map(Some)
}

/// INT-038, PRIV-008, D-5982: the age stop's text as [`stop_if_under_18`] keeps it. A queued
/// text passes through; a text the consent guard refused ([`IntakeError::NoConsent`]) is `None`,
/// so the close, the job cancels, the under-13 purge and the audit row still commit; every other
/// error stays an error, so the stop rolls back. It never makes a [`Queued`] and never asks or
/// skips the guard.
///
/// # Errors
///
/// Every error of `sent` other than [`IntakeError::NoConsent`], unchanged.
pub(crate) fn text_unless_refused(
    sent: Result<Queued, IntakeError>,
) -> Result<Option<Queued>, IntakeError> {
    match sent {
        Ok(queued) => Ok(Some(queued)),
        Err(IntakeError::NoConsent) => Ok(None),
        Err(other) => Err(other),
    }
}

/// INT-038, D-6087: alert when the age stop exhausts its cancellation retries.
pub const AGE_STOP_JOB_OPEN: &str = "intake.age_stop_job_open";

/// INT-038: only another request has the paid-stage exemption (D-6062).
#[derive(Clone, Copy, PartialEq, Eq)]
enum JobOf {
    Stopped,
    Other,
}

/// INT-038, D-6062: re-evaluate final and exempt paid-stage jobs on every read.
fn left_as_is(status: JobStatus, of: JobOf) -> bool {
    status.is_final() || (of == JobOf::Other && PAID_STAGES.contains(&status.code()))
}

/// INT-038, D-6087, D-6090: one initial move plus a bounded number of retries.
/// An applied cancel queues the masked line's close (CALL-009, CALL-010); exhausted
/// retries alert without undoing the stop unless the alert write itself fails.
async fn cancel_job(
    db: &mut PgConnection,
    job: Uuid,
    at: Timestamp,
    of: JobOf,
) -> Result<(), IntakeError> {
    for _ in 0..=JobStatus::ALL.len() {
        let status = current(db, job).await.map_err(|_| IntakeError::Job)?.status;
        if left_as_is(status, of) {
            return Ok(());
        }
        let moved = move_to(db, job, (status, JobStatus::Cancelled), at, Actor::System)
            .await
            .map_err(|_| IntakeError::Job)?;
        if let Guarded::Applied(()) = moved {
            queue_line_close(db, job, LineCloseReason::Cancelled, at)
                .await
                .map_err(|_| IntakeError::Job)?;
            return Ok(());
        }
    }
    alert_if_still_open(db, job, of).await
}

/// INT-038, D-6087: one last read before raising a single open High alert.
async fn alert_if_still_open(
    db: &mut PgConnection,
    job: Uuid,
    of: JobOf,
) -> Result<(), IntakeError> {
    let status = current(db, job).await.map_err(|_| IntakeError::Job)?.status;
    if left_as_is(status, of) {
        return Ok(());
    }
    raise_alert_once(db, AGE_STOP_JOB_OPEN, Severity::High, ("jobs.job", job))
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Alert)
}

/// Asks the name-and-address question (INT-027, D-238): the last intake question, only once the
/// ZIP and area check made a property row; `None` before that. It carries the who-sees-it line
/// and asks nothing about renting or owning (D-437). The transaction that queues it also stores
/// one [`NAME_ADDRESS_ASKED`] row (no words, the ask's time), which opens the question for
/// [`name_address_open`] (D-3701).
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub async fn ask_name_address(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<Queued>, IntakeError> {
    ask_name_address_with(
        db,
        &crate::routing::ToOutbox(secret),
        msg,
        conversation,
        spanish_on,
    )
    .await
}

/// INT-027: return a name/address re-ask to the verified page; mark each successful ask.
/// Dispatch authenticates the session and contact before calling.
///
/// # Errors
/// As [`ask_name_address`], or [`IntakeError::UnknownRequest`].
pub async fn ask_name_address_for_page(
    db: &mut PgConnection,
    session: Uuid,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<PageReply>, IntakeError> {
    ask_name_address_with(
        db,
        &crate::routing::ToPage(session),
        msg,
        conversation,
        spanish_on,
    )
    .await
}

/// INT-027, INT-043: shared marker and transport selection, in one transaction.
pub(crate) async fn ask_name_address_with<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Kept<S::Out> {
    kept(name_address_steps(db, sink, msg, conversation, spanish_on).await)
}

/// INT-027, INT-043: render the ask, hand it to `sink`, mark it asked and commit.
async fn name_address_steps<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<S::Out, Halt> {
    let (mut tx, language) = open_name_address(db, msg, conversation).await?;
    let subject = [conversation, msg.inbox_id];
    let body = render(NAME_ADDRESS_TEMPLATE, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let ask = sink
        .deliver(
            &mut tx,
            (conversation, msg.contact),
            (NAME_ADDRESS_TEMPLATE, &subject, body),
        )
        .await?;
    let asked = (NAME_ADDRESS_ASKED, "asked");
    models::insert_plain(&mut tx, conversation, asked, msg.received_at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(ask)
}

/// INT-027, INT-043: `Skip` unless the request is open and, under the homeowner lock, the ask is
/// due ([`name_address_due`]); otherwise the open transaction and the request's language.
async fn open_name_address<'c>(
    db: &'c mut PgConnection,
    msg: &TextIn<'_>,
    conversation: Uuid,
) -> Result<(sqlx::Transaction<'c, sqlx::Postgres>, Language), Halt> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Err(Halt::Skip);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    if !name_address_due(&mut tx, (conversation, homeowner), msg.contact).await? {
        return Err(Halt::Skip);
    }
    let language = crate::service::request_language(&mut tx, conversation).await?;
    Ok((tx, language))
}

/// INT-027, INT-043: under the homeowner lock, whether the name-and-address ask is due: the
/// sender is the request's homeowner (else [`IntakeError::UnknownRequest`]), the request is
/// still open and the area check made a property row.
async fn name_address_due(
    tx: &mut PgConnection,
    (conversation, homeowner): (Uuid, Uuid),
    contact: Uuid,
) -> Result<bool, IntakeError> {
    same_recipient(tx, conversation, contact).await?;
    let state = models::conversation_state(tx, conversation).await?;
    let area = models::latest_property(tx, homeowner).await?;
    Ok(matches!((state, area), (Some((_, true)), Some(_))))
}

/// Whether the open request of vault contact `contact` waits for her name-and-address answer
/// (INT-027, INT-002, D-165, D-3701): its latest [`NAME_ADDRESS_ASKED`] row is newer than its
/// latest `address_contact` answer. Reads only `intake` rows, no words; `false` with no open
/// request or no ask.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn name_address_open(db: &mut PgConnection, contact: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.conversation c
             JOIN intake.homeowner h ON h.id = c.homeowner_id
             WHERE h.contact_id = $1 AND c.closed_at IS NULL
             AND (SELECT max(a.answered_at) FROM intake.intake_answer a
                  WHERE a.conversation_id = c.id AND a.question_id = $2)
               > COALESCE((SELECT max(a.answered_at) FROM intake.intake_answer a
                  WHERE a.conversation_id = c.id AND a.question_id = $3),
                  '-infinity'::timestamptz)) AS "open!""#,
        contact,
        NAME_ADDRESS_ASKED,
        ADDRESS_CONTACT
    )
    .fetch_one(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// INT-027: the open address question of this exact request, not another of her requests.
pub(crate) async fn name_address_open_for_request(
    db: &mut PgConnection,
    request: Uuid,
) -> Result<bool, IntakeError> {
    let asked = models::latest_answer_time(db, request, NAME_ADDRESS_ASKED).await?;
    let answered = models::latest_answer_time(db, request, ADDRESS_CONTACT).await?;
    Ok(models::asked_since_answer(asked, answered))
}

/// What [`take_name_address`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// Written onto the homeowner's own vault contact, this ID.
    Stored(Uuid),
    /// No street number was given: ask again.
    Again,
    /// The request is closed, or the retention purge treats it as ended (PRIV-007): nothing
    /// written, so a purged contact is never refilled (D-3431).
    Ended,
}

/// How long after a request's job became final, or a jobless request's latest answer, the
/// retention purge clears her contact: the purge's private `CONTACT_DAYS` in `purge.rs`
/// (PRIV-007, D-3431). Keep the two equal.
const PURGE_AFTER_DAYS: i64 = 180;

/// Writes the raw name-and-address answer onto the homeowner's own vault contact, the one
/// `models::recipient` names, never a second contact (INT-027, PRIV-001, PRIV-007, D-146,
/// D-3431), and records that contact's ID as the `address_contact` answer. One transaction:
/// the homeowner row first (lock (2) of the retention lock order, which the contact purge holds
/// while it decides), then only for an open request the purge cannot yet have cleared (see
/// [`within_retention`]), `privacy::api::set_name_address` (lock (3)). Before commit, any pick
/// of the request whose release waited for the address gets its `intake.address_in` event
/// ([`address_arrived`]). The words never reach the AI, the scrubber's output or a log. Pass the
/// raw text, not the scrubbed words.
///
/// # Errors
///
/// [`IntakeError::Vault`], [`IntakeError::Job`], [`IntakeError::UnknownRequest`] or
/// [`IntakeError::Database`]; nothing kept.
pub async fn take_name_address(
    db: &mut PgConnection,
    vault: &Vault,
    (conversation, inbox): (Uuid, Uuid),
    raw: &SecretString,
    at: Timestamp,
) -> Result<Taken, IntakeError> {
    use secrecy::ExposeSecret;
    let Some((name, address)) = split_name_address(raw.expose_secret()) else {
        return Ok(Taken::Again);
    };
    let Some((homeowner, _)) = models::conversation_state(db, conversation).await? else {
        return Err(IntakeError::UnknownRequest);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    if !within_retention(&mut tx, conversation, at).await? {
        return Ok(Taken::Ended);
    }
    let (contact, _) = models::recipient(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let (name, address) = (SecretString::from(name), SecretString::from(address));
    set_name_address(&mut tx, vault, contact, &name, &address)
        .await
        .map_err(|_| IntakeError::Vault)?;
    let hex = contact.simple().to_string();
    models::insert_answer(&mut tx, (conversation, inbox), (ADDRESS_CONTACT, &hex), at).await?;
    address_arrived(&mut tx, conversation, at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Taken::Stored(contact))
}

/// True while the retention purge cannot yet have cleared the request's contact (PRIV-007,
/// D-3431): the request is open, and either one of its jobs is not final
/// (`JobStatus::targets` not empty) or became final less than [`PURGE_AFTER_DAYS`] before the
/// check instant, or it has no job and its latest answer (else its opening) is that recent. The
/// check instant is the later of `at` and database wall time after the homeowner lock.
/// Transaction time can predate a purge that held the lock first (L-1643).
async fn within_retention(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let row = sqlx::query!(
        r#"SELECT c.closed_at IS NULL AS "open!", clock_timestamp() AS "now!",
             GREATEST(c.opened_at, (SELECT max(a.answered_at) FROM intake.intake_answer a
               WHERE a.conversation_id = c.id)) AS "last!"
           FROM intake.conversation c WHERE c.id = $1"#,
        conversation
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(|_| IntakeError::Database)?
    .ok_or(IntakeError::UnknownRequest)?;
    if !row.open {
        return Ok(false);
    }
    let since = at.max(row.now.to_jiff()) - SignedDuration::from_hours(PURGE_AFTER_DAYS * 24);
    let jobs = models::request_jobs(db, conversation).await?;
    if jobs.is_empty() {
        return Ok(row.last.to_jiff() > since);
    }
    for job in jobs {
        let found = current(db, job).await.map_err(|_| IntakeError::Job)?;
        if !found.status.targets().is_empty() || found.status_at > since {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Renders one text to `recipient` under `subject` (TXT-011) and queues it through
/// `handlers::queue_body`, so T856's guard decides it (CON-021, CON-007, D-5848).
///
/// # Errors
///
/// [`IntakeError::Template`], or `queue_body`'s.
pub(crate) async fn queue_text(
    db: &mut PgConnection,
    secret: &SecretString,
    recipient: Uuid,
    (template, language): (&'static str, Language),
    subject: &[Uuid],
    spanish_on: bool,
) -> Result<Queued, IntakeError> {
    let body = render(template, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    queue_body(db, secret, (recipient, template), subject, &body).await
}

/// The CON-001 reply to a business owner's message, with the sign-up link (INT-020, D-132).
pub const BUSINESS_SIGNUP_TEMPLATE: &str = "business_signup_reply";

/// D-132's widened business-intent phrase list, folded (apostrophes dropped, accents plain).
const BUSINESS_PHRASES: &[&str] = &[
    "get on your list",
    "put me on your list",
    "add me to your list",
    "im a contractor",
    "i am a contractor",
    "we are a contractor",
    "send me jobs",
    "send me leads",
    "send us jobs",
    "send us leads",
    "looking for leads",
    "looking for more work",
    "list my business",
    "add my business",
    "sign up my business",
    "join your network",
    "become a provider",
    // L-1645: keep appointment questions on the homeowner path.
    "can i work for you",
    "can we work for you",
    "could i work for you",
    "could we work for you",
    "i can work for you",
    "we can work for you",
    "i want to work for you",
    "we want to work for you",
    "id like to work for you",
    "wed like to work for you",
    "i would like to work for you",
    "we would like to work for you",
    "soy contratista",
    "somos contratistas",
    "mandame trabajos",
    "registrar mi negocio",
];

/// What may stand between a negation and the business phrase it refuses ("don't WANT TO get on your
/// list", L-1648), longest first. A bare "you" is not here: "why don't you send me jobs" asks for them.
const REFUSAL_LINKS: &[&str] = &[
    "want you to",
    "need you to",
    "want to",
    "need to",
    "please",
    "ever",
    "quiero",
    "necesito",
];

/// INT-020, CON-001, D-132: whether scrubbed `words` show business intent by the phrase list, as
/// whole words (the AI second opinion ships with T394, D-3881). "I need a contractor" does not, and
/// neither does a phrase she refuses ([`refused_phrase`]).
#[must_use]
pub fn shows_business_intent(words: &str) -> bool {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let said = reply_words::bare(&all);
    let places: Vec<usize> = (0..all.len())
        .filter(|&i| all[i] != reply_words::CLAUSE)
        .collect();
    let meant =
        |p: &str| reply_words::starts_of(&said, p).any(|i| !refused_phrase(&all[..places[i]], p));
    said == ["work", "for", "you"] || BUSINESS_PHRASES.iter().any(|p| meant(p))
}

/// Whether the words `before` a business phrase refuse it: a negation in the same clause, right
/// before it or before one of [`REFUSAL_LINKS`] ("don't put me on your list", L-1648, D-7632). "I can't
/// get on your list" asks for help, and a bare "no" refuses only a Spanish phrase, since "no im a
/// contractor" answers a question.
fn refused_phrase(before: &[&str], phrase: &str) -> bool {
    let link = REFUSAL_LINKS.iter().find_map(|link| {
        let head = before.len().checked_sub(link.split(' ').count())?;
        before[head..]
            .iter()
            .copied()
            .eq(link.split(' '))
            .then_some(head)
    });
    let spanish = ["soy ", "somos ", "mandame ", "registrar "]
        .iter()
        .any(|start| phrase.starts_with(start));
    let last = before[..link.unwrap_or(before.len())].last();
    last.is_some_and(|w| match *w {
        "cant" | "cannot" => false,
        "no" => spanish,
        w => reply_words::NEGATIONS.contains(&w),
    })
}
