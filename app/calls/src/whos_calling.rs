//! The who's-calling text (TXT-027, QH-004, TXT-014; T318, D-1687, D-2206, D-3118).
//!
//! After a release opens the job's masked line, `picks` queues one [`WHOS_CALLING_KIND`] task per
//! pick with [`queue_whos_calling`] (IDs, the request number and the emergency flag only, never a
//! contact value, PRIV-002). Its handler, [`run_whos_calling`], registered in `server`, calls
//! [`send_whos_calling`]: it reads the line opened for that pick's job, business and homeowner
//! contact (none yet: the task fails and runs again after its backoff, so a line that opens later
//! through `picks.line_retry` still gets the text once), then asks `messaging::api::send_window`
//! when the text may go. An emergency job's text goes at once at any hour (QH-004, stored exempt);
//! a regular job's goes now inside her window, else one more task is queued at the window's start
//! and the text waits for it (QH-001, QH-006); an opted-out or untextable number gets nothing
//! (CON-013, QH-003). The text names the business by its public name
//! (`businesses::api::public_names`, [`generic_name`] when it has none) and the masked number;
//! an email-contact pick (PICK-018) gets [`WHOS_CALLING_EMAIL_TEMPLATE`]'s words instead, still by
//! text (TD-TXT-29). Both templates are important texts (`messaging`'s `IMPORTANT_TEMPLATES`),
//! so failed sends are retried, then emailed (TXT-014, TXT-015). The outbox keys the text by its
//! template, job, pick and recipient, so a repeated task never sends it twice.
//!
//! Her language (TXT-039, D-4052 item B22, T590): `calls` may not read `intake`, so the
//! composition passes a [`JobLanguage`] to [`run_whos_calling_in`] (`server` gives it
//! `intake::api::job_language`); the text and [`generic_name`] then follow her request's language.
//! [`run_whos_calling`] and [`send_whos_calling`] read none and stay English, and a failed read
//! sends English rather than holding a time-critical call text.
//!
//! Her consent (CON-005, CON-021, D-5848, D-6926, T693): [`run_whos_calling_consented`] also
//! takes a [`JobSms`] (`server` gives it `intake::api::job_sms_consented`, the request's own
//! `sms` record) and asks it before her send window: a request without one queues nothing, reads
//! no phone and finishes as [`WhosCallingSent::NotTextable`]; a failed read fails the task so it
//! runs again (fail closed). The worker also reads the pick's release through [`CallRelease`]
//! on every run, including a quiet-hours deferral and tasks queued before this check existed.
//! A closed or superseded line ends the task without sending.

use std::future::Future;
use std::pin::Pin;

use askhava_businesses::api::public_names;
use askhava_core::api::{Claimed, HandlerError, NewTask, enqueue as enqueue_task};
use askhava_messaging::api::{
    Exemption, Language, NewText, Relation, SendWindow, enqueue, enqueue_exempt, render,
    send_window,
};
use askhava_privacy::api::Vault;
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{CallsError, NotificationLine, notification_line};

/// The task kind that sends the who's-calling text (TXT-027, D-1687).
pub const WHOS_CALLING_KIND: &str = "calls.whos_calling";
/// The who's-calling text for a homeowner who takes the business's call (TXT-027).
pub const WHOS_CALLING_TEMPLATE: &str = "whos_calling";
/// The who's-calling text for a homeowner who chose email contact (TXT-027, PICK-018).
pub const WHOS_CALLING_EMAIL_TEMPLATE: &str = "whos_calling_email";

/// Claims the first task gets while it waits for a line `picks.line_retry` opens later: with the
/// worker's backoff (30 seconds doubling to an hour) about 3 hours (D-3118).
pub const LINE_WAIT_ATTEMPTS: i32 = 10;

/// TXT-039, D-4052 (B22): reads the language of job `job`'s homeowner texts, Spanish only when her
/// request is Spanish and Spanish conversations are on; `None` when the read fails (English is
/// sent). Passed in by the composition because `calls` and `picks` may not call `intake`.
pub type JobLanguage = for<'a> fn(
    &'a mut PgConnection,
    Uuid,
) -> Pin<Box<dyn Future<Output = Option<Language>> + Send + 'a>>;

/// CON-005, CON-021, D-5848, D-6926: reads whether job `job`'s request has an `sms` consent
/// record of its own (`Some(false)` for none or no request), `None` when the read fails. Passed in
/// by the composition because `calls` and `picks` may not call `intake`.
pub type JobSms = for<'a> fn(
    &'a mut PgConnection,
    Uuid,
) -> Pin<Box<dyn Future<Output = Option<bool>> + Send + 'a>>;

/// CON-005, CON-021, D-5848, D-6926: whether job `job`'s homeowner may be texted per `source`:
/// `Some(true)` with no source (the entry points that read none), else `source`'s read, `None`
/// when it fails (the caller fails closed).
pub async fn her_sms(db: &mut PgConnection, source: Option<JobSms>, job: Uuid) -> Option<bool> {
    match source {
        Some(read) => read(db, job).await,
        None => Some(true),
    }
}

/// TXT-039, D-4052 (B22): the `(language, spanish_on)` pair for `render` from `source`'s read of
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
    /// The released pick; the task and the text are kept once per pick (D-3118).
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

/// TXT-027: the business's name when it has no public name, in `language` (D-2206).
#[must_use]
pub const fn generic_name(language: Language) -> &'static str {
    match language {
        Language::En => "The business you picked",
        Language::Es => "La empresa que eligió",
    }
}

/// TXT-027, D-3118: queues the one [`WHOS_CALLING_KIND`] task of `call`'s pick, due at `at`; a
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

/// TXT-027, QH-001, QH-004, QH-006, PICK-018, D-1687: sends `call`'s who's-calling text (see the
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
    // D-753: never hold the release or line lock across a vault read.
    let reach = send_window(db, vault, call.homeowner, now)
        .await
        .map_err(|_| CallsError::Messaging)?;
    if matches!(reach, SendWindow::OptedOut | SendWindow::NotTextable) {
        return Ok(WhosCallingSent::NotTextable);
    }
    let mut tx = db.begin().await.map_err(|_| CallsError::Database)?;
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
    tx.commit().await.map_err(|_| CallsError::Database)?;
    Ok(outcome)
}

/// TXT-027: the line and release remain locked until the outbox insert commits.
async fn queue_text(
    db: &mut PgConnection,
    secret: &SecretString,
    call: &WhosCalling,
    language: (Language, bool),
    number: &str,
) -> Result<(), CallsError> {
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
/// English; a line not open yet fails the task so the worker runs it again after its backoff
/// (D-3118).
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

/// TXT-027, TXT-039, D-4052 (B22): [`run_whos_calling`] with the text in her request's language,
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

/// CON-005, CON-021, D-5848, D-6926, TXT-027, TXT-039: [`run_whos_calling_in`] that first asks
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
