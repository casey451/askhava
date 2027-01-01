//! What happens to a homeowner's open jobs after they opt out of texts.
//!
//! A CANCEL also withdraws the waiting pick of each job it paused. If an email is on file, one
//! email per open job says the request is still open. It never texts. A rerun stores nothing more.
//! The email is read outside any transaction, because the vault refuses to read inside one.
//! Requirements: CON-009, CON-028, CON-029.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_core::api::{Claimed, HandlerError};
use laftly_jobs::api::{current, job_number};
use laftly_messaging::api::{
    Audience, EmailClass, EmailError, MailboxKind, NewEmail, Notice, OnDomain, PostalAddress,
    Recipient, homeowner_has_email, queue_email,
};
use laftly_ops::api::Actor;
use laftly_picks::api::withdraw_paused;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::job_texts::paused_under_lock;
use crate::models;
use crate::rules::language_from_code;

/// The CON-028 email's template ID, part of its key (`email.send`): "Your request <number> is still
/// open. Close it on your quote page."
///
/// The key also holds the inbox row and the job, so a rerun of the task stores no second email.
/// `service::on_opt_out` already withdrew the waiting picks of a CANCEL in its own transaction, so
/// this task finds one only when a pick waits again. A job whose pause has ended keeps its pick
/// (CON-028, CON-029).
pub const STILL_OPEN_EMAIL: &str = "still_open_email";

/// Her portal page, the email's "Manage email notices" link.
const MANAGE: OnDomain = OnDomain("/h");

const FAILED: HandlerError = HandlerError("the opted-out live job step failed");
const MALFORMED: HandlerError = HandlerError("opted-out live job payload is malformed");

/// What the CON-028 email needs: the `ID_SECRET` (its key), the footer's checked postal line and
/// the vault, through which `messaging` alone reads whether she has an email (PRIV-004).
pub struct StillOpenSender {
    secret: SecretString,
    postal: PostalAddress,
    vault: Vault,
}

impl StillOpenSender {
    /// A sender with a checked postal line (`kind`: a P.O. box or private mailbox, SEC-028).
    ///
    /// # Errors
    /// The postal line's refusal.
    pub fn new(
        secret: SecretString,
        (postal, kind): (&str, MailboxKind),
        vault: Vault,
    ) -> Result<Self, EmailError> {
        Ok(Self {
            secret,
            postal: PostalAddress::new(postal, kind)?,
            vault,
        })
    }
}

/// The event's fields, parsed once.
struct Event {
    conversation: Uuid,
    jobs: Vec<Uuid>,
    paused: bool,
    inbox: Uuid,
}

fn parse(p: &Value) -> Option<Event> {
    let id = |v: &Value| v.as_str().and_then(|s| Uuid::parse_str(s).ok());
    let jobs = p["jobs"]
        .as_array()?
        .iter()
        .map(id)
        .collect::<Option<_>>()?;
    Some(Event {
        conversation: id(&p["conversation"])?,
        jobs,
        paused: p["paused"].as_bool()?,
        inbox: id(&p["inbox"])?,
    })
}

/// CON-028, CON-029: the `intake.opted_out_live_job` handler. A CANCEL's waiting
/// picks are withdrawn first (each business told by `picks`), then the "still open" email goes
/// by email only; `sender` is `None` until the footer postal setting and both vault keys exist,
/// when no email is stored. Safe to run twice.
///
/// # Errors
/// A fixed sentence for a malformed payload or a failed step (the queue tries again); never a
/// value.
pub async fn run_opted_out_live(
    pool: PgPool,
    sender: Option<Arc<StillOpenSender>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    let event = parse(&task.payload).ok_or(MALFORMED)?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    if event.paused {
        withdraw_still_paused(&mut db, &event).await?;
    }
    match sender {
        Some(sender) => still_open_emails(&mut db, &sender, &event).await,
        None => Ok(()),
    }
}

/// CON-029: under the homeowner lock, withdraws the waiting pick of each event job still paused.
async fn withdraw_still_paused(db: &mut PgConnection, event: &Event) -> Result<(), HandlerError> {
    let mut tx = db.begin().await.map_err(|_| FAILED)?;
    let (homeowner, _) = models::conversation_state(&mut tx, event.conversation)
        .await
        .map_err(|_| FAILED)?
        .ok_or(MALFORMED)?;
    let mut paused = Vec::new();
    for &job in &event.jobs {
        if paused_under_lock(&mut tx, event.conversation, job)
            .await
            .map_err(|_| FAILED)?
        {
            paused.push(job);
        }
    }
    withdraw_paused(
        &mut tx,
        &paused,
        Actor::Homeowner(homeowner),
        Timestamp::now(),
    )
    .await
    .map_err(|_| FAILED)?;
    tx.commit().await.map_err(|_| FAILED)
}

/// CON-028: with an email on file, one "still open" email per event job not yet final, in her
/// language, keyed on the inbox row and the job.
async fn still_open_emails(
    db: &mut PgConnection,
    sender: &StillOpenSender,
    event: &Event,
) -> Result<(), HandlerError> {
    let Some((contact, language)) = models::recipient(db, event.conversation)
        .await
        .map_err(|_| FAILED)?
    else {
        return Ok(());
    };
    if !homeowner_has_email(db, &sender.vault, contact)
        .await
        .map_err(|_| FAILED)?
    {
        return Ok(());
    }
    let manage = MANAGE.to_string();
    let to = Recipient {
        id: contact,
        audience: Audience::Homeowner,
        language: language_from_code(&language),
        manage_url: &manage,
    };
    for &job in &event.jobs {
        if current(db, job)
            .await
            .map_err(|_| FAILED)?
            .status
            .is_final()
        {
            continue;
        }
        let number = job_number(db, job).await.map_err(|_| FAILED)?;
        let subject = [event.inbox, job];
        let email = NewEmail {
            template_id: STILL_OPEN_EMAIL,
            subject: &subject,
            class: EmailClass::Notice,
            notice: Notice::StillOpen(number),
        };
        let keys = (&sender.secret, &sender.postal);
        queue_email(db, keys, &to, &email, Timestamp::now())
            .await
            .map_err(|_| FAILED)?;
    }
    Ok(())
}
