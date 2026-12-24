//! The sender of the homeowner texts a job event asks for: the `jobs.homeowner_text` handler
//! (JOB-009, JOB-010, JOB-011, JOB-012, JOB-015, JOB-016, JOB-017, JOB-025, JOB-027, TXT-016,
//! TXT-029, TXT-042, TXT-040, QH-001, QH-006, QH-007, SEC-037, CON-021, CON-028; D-871, D-872,
//! D-1030 (A), D-1215, D-1301 to D-1303, D-1842).
//!
//! `jobs` holds no homeowner contact, so a move that texts the homeowner queues a `core.task` of
//! kind `jobs::api::TEXT_KIND` with the job ID, the job's version, the template ID and the numbers
//! the template needs (D-871). [`job_text_step`] sends it: it skips a job whose version moved on
//! since the event (`jobs::api::text_due`, so a held text of a job that closed meanwhile is
//! dropped while a close text, whose version is a final status's, still goes: QH-007, D-461),
//! finds the unique request and homeowner from the job ID through `handlers::request_of_subject`
//! (durable `intake.request_job` or first job; D-6038), skips a request with no SMS consent
//! record (CON-021) and asks `messaging::api::send_window` when it may go: an opted-out number
//! gets nothing (her job carries on by email and the quote page, CON-028), a number outside the
//! area-code table nothing (QH-003), and outside 8 a.m. to 8 p.m. in Arizona or her area-code
//! zone the same event is queued again for the next instant both are open (QH-001, QH-006). Intake
//! never sees her number (D-1196). Inside the window it renders the template in her language with
//! the request number and, for TXT-042, `quoted` and `count`, and for TXT-042 and TXT-016
//! (`first_quote`, sent with the first-quote move, D-1517) her quote-page link, and for JOB-017's
//! `feedback_request` the feedback page's `/f/` link (D-1842), whose token
//! `jobs::api::quote_token::live_or_issue` gives at send time (SEC-037; never in a payload or a
//! log): the job's live one, so the links she already has keep working (D-7605). It queues one
//! outbox row keyed on template, contact and job, in one transaction with the token.
//!
//! T328 (PICK-046, PICK-035, QH-004, D-3579): `picks`' `pick_ended` queues `pick_lapsed` with the
//! IDs `{job, pick, business}` when a pick `payments` ended has no backup. Its body is
//! `picks::api::lapse_text` from the business's public name, the TXT-031 lines
//! (`quotes::api::list_lines`) of the quotes `picks::api::lapse_plan` leaves her and her `/q/`
//! link; its outbox row is keyed on the job and the pick, so each ended pick gets one, and one that
//! lists quotes records its PICK-016 Terms line in the same transaction (D-6916). Consent,
//! opt-out and the area-code check apply as above; outside the window a regular job's event is
//! held, and an emergency job's (read from the job now, never from the event) goes at once through
//! `messaging::api::enqueue_exempt` with `Exemption::EmergencyJob`. `server` registers
//! [`run_job_text_at`] on the worker's clock.
//!
//! T446 (PICK-046, CON-028, CON-021, PRIV-004; D-3579, D-3880): when that text cannot go (no
//! consent record, opted out, not textable) and she has an email on file
//! (`messaging::api::homeowner_has_email`, read outside any transaction: the vault refuses one),
//! [`lapsed_by_email`] queues one [`PICK_LAPSED_EMAIL`] (`messaging`'s `Notice::PickLapsed`: the
//! business's public name and, while other quotes remain, her `/q/` link) keyed on the job and the
//! pick, so a rerun stores nothing more. The footer postal line reaches it through
//! [`JobTextKeys::with_postal`]; without it the step sends nothing and logs why. A text that can
//! go goes as above, never both.
//!
//! T840 (TXT-018, TXT-034, CON-035, D-5639, D-5640): for a template in `UPDATE_TEMPLATES` only,
//! [`way`] reads her update channel: `Email`, or `Both` when a text gate fails, skips the text
//! gates and quiet hours and stores her update email alone (`messaging::api::queue_update_email`,
//! no text row; none stored is [`JobTextSkip::NoUpdateEmail`]); `Both` in quiet hours with texting
//! possible holds the whole update. [`first_quote_now`] sends the first-quote text through the
//! same gates when her first-quote email never reached her.
//!
//! T471 (PICK-047, QH-004, D-3750): `picks` queues `pick_moved` with `{job, pick, moved, business}`
//! when an ended pick moved to her backup. Its body is `picks::api::backup_text` with the ended
//! business's and the backup's public names (the backup's business read through
//! `picks::api::pick_business` from the `moved` pick); it carries no link and has no email. Like
//! `pick_lapsed` it is exempt on an emergency job and keyed and held on the ended pick.
//!
//! PICK-045, D-6737: `page_pick_done` is a non-emergency served page-pick notice. The waiting
//! pick is checked before the job version, including in the insert transaction. Hard text
//! refusals fall back to an update-address email; quiet hours hold the text instead.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_businesses::api::public_names;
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
/// JOB-027's close text after the unreachable refund (`picks`' `close_unreachable`, D-1842).
pub const UNREACHABLE_CLOSED_TEMPLATE: &str = "unreachable_closed";
/// JOB-027's 72-hour question to an email-contact homeowner (sent by T281's step, D-1817).
pub const EMAILED_QUESTION_TEMPLATE: &str = "emailed_question";
/// The reply to MORE or MÁS at a check-in: the full list of answers (JOB-015, JOB-028, D-1842).
pub const CHECK_IN_MORE_TEMPLATE: &str = "check_in_more";
/// Every template a `jobs.homeowner_text` event may name: JOB-010, JOB-011, JOB-012, JOB-025's
/// closing note, TXT-042 and TXT-016 (`jobs`' `timeout_text`, `handlers` and `first_quote`), the
/// day-3 and day-14 check-ins and the MORE list (JOB-015), the feedback request (JOB-017), the
/// TXT-029 PROBLEM reply (JOB-016), JOB-027's close text and 72-hour question (D-1842),
/// PICK-046's text after a pick ended with no backup (`picks`' `pick_ended`, D-3579) and PICK-047's
/// after it moved to her backup (D-3750).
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
/// `/q/` for TXT-016, TXT-042 and PICK-046 (PICK-010), the private feedback page `/f/` for JOB-017 (T230,
/// D-1821); both take the job's quote-page link token (SEC-037). Other templates carry no link.
const LINKED_TEMPLATES: [(&str, &str); 4] = [
    (ALL_QUOTES_IN_TEMPLATE, "q"),
    (FIRST_QUOTE_TEMPLATE, "q"),
    (PICK_LAPSED_TEMPLATE, "q"),
    (FEEDBACK_REQUEST, "f"),
];
/// The link `https://<domain>/<page>/<token>` (PICK-010, TXT-016, JOB-017, D-1932; the `/q/` and
/// `/f/` routes are `portals`').
fn page_link(page: &str, token: &str) -> String {
    format!("https://{}/{page}/{token}", brand().domain())
}

/// PICK-046's email when she can't be texted (T446, D-3579); with the contact and the subject IDs
/// (the job and the pick) it makes the email's key.
pub const PICK_LAPSED_EMAIL: &str = "pick_lapsed_email";
/// Her portal page, the email's "Manage email notices" link.
const MANAGE: OnDomain = OnDomain("/h");

const BAD_PAYLOAD: &str = "bad jobs homeowner-text payload";
const FAILED: &str = "the jobs homeowner-text step failed";

/// What the sender needs and never logs: the `ID_SECRET` as the link-token key and as the outbox
/// and email key, the vault `messaging` reads her number and email from (SEC-037, SEC-018,
/// PRIV-004), and the footer postal line PICK-046's email needs (SEC-028; `None` sends no email).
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

    /// The same keys with the footer's checked postal line, so PICK-046's email can go when she
    /// can't be texted (T446, SEC-028).
    #[must_use]
    pub fn with_postal(self, postal: PostalAddress) -> Self {
        Self {
            postal: Some(postal),
            ..self
        }
    }
}

/// One `jobs.homeowner_text` event, parsed once (D-871).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobText {
    /// The job.
    pub job: Uuid,
    /// The job's version when the event was queued; a newer one means it moved on.
    pub version: i32,
    /// One of [`JOB_TEXT_TEMPLATES`].
    pub template: &'static str,
    /// The numbers the template needs: `job`, and for TXT-042 `quoted` and `count`.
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
    /// The job's request has no `sms` consent record of its own (CON-021, D-5848).
    NoConsent,
    /// Her number is on the suppression list (CON-028).
    OptedOut,
    /// Her number is not one quiet hours can place (QH-003).
    NotTextable,
    /// The same text is already in the outbox (TXT-011).
    AlreadyQueued,
    /// The update could go only by email and none could be stored: no footer, her address
    /// bounced or no quote link (TXT-018, TXT-034, D-5640).
    NoUpdateEmail,
}

/// What [`job_text_step`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobTextStep {
    /// The text was queued.
    Queued(Queued),
    /// Quiet hours or a prior linked text: the event was queued again for this instant.
    Held(Timestamp),
    /// Nothing was sent.
    Skipped(JobTextSkip),
}

/// [`run_job_text_at`] at the system clock's now (D-1030 (A)). `server` registers
/// [`run_job_text_at`]; this stays for `src/tests/job_texts.rs`, a file T328 may not change
/// (D-3573).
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

/// The `jobs.homeowner_text` handler `server` registers (D-1030 (A)): [`job_text_step`] on the
/// task's payload at `now`, the worker clock's time, so a manual clock drives quiet hours in the
/// registry tests (T328, D-3579).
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

/// Sends one job text at `now` (JOB-010 to JOB-012, TXT-042, CON-021, CON-028, QH-001, QH-006,
/// QH-007): the checks in the module order, then the text. Safe to run twice: the outbox keeps
/// one row per template, contact and job. Call it outside a transaction (the vault read).
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Outbox`], [`IntakeError::Template`] or
/// [`IntakeError::Database`].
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
            if text.template == "page_pick_done" {
                done_by_email(db, keys, text, (contact, &language), now).await?;
            } else {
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
/// QH-001, D-5639).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// By text (with the shared insert's email for `Both`), now or held to the window's opening.
    Text(Option<Timestamp>),
    /// By `messaging::api::queue_update_email` alone, now: no text row.
    EmailOnly,
}

/// TXT-018, TXT-034, CON-021, CON-028, QH-001, QH-003, CON-035, D-5639, D-5640: how `template` to
/// homeowner `contact` of request `conversation` goes at `now` (D-5848: the gate reads that
/// request's own `sms` record, never another request's of the same contact). Only a template in `UPDATE_TEMPLATES` reads her update
/// channel: `Email` goes by email now, without the text gates or text quiet hours; `Both` goes by
/// email now when a text gate fails (STOP stops texts only), else as a text, held whole in quiet
/// hours. Every other channel and template keeps every text gate, the failed gate being the `Err`.
/// Call it outside a transaction (the vault read).
pub(crate) async fn way(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    ((conversation, contact), template): ((Uuid, Uuid), &str),
    now: Timestamp,
) -> Result<Result<Way, JobTextSkip>, IntakeError> {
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

/// CON-021, CON-028, QH-001, QH-003, QH-006, D-5848: the text gates for `contact` at `now`: an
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

/// TXT-018, TXT-034, SEC-037, D-5639: queue only her email and token together.
/// A duplicate or pending linked text rolls the replacement back.
async fn email_update(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
        tx.rollback().await.map_err(|_| IntakeError::Database)?;
        return defer_link(db, text, now).await;
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    let template = text.template;
    Ok(JobTextStep::Queued(Queued {
        outbox_id,
        template,
    }))
}

/// TXT-016, TXT-018, CON-021, CON-028, QH-001, QH-004, D-5639, D-5640: the first-quote text of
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

/// PICK-046, CON-028, CON-021, PRIV-004, D-3579, D-3880: PICK-046's text could not go, so with
/// the postal line set and an email on file (read before the transaction: the vault refuses one)
/// one [`PICK_LAPSED_EMAIL`] keyed on the job and the pick, in one transaction with its link
/// token; an email already stored rolls any new token back. Any other template sends nothing.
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if !due(&mut tx, text).await? {
        return Ok(());
    }
    let language = language_from_code(language);
    let (name, lines) = lapsed_parts(&mut tx, text, language, now).await?;
    let link = if lines.is_empty() {
        None
    } else {
        Some(quote_link(&mut tx, keys, text.job, now).await?)
    };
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
        tx.commit().await.map_err(|_| IntakeError::Database)?;
    }
    Ok(())
}

/// The footer postal line when PICK-046's email may go: the event is `pick_lapsed`, the line is
/// set (else a warn log naming only the job) and she has an email on file (PRIV-004; the vault
/// read, outside any transaction).
async fn email_postal<'k>(
    db: &mut PgConnection,
    keys: &'k JobTextKeys,
    text: &JobText,
    contact: Uuid,
) -> Result<Option<&'k PostalAddress>, IntakeError> {
    if text.template != PICK_LAPSED_TEMPLATE {
        return Ok(None);
    }
    let Some(postal) = keys.postal.as_ref() else {
        tracing::warn!(job = %text.job, "intake: PICK-046's email not sent, no footer postal line set");
        return Ok(None);
    };
    let has = homeowner_has_email(db, &keys.vault, contact)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    Ok(has.then_some(postal))
}

/// Her quote page `/q/<token>` with the job's live token, or one issued in `tx` when it has none
/// (PICK-010, SEC-037, D-7605).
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

/// QH-004, D-3579, D-3750: PICK-046's and PICK-047's texts of a job the homeowner chose as an
/// emergency may go outside the window; the choice is read from the job now, never from the event.
async fn exempt(db: &mut PgConnection, text: &JobText) -> Result<bool, IntakeError> {
    if !matches!(text.template, PICK_LAPSED_TEMPLATE | PICK_MOVED_TEMPLATE) {
        return Ok(false);
    }
    let row = current(db, text.job).await.map_err(|_| IntakeError::Job)?;
    Ok(row.emergency)
}

/// PICK-045, PICK-046, PICK-047, D-3572, D-3750: the outbox and hold key carry the pick ID.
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

/// TXT-002, TXT-039, D-6192 TR-15: the language code `template` goes out in for a request stored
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

/// CON-021, D-6038: the unique request of `job`, open or closed, its homeowner's vault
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
/// her number) and the request's language (D-993, D-1516).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobHomeowner {
    /// The open request (conversation) that opened the job.
    pub conversation: Uuid,
    /// Her vault contact ID.
    pub contact: Uuid,
    /// The request's language.
    pub language: Language,
}

/// CON-021, D-6038: the homeowner of live job `job`: its unique open request, her vault
/// contact ID and the request's language, found as [`homeowner_of`] finds a job's request.
/// `None` for missing, ambiguous or closed requests (PICK-013, PICK-016, TERMS-016, D-1516).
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
/// `job` is paused by her (CON-029, D-1605): a CANCEL committing meanwhile is waited for and seen,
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
/// dedupe key names that instant (and, for PICK-046's text, the pick, D-3572), so a second run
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
/// listing quotes records its Terms line before the commit (PICK-016, D-6916).
async fn queue(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    (now, exemption): (Timestamp, Option<Exemption>),
) -> Result<JobTextStep, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
        tx.rollback().await.map_err(|_| IntakeError::Database)?;
        return defer_link(db, text, now).await;
    }
    record_lapse_terms(&mut tx, text, (outbox_id, &body), (language, now)).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    let template = text.template;
    Ok(JobTextStep::Queued(Queued {
        outbox_id,
        template,
    }))
}

/// PICK-046, PICK-016, D-6916, D-6980: a queued `pick_lapsed` text listing quotes ends with the
/// Terms line ([`terms_line`], in either language), so it is recorded for the job in `tx`
/// with its outbox row and `picks`' template version, and a "<number> YES" after it picks at once;
/// the no-quote lapse text and every other template record nothing. Recorded at queue time, so a
/// text held for quiet hours counts as sent (D-492).
async fn record_lapse_terms(
    tx: &mut PgConnection,
    text: &JobText,
    (outbox, body): (Uuid, &str),
    (language, now): (Language, Timestamp),
) -> Result<(), IntakeError> {
    if text.template != PICK_LAPSED_TEMPLATE || !body.ends_with(terms_line(language)) {
        return Ok(());
    }
    let version = template_version(text.template, language, body);
    record_terms_line(tx, (text.job, outbox), &version, now)
        .await
        .map_err(|_| IntakeError::Database)
}

/// The body of `text` in `language`: the template's link, with the job's live token or one
/// issued in `tx` (SEC-037, D-7605), then PICK-046's [`lapsed_body`] or the template's own [`job_text_body`]; PICK-047's
/// [`moved_body`] has no link.
async fn body_of(
    tx: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    language: Language,
    now: Timestamp,
) -> Result<String, IntakeError> {
    if text.template == "page_pick_done" {
        return done_body(tx, text, language, text.template).await;
    }
    if text.template == PICK_MOVED_TEMPLATE {
        return moved_body(tx, text, language).await;
    }
    let page = LINKED_TEMPLATES
        .iter()
        .find_map(|(id, page)| (*id == text.template).then_some(*page));
    let link = match page {
        Some(page) => {
            let token = live_or_issue(&mut *tx, &keys.link, text.job, now)
                .await
                .map_err(|_| IntakeError::Job)?;
            Some(page_link(page, token.as_str()))
        }
        None => None,
    };
    match (text.template == PICK_LAPSED_TEMPLATE, link) {
        (true, Some(link)) => lapsed_body(tx, text, language, (&link, now)).await,
        (_, link) => job_text_body(text, language, link.as_deref()),
    }
}

/// PICK-047, D-3750: `picks::api::backup_text` in `language` naming the ended pick's business
/// (`business`) and her backup's (the `moved` pick's) by their public names.
async fn moved_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
) -> Result<String, IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let moved = id_value(&text.values, "moved").ok_or(IntakeError::Template)?;
    let backup = pick_business(&mut *tx, moved)
        .await
        .map_err(|_| IntakeError::Database)?;
    let names = public_names(&mut *tx, &[business, backup])
        .await
        .map_err(|_| IntakeError::Database)?;
    let ended = name_or(&names, business, picked_name(language));
    let backup = name_or(&names, backup, backup_name(language));
    Ok(backup_text(ended, backup, language))
}

/// PICK-045, PICK-046, PICK-047, D-7632: the business she picked, in `language`, when
/// `public_names` leaves its name out: her text still goes and that function's alert is kept
/// (L-1733). The Spanish is a draft (TXT-003).
const fn picked_name(language: Language) -> &'static str {
    match language {
        Language::En => "The business you picked",
        Language::Es => "El negocio que eligió",
    }
}

/// PICK-047, D-7632: the same for her backup, inside the sentence (Spanish is a draft).
const fn backup_name(language: Language) -> &'static str {
    match language {
        Language::En => "the other business you chose",
        Language::Es => "el otro negocio que eligió",
    }
}

/// PICK-046, TXT-031, D-7632: the same for a business still in her quote list (Spanish is a draft).
const fn listed_name(language: Language) -> &'static str {
    match language {
        Language::En => "A business",
        Language::Es => "Un negocio",
    }
}

/// `business`'s name in `names`, else `fallback`.
fn name_or<'a>(names: &'a [(Uuid, String)], business: Uuid, fallback: &'a str) -> &'a str {
    let found = names.iter().find(|(id, _)| *id == business);
    found.map_or(fallback, |(_, name)| name)
}

/// An ID the event carries in `values` under `key` (PICK-046's and PICK-047's `pick` and
/// `business`, PICK-047's `moved`).
fn id_value(values: &Value, key: &str) -> Option<Uuid> {
    values[key].as_str().and_then(|v| Uuid::parse_str(v).ok())
}

/// PICK-046, PICK-035, PICK-016, D-3579, D-3571: `picks::api::lapse_text` naming the ended
/// business by its public name, with the TXT-031 lines (`quotes::api::list_lines`) of the quotes
/// `picks::api::lapse_plan` leaves her, never the ended business's own nor any business whose
/// pick on the job already ended (`picks::api::ended_businesses`), and `link` her quote page;
/// with none left it is the "we'll text you" text. PICK-008, D-2632, D-3999: each pickable page
/// quote is numbered by its business's shown number before `lapse_plan`, so `others` and the
/// lines use the one numbering a "<number> YES" picks by.
async fn lapsed_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    (link, now): (&str, Timestamp),
) -> Result<String, IntakeError> {
    let (name, lines) = lapsed_parts(tx, text, language, now).await?;
    Ok(lapse_text(&name, &lines, link, language))
}

/// PICK-046, PICK-035, PICK-008, D-3999: the ended business's public name and the TXT-031 lines
/// of the quotes left to her, as [`lapsed_body`] describes; the email uses only whether any is left.
async fn lapsed_parts(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    now: Timestamp,
) -> Result<(String, Vec<String>), IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let page = page_quotes(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let ended = ended_businesses(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Database)?;
    let shown = shown_numbers(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let pickable: Vec<(u32, Uuid)> = shown
        .into_iter()
        .filter(|(_, b)| page.iter().any(|q| q.business == *b && !q.unavailable))
        .collect();
    let ids: Vec<Uuid> = std::iter::once(business)
        .chain(pickable.iter().map(|(_, b)| *b))
        .collect();
    let quotes: Vec<(u32, Uuid)> = pickable
        .into_iter()
        .filter(|(_, b)| !ended.contains(b))
        .collect();
    let others = lapse_plan((now, false), business, &quotes).others;
    let mut names = public_names(&mut *tx, &ids)
        .await
        .map_err(|_| IntakeError::Database)?;
    let name = name_or(&names, business, picked_name(language)).to_owned();
    // `list_lines` refuses a pickable quote with no name.
    for id in ids {
        if names.iter().all(|(named, _)| *named != id) {
            names.push((id, listed_name(language).to_owned()));
        }
    }
    let lines: Vec<String> = list_lines(&mut *tx, text.job, language, &names)
        .await
        .map_err(|_| IntakeError::Quotes)?
        .into_iter()
        .filter(|(n, _)| others.contains(n))
        .map(|(_, line)| line)
        .collect();
    Ok((name, lines))
}

/// The text of `text` in `language` (Spanish only for a Spanish request): `{job}` from the
/// request number, `{quoted}` and `{count}` from the event, `{business}` (the business's public
/// name, JOB-027's texts) from the event, `{link}` from `link` (TXT-040, TXT-042, JOB-027).
///
/// # Errors
///
/// [`IntakeError::Template`] for a value the template needs and the event lacks.
pub fn job_text_body(
    text: &JobText,
    language: Language,
    link: Option<&str>,
) -> Result<String, IntakeError> {
    let number = |key: &str| text.values[key].as_i64().map(|n| n.to_string());
    let owned: Vec<(&str, String)> = ["job", "quoted", "count"]
        .into_iter()
        .filter_map(|key| number(key).map(|n| (key, n)))
        .chain(
            text.values["business"]
                .as_str()
                .map(|b| ("business", b.to_owned())),
        )
        .chain(link.map(|l| ("link", l.to_owned())))
        .collect();
    let values: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
    render(text.template, language, language == Language::Es, &values)
        .map(|t| t.body)
        .map_err(|_| IntakeError::Template)
}

/// PICK-045: render the selected business's public name, never the event's UUID as text.
async fn done_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    template: &str,
) -> Result<String, IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let names = public_names(tx, &[business])
        .await
        .map_err(|_| IntakeError::Database)?;
    let name = name_or(&names, business, picked_name(language));
    render(
        template,
        language,
        language == Language::Es,
        &[("business", name)],
    )
    .map(|t| t.body)
    .map_err(|_| IntakeError::Template)
}

/// PICK-045: hard text refusal only; fence the waiting pick and roll back an unused link.
async fn done_by_email(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if !due(&mut tx, text).await? {
        return Ok(());
    }
    let pick = id_value(&text.values, "pick").ok_or(IntakeError::Template)?;
    let body = done_body(
        &mut tx,
        text,
        language_from_code(language),
        "page_pick_done_email",
    )
    .await?;
    let link = quote_link(&mut tx, keys, text.job, now).await?;
    let queued = queue_page_pick_done_email(
        &mut tx,
        &keys.outbox,
        (contact, text.job, pick),
        (&body, &link),
    )
    .await
    .map_err(|_| IntakeError::Outbox)?;
    if matches!(queued, Some((_, true))) {
        tx.commit().await.map_err(|_| IntakeError::Database)?;
    }
    Ok(())
}

/// TD-PICK-54: two pending lapses must each queue their own wording and
/// Terms. Share only the current verified link while its row is locked.
async fn pending_lapse_link(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    keys: &JobTextKeys,
    text: &JobText,
) -> Result<Option<String>, IntakeError> {
    if text.template != PICK_LAPSED_TEMPLATE {
        return Ok(None);
    }
    let pending =
        laftly_messaging::api::pending_job_text(tx, text.job, None, &[PICK_LAPSED_TEMPLATE]);
    if !pending.await.map_err(|_| IntakeError::Outbox)? {
        return Ok(None);
    }
    let token = laftly_jobs::api::quote_token::locked_live(tx, &keys.link, text.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(token.map(|t| page_link("q", t.as_str())))
}

/// SEC-037, L-1735: check after issuance and deduplication, before committing.
/// The live token row's lock, or the one-live-token index on a first issue,
/// serializes concurrent senders. A fresh read now sees the winner's outbox row.
/// Roll back this text's outbox rows, and any new token, while the prior one waits.
async fn linked_text_waiting(
    tx: &mut PgConnection,
    text: &JobText,
    outbox: Uuid,
    shared_lapse: bool,
) -> Result<bool, IntakeError> {
    let linked = LINKED_TEMPLATES.map(|(template, _)| template);
    if !linked.contains(&text.template) {
        return Ok(false);
    }
    let blocked: Vec<_> = linked
        .into_iter()
        .filter(|template| !shared_lapse || *template != PICK_LAPSED_TEMPLATE)
        .collect();
    laftly_messaging::api::pending_job_text(tx, text.job, Some(outbox), &blocked)
        .await
        .map_err(|_| IntakeError::Outbox)
}

/// Retry the event through its usual version, consent and quiet-hours gates.
/// Eight waits reach the hourly backoff cap. A persistent stall then goes to
/// normal task retry and dead-letter handling instead of spawning holds forever.
async fn defer_link(
    db: &mut PgConnection,
    text: &JobText,
    now: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    let mut next = text.clone();
    let values = next.values.as_object_mut().ok_or(IntakeError::Template)?;
    let waits = values
        .get("link_waits")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if waits >= 8 {
        return Err(IntakeError::Outbox);
    }
    let attempt = i32::try_from(waits + 1).map_err(|_| IntakeError::Template)?;
    values.insert("link_waits".to_owned(), json!(attempt));
    hold(db, &next, now + laftly_core::api::backoff(attempt)).await
}
