//! Closes jobs when the homeowner says so, by text or with the page's button.
//!
//! "CLOSE 1042" or "CLOSE ALL" closes at once. A plain wish to cancel closes the only open job, or
//! asks which. A bare "cancel" is an opt-out and closes nothing. An unanswered "Close which?"
//! lapses after 24 hours, so a number sent days later never closes a job.
//! Requirements: JOB-018 to JOB-023.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::Guarded;
use laftly_core::api::database_failure;
use laftly_jobs::api::{
    JobStatus, LineCloseReason, current, job_number, lock_for_quote_change, move_to,
    queue_line_close,
};
use laftly_messaging::api::{Language, render};
use laftly_ops::api::Actor;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::routing::{Sink, ToOutbox, ToPage};
use crate::rules::{
    CloseReading, CloseTarget, close_reading, fold, language_from_code, number_named,
};
use crate::service::{Queued, TextIn};

/// "Close which?" with the open request numbers and the ALL option (JOB-021).
pub const CLOSE_WHICH_TEMPLATE: &str = "close_which";
/// The JOB-023 line: "Laftly: To close request <number>, reply CLOSE <number>."
pub const CLOSE_MENTION_TEMPLATE: &str = "close_mention";
/// One job closed at the homeowner's word (JOB-022).
pub const JOB_CLOSED_TEMPLATE: &str = "job_closed";
/// Several jobs closed by CLOSE ALL (JOB-021).
pub const JOBS_CLOSED_TEMPLATE: &str = "jobs_closed";
/// The `intake_answer` question that marks a "Close which?" waiting (`asked`) or done (`answered`).
/// While it waits, a lone open number or ALL answers it. Any other lone number is left to the
/// normal intake, and any other reply that closes nothing drops the question.
const WHICH_QUESTION: &str = "close_which";

/// What [`answer_close`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closing {
    /// These request numbers moved to Cancelled.
    Closed(Vec<i64>),
    /// The homeowner withdrew before any job was opened.
    Withdrew,
    /// Every selected job became final before cancellation. Consume the command silently.
    AlreadyFinal,
    /// "Close which?" went, listing these numbers; nothing closed (JOB-021).
    Which(Vec<i64>),
    /// The JOB-023 how-to-close line went, naming this number; nothing closed.
    Explained(i64),
    /// Not about closing, an opt-out, or no open job: nothing sent, nothing closed.
    Nothing,
}

/// One open job of a request: ID and number. The status can change after this is read, so read it
/// again under the job's lock before a cancel.
type Open = (Uuid, i64);

/// Answers one homeowner text about closing (JOB-018 to JOB-023), in one
/// transaction under the homeowner lock. Returns what it did and the text it queued, if any.
///
/// A message that only mentions cancelling closes nothing and gets the line that says how to
/// close. An opt-out, a bare "cancel" included, was already answered by `messaging` and changes no
/// job here. A close moves the job to Cancelled from any status before Done, and the request closes
/// once all its jobs are final.
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Template`], [`IntakeError::Outbox`] or
/// [`IntakeError::Database`].
pub async fn answer_close(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
) -> Result<(Closing, Option<Queued>), IntakeError> {
    answer_close_with(db, (&ToOutbox(secret), None), msg).await
}

/// Web intake uses this path for CLOSE and withdrawal before a job exists. The quote page
/// closes a specific job through [`close_from_page`].
/// [`answer_close`] for a web chat request (TXT-034, CON-005): the same closes, marks and
/// transaction, but the reply is returned for the page of chat session `session` and nothing is
/// queued.
///
/// # Errors
///
/// As [`answer_close`] (without the outbox); [`IntakeError::UnknownRequest`] when the sender has
/// no open request, or it is closed or not session `session`'s web request (checked by
/// [`page_check`] before any mark or cancel), which keeps nothing.
pub async fn answer_close_for_page(
    db: &mut PgConnection,
    session: Uuid,
    msg: &TextIn<'_>,
) -> Result<(Closing, Option<PageReply>), IntakeError> {
    answer_close_with(db, (&ToPage(session), Some(session)), msg).await
}

/// [`answer_close`] with the reply handed to `sink`; `page` is the chat session on the page path
/// (`None` on the SMS path, whose early return and lock order are unchanged).
async fn answer_close_with<S: Sink>(
    db: &mut PgConnection,
    (sink, page): (&S, Option<Uuid>),
    msg: &TextIn<'_>,
) -> Result<(Closing, Option<S::Out>), IntakeError> {
    let in_scope = !msg.inbound.opt_out && !msg.inbound.help;
    let found = models::open_conversation(db, msg.contact).await?;
    let Some(conversation) = found.filter(|_| in_scope || page.is_some()) else {
        return page.map_or(Ok((Closing::Nothing, None)), |_| {
            Err(IntakeError::UnknownRequest)
        });
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    if let Some(session) = page {
        page_check(&mut tx, session, conversation).await?;
    }
    if !in_scope {
        return Ok((Closing::Nothing, None));
    }
    let open = open_jobs(&mut tx, conversation).await?;
    let at = msg.received_at;
    let waiting = still_waiting(&mut tx, conversation, at).await?;
    let numbers: Vec<i64> = open.iter().map(|j| j.1).collect();
    let asked: &[i64] = if waiting { &numbers } else { &[] };
    let reading = close_reading(msg.inbound.words, asked);
    let mut closing = decide(reading, &numbers, number_named(msg.inbound.words, &numbers));
    if open.is_empty()
        && matches!(reading, CloseReading::Intent)
        && withdraw_before_job(&mut tx, conversation, at).await?
    {
        closing = Closing::Withdrew;
    }
    let mark = which_mark(&closing, waiting, msg.inbound.words);
    if let Some(choice) = mark {
        models::insert_plain(&mut tx, conversation, (WHICH_QUESTION, choice), at).await?;
    }
    if let Closing::Closed(numbers) = &closing {
        let actor = Actor::Homeowner(homeowner);
        closing = cancel_selected(&mut tx, &open, numbers, (at, actor)).await?;
        close_when_final(&mut tx, conversation, at).await?;
    }
    let text = say(&mut tx, sink, (msg, conversation), &closing, &open).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok((closing, text))
}

/// A request with no open jobs may have finished jobs. Only a request that
/// never reached a job can be withdrawn here.
async fn withdraw_before_job(
    db: &mut PgConnection,
    request: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    if !models::lock_conversation(db, request).await?
        || !models::request_jobs(db, request).await?.is_empty()
    {
        return Ok(false);
    }
    models::close_request(db, request, at).await
}

/// TXT-034, CON-005, CON-021: the page path's check, run in `tx` before any
/// mark or cancel. With the homeowner already locked, lock the request and
/// refuse a closed or missing one before calling `page_reply`'s
/// web-request check for chat session `session` (called, not copied); every refusal is
/// [`IntakeError::UnknownRequest`]. The request is the sender's own (`open_conversation`).
async fn page_check(
    tx: &mut PgConnection,
    session: Uuid,
    conversation: Uuid,
) -> Result<(), IntakeError> {
    if !models::lock_conversation(tx, conversation).await? {
        return Err(IntakeError::UnknownRequest);
    }
    page_reply(
        tx,
        (conversation, session),
        (CLOSE_WHICH_TEMPLATE, String::new()),
    )
    .await
    .map(|_| ())
}

/// Whether "Close which?" still waits at `now` (JOB-021): the latest
/// `close_which` mark is `asked` and less than 24 hours old. One asked 24 hours or more before
/// (inclusive) is no waiting question: the reply is read as if none was asked, and nothing is
/// written for the old mark.
pub(crate) async fn still_waiting(
    db: &mut PgConnection,
    conversation: Uuid,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let latest = models::latest_answer(db, conversation, WHICH_QUESTION).await?;
    if latest.as_deref() != Some("asked") {
        return Ok(false);
    }
    let asked_at = models::latest_answer_time(db, conversation, WHICH_QUESTION).await?;
    Ok(asked_at.is_some_and(|t| now.duration_since(t) < SignedDuration::from_hours(24)))
}

/// The `close_which` mark this reply writes, if any (JOB-021): `asked`
/// when "Close which?" goes; while it waits (`asked`, from [`still_waiting`]), `answered` on a
/// close, and `dropped` on a reply that closes nothing and is not a lone number, so a later lone
/// number or ALL is no longer read as its answer. A lone number that is not open (a ZIP) leaves
/// the question waiting.
fn which_mark(closing: &Closing, asked: bool, words: &str) -> Option<&'static str> {
    match closing {
        Closing::Which(_) => Some("asked"),
        Closing::Closed(_) if asked => Some("answered"),
        Closing::Nothing | Closing::Explained(_) if asked && !lone_number(words) => Some("dropped"),
        _ => None,
    }
}

/// Whether `words` is one number alone, the lone-number arm of `rules::close_target`.
fn lone_number(words: &str) -> bool {
    let folded = fold(words);
    let tokens: Vec<&str> = folded.split(' ').filter(|t| !t.is_empty()).collect();
    match tokens.as_slice() {
        [t] => t.bytes().all(|b| b.is_ascii_digit()) && t.parse::<i64>().is_ok(),
        _ => false,
    }
}

/// The rule (JOB-019 to JOB-023): a number not open gets the how-to line with
/// one open job and "Close which?" with several; intent closes the only job or asks which; a
/// mention names the open number it holds ("cancel 1042"), else the newest.
fn decide(reading: CloseReading, numbers: &[i64], named: Option<i64>) -> Closing {
    let (Some(&newest), several) = (numbers.last(), numbers.len() > 1) else {
        return Closing::Nothing;
    };
    match reading {
        CloseReading::Close(CloseTarget::All) => Closing::Closed(numbers.to_vec()),
        CloseReading::Close(CloseTarget::Number(n)) if numbers.contains(&n) => {
            Closing::Closed(vec![n])
        }
        CloseReading::Close(_) | CloseReading::Intent if several => {
            Closing::Which(numbers.to_vec())
        }
        CloseReading::Intent => Closing::Closed(numbers.to_vec()),
        CloseReading::Close(_) | CloseReading::Mention => {
            Closing::Explained(named.unwrap_or(newest))
        }
        CloseReading::Other => Closing::Nothing,
    }
}

/// The request's jobs before a final status, by number (JOB-018).
async fn open_jobs(db: &mut PgConnection, conversation: Uuid) -> Result<Vec<Open>, IntakeError> {
    let mut open = Vec::new();
    for job in models::request_jobs(db, conversation).await? {
        let status = current(db, job).await.map_err(|_| IntakeError::Job)?.status;
        if !status.is_final() {
            let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
            open.push((job, number));
        }
    }
    open.sort_by_key(|j| j.1);
    Ok(open)
}

/// JOB-021, JOB-022: keep the original selection and order, confirming only applied moves.
async fn cancel_selected(
    db: &mut PgConnection,
    open: &[Open],
    selected: &[i64],
    by: (Timestamp, Actor),
) -> Result<Closing, IntakeError> {
    let mut applied = Vec::new();
    for &(job, number) in open {
        if selected.contains(&number) && cancel(db, job, by).await? {
            applied.push(number);
        }
    }
    Ok(if applied.is_empty() {
        Closing::AlreadyFinal
    } else {
        Closing::Closed(applied)
    })
}

/// JOB-018: lock the selected job before deciding which transition to make.
/// A competing timer may have advanced it to another cancellable status or ended it.
/// Only an applied cancellation closes the masked line (CALL-009, CALL-010).
async fn cancel(
    db: &mut PgConnection,
    job: Uuid,
    (at, actor): (Timestamp, Actor),
) -> Result<bool, IntakeError> {
    let status = lock_for_quote_change(db, job)
        .await
        .map_err(|_| IntakeError::Job)?;
    if status.is_final() {
        return Ok(false);
    }
    let moved = move_to(db, job, (status, JobStatus::Cancelled), at, actor)
        .await
        .map_err(|_| IntakeError::Job)?;
    if let Guarded::MovedOn = moved {
        // The row is still locked. A failed guard here must roll back the whole reply.
        return Err(IntakeError::Job);
    }
    refund_on_cancel(db, job, status, at).await?;
    queue_line_close(db, job, LineCloseReason::Cancelled, at)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(true)
}

/// FEE-023, FEE-024: only these stages can have an outstanding charge.
pub(crate) async fn refund_on_cancel(
    db: &mut PgConnection,
    job: Uuid,
    previous: JobStatus,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if crate::conversation::PAID_STAGES.contains(&previous.code()) {
        laftly_picks::api::queue_cancel_refund(db, job, at)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    Ok(())
}

/// Closes request `conversation` at `at` once every job it opened is final, so the next text
/// starts a new request.
async fn close_when_final(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if open_jobs(db, conversation).await?.is_empty() {
        models::close_request(db, conversation, at).await?;
    }
    Ok(())
}

/// Queues the text for `closing` in the request's language (JOB-021 to JOB-023). Keys: one
/// confirmation per job; the others per inbound text. The outbox path is guarded (CON-021).
async fn say<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    closing: &Closing,
    open: &[Open],
) -> Result<Option<S::Out>, IntakeError> {
    let code = models::recipient(db, conversation).await?.map(|r| r.1);
    let language = language_from_code(code.as_deref().unwrap_or("en"));
    let list = |numbers: &[i64]| joined(numbers, language);
    let (template, number) = match closing {
        Closing::Withdrew => ("request_withdrawn", String::new()),
        Closing::Closed(n) if n.len() == 1 => (JOB_CLOSED_TEMPLATE, list(n)),
        Closing::Closed(n) => (JOBS_CLOSED_TEMPLATE, list(n)),
        Closing::Which(n) => (CLOSE_WHICH_TEMPLATE, list(n)),
        Closing::Explained(n) => (CLOSE_MENTION_TEMPLATE, n.to_string()),
        Closing::AlreadyFinal | Closing::Nothing => return Ok(None),
    };
    let one = match closing {
        Closing::Closed(n) if n.len() == 1 => open.iter().find(|j| j.1 == n[0]).map(|j| j.0),
        _ => None,
    };
    let subject = one.map_or_else(|| vec![conversation, msg.inbox_id], |job| vec![job]);
    let body = render(
        template,
        language,
        language == Language::Es,
        &[("job", &number)],
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    let to = (template, subject.as_slice(), body);
    sink.deliver(db, (conversation, msg.contact), to)
        .await
        .map(Some)
}

/// Request numbers as a person writes them: "1042", "1042 and 1043", "1042, 1043 and 1044"
/// ("y" in Spanish).
fn joined(numbers: &[i64], language: Language) -> String {
    let words: Vec<String> = numbers.iter().map(i64::to_string).collect();
    let and = if language == Language::Es {
        " y "
    } else {
        " and "
    };
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{}{and}{last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// The quote page's close button (JOB-018, JOB-019): moves job `job` to Cancelled at `at` from any
/// status before Done, as its homeowner, and closes the request once every job is final. The page
/// shows the result, so no text goes. `false` when the job is already final or has no open
/// request. Safe to press twice.
///
/// # Errors
///
/// [`IntakeError::Job`] or [`IntakeError::Database`].
pub async fn close_from_page(
    db: &mut PgConnection,
    job: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let Some((conversation, homeowner)) = models::request_of_job(&mut tx, job).await? else {
        return Ok(false);
    };
    models::lock_homeowner(&mut tx, homeowner).await?;
    let applied = cancel(&mut tx, job, (at, Actor::Homeowner(homeowner))).await?;
    close_when_final(&mut tx, conversation, at).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(applied)
}
