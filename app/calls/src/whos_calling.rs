//! Texts the homeowner which business will call, and from what number.
//!
//! `picks` queues one task per pick after a release. The text waits until the masked line is open,
//! so a line that opens late still gets it, once. It goes at once for an emergency and otherwise
//! inside texting hours. It follows the language of the request, and English when that can't be
//! read. Each run checks the opt-out list, the request's own texting consent and that the pick
//! still stands; when any of those reads fails, the task runs again and does not guess.
//!
//! Test design: TD-TXT-29.
//! Requirements: CON-005, CON-013, CON-021, PICK-018, PRIV-002, QH-001, QH-003, QH-004, QH-006,
//! TXT-014, TXT-015, TXT-027, TXT-039.

use std::future::Future;
use std::pin::Pin;

use jiff::Timestamp;
use laftly_businesses::api::public_names;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue as enqueue_task};
use laftly_messaging::api::{
    Exemption, Language, NewText, Relation, SendWindow, enqueue, enqueue_exempt, render,
    send_window,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{CallsError, NotificationLine, notification_line};

/// The task kind that sends the who's-calling text (TXT-027).
pub const WHOS_CALLING_KIND: &str = "calls.whos_calling";
/// The who's-calling text for a homeowner who takes the business's call (TXT-027).
pub const WHOS_CALLING_TEMPLATE: &str = "whos_calling";
/// The who's-calling text for a homeowner who chose email contact (TXT-027, PICK-018).
pub const WHOS_CALLING_EMAIL_TEMPLATE: &str = "whos_calling_email";

/// Claims the first task gets while it waits for a line `picks.line_retry` opens later: with the
/// worker's backoff (30 seconds doubling to an hour) about 3 hours.
pub const LINE_WAIT_ATTEMPTS: i32 = 10;

/// TXT-039: reads the language of job `job`'s homeowner texts, Spanish only when her
/// request is Spanish and Spanish conversations are on; `None` when the read fails (English is
/// sent). Passed in by the composition because `calls` and `picks` may not call `intake`.
pub type JobLanguage = for<'a> fn(
    &'a mut PgConnection,
    Uuid,
) -> Pin<Box<dyn Future<Output = Option<Language>> + Send + 'a>>;

/// CON-005, CON-021: reads whether job `job`'s request has an `sms` consent
/// record of its own (`Some(false)` for none or no request), `None` when the read fails. Passed in
/// by the composition because `calls` and `picks` may not call `intake`.
pub type JobSms = for<'a> fn(
    &'a mut PgConnection,
    Uuid,
) -> Pin<Box<dyn Future<Output = Option<bool>> + Send + 'a>>;

/// CON-005, CON-021: whether job `job`'s homeowner may be texted per `source`:
/// `Some(true)` with no source (the entry points that read none), else `source`'s read, `None`
/// when it fails (the caller fails closed).
pub async fn her_sms(db: &mut PgConnection, source: Option<JobSms>, job: Uuid) -> Option<bool> {
    match source {
        Some(read) => read(db, job).await,
        None => Some(true),
    }
}

/// TXT-039: the `(language, spanish_on)` pair for `render` from `source`'s read of
/// job `job`: English with no source or a failed read.
pub async fn her_language(
    db: &mut PgConnection,
    source: Option<JobLanguage>,
    job: Uuid,
) -> (Language, bool) {
    let read = match source {
        Some(read) => read(db, job).await,
        None => None,
    };
    match read {
        Some(Language::Es) => (Language::Es, true),
        Some(Language::En) | None => (Language::En, false),
    }
}

/// One pick's who's-calling text: IDs, the request number and the emergency flag only (PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhosCalling {
    /// The released pick; the task and the text are kept once per pick.
    pub pick: Uuid,
    /// The pick's job.
    pub job: Uuid,
    /// The job's request number, for `{job}`.
    pub job_number: i64,
    /// The picked business.
    pub business: Uuid,
    /// The homeowner's vault contact bound to the release.
    pub homeowner: Uuid,
    /// She chose email contact at the pick (PICK-018).
    pub email_contact: bool,
    /// She chose emergency for the job (QH-004).
    pub emergency: bool,
}

impl WhosCalling {
    /// TXT-027, PICK-018: the template for her contact choice.
    #[must_use]
    pub const fn template(&self) -> &'static str {
        if self.email_contact {
            WHOS_CALLING_EMAIL_TEMPLATE
        } else {
            WHOS_CALLING_TEMPLATE
        }
    }

    fn payload(&self) -> Value {
        json!({
            "pick": self.pick, "job": self.job, "job_number": self.job_number,
            "business": self.business, "homeowner": self.homeowner,
            "email_contact": self.email_contact, "emergency": self.emergency,
        })
    }

    fn from_payload(payload: &Value) -> Option<Self> {
        let id = |key: &str| payload[key].as_str().and_then(|v| Uuid::parse_str(v).ok());
        Some(Self {
            pick: id("pick")?,
            job: id("job")?,
            job_number: payload["job_number"].as_i64()?,
            business: id("business")?,
            homeowner: id("homeowner")?,
            email_contact: payload["email_contact"].as_bool()?,
            emergency: payload["emergency"].as_bool()?,
        })
    }
}

/// TXT-027: reads and locks the pick's matching release in the enqueue transaction.
/// A missing or superseded release returns `Ok(None)`.
pub type CallRelease = for<'a> fn(
    &'a mut PgConnection,
    WhosCalling,
) -> Pin<
    Box<dyn Future<Output = Result<Option<Timestamp>, CallsError>> + Send + 'a>,
>;

/// What [`send_whos_calling`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhosCallingSent {
    /// The text is queued in the outbox (now, or before by an earlier run).
    Queued,
    /// Outside her window on a regular job: one task waits for `until` (QH-001, QH-006).
    Held {
        /// The window's start.
        until: Timestamp,
    },
    /// Her number is opted out or cannot be texted: no text (CON-013, QH-003).
    NotTextable,
    /// The pick's masked line is not open yet: nothing sent.
    NoLine,
    /// The release or its line is no longer current. Do not retry.
    Inactive,
}

/// TXT-027: the business's name when it has no public name, in `language`.
#[must_use]
pub const fn generic_name(language: Language) -> &'static str {
    match language {
        Language::En => "The business you picked",
        Language::Es => "La empresa que eligió",
    }
}

/// TXT-027: queues the one [`WHOS_CALLING_KIND`] task of `call`'s pick, due at `at`; a
/// repeated release or retry queues none (one dedupe key per pick). `true` when this call queued
/// it.
///
/// # Errors
/// [`CallsError::Database`].
pub async fn queue_whos_calling(
    db: &mut PgConnection,
    call: &WhosCalling,
    at: Timestamp,
) -> Result<bool, CallsError> {
    let mut task = NewTask::new(WHOS_CALLING_KIND, call.payload(), at);
    task.max_attempts = LINE_WAIT_ATTEMPTS;
    task.dedupe_key = Some(format!("{WHOS_CALLING_KIND}.{}", call.pick));
    let queued = enqueue_task(db, &task)
        .await
        .map_err(|_| CallsError::Database)?;
    Ok(queued.is_some())
}

/// TXT-027, QH-001, QH-004, QH-006, PICK-018: sends `call`'s who's-calling text (see the
/// module docs) in English: at once on an emergency job, else inside her window, else one task at
/// the window's start. Reads her phone through `send_window`, so call it outside a transaction.
///
/// # Errors
/// [`CallsError::Database`] or [`CallsError::Messaging`] (the window, the template or the outbox).
pub async fn send_whos_calling(
    db: &mut PgConnection,
    keys: (&Vault, &SecretString),
    call: &WhosCalling,
    now: Timestamp,
) -> Result<WhosCallingSent, CallsError> {
    send_in(db, keys, call, (Language::En, false), None, now).await
}

/// Check before reading the phone, then again under lock through the queue write.
async fn current_line(
    db: &mut PgConnection,
    call: &WhosCalling,
    release: Option<CallRelease>,
    now: Timestamp,
) -> Result<NotificationLine, CallsError> {
    let released = if let Some(read) = release {
        let Some(at) = read(db, *call).await? else {
            return Ok(NotificationLine::Inactive);
        };
        Some(at)
    } else {
        None
    };
    let whose = (call.job, call.business, call.homeowner);
    notification_line(db, whose, released, now).await
}

/// TXT-027, TXT-039: [`send_whos_calling`] rendered in `language` (`(language, spanish_on)`).
async fn send_in(
    db: &mut PgConnection,
    (vault, secret): (&Vault, &SecretString),
    call: &WhosCalling,
    language: (Language, bool),
    release: Option<CallRelease>,
    now: Timestamp,
) -> Result<WhosCallingSent, CallsError> {
    match current_line(db, call, release, now).await? {
        NotificationLine::Pending => return Ok(WhosCallingSent::NoLine),
        NotificationLine::Inactive => return Ok(WhosCallingSent::Inactive),
        NotificationLine::Open(_) => {}
    }
    // Never hold the release or line lock across a vault read.
    let reach = send_window(db, vault, call.homeowner, now)
        .await
        .map_err(|_| CallsError::Messaging)?;
    if matches!(reach, SendWindow::OptedOut | SendWindow::NotTextable) {
        return Ok(WhosCallingSent::NotTextable);
    }
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let number = match current_line(&mut tx, call, release, now).await? {
        NotificationLine::Pending => return Ok(WhosCallingSent::NoLine),
        NotificationLine::Inactive => return Ok(WhosCallingSent::Inactive),
        NotificationLine::Open(number) => number,
    };
    let outcome = if let SendWindow::Hold { until } = reach
        && !call.emergency
    {
        hold(&mut tx, call, until).await?;
        WhosCallingSent::Held { until }
    } else {
        queue_text(&mut tx, secret, call, language, &number).await?;
        WhosCallingSent::Queued
    };
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(outcome)
}

/// Show the same notice in a verified chat while the bound release and its line
/// are current. The caller holds the transaction until it renders the page.
/// This does not read a private phone number or enqueue a message.
///
/// # Errors
/// A failed release, line, name or template read.
pub async fn page_call_notice(
    db: &mut PgConnection,
    call: &WhosCalling,
    release: CallRelease,
    language: (Language, bool),
    now: Timestamp,
) -> Result<Option<String>, CallsError> {
    let NotificationLine::Open(number) = current_line(db, call, Some(release), now).await? else {
        return Ok(None);
    };
    notice_body(db, call, language, &number).await.map(Some)
}

/// The business's public name and the current masked number, in her language.
async fn notice_body(
    db: &mut PgConnection,
    call: &WhosCalling,
    language: (Language, bool),
    number: &str,
) -> Result<String, CallsError> {
    let name = public_names(db, &[call.business])
        .await
        .map_err(|_| CallsError::Database)?
        .into_iter()
        .next()
        .map(|(_, name)| name);
    let name = name.as_deref().unwrap_or(generic_name(language.0));
    let job = call.job_number.to_string();
    let values = [
        ("business", name),
        ("job", job.as_str()),
        ("number", number),
    ];
    let body = render(call.template(), language.0, language.1, &values)
        .map_err(|_| CallsError::Messaging)?
        .body;
    Ok(body)
}

/// TXT-027: the line and release remain locked until the outbox insert commits.
async fn queue_text(
    db: &mut PgConnection,
    secret: &SecretString,
    call: &WhosCalling,
    language: (Language, bool),
    number: &str,
) -> Result<(), CallsError> {
    let body = notice_body(db, call, language, number).await?;
    let subject = [call.job, call.pick];
    let text = NewText {
        template_id: call.template(),
        subject: &subject,
        recipient: call.homeowner,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = if call.emergency {
        enqueue_exempt(db, secret, &text, Exemption::EmergencyJob).await
    } else {
        enqueue(db, secret, &text).await
    };
    queued.map_err(|_| CallsError::Messaging)?;
    Ok(())
}

/// QH-006: one more [`WHOS_CALLING_KIND`] task at `until`, the window's start, kept once per pick
/// and start time.
async fn hold(
    db: &mut PgConnection,
    call: &WhosCalling,
    until: Timestamp,
) -> Result<(), CallsError> {
    let mut task = NewTask::new(WHOS_CALLING_KIND, call.payload(), until);
    task.dedupe_key = Some(format!("{WHOS_CALLING_KIND}.{}.{until}", call.pick));
    enqueue_task(db, &task)
        .await
        .map_err(|_| CallsError::Database)
        .map(drop)
}

/// The [`WHOS_CALLING_KIND`] handler (TXT-027): [`send_whos_calling`] for the task's pick, in
/// English; a line not open yet fails the task
/// so the worker runs it again after its backoff.
///
/// # Errors
/// [`HandlerError`] for a bad payload, a failed send or a line not open yet.
pub async fn run_whos_calling(
    pool: PgPool,
    keys: (&Vault, &SecretString),
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    run(pool, keys, (None, None, None), task, now).await
}

/// TXT-027, TXT-039: [`run_whos_calling`] with the text in her request's language,
/// read through `language` (English when the read fails, never held).
///
/// # Errors
/// [`HandlerError`] for a bad payload, a failed send or a line not open yet.
pub async fn run_whos_calling_in(
    pool: PgPool,
    keys: (&Vault, &SecretString),
    language: JobLanguage,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    run(pool, keys, (Some(language), None, None), task, now).await
}

/// CON-005, CON-021, TXT-027, TXT-039: [`run_whos_calling_in`] that first asks
/// `sms` whether her request has its own `sms` consent record: without one nothing is queued and
/// no phone is read (the task finishes); a failed read fails the task so it runs again.
///
/// # Errors
/// [`HandlerError`] for a bad payload, a failed consent read, a failed send or a line not open
/// yet.
pub async fn run_whos_calling_consented(
    pool: PgPool,
    keys: (&Vault, &SecretString),
    (language, sms, release): (JobLanguage, JobSms, CallRelease),
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    run(
        pool,
        keys,
        (Some(language), Some(sms), Some(release)),
        task,
        now,
    )
    .await
}

async fn run(
    pool: PgPool,
    keys: (&Vault, &SecretString),
    (source, sms, release): (Option<JobLanguage>, Option<JobSms>, Option<CallRelease>),
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let call = WhosCalling::from_payload(&task.payload)
        .ok_or(HandlerError("who's-calling task has a bad payload"))?;
    let mut db = pool
        .acquire()
        .await
        .map_err(|_| HandlerError("who's-calling text failed"))?;
    match her_sms(&mut db, sms, call.job).await {
        Some(true) => {}
        Some(false) => return Ok(()),
        None => return Err(HandlerError("who's-calling consent read failed")),
    }
    let language = her_language(&mut db, source, call.job).await;
    match send_in(&mut db, keys, &call, language, release, now).await {
        Ok(WhosCallingSent::NoLine) => Err(HandlerError("who's-calling line is not open yet")),
        Ok(_) => Ok(()),
        Err(_) => Err(HandlerError("who's-calling text failed")),
    }
}
