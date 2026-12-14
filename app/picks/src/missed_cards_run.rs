//! The daily missed-cards email run, `picks.missed_cards_email` (BIZ-044, BIZ-025, OPS-038,
//! CON-019; T685, D-331, D-1994, D-4361, D-7247).
//!
//! The worker seeds one run at start ([`schedule_missed_cards`], one per Arizona day by dedupe
//! key) and each run queues the next day's at 9 a.m. Arizona time first. A run acts only when
//! `messaging::api::first_of_month` holds (the Arizona date): for every business with a job card
//! last month (`quotes::api::last_month_cards`), it reads the owner's switch
//! (`businesses::api::missed_cards_email_on`, `false` for a business that left, BIZ-051, D-7263)
//! and asks `messaging::api::missed_email_due`; when it
//! says so, `missed_cards_line` (the spec's sentence with the inbox-steps and backup-address links
//! the composition gives) is stored once with `queue_email` as `EmailClass::Bulk` to the owner's
//! sign-in mailbox, so above the daily limit's share it waits for the reset (OPS-038). It is an
//! account notice under the business's sign-up consent (CON-019), never marketing. The key is the
//! template, the mailbox, the business and an ID made from last month's start, so a rerun the same
//! day or month stores nothing twice. No member language is stored yet, so the email is English.
//! Without the footer postal line (dev and CI) a run only queues the next one.

use std::sync::Arc;

use askhava_businesses::api::{BusinessesError, members, missed_cards_email_on};
use askhava_core::api::{
    Claimed, HandlerError, NewTask, TaskError, arizona, arizona_time, enqueue,
};
use askhava_messaging::api::{
    Audience, EmailClass, Language, MissedSettings, MonthCards, NewEmail, Notice, OnDomain,
    PostalAddress, Recipient, first_of_month, missed_email_due, queue_email,
};
use askhava_quotes::api::{last_month, last_month_cards};
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::open_cards_email::missed_cards_line;

/// The task kind of the daily missed-cards email run (BIZ-044).
pub const MISSED_CARDS_EMAIL_KIND: &str = "picks.missed_cards_email";
/// The template ID of the missed-cards email's outbox rows (BIZ-044).
pub const MISSED_CARDS_TEMPLATE: &str = "picks.missed_cards_email";
/// The first half of the month ID in an email's key ("missmnth"); the second is the month's start.
const MONTH_MARK: u64 = 0x6d69_7373_6d6e_7468;
/// The Arizona hour of the day each run after the first is due.
const RUN_HOUR: i8 = 9;
const PORTAL: OnDomain = OnDomain("/b");
const FAILED: HandlerError = HandlerError("the missed-cards email run failed");

/// What the run needs from the composition: the key secret, the footer postal line (unset in dev
/// and CI: nothing is queued), BIZ-044's settings and its two links.
pub struct MissedCardsParts {
    /// `ID_SECRET`, for the email's key (SEC-018).
    pub secret: SecretString,
    /// The SEC-028 footer postal line.
    pub postal: Option<PostalAddress>,
    /// The fewest cards and the share ended without a quote (3 and 50%, D-1994).
    pub settings: MissedSettings,
    /// The absolute link to the inbox steps (BIZ-042).
    pub fix_link: String,
    /// The absolute link to add a backup address (BIZ-043).
    pub backup_link: String,
}

/// Queues the run due at `run_at`, one per Arizona day (BIZ-044, JOB-006).
///
/// # Errors
///
/// The [`TaskError`] of the insert.
pub async fn schedule_missed_cards(
    db: &mut PgConnection,
    run_at: Timestamp,
) -> Result<(), TaskError> {
    let mut task = NewTask::new(MISSED_CARDS_EMAIL_KIND, json!({}), run_at);
    let day = arizona_time(run_at).date();
    task.dedupe_key = Some(format!("{MISSED_CARDS_EMAIL_KIND}:{day}"));
    enqueue(db, &task).await.map(drop)
}

/// 9 a.m. Arizona time on the Arizona day after `now`.
fn next_run(now: Timestamp) -> Result<Timestamp, HandlerError> {
    let tomorrow = arizona_time(now).date().tomorrow().map_err(|_| FAILED)?;
    let at = tomorrow.at(RUN_HOUR, 0, 0, 0).to_zoned(arizona());
    at.map(|z| z.timestamp()).map_err(|_| FAILED)
}

/// BIZ-044, OPS-038: the [`MISSED_CARDS_EMAIL_KIND`] handler at `now` (the worker's clock):
/// queues the next day's run first, then, on the first of the month (Arizona date), each due
/// owner's email. Safe to run twice: an email already stored for the business and month is not
/// stored again.
///
/// # Errors
///
/// A fixed [`HandlerError`] when a read or the store fails.
pub async fn run_missed_cards_email(
    pool: PgPool,
    parts: Arc<MissedCardsParts>,
    _task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_missed_cards(&mut db, next_run(now)?)
        .await
        .map_err(|_| FAILED)?;
    let Some(postal) = &parts.postal else {
        return Ok(());
    };
    if !first_of_month(now) {
        return Ok(());
    }
    let (from, _) = last_month(now).map_err(|_| FAILED)?;
    let month_id = Uuid::from_u64_pair(MONTH_MARK, from.as_second().unsigned_abs());
    for (business, month) in last_month_cards(&mut db, now).await.map_err(|_| FAILED)? {
        let keys = (&parts.secret, postal);
        email_business(&mut db, (&parts, keys), (business, month, month_id), now).await?;
    }
    Ok(())
}

/// BIZ-044, BIZ-051, D-1994, D-7263, CON-019: stores `business`'s email to its owner when the
/// switch is on (never for a business that left) and
/// `missed_email_due` says so. A business ID with no business row (a card's `business_id` has no
/// foreign key) is skipped after one log line naming only the ID (D-6850).
async fn email_business(
    db: &mut PgConnection,
    (parts, keys): (&MissedCardsParts, (&SecretString, &PostalAddress)),
    (business, month, month_id): (Uuid, MonthCards, Uuid),
    now: Timestamp,
) -> Result<(), HandlerError> {
    let on = match missed_cards_email_on(db, business).await {
        Ok(on) => on,
        Err(BusinessesError::UnknownBusiness) => {
            tracing::warn!(business = %business, "missed_cards_unknown_business");
            return Ok(());
        }
        Err(_) => return Err(FAILED),
    };
    if !missed_email_due(month, parts.settings, on) {
        return Ok(());
    }
    let team = members(db, business).await.map_err(|_| FAILED)?;
    let Some(owner) = team.iter().find(|m| m.owner) else {
        return Ok(());
    };
    let links = (parts.fix_link.as_str(), parts.backup_link.as_str());
    let line = missed_cards_line(month, links, Language::En);
    let to = Recipient {
        id: owner.mailbox,
        audience: Audience::Business,
        language: Language::En,
        manage_url: &PORTAL.to_string(),
    };
    let new = NewEmail {
        template_id: MISSED_CARDS_TEMPLATE,
        subject: &[business, month_id],
        class: EmailClass::Bulk,
        notice: Notice::MissedCards {
            line: &line,
            missed: month.ended_unquoted,
            got: month.got,
        },
    };
    queue_email(db, keys, &to, &new, now)
        .await
        .map(drop)
        .map_err(|_| FAILED)
}
