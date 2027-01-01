//! Sends the texts a job event owes the homeowner, such as first quote and pick lapsed.
//!
//! `jobs` and `picks` hold no homeowner contact, so they queue a task with IDs only, and this file
//! finds the request, checks consent, opt-out and texting hours, and queues the text.
//! A job that moved on since the event gets nothing. When a text can't go, some notices go by email
//! instead. No phone number, link or token goes in a payload or a log.
//! Requirements: CON-021, CON-028, CON-035, JOB-009, JOB-010, JOB-011, JOB-012, JOB-015, JOB-016,
//! JOB-017, JOB-025, JOB-027, PICK-016, PICK-035, PICK-045, PICK-046, PICK-047, PRIV-004, QH-001,
//! QH-003, QH-004, QH-006, QH-007, SEC-037, TXT-016, TXT-018, TXT-021, TXT-022, TXT-029, TXT-031,
//! TXT-034, TXT-040, TXT-042.

mod check_ins;

use check_ins::{check_in_by_email, homeowner_line_paused};
use std::sync::Arc;

use jiff::Timestamp;
use laftly_businesses::api::public_names;
use laftly_core::api::database_failure;
use laftly_core::api::{
    Claimed, Clock, HandlerError, IdSecret, NewTask, SystemClock, brand, enqueue,
};
use laftly_jobs::api::quote_token::live_or_issue;
use laftly_jobs::api::{
    CHECK_IN_DAY3, CHECK_IN_DAY14, FEEDBACK_REQUEST, PROBLEM_REPLY, TEXT_KIND, current, job_number,
    lock_for_quote_change, text_due,
};
use laftly_messaging::api::{
    Audience, EmailClass, Exemption, Language, NewEmail, NewText, Notice, OnDomain, PostalAddress,
    Recipient, Registry, Relation, SendWindow, UPDATE_TEMPLATES, UpdateChannel, enqueue_exempt,
    homeowner_has_email, queue_email, queue_page_pick_done_email, queue_update_email, render,
    send_window, spanish_switch, update_channel,
};
use laftly_picks::api::{
    PICK_LAPSED_TEMPLATE, PICK_MOVED_TEMPLATE, backup_text, ended_businesses, lapse_plan,
    lapse_text, page_pick_done_waiting, pick_business, record_terms_line, template_version,
    terms_line,
};
use laftly_privacy::api::Vault;
use laftly_quotes::api::{list_lines, page_quotes, shown_numbers};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::handlers::request_of_subject;
use crate::models::{self, IntakeError};
use crate::rules::language_from_code;
use crate::service::{Queued, may_text_request};

/// The TXT-042 template, the one that carries the quote-page link and the counts.
pub const ALL_QUOTES_IN_TEMPLATE: &str = "all_quotes_in";
/// The TXT-016 template, sent with the first-quote move to Quotes ready; it carries the link too.
const FIRST_QUOTE_TEMPLATE: &str = "first_quote";
/// JOB-027's close text after the unreachable refund (`picks`' `close_unreachable`).
pub const UNREACHABLE_CLOSED_TEMPLATE: &str = "unreachable_closed";
/// JOB-027's 72-hour question to an email-contact homeowner (sent by the step).
pub const EMAILED_QUESTION_TEMPLATE: &str = "emailed_question";
/// The reply to MORE or MÁS at a check-in: the full list of answers (JOB-015, JOB-028).
pub const CHECK_IN_MORE_TEMPLATE: &str = "check_in_more";
/// Every template a `jobs.homeowner_text` event may name: JOB-010, JOB-011, JOB-012, JOB-025's
/// closing note, TXT-042 and TXT-016 (`jobs`' `timeout_text`, `handlers` and `first_quote`), the
/// day-3 and day-14 check-ins and the MORE list (JOB-015), the feedback request (JOB-017), the
/// TXT-029 PROBLEM reply (JOB-016), JOB-027's close text and 72-hour question,
/// PICK-046's text after a pick ended with no backup (`picks`' `pick_ended`) and PICK-047's
/// after it moved to her backup.
pub const JOB_TEXT_TEMPLATES: [&str; 16] = [
    "no_quotes_yet",
    "closed_no_quotes",
    "closed_no_pick",
    "closed_no_quote_left",
    ALL_QUOTES_IN_TEMPLATE,
    FIRST_QUOTE_TEMPLATE,
    CHECK_IN_DAY3,
    CHECK_IN_DAY14,
    CHECK_IN_MORE_TEMPLATE,
    FEEDBACK_REQUEST,
    PROBLEM_REPLY,
    UNREACHABLE_CLOSED_TEMPLATE,
    EMAILED_QUESTION_TEMPLATE,
    PICK_LAPSED_TEMPLATE,
    PICK_MOVED_TEMPLATE,
    "page_pick_done",
];
/// The page a template's `{link}` opens, by path prefix on the brand's domain: her quote page
/// `/q/` for TXT-016, TXT-042 and PICK-046 (PICK-010), the private feedback page `/f/` for JOB-017;
/// both take the job's quote-page link token (SEC-037). Other templates carry no link.
const LINKED_TEMPLATES: [(&str, &str); 4] = [
    (ALL_QUOTES_IN_TEMPLATE, "q"),
    (FIRST_QUOTE_TEMPLATE, "q"),
    (PICK_LAPSED_TEMPLATE, "q"),
    (FEEDBACK_REQUEST, "f"),
];
/// The link `https://<domain>/<page>/<token>` (PICK-010, TXT-016, JOB-017; the `/q/` and
/// `/f/` routes are `portals`').
fn page_link(page: &str, token: &str) -> String {
    format!("https://{}/{page}/{token}", brand().domain())
}

/// PICK-046's email when she can't be texted; with the contact and the subject IDs
/// (the job and the pick) it makes the email's key.
pub const PICK_LAPSED_EMAIL: &str = "pick_lapsed_email";
/// Her portal page, the email's "Manage email notices" link.
const MANAGE: OnDomain = OnDomain("/h");

const BAD_PAYLOAD: &str = "bad jobs homeowner-text payload";
const FAILED: &str = "the jobs homeowner-text step failed";

/// What the sender needs and never logs: the `ID_SECRET` as the link-token key and as the outbox
/// and email key, the vault `messaging` reads her number and email from (SEC-037, SEC-018,
/// PRIV-004), and the email footer postal line (SEC-028; `None` sends no email).
pub struct JobTextKeys {
    link: IdSecret,
    pub(crate) outbox: SecretString,
    pub(crate) vault: Vault,
    postal: Option<PostalAddress>,
}

impl JobTextKeys {
    /// The keys: `link` signs quote-page tokens, `outbox` derives text keys, `vault` holds her
    /// number for `messaging::api::send_window`.
    #[must_use]
    pub fn new(link: IdSecret, outbox: SecretString, vault: Vault) -> Self {
        Self {
            link,
            outbox,
            vault,
            postal: None,
        }
    }

    /// The same keys with the footer's checked postal line, for PICK-046 and TXT-034 when she
    /// can't be texted (SEC-028).
    #[must_use]
    pub fn with_postal(self, postal: PostalAddress) -> Self {
        Self {
            postal: Some(postal),
            ..self
        }
    }
}

/// One `jobs.homeowner_text` event, parsed once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobText {
    /// The job.
    pub job: Uuid,
    /// The job's version when the event was queued; a newer one means it moved on.
    pub version: i32,
    /// One of [`JOB_TEXT_TEMPLATES`].
    pub template: &'static str,
    /// Template values include the request number and TXT-042's quote counts.
    /// An immediate JOB-025 close also carries `pick` and `business` UUIDs for the
    /// PICK-046 email fallback only. Neither ID belongs in the closure text.
    pub values: Value,
}

/// Parses a `jobs.homeowner_text` payload; `None` for a template not in [`JOB_TEXT_TEMPLATES`]
/// or a missing field.
#[must_use]
pub fn parse_job_text(payload: &Value) -> Option<JobText> {
    let name = payload["template"].as_str()?;
    Some(JobText {
        job: Uuid::parse_str(payload["job"].as_str()?).ok()?,
        version: i32::try_from(payload["version"].as_i64()?).ok()?,
        template: JOB_TEXT_TEMPLATES.into_iter().find(|t| *t == name)?,
        values: payload["values"].clone(),
    })
}

/// Why a job text was not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobTextSkip {
    /// The job's version moved on since the event (a pick, a close, a return; QH-007, TXT-042).
    MovedOn,
    /// No request names the job.
    NoRequest,
    /// The job's request has no `sms` consent record of its own (CON-021).
    NoConsent,
    /// The homeowner line was switched off or suspended (TXT-021, TXT-022).
    TextingPaused,
    /// Her number is on the suppression list (CON-028).
    OptedOut,
    /// Her number is not one quiet hours can place (QH-003).
    NotTextable,
    /// The same text is already in the outbox (TXT-011).
    AlreadyQueued,
    /// The update could go only by email and none could be stored: no footer, her address
    /// bounced or no quote link (TXT-018, TXT-034).
    NoUpdateEmail,
}

/// What [`job_text_step`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobTextStep {
    /// The text was queued.
    Queued(Queued),
    /// Quiet hours or a prior linked text: the event was queued again for this instant.
    Held(Timestamp),
    /// No text was queued. Some notices can still go by email.
    Skipped(JobTextSkip),
}

/// Runs [`run_job_text_at`] with the system clock for tests.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_job_text(
    pool: PgPool,
    keys: Arc<JobTextKeys>,
    task: Claimed,
) -> Result<(), HandlerError> {
    run_job_text_at(pool, keys, task, SystemClock.now()).await
}

/// The worker runs [`job_text_step`] on the `jobs.homeowner_text` payload at `now`.
/// Its clock also drives quiet hours in registry tests.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_job_text_at(
    pool: PgPool,
    keys: Arc<JobTextKeys>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let text = parse_job_text(&task.payload).ok_or(HandlerError(BAD_PAYLOAD))?;
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    job_text_step(&mut db, &keys, &text, now)
        .await
        .map(|_| ())
        .map_err(|_| HandlerError(FAILED))
}

/// Send one job text after the module checks. Safe to retry. Call outside a transaction.
///
/// # Errors
///
/// [`IntakeError`] if the job, template, outbox, alert or database fails.
pub async fn job_text_step(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    now: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    if !due(db, text).await? {
        return Ok(JobTextStep::Skipped(JobTextSkip::MovedOn));
    }
    let Some((conversation, contact, stored)) = homeowner_of(db, text.job).await? else {
        return Ok(JobTextStep::Skipped(JobTextSkip::NoRequest));
    };
    let language = shown_language(db, text.template, stored).await?;
    let to = ((conversation, contact), text.template);
    let way = match way(db, keys, to, now).await? {
        Ok(way) => way,
        Err(skip) => {
            if text.template == FIRST_QUOTE_TEMPLATE && skip == JobTextSkip::NotTextable {
                crate::quote_callback::check(db, &keys.vault, to.0, now).await?;
            }
            if text.template == "page_pick_done" {
                done_by_email(db, keys, text, (contact, &language), now).await?;
            } else if matches!(text.template, CHECK_IN_DAY3 | CHECK_IN_DAY14) {
                check_in_by_email(db, keys, text, (contact, &language), now).await?;
            } else if text.template == PICK_LAPSED_TEMPLATE || closed_by_lapse(text) {
                lapsed_by_email(db, keys, text, (contact, &language), now).await?;
            }
            return Ok(JobTextStep::Skipped(skip));
        }
    };
    match way {
        Way::EmailOnly => email_update(db, keys, text, (contact, &language), now).await,
        Way::Text(_) if exempt(db, text).await? => {
            let exemption = Some(Exemption::EmergencyJob);
            queue(db, keys, text, (contact, &language), (now, exemption)).await
        }
        Way::Text(None) => queue(db, keys, text, (contact, &language), (now, None)).await,
        Way::Text(Some(until)) => hold(db, text, until).await,
    }
}

/// How an update or job text goes after the text gates (TXT-018, TXT-034, CON-021, CON-028,
/// QH-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// By text (with the shared insert's email for `Both`), now or held to the window's opening.
    Text(Option<Timestamp>),
    /// By `messaging::api::queue_update_email` alone, now: no text row.
    EmailOnly,
}

/// A paused homeowner line sends check-ins to their email fallback (TXT-021, TXT-022).
///
/// Only quote updates follow the update channel. Email goes now. With both channels
/// selected, quiet hours hold both, but email goes alone when this request lacks
/// SMS consent or the number cannot be texted. Call outside a transaction for the vault read
/// (TXT-018, TXT-034, CON-021, CON-028, CON-035, QH-001, QH-003).
pub(crate) async fn way(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    ((conversation, contact), template): ((Uuid, Uuid), &str),
    now: Timestamp,
) -> Result<Result<Way, JobTextSkip>, IntakeError> {
    if matches!(template, CHECK_IN_DAY3 | CHECK_IN_DAY14) && homeowner_line_paused(db).await? {
        return Ok(Err(JobTextSkip::TextingPaused));
    }
    let channel = if UPDATE_TEMPLATES.contains(&template) {
        update_channel(db, contact)
            .await
            .map_err(|_| IntakeError::Database)?
    } else {
        UpdateChannel::Text
    };
    if channel == UpdateChannel::Email {
        return Ok(Ok(Way::EmailOnly));
    }
    Ok(
        match text_gate(db, keys, (conversation, contact), now).await? {
            Err(_) if channel == UpdateChannel::Both => Ok(Way::EmailOnly),
            gate => gate.map(Way::Text),
        },
    )
}

/// CON-021, CON-028, QH-001, QH-003, QH-006: the text gates for `contact` at `now`: an
/// `sms` consent record of request `conversation` itself, then `send_window` (opted out, not
/// textable, now or held until the window opens).
pub(crate) async fn text_gate(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    (conversation, contact): (Uuid, Uuid),
    now: Timestamp,
) -> Result<Result<Option<Timestamp>, JobTextSkip>, IntakeError> {
    if !may_text_request(db, conversation).await? {
        return Ok(Err(JobTextSkip::NoConsent));
    }
    let window = send_window(db, &keys.vault, contact, now)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    Ok(match window {
        SendWindow::OptedOut => Err(JobTextSkip::OptedOut),
        SendWindow::NotTextable => Err(JobTextSkip::NotTextable),
        SendWindow::Now => Ok(None),
        SendWindow::Hold { until } => Ok(Some(until)),
    })
}

/// TXT-018, TXT-034, SEC-037: queue only her email and token together.
/// A duplicate or pending linked text rolls the replacement back.
async fn email_update(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    // Keep the checked version stable through email and link commit.
    // For PICK-045, due takes the pick lock before the job lock.
    if text.template != "page_pick_done" {
        lock_for_quote_change(&mut tx, text.job)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    if !due(&mut tx, text).await? {
        return Ok(JobTextStep::Skipped(JobTextSkip::MovedOn));
    }
    let language = language_from_code(language);
    let body = body_of(&mut tx, keys, text, language, now).await?;
    let new = NewText {
        template_id: text.template,
        subject: &[text.job],
        recipient: contact,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = queue_update_email(&mut tx, &keys.outbox, &new).await;
    let outbox_id = match queued.map_err(|_| IntakeError::Outbox)? {
        None => return Ok(JobTextStep::Skipped(JobTextSkip::NoUpdateEmail)),
        Some((_, false)) => return Ok(JobTextStep::Skipped(JobTextSkip::AlreadyQueued)),
        Some((id, true)) => id,
    };
    if linked_text_waiting(&mut tx, text, outbox_id, false).await? {
        tx.rollback()
            .await
            .map_err(database_failure(IntakeError::Database))?;
        return defer_link(db, text, now).await;
    }
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let template = text.template;
    Ok(JobTextStep::Queued(Queued {
        outbox_id,
        template,
    }))
}

/// TXT-016, TXT-018, CON-021, CON-028, QH-001, QH-004: the first-quote text of
/// `job` now, for a homeowner whose `update.first_quote` email never reached her: the job's
/// current version, the gates of [`job_text_step`] (consent, `send_window`, an emergency job going
/// at any hour) and, in quiet hours, its hold. The caller passes the window read outside
/// the transaction, then locks the job and confirms the same open request before this step.
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Outbox`], [`IntakeError::Template`] or
/// [`IntakeError::Database`].
pub(crate) async fn first_quote_now(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    job: Uuid,
    (her, now, opens): (&JobHomeowner, Timestamp, Option<Timestamp>),
) -> Result<JobTextStep, IntakeError> {
    if !may_text_request(db, her.conversation).await? {
        return Ok(JobTextStep::Skipped(JobTextSkip::NoConsent));
    }
    let stored = crate::rules::language_code(her.language).to_owned();
    let language = shown_language(db, FIRST_QUOTE_TEMPLATE, stored).await?;
    let row = current(&mut *db, job).await.map_err(|_| IntakeError::Job)?;
    let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
    // The version and number belong to the same locked job as the fallback check.
    let text = JobText {
        job,
        version: row.version,
        template: FIRST_QUOTE_TEMPLATE,
        values: json!({ "job": number }),
    };
    let to = (her.contact, language.as_str());
    // Emergency jobs bypass quiet hours only after the ordinary text gates pass.
    match opens {
        _ if row.emergency => {
            let exemption = Some(Exemption::EmergencyJob);
            queue(db, keys, &text, to, (now, exemption)).await
        }
        None => queue(db, keys, &text, to, (now, None)).await,
        Some(until) => hold(db, &text, until).await,
    }
}

/// JOB-025, PICK-046: only an immediate close after a failed pick carries both IDs.
/// Ordinary closures stay text-only. The lapse notice goes to the contact email.
fn closed_by_lapse(text: &JobText) -> bool {
    text.template == "closed_no_quote_left"
        && id_value(&text.values, "pick").is_some()
        && id_value(&text.values, "business").is_some()
}

/// PICK-046, CON-028, CON-021, PRIV-004: PICK-046's text could not go, so with
/// the postal line set and an email on file (read before the transaction: the vault refuses one)
/// one [`PICK_LAPSED_EMAIL`] keyed on the job and the pick, in one transaction with its link
/// token; an email already stored rolls any new token back.
async fn lapsed_by_email(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let Some(postal) = email_postal(db, keys, text, contact).await? else {
        return Ok(());
    };
    let pick = id_value(&text.values, "pick").ok_or(IntakeError::Template)?;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    if !due(&mut tx, text).await? {
        return Ok(());
    }
    let language = language_from_code(language);
    let (name, link) = lapse_email_parts(&mut tx, keys, text, language, now).await?;
    let manage = MANAGE.to_string();
    let to = Recipient {
        id: contact,
        audience: Audience::Homeowner,
        language,
        manage_url: &manage,
    };
    let notice = Notice::PickLapsed {
        business: &name,
        quotes_link: link.as_deref(),
        closed: closed_by_lapse(text),
    };
    let subject = [text.job, pick];
    let email = NewEmail {
        template_id: PICK_LAPSED_EMAIL,
        subject: &subject,
        class: EmailClass::Notice,
        notice,
    };
    let (_, created) = queue_email(&mut tx, (&keys.outbox, postal), &to, &email, now)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    if created {
        tx.commit()
            .await
            .map_err(database_failure(IntakeError::Database))?;
    }
    Ok(())
}

/// JOB-025, PICK-046: a closed request needs only the business name. Issue a
/// quote-page link only when the homeowner still has a choice.
async fn lapse_email_parts(
    tx: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    language: Language,
    now: Timestamp,
) -> Result<(String, Option<String>), IntakeError> {
    if closed_by_lapse(text) {
        return Ok((event_business_name(tx, text, language).await?, None));
    }
    let (name, lines) = lapsed_parts(tx, text, language, now).await?;
    let link = if lines.is_empty() {
        None
    } else {
        Some(quote_link(tx, keys, text.job, now).await?)
    };
    Ok((name, link))
}

/// PICK-046, TXT-034: require a checked footer and a contact email on file
/// (PRIV-004, vault read outside the transaction).
async fn email_postal<'k>(
    db: &mut PgConnection,
    keys: &'k JobTextKeys,
    text: &JobText,
    contact: Uuid,
) -> Result<Option<&'k PostalAddress>, IntakeError> {
    let Some(postal) = keys.postal.as_ref() else {
        tracing::warn!(job = %text.job, "intake: job email not sent, no footer postal line set");
        return Ok(None);
    };
    let has = homeowner_has_email(db, &keys.vault, contact)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    Ok(has.then_some(postal))
}

/// Her quote page `/q/<token>` with the job's live token, or one issued in `tx` when it has none
/// (PICK-010, SEC-037).
pub(crate) async fn quote_link(
    tx: &mut PgConnection,
    keys: &JobTextKeys,
    job: Uuid,
    now: Timestamp,
) -> Result<String, IntakeError> {
    let token = live_or_issue(&mut *tx, &keys.link, job, now)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(page_link("q", token.as_str()))
}

/// QH-004: PICK-046's and PICK-047's texts of a job the homeowner chose as an
/// emergency may go outside the window; the choice is read from the job now, never from the event.
async fn exempt(db: &mut PgConnection, text: &JobText) -> Result<bool, IntakeError> {
    if !matches!(text.template, PICK_LAPSED_TEMPLATE | PICK_MOVED_TEMPLATE)
        && !closed_by_lapse(text)
    {
        return Ok(false);
    }
    let row = current(db, text.job).await.map_err(|_| IntakeError::Job)?;
    Ok(row.emergency)
}

/// PICK-045, PICK-046, PICK-047: the outbox and hold key carry the pick ID.
fn per_pick(text: &JobText) -> bool {
    matches!(
        text.template,
        PICK_LAPSED_TEMPLATE | PICK_MOVED_TEMPLATE | "page_pick_done"
    )
}

/// True while the job is still at the event's version (`jobs::api::text_due`). PICK-045 also
/// requires the same waiting pick and takes the pick lock before the job lock.
async fn due(db: &mut PgConnection, text: &JobText) -> Result<bool, IntakeError> {
    if text.template == "page_pick_done" {
        let (Some(pick), Some(business)) = (
            id_value(&text.values, "pick"),
            id_value(&text.values, "business"),
        ) else {
            return Err(IntakeError::Template);
        };
        if !page_pick_done_waiting(db, (text.job, pick, business))
            .await
            .map_err(|_| IntakeError::Database)?
        {
            return Ok(false);
        }
        lock_for_quote_change(db, text.job)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    text_due(db, text.job, text.version)
        .await
        .map_err(|_| IntakeError::Job)
}

/// TXT-002, TXT-039: the language code `template` goes out in for a request stored
/// as `stored`: Spanish only while the stored "Spanish conversations" switch is on or the Spanish
/// template is marked `spanish_stays_on` (`Registry::language_for`; a template outside the
/// registry, such as `picks`' texts, has no such mark), else English, read at each text, so a
/// request stored as Spanish gets English once the switch is off.
async fn shown_language(
    db: &mut PgConnection,
    template: &str,
    stored: String,
) -> Result<String, IntakeError> {
    let wanted = language_from_code(&stored);
    if wanted == Language::En {
        return Ok(stored);
    }
    let on = spanish_switch(db)
        .await
        .map_err(|_| IntakeError::Database)?
        .is_on();
    let stays = || {
        Registry::embedded()
            .and_then(|r| r.language_for(template, wanted, false))
            .is_ok_and(|shown| shown == wanted)
    };
    Ok(if on || stays() {
        stored
    } else {
        "en".to_owned()
    })
}

/// CON-021: the unique request of `job`, open or closed, its homeowner's vault
/// contact ID and its language. Missing or ambiguous links fail closed.
async fn homeowner_of(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Option<(Uuid, Uuid, String)>, IntakeError> {
    let Some(conversation) = request_of_subject(db, &[job]).await? else {
        return Ok(None);
    };
    Ok(models::recipient(db, conversation)
        .await?
        .map(|(contact, language)| (conversation, contact, language)))
}

/// The homeowner of a job as the page pick needs her: the request, her vault contact ID (never
/// her number) and the request's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobHomeowner {
    /// The open request (conversation) that opened the job.
    pub conversation: Uuid,
    /// Her vault contact ID.
    pub contact: Uuid,
    /// The request's language.
    pub language: Language,
}

/// CON-021: the homeowner of live job `job`: its unique open request, her vault
/// contact ID and the request's language, found as [`homeowner_of`] finds a job's request.
/// `None` for missing, ambiguous or closed requests (PICK-013, PICK-016, TERMS-016).
/// The page pick sends its code to this contact and stores terms acceptance on this request.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn job_homeowner(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Option<JobHomeowner>, IntakeError> {
    let Some((conversation, contact, code)) = homeowner_of(db, job).await? else {
        return Ok(None);
    };
    if !matches!(
        models::conversation_state(db, conversation).await?,
        Some((_, true))
    ) {
        return Ok(None);
    }
    Ok(Some(JobHomeowner {
        conversation,
        contact,
        language: language_from_code(&code),
    }))
}

/// Takes the homeowner lock of request `conversation` in the caller's transaction (the lock
/// [`crate::api::on_opt_out`] and [`crate::api::answer_text_pick`] take), then says whether job
/// `job` is paused by her (CON-029): a CANCEL committing meanwhile is waited for and seen,
/// so a page pick stored in the same transaction never lands on a paused job.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] or [`IntakeError::Database`].
pub async fn paused_under_lock(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    let (homeowner, _) = models::conversation_state(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(tx, homeowner).await?;
    models::is_paused(tx, job).await
}

/// Queues the same event again for `until`, the next instant both zones are open (QH-006); the
/// dedupe key names that instant (and, for PICK-046's text, the pick), so a second run
/// queues it once and two ended picks held to one instant stay two.
async fn hold(
    db: &mut PgConnection,
    text: &JobText,
    until: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    let payload = json!({"job": text.job, "version": text.version,
        "template": text.template, "values": text.values});
    let mut task = NewTask::new(TEXT_KIND, payload, until);
    let run = until.as_microsecond();
    let pick = id_value(&text.values, "pick")
        .filter(|_| per_pick(text))
        .map_or_else(String::new, |p| format!(".{p}"));
    task.dedupe_key = Some(format!(
        "{TEXT_KIND}.{}.{}{pick}.{run}",
        text.job, text.template
    ));
    enqueue(db, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(JobTextStep::Held(until))
}

/// Renders and queues the text in one transaction with its link token (TXT-016, TXT-042,
/// JOB-017, PICK-046, SEC-037), re-checking the version inside it; an outbox row already there
/// rolls any new token back. PICK-046's row is keyed on the job and the pick, so each ended pick
/// gets its own; `exemption` lets an emergency job's go at any hour (QH-004); a new PICK-046 row
/// listing quotes records its Terms line before the commit (PICK-016).
async fn queue(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    (now, exemption): (Timestamp, Option<Exemption>),
) -> Result<JobTextStep, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    if !due(&mut tx, text).await? {
        return Ok(JobTextStep::Skipped(JobTextSkip::MovedOn));
    }
    let language = language_from_code(language);
    let shared = pending_lapse_link(&mut tx, keys, text).await?;
    let body = match &shared {
        Some(link) => lapsed_body(&mut tx, text, language, (link, now)).await?,
        None => body_of(&mut tx, keys, text, language, now).await?,
    };
    let subject: Vec<Uuid> = std::iter::once(text.job)
        .chain(id_value(&text.values, "pick").filter(|_| per_pick(text)))
        .collect();
    let new = NewText {
        template_id: text.template,
        subject: &subject,
        recipient: contact,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = match exemption {
        Some(e) => enqueue_exempt(&mut tx, &keys.outbox, &new, e).await,
        None => laftly_messaging::api::enqueue(&mut tx, &keys.outbox, &new).await,
    };
    let (outbox_id, created) = queued.map_err(|_| IntakeError::Outbox)?;
    if !created {
        return Ok(JobTextStep::Skipped(JobTextSkip::AlreadyQueued));
    }
    if linked_text_waiting(&mut tx, text, outbox_id, shared.is_some()).await? {
        tx.rollback()
            .await
            .map_err(database_failure(IntakeError::Database))?;
        return defer_link(db, text, now).await;
    }
    record_lapse_terms(&mut tx, text, (outbox_id, &body), (language, now)).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let template = text.template;
    Ok(JobTextStep::Queued(Queued {
        outbox_id,
        template,
    }))
}

mod lapse;
pub use lapse::job_text_body;
use lapse::{
    body_of, defer_link, done_by_email, event_business_name, id_value, lapsed_body, lapsed_parts,
    linked_text_waiting, pending_lapse_link, record_lapse_terms,
};
