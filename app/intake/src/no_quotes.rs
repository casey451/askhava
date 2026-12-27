//! Handles replies to a sent no-quotes prompt and later additions to the business job page.
//!
//! An answer belongs to the latest actual carrier prompt. Never reinterpret an intake
//! choice as a cancellation. Only scrubbed details and separately confirmed pictures
//! are shown, without altering the approved revision or the original job timer.
//! Requirements: JOB-010, JOB-019, CARD-008, CARD-023, INT-044, PRIV-008, PRIV-027.

use jiff::Timestamp;
use laftly_businesses::api::{NoticePurpose, notice_recipients};
use laftly_core::api::{NewTask, enqueue};
use laftly_jobs::api::{JobStatus, current_all, job_number, lock_for_quote_change};
use laftly_messaging::api::{BUSINESS_NOTICE_KIND, latest_homeowner_prompt, render};
use laftly_quotes::api::{HomeownerAnswer, card_holders, later_description};
use secrecy::SecretString;
use serde_json::json;
use sqlx::{PgConnection, types::Uuid};

use crate::closing::answer_close;
use crate::handlers::queue_body;
use crate::models::{self, IntakeError};
use crate::photos::{self, PHOTO_CHECK_TEMPLATE, PhotoStep};
use crate::replies::Reply;
use crate::rules::{Settings, Then};
use crate::service::{
    Handled, Queued, Screened, TextIn, may_text_request, request_language, safe_hold,
};
use crate::text_pick_reply::from_her_phone;

const MENU: &str = "no_quotes_yet";
const ASK: &str = "details_ask";
const WAIT: &str = "details_wait";
const ADDED: &str = "details_added";
const NOTICE: &str = "job_details_notice";

fn marker(job: Uuid) -> String {
    format!("no_quotes.{}", job.simple())
}
fn message_key(job: Uuid) -> String {
    format!("more_words.{}", job.simple())
}
fn photos_key(job: Uuid) -> String {
    format!("more_photos.{}", job.simple())
}
fn binding(inbox: Uuid) -> String {
    format!("more_media.{}", inbox.simple())
}

/// JOB-010. Only the homeowner's current request, with no intake or other
/// unanswered no-quotes job, can use these unnumbered menu answers.
async fn target(db: &mut PgConnection, request: Uuid) -> Result<Option<Uuid>, IntakeError> {
    let jobs = models::request_jobs(db, request).await?;
    if jobs.is_empty() {
        return Ok(None);
    }
    let rows = current_all(db, &jobs).await.map_err(|_| IntakeError::Job)?;
    let mut found = None;
    for (job, row) in rows {
        if row.status.can_move_to(JobStatus::ClosedEarly) {
            return Ok(None);
        }
        if row.status.awaits_details() && found.replace(job).is_some() {
            return Ok(None);
        }
    }
    Ok(found)
}

/// Called only after the normal carrier help, age, cancellation, pick and address paths.
pub(crate) async fn answer(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, request): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Option<Reply>, IntakeError> {
    if msg.inbound.emergency || msg.inbound.opt_out || msg.inbound.help {
        return Ok(None);
    }
    let Some(job) = target(db, request).await? else {
        return Ok(None);
    };
    if !from_her_phone(db, msg).await?
        || safe_hold(db, request).await?
        || !may_text_request(db, request).await?
        || models::is_paused(db, job).await?
    {
        return Ok(None);
    }
    let last = latest_homeowner_prompt(db, msg.contact, msg.received_at)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    let Some((template, ids)) = last else {
        return Ok(None);
    };
    let current = lock_for_quote_change(db, job)
        .await
        .map_err(|_| IntakeError::Job)?;
    if !current.awaits_details() {
        return Ok(None);
    }
    let key = marker(job);
    let state = models::latest_answer(db, request, &key).await?;
    let context = (msg, request, job);
    let on = settings.spanish_conversations_on;
    let result = match (template.as_str(), ids.as_slice(), state.as_deref()) {
        (MENU, [id], None) if *id == job => return menu(db, secret, context, on).await,
        (ASK, [id, prompt], Some("add")) if *id == job && *prompt != msg.inbox_id => {
            save(db, secret, context, on).await?
        }
        (photos::PHOTO_REASK_TEMPLATE | photos::PHOTO_HEIC_TEMPLATE, [id, prompt], Some("add"))
            if *id == request
                && *prompt != msg.inbox_id
                && photos::is_picture_text(db, (msg, request)).await? =>
        {
            save(db, secret, context, on).await?
        }
        (PHOTO_CHECK_TEMPLATE, [id, prompt], Some("review"))
            if *id == request && *prompt != msg.inbox_id =>
        {
            review(db, secret, context, on).await?
        }
        _ => return Ok(None),
    };
    Ok(Some(handled(request, result)))
}

fn handled(request: Uuid, texts: Vec<Queued>) -> Reply {
    Reply::Handled(Handled {
        conversation: Some(request),
        texts,
        then: Then::Nothing,
        screened: Screened::Clear,
    })
}

async fn menu(
    db: &mut PgConnection,
    secret: &SecretString,
    context: (&TextIn<'_>, Uuid, Uuid),
    on: bool,
) -> Result<Option<Reply>, IntakeError> {
    let (msg, request, job) = context;
    let (choice, template) = match msg.inbound.words.trim() {
        "1" => ("add", ASK),
        "2" => ("wait", WAIT),
        "3" => {
            // Reuse the numbered close path under the job lock, including audit and line closure.
            let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
            let words = format!("CLOSE {number}");
            let mut command = *msg;
            command.inbound.words = &words;
            let (closed, sent) = answer_close(db, secret, &command).await?;
            return Ok(Some(Reply::Closed(closed, sent)));
        }
        _ => return Ok(None),
    };
    record(db, context, choice).await?;
    let text = say(db, secret, context, template, on).await?;
    Ok(Some(handled(request, vec![text])))
}

async fn record(
    db: &mut PgConnection,
    (msg, request, job): (&TextIn<'_>, Uuid, Uuid),
    choice: &str,
) -> Result<(), IntakeError> {
    models::insert_answer(
        db,
        (request, msg.inbox_id),
        (&marker(job), choice),
        msg.received_at,
    )
    .await
}

async fn say(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, request, job): (&TextIn<'_>, Uuid, Uuid),
    template: &'static str,
    on: bool,
) -> Result<Queued, IntakeError> {
    let number = job_number(db, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let language = request_language(db, request).await?;
    let body = render(template, language, on, &[("job", &number)])
        .map_err(|_| IntakeError::Template)?
        .body;
    queue_body(
        db,
        secret,
        (msg.contact, template),
        &[job, msg.inbox_id],
        &body,
    )
    .await
}

/// Store only the next answer. Never include the phone's raw body in the event.
async fn save(
    db: &mut PgConnection,
    secret: &SecretString,
    context: (&TextIn<'_>, Uuid, Uuid),
    on: bool,
) -> Result<Vec<Queued>, IntakeError> {
    let (msg, request, job) = context;
    let at = msg.received_at;
    let words = msg.inbound.words.trim();
    let media = photos::is_picture_text(db, (msg, request)).await?;
    let has_words = !words.is_empty() && words != "[removed]" && !matches!(words, "1" | "2" | "3");
    if !media && !has_words {
        return Ok(vec![say(db, secret, context, ASK, on).await?]);
    }
    let mut replies = Vec::new();
    if has_words && crate::order::keep_words(db, (request, job), msg.inbox_id, (words, at)).await? {
        let id = msg.inbox_id.simple().to_string();
        models::insert_plain(db, request, (&message_key(job), &id), at).await?;
        if !later_details(db, job).await?.is_empty() {
            notify(db, job, at).await?;
            replies.push(say(db, secret, context, ADDED, on).await?);
        } else if !media {
            return Ok(vec![say(db, secret, context, ASK, on).await?]);
        }
    }
    if media {
        let code = job.simple().to_string();
        models::insert_plain(db, request, (&binding(msg.inbox_id), &code), at).await?;
    }
    record(db, context, if media { "media" } else { "done" }).await?;
    Ok(replies)
}

/// JOB-010: return only the marked follow-up message, after the final contact gate.
///
/// # Errors
/// Failed marker or description lookup.
pub async fn later_details(db: &mut PgConnection, job: Uuid) -> Result<Vec<String>, IntakeError> {
    let Some((request, _)) = models::request_of_job(db, job).await? else {
        return Ok(Vec::new());
    };
    let message = models::latest_answer(db, request, &message_key(job)).await?;
    let Some(id) = message.and_then(|s| Uuid::parse_str(&s).ok()) else {
        return Ok(Vec::new());
    };
    let text = later_description(db, job, id)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(text.into_iter().collect())
}

/// Mail only the original card holders' current card recipients, once per job and business.
async fn notify(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<(), IntakeError> {
    let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
    let holders = card_holders(db, job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    for business in holders {
        let people = notice_recipients(db, business, NoticePurpose::Cards, false)
            .await
            .map_err(|_| IntakeError::Outbox)?;
        let to: Vec<_> = people
            .iter()
            .filter(|p| p.email)
            .map(|p| p.mailbox)
            .collect();
        if to.is_empty() {
            continue;
        }
        let payload = json!({
            "template": NOTICE, "business": business, "job": job, "to": to,
            "texts": [], "values": {"job": number},
        });
        let mut task = NewTask::new(BUSINESS_NOTICE_KIND, payload, at);
        task.dedupe_key = Some(format!("{BUSINESS_NOTICE_KIND}.details.{job}.{business}"));
        enqueue(db, &task)
            .await
            .map_err(|_| IntakeError::Database)?;
    }
    Ok(())
}

/// The job explicitly selected when this particular follow-up picture arrived.
pub(crate) async fn picture_job(
    db: &mut PgConnection,
    request: Uuid,
    inbox: Uuid,
) -> Result<Option<Uuid>, IntakeError> {
    let code = models::latest_answer(db, request, &binding(inbox)).await?;
    Ok(code.and_then(|id| Uuid::parse_str(&id).ok()))
}

/// The worker has already rechecked the exact request, consent, pause and job.
/// Record only the IDs that passed the ordinary picture checks.
pub(crate) async fn show_pictures(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, request): (&TextIn<'_>, Uuid),
    (job, on): (Uuid, bool),
    steps: &[PhotoStep],
) -> Result<bool, IntakeError> {
    if picture_job(db, request, msg.inbox_id).await? != Some(job) {
        return Ok(false);
    }
    if models::latest_answer(db, request, &marker(job))
        .await?
        .as_deref()
        != Some("media")
        || !lock_for_quote_change(db, job)
            .await
            .map_err(|_| IntakeError::Job)?
            .awaits_details()
    {
        return Ok(true);
    }
    let key = photos_key(job);
    for step in steps {
        if let PhotoStep::Preview(photo) = step {
            let code = photo.simple().to_string();
            models::insert_plain(db, request, (&key, &code), msg.received_at).await?;
        }
    }
    let context = (msg, request, job);
    if !next_photo(db, secret, context, on).await?.is_empty() {
        record(db, context, "review").await?;
    } else if steps.contains(&PhotoStep::ReAsk) || steps.contains(&PhotoStep::Heic) {
        let text = if steps.contains(&PhotoStep::ReAsk) {
            photos::PhotoText::ReAsk
        } else {
            photos::PhotoText::Heic
        };
        photos::photo_text(db, secret, (msg, request), text, on).await?;
        record(db, context, "add").await?;
    } else {
        record(db, context, "done").await?;
    }
    Ok(true)
}

async fn next_photo(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, request, job): (&TextIn<'_>, Uuid, Uuid),
    on: bool,
) -> Result<Vec<Queued>, IntakeError> {
    let (waiting, unshown) = photos::photo_queue(db, request, job).await?;
    if waiting.is_some() {
        return Ok(Vec::new());
    }
    let later = photos::choices(db, request, &photos_key(job)).await?;
    let next = unshown
        .iter()
        .find(|id| later.contains(&id.simple().to_string()));
    match next {
        Some(photo) => photos::show(db, secret, (msg, request), (*photo, on)).await,
        None => Ok(Vec::new()),
    }
}

async fn review(
    db: &mut PgConnection,
    secret: &SecretString,
    context: (&TextIn<'_>, Uuid, Uuid),
    on: bool,
) -> Result<Vec<Queued>, IntakeError> {
    let (msg, request, job) = context;
    let (Some(photo), _) = photos::photo_queue(db, request, job).await? else {
        return Ok(Vec::new());
    };
    let later = photos::choices(db, request, &photos_key(job)).await?;
    if !later.contains(&photo.simple().to_string()) {
        return Ok(Vec::new());
    }
    photos::answer_shown(db, (request, job), photo, msg).await?;
    let confirmed = photos::photo_answer(msg.inbound.words) == HomeownerAnswer::Confirmed;
    if confirmed {
        notify(db, job, msg.received_at).await?;
    }
    let mut lines = next_photo(db, secret, context, on).await?;
    if lines.is_empty() {
        record(db, context, "done").await?;
        if confirmed {
            lines.push(say(db, secret, context, ADDED, on).await?)
        }
    }
    Ok(lines)
}

/// JOB-010, INT-044: only confirmed additions that still belong to this job.
///
/// # Errors
/// Cannot read the request, photo list or confirmation markers.
pub async fn later_photos(db: &mut PgConnection, job: Uuid) -> Result<Vec<Uuid>, IntakeError> {
    let Some((request, _)) = models::request_of_job(db, job).await? else {
        return Ok(Vec::new());
    };
    let later = photos::choices(db, request, &photos_key(job)).await?;
    if later.is_empty() {
        return Ok(Vec::new());
    }
    let mut confirmed = photos::confirmed_photos(db, job).await?;
    confirmed.retain(|id| later.contains(&id.simple().to_string()));
    Ok(confirmed)
}
