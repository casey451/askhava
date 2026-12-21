//! Closing a job at the homeowner's word (JOB-018 to JOB-023, D-005, D-1200 to D-1203).
//!
//! [`answer_close`] reads one homeowner text with [`close_reading`]: "CLOSE 1042" (or CERRAR)
//! closes that job, "CLOSE ALL" every open job; a cancel-intent message closes the only open job
//! and says so, or, with several open jobs, asks "Close which?" with each number and an ALL
//! option and closes nothing until answered (a lone open number or ALL then answers it; any other
//! lone number is left to the normal intake; any other reply that closes nothing drops the
//! question, so it never answers days later, D-5161; nor does one asked 24 hours or more before,
//! D-5400, D-5585); a message that only mentions cancelling gets the
//! JOB-023 how-to-close line, naming the open number it holds, and closes nothing. An
//! opt-out (bare "cancel" included) changes no job (D-005): `messaging` already answered it.
//! [`close_from_page`] is the quote page's close button. A close moves the job to Cancelled from
//! any status before Done (JOB-018), with its audit row, and closes the request once every job is
//! final. [`answer_close_for_page`] first locks the request and runs `page_reply`'s session
//! check, so a refused session keeps nothing (D-6086, D-6091). `replies::reply_in` calls [`answer_close`] for a clear text in an open request, inside
//! the reply's transaction, so its `begin` is a savepoint (D-4051, D-4064).

use askhava_core::api::Guarded;
use askhava_jobs::api::{
    JobStatus, LineCloseReason, current, job_number, lock_for_quote_change, move_to,
    queue_line_close,
};
use askhava_messaging::api::{Language, render};
use askhava_ops::api::Actor;
use jiff::{SignedDuration, Timestamp};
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
/// The JOB-023 line: "Ask Hava: To close request <number>, reply CLOSE <number>."
pub const CLOSE_MENTION_TEMPLATE: &str = "close_mention";
/// One job closed at the homeowner's word (JOB-022).
pub const JOB_CLOSED_TEMPLATE: &str = "job_closed";
/// Several jobs closed by CLOSE ALL (JOB-021).
pub const JOBS_CLOSED_TEMPLATE: &str = "jobs_closed";
/// The `intake_answer` question that marks a "Close which?" waiting (`asked`) or done (`answered`).
const WHICH_QUESTION: &str = "close_which";

/// What [`answer_close`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closing {
    /// These request numbers moved to Cancelled.
    Closed(Vec<i64>),
    /// Every selected job became final before cancellation. Consume the command silently.
    AlreadyFinal,
    /// "Close which?" went, listing these numbers; nothing closed (JOB-021).
    Which(Vec<i64>),
    /// The JOB-023 how-to-close line went, naming this number; nothing closed.
    Explained(i64),
    /// Not about closing, an opt-out, or no open job: nothing sent, nothing closed.
    Nothing,
}

/// One open job of a request: ID and number. Read the status again under lock to cancel.
type Open = (Uuid, i64);

/// Answers one homeowner text about closing (JOB-018 to JOB-023, D-005, D-1200, D-1201), in one
/// transaction under the homeowner lock. Returns what it did and the text it queued, if any.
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

/// [`answer_close`] for a web chat request (TXT-034, CON-005, D-5848): the same closes, marks and
/// transaction, but the reply is returned for the page of chat session `session` and nothing is
/// queued.
///
/// # Errors
///
/// As [`answer_close`] (without the outbox); [`IntakeError::UnknownRequest`] when the sender has
/// no open request, or it is closed or not session `session`'s web request (checked by
/// [`page_check`] before any mark or cancel, D-6086, D-6091), which keeps nothing.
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if let Some(session) = page {
        page_check(&mut tx, session, conversation).await?;
    }
    if !in_scope {
        return Ok((Closing::Nothing, None));
    }
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let open = open_jobs(&mut tx, conversation).await?;
    let at = msg.received_at;
    let waiting = still_waiting(&mut tx, conversation, at).await?;
    let numbers: Vec<i64> = open.iter().map(|j| j.1).collect();
    let asked: &[i64] = if waiting { &numbers } else { &[] };
    let reading = close_reading(msg.inbound.words, asked);
    let mut closing = decide(reading, &numbers, number_named(msg.inbound.words, &numbers));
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok((closing, text))
}

/// TXT-034, CON-005, CON-021 (D-6086, D-6091): the page path's check, run in `tx` before any
/// mark or cancel. It locks request `conversation` first (the request before the homeowner, as
/// the web turn does, D-6062) and refuses a closed or missing one, then calls `page_reply`'s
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

/// Whether "Close which?" still waits at `now` (JOB-021, D-5400, D-5585, D-5657): the latest
/// `close_which` mark is `asked` and less than 24 hours old. One asked 24 hours or more before
/// (inclusive) is no waiting question: the reply is read as if none was asked, and nothing is
/// written for the old mark.
async fn still_waiting(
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

/// The `close_which` mark this reply writes, if any (JOB-021, D-1203, D-4777, D-5161): `asked`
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

/// Whether `words` is one number alone, the lone-number arm of `rules::close_target` (D-5161).
fn lone_number(words: &str) -> bool {
    let folded = fold(words);
    let tokens: Vec<&str> = folded.split(' ').filter(|t| !t.is_empty()).collect();
    match tokens.as_slice() {
        [t] => t.bytes().all(|b| b.is_ascii_digit()) && t.parse::<i64>().is_ok(),
        _ => false,
    }
}

/// The rule (JOB-019 to JOB-023, D-1201, D-1203): a number not open gets the how-to line with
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

/// JOB-018, L-1635: lock the selected job before deciding which transition to make.
/// A competing timer may have advanced it to another cancellable status or ended it.
/// Only an applied cancellation closes the masked line (CALL-009, CALL-010, D-4338).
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
    queue_line_close(db, job, LineCloseReason::Cancelled, at)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(true)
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
/// confirmation per job; the others per inbound text. The outbox path is guarded (CON-021, D-5848).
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let Some((conversation, homeowner)) = models::request_of_job(&mut tx, job).await? else {
        return Ok(false);
    };
    models::lock_homeowner(&mut tx, homeowner).await?;
    let applied = cancel(&mut tx, job, (at, Actor::Homeowner(homeowner))).await?;
    close_when_final(&mut tx, conversation, at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(applied)
}
