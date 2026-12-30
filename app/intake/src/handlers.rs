//! A request's timers and side replies: no-reply reminder and close, LIST, HELP and call-back.
//!
//! It also holds `queue_body`, the one place that puts a request's text in the outbox. Every such
//! text must go through it: it finds the request by ID, never by contact, and asks the consent
//! guard first.
//! Intake and quote updates use `queue_call_back` for unreachable requests.
//! Requirements: CARD-008, CON-005, CON-007, CON-021, CON-034, INT-019, INT-021, INT-023, OPS-036,
//! PICK-016, PRIV-030, TXT-031, TXT-034.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::database_failure;
use laftly_core::api::{
    Claimed, Clock, HandlerError, NewTask, SystemClock, TEXTING_CLOSE_HOUR, TEXTING_OPEN_HOUR,
    arizona, arizona_time, enqueue as enqueue_task,
};
use laftly_jobs::api::{JobRow, JobStatus, current, job_number, move_to, restart_timer};
use laftly_messaging::api::{
    Exemption, HelpNotice, Language, NewText, Relation, enqueue, enqueue_exempt, last_text,
    queue_help_notice, render, spanish_switch,
};
use laftly_ops::api::{
    Actor, Asker, HelpLimits, HelpOpened, NewAlert, Severity, help_keyword_recent,
    open_help_request, raise_alert, record_help_keyword,
};
use laftly_picks::api::{record_terms_line, template_version, terms_line};
use laftly_privacy::api::{
    CommonWords, InboundEmail, Known, NameMemory, ScrubbedText, Standing, keep_problem_words, scrub,
};
use laftly_quotes::api::{
    Reader, final_gate, help_quote_summary, list_texts, shown_quotes, which_job_text,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::consent_guard::{TextKind, may_queue};
use crate::models::{self, IntakeError};
use crate::rules::language_from_code;
use crate::safe_again::reminder_template;
use crate::service::{Queued, TextIn};

/// The `core.task` kind of a job's no-reply step (INT-019).
pub const NO_REPLY_KIND: &str = "intake.no_reply";
/// The one reminder goes this long after the homeowner's last reply (INT-019).
pub const REMIND_AFTER: SignedDuration = SignedDuration::from_hours(24);
/// The job closes this long after the homeowner's last reply (INT-019).
pub const CLOSE_AFTER: SignedDuration = SignedDuration::from_hours(72);
/// The 24-hour reminder.
pub const REMINDER_TEMPLATE: &str = "intake_reminder";
/// The INT-019 closing text.
pub const CLOSED_TEMPLATE: &str = "intake_closed_no_reply";
/// INT-023's default wait for a call-back on a job that is not urgent (a setting), in days.
pub const CALL_BACK_DAYS: i64 = 4;
/// Every new request hears back within this, and an urgent call-back is due within it (INT-023).
pub const HEAR_BACK_WITHIN: SignedDuration = SignedDuration::from_hours(24);
const BAD_PAYLOAD: &str = "bad intake no-reply payload";
const FAILED: &str = "the intake no-reply step failed";

/// One step of a job's no-reply wait (INT-019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoReply {
    /// The 24-hour reminder.
    Remind,
    /// The 72-hour close.
    Close,
    /// The closing text held from a close at night.
    Tell,
}

impl NoReply {
    const fn code(self) -> &'static str {
        match self {
            Self::Remind => "remind",
            Self::Close => "close",
            Self::Tell => "tell",
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        [Self::Remind, Self::Close, Self::Tell]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

/// One no-reply step of job `job` in request `conversation`, for the wait counted from `from`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    /// The job.
    pub job: Uuid,
    /// The request it belongs to.
    pub conversation: Uuid,
    /// Which step.
    pub step: NoReply,
    /// The start of the silence: the job's `timer_from` when the step was queued.
    pub from: Timestamp,
}

/// `at` when it is inside 8:00:00 to 19:59:59 Arizona time, else the next 8 a.m. Arizona (QH-001,
/// INT-019's reminder and closing text; the area-code zone is the send path's).
#[must_use]
pub fn texting_window(at: Timestamp) -> Timestamp {
    let local = arizona_time(at);
    if (TEXTING_OPEN_HOUR..TEXTING_CLOSE_HOUR).contains(&local.hour()) {
        return at;
    }
    let day = if local.hour() >= TEXTING_CLOSE_HOUR {
        local.date().tomorrow().ok()
    } else {
        Some(local.date())
    };
    day.and_then(|d| d.at(TEXTING_OPEN_HOUR, 0, 0, 0).to_zoned(arizona()).ok())
        .map_or(at, |z| z.timestamp())
}

/// Atomically queues the reminder and close from `job`'s current `timer_from` if it is still in
/// Intake (INT-019). Safe to run twice: the dedupe key names job, step, start and run time.
pub(crate) async fn schedule_no_reply(
    db: &mut PgConnection,
    (job, conversation): (Uuid, Uuid),
) -> Result<(), IntakeError> {
    let row = current(db, job).await.map_err(|_| IntakeError::Job)?;
    if row.status.code() != "intake" {
        return Ok(());
    }
    let mut wait = Wait {
        job,
        conversation,
        step: NoReply::Remind,
        from: row.timer_from,
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let reminder = texting_window(row.timer_from + REMIND_AFTER);
    queue_step(&mut tx, &wait, reminder).await?;
    wait.step = NoReply::Close;
    queue_step(&mut tx, &wait, row.timer_from + CLOSE_AFTER).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))
}

/// Restarts job `job`'s Intake wait at the homeowner's reply `at` and queues its new pair
/// (INT-019); a job no longer in Intake is left alone.
pub(crate) async fn restart_no_reply(
    db: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    (job, conversation): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let moved = restart_timer(db, job, (JobStatus::Intake, at))
        .await
        .map_err(|_| IntakeError::Job)?;
    if moved.applied().is_some() {
        schedule_no_reply(db, (job, conversation)).await?;
    }
    Ok(())
}

async fn queue_step(db: &mut PgConnection, wait: &Wait, at: Timestamp) -> Result<(), IntakeError> {
    let from = wait.from.as_microsecond();
    let payload = json!({"job": wait.job, "conversation": wait.conversation,
        "step": wait.step.code(), "from": from});
    let mut task = NewTask::new(NO_REPLY_KIND, payload, at);
    let run = at.as_microsecond();
    let key = format!(
        "{NO_REPLY_KIND}.{}.{}.{from}.{run}",
        wait.job,
        wait.step.code()
    );
    task.dedupe_key = Some(key);
    enqueue_task(db, &task)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Database)
}

fn parse(p: &Value) -> Option<Wait> {
    let id = |key: &str| p[key].as_str().and_then(|s| Uuid::parse_str(s).ok());
    Some(Wait {
        job: id("job")?,
        conversation: id("conversation")?,
        step: NoReply::from_code(p["step"].as_str()?)?,
        from: Timestamp::from_microsecond(p["from"].as_i64()?).ok()?,
    })
}

/// The [`NO_REPLY_KIND`] handler: [`run_no_reply_at`] at the wall clock.
///
/// # Errors
///
/// As [`run_no_reply_at`].
pub async fn run_no_reply(
    pool: PgPool,
    secret: SecretString,
    task: Claimed,
) -> Result<(), HandlerError> {
    run_no_reply_at(pool, secret, task, SystemClock.now()).await
}

/// The [`NO_REPLY_KIND`] handler `server` registers on the worker clock, `secret` being the
/// `ID_SECRET` (INT-019, JOB-006): [`no_reply_step`] on the task's payload at `now`.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_no_reply_at(
    pool: PgPool,
    secret: SecretString,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let wait = parse(&task.payload).ok_or(HandlerError(BAD_PAYLOAD))?;
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    no_reply_step(&mut db, &secret, &wait, now)
        .await
        .map(|_| ())
        .map_err(|_| HandlerError(FAILED))
}

/// Runs one no-reply step at `now` (INT-019, JOB-006, QH-001): re-checks the job first, so a step
/// whose wait was restarted by a reply, or whose job left Intake another way, sends nothing. A step
/// run before its due time does nothing; a text step run in quiet hours queues itself again for the
/// next 8 a.m. Arizona and sends nothing now. Returns the text it queued, if any. Safe to run
/// twice: the outbox keeps one row per text.
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Template`], [`IntakeError::Outbox`] or
/// [`IntakeError::Database`].
pub async fn no_reply_step(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: &Wait,
    now: Timestamp,
) -> Result<Option<Queued>, IntakeError> {
    if now < earliest(wait) {
        return Ok(None);
    }
    let job = current(db, wait.job).await.map_err(|_| IntakeError::Job)?;
    match wait.step {
        NoReply::Remind if waiting(&job, wait.from) => remind(db, secret, wait, now).await,
        NoReply::Close => close(db, secret, wait, (&job, now)).await,
        NoReply::Tell if closed_by_wait(&job, wait.from) => {
            tell_in_window(db, secret, wait, now).await
        }
        NoReply::Remind | NoReply::Tell => Ok(None),
    }
}

/// The reminder under the homeowner's lock, the job read again there: a reply being handled goes
/// first, so a SAFE leaves nothing to remind her of (INT-005).
async fn remind(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: &Wait,
    now: Timestamp,
) -> Result<Option<Queued>, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let open = models::lock_homeowner_request(&mut tx, wait.conversation).await?;
    let job = current(&mut tx, wait.job).await;
    if !open || !waiting(&job.map_err(|_| IntakeError::Job)?, wait.from) {
        return Ok(None);
    }
    let sent = tell_in_window(&mut tx, secret, wait, now).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(sent)
}

/// The first instant step `wait` may act: the reminder at 24 hours (in the window), the close
/// and its held text at 72 hours (INT-019).
fn earliest(wait: &Wait) -> Timestamp {
    match wait.step {
        NoReply::Remind => texting_window(wait.from + REMIND_AFTER),
        NoReply::Close | NoReply::Tell => wait.from + CLOSE_AFTER,
    }
}

/// Sends the step's text now when `now` is inside the texting window, else queues the same step
/// for the window's next opening (QH-001, QH-008: checked when the step runs, not only when it
/// was queued).
async fn tell_in_window(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: &Wait,
    now: Timestamp,
) -> Result<Option<Queued>, IntakeError> {
    let open = texting_window(now);
    if open != now {
        queue_step(db, wait, open).await?;
        return Ok(None);
    }
    let what = match wait.step {
        NoReply::Remind => reminder_template(db, wait.conversation, REMINDER_TEMPLATE).await?,
        NoReply::Close | NoReply::Tell => (CLOSED_TEMPLATE, None),
    };
    tell(db, secret, wait, what).await
}

/// Still in Intake, waiting since `from`.
fn waiting(job: &JobRow, from: Timestamp) -> bool {
    job.status.code() == "intake" && job.timer_from == from
}

/// Closed early at the 72-hour mark of the wait from `from`, by this step or `jobs`' own timer.
fn closed_by_wait(job: &JobRow, from: Timestamp) -> bool {
    job.status.code() == "closed_early" && job.status_at == from + CLOSE_AFTER
}

async fn close(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: &Wait,
    (job, now): (&JobRow, Timestamp),
) -> Result<Option<Queued>, IntakeError> {
    let due = wait.from + CLOSE_AFTER;
    if waiting(job, wait.from) {
        let step = (JobStatus::Intake, JobStatus::ClosedEarly);
        // A move that lost to another event is settled by the reload below.
        let _moved = move_to(db, wait.job, step, due, Actor::System)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    let job = current(db, wait.job).await.map_err(|_| IntakeError::Job)?;
    if !closed_by_wait(&job, wait.from) {
        return Ok(None);
    }
    close_if_done(db, wait.conversation, due).await?;
    let held = Wait {
        step: NoReply::Tell,
        ..*wait
    };
    tell_in_window(db, secret, &held, now).await
}

/// Closes request `conversation` at `at` once every job it opened is final, so the next text
/// starts a new request ("Text us any time and we'll start again.").
async fn close_if_done(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    for job in models::request_jobs(db, conversation).await? {
        let row = current(db, job).await.map_err(|_| IntakeError::Job)?;
        if !row.status.is_final() {
            return Ok(());
        }
    }
    models::close_request(db, conversation, at)
        .await
        .map(|_| ())
}

/// Queues `template` about the job to the request's homeowner, only when the consent guard lets
/// a request text go: the request has its own `sms` consent record, so a request made only in the
/// web chat gets none (CON-007, CON-021). The text is in the request's language while the stored
/// "Spanish conversations" switch is on. Once it is off, a Spanish request gets English, except
/// for the few templates `render` keeps in Spanish (TXT-002, TXT-039).
async fn tell(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: &Wait,
    (template, hold): (&'static str, Option<Uuid>),
) -> Result<Option<Queued>, IntakeError> {
    if !may_queue(db, wait.conversation, TextKind::Request).await? {
        return Ok(None);
    }
    let Some((contact, code)) = models::recipient(db, wait.conversation).await? else {
        return Ok(None);
    };
    let number = job_number(db, wait.job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let language = language_from_code(&code);
    let spanish = language == Language::Es && spanish_on(db).await?;
    let body = render(template, language, spanish, &[("job", &number)])
        .map_err(|_| IntakeError::Template)?
        .body;
    let to = (contact, template);
    let subject = match hold {
        Some(hold) => vec![wait.conversation, hold],
        None => vec![wait.job],
    };
    queue_body(db, secret, to, &subject, &body).await.map(Some)
}

/// TXT-039: whether the stored "Spanish conversations" switch is on now.
async fn spanish_on(db: &mut PgConnection) -> Result<bool, IntakeError> {
    spanish_switch(db)
        .await
        .map(|switch| switch.is_on())
        .map_err(|_| IntakeError::Database)
}

/// Queues `body` from `template` to the request's homeowner `recipient` about `subject`
/// (TXT-011: the outbox key is over template, recipient and subject), only after the guard
/// (CON-021, CON-007): the request is `subject[0]`'s ([`request_of_subject`], never found
/// by contact), its homeowner must be `recipient`, and `consent_guard::may_queue` must
/// allow it; otherwise nothing is queued.
///
/// # Errors
///
/// [`IntakeError::NoConsent`] when no one request is found, the recipient differs or the guard
/// refuses it;
/// [`IntakeError::Outbox`] when the outbox fails; [`IntakeError::Database`].
pub(crate) async fn queue_body(
    db: &mut PgConnection,
    secret: &SecretString,
    (recipient, template): (Uuid, &'static str),
    subject: &[Uuid],
    body: &str,
) -> Result<Queued, IntakeError> {
    queue_body_as(db, secret, (recipient, template), (subject, body), None).await
}

/// [`queue_body`] with the QH-004 exemption `exemption` stored on the row when set.
///
/// # Errors
///
/// As [`queue_body`].
pub(crate) async fn queue_body_as(
    db: &mut PgConnection,
    secret: &SecretString,
    (recipient, template): (Uuid, &'static str),
    (subject, body): (&[Uuid], &str),
    exemption: Option<Exemption>,
) -> Result<Queued, IntakeError> {
    let Some(request) = request_of_subject(db, subject).await? else {
        return Err(IntakeError::NoConsent);
    };
    if models::recipient(db, request).await?.map(|r| r.0) != Some(recipient) {
        return Err(IntakeError::NoConsent);
    }
    if !may_queue(db, request, TextKind::Request).await? {
        return Err(IntakeError::NoConsent);
    }
    let body = crate::reply_disclosure::before_question(recipient, body);
    let text = NewText {
        template_id: template,
        subject,
        recipient,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = match exemption {
        Some(exemption) => enqueue_exempt(db, secret, &text, exemption).await,
        None => enqueue(db, secret, &text).await,
    };
    let (outbox_id, _) = queued.map_err(|_| IntakeError::Outbox)?;
    Ok(Queued {
        outbox_id,
        template,
    })
}

/// CON-021: the one request a text's `subject` is about, from `subject[0]` alone: a
/// request ID, or a job ID mapped to the request that opened it (`intake.request_job`, kept after
/// a close, or the request's first job). `None` for an empty subject, any other ID (an inbox-only
/// subject is `service`'s business reply, never this sink's) or a job two requests name, so the
/// caller refuses (fail closed). Never resolved by contact.
pub(crate) async fn request_of_subject(
    db: &mut PgConnection,
    subject: &[Uuid],
) -> Result<Option<Uuid>, IntakeError> {
    let Some(&first) = subject.first() else {
        return Ok(None);
    };
    let found = sqlx::query_scalar!(
        r#"SELECT r.id AS "id!" FROM (SELECT id FROM intake.conversation WHERE id = $1
           UNION SELECT conversation_id FROM intake.request_job WHERE job_id = $1
           UNION SELECT id FROM intake.conversation WHERE job_id = $1) r LIMIT 2"#,
        first
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(match found.as_slice() {
        [one] => Some(*one),
        _ => None,
    })
}

/// One reply for the web chat page to show, never an outbox row (TXT-034, CON-005).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageReply {
    /// The request it answers.
    pub conversation: Uuid,
    /// The template it was rendered from.
    pub template: &'static str,
    /// The rendered words.
    pub body: String,
}

/// TXT-034, CON-005, CON-021: the reply `body` from `template` for web dispatch to show
/// on the page of request `conversation` in chat session `session`; nothing is queued. Only a
/// web request passes: one with a `web_chat` consent record of this session and no `sms`
/// record (after her first text the request goes on by text). Anything else shows nothing.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for any other request or session, or
/// [`IntakeError::Database`].
pub async fn page_reply(
    db: &mut PgConnection,
    (conversation, session): (Uuid, Uuid),
    (template, body): (&'static str, String),
) -> Result<PageReply, IntakeError> {
    let web = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.consent_record WHERE conversation_id = $1 \
         AND channel = 'web_chat' AND web_chat_session = $2) AND NOT EXISTS (SELECT 1 \
         FROM intake.consent_record WHERE conversation_id = $1 AND channel = 'sms') AS \"ok!\"",
        conversation,
        session
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    if !web {
        return Err(IntakeError::UnknownRequest);
    }
    Ok(PageReply {
        conversation,
        template,
        body,
    })
}

/// A LIST text: LIST or LISTA alone, or with one request number (TXT-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListAsk {
    /// LISTA: the Spanish word.
    pub spanish: bool,
    /// The request number after the word, if any.
    pub job: Option<i64>,
}

/// Reads `words` as a LIST text (TXT-031): LIST or LISTA in any case, optionally followed by one
/// request number written in digits only (no sign); anything else is `None`.
#[must_use]
pub fn list_ask(words: &str) -> Option<ListAsk> {
    let mut parts = words.split_whitespace();
    let word = parts.next()?.to_lowercase();
    let spanish = match word.as_str() {
        "list" => false,
        "lista" => true,
        _ => return None,
    };
    let job = match parts.next() {
        Some(n) if n.bytes().all(|b| b.is_ascii_digit()) => Some(n.parse().ok()?),
        Some(_) => return None,
        None => None,
    };
    parts.next().is_none().then_some(ListAsk { spanish, job })
}

mod requests;
pub use requests::{
    CALL_BACK_ALERT, CALL_BACK_URGENT_ALERT, CHARGE_QUESTION, CallBack, HELP_DUE, answer_list,
    business_help, call_back_due, counts_urgent, help_answered, help_follow_up, note_help,
    queue_call_back, receive_help_email, run_help_request_opened,
};
pub(crate) use requests::{
    CALL_BACK_QUESTION, answer_list_for_page, list_question_again, request_urgent,
};
