//! The log on a job's page of every notice sent to that business about it.
//!
//! It shows when each one went, where to, what the mail provider said, and when its link was first
//! opened, so a missed job can be explained.
//! Never break: only a business that holds a card for the job sees it. No homeowner detail is on
//! it, and there is no tracking pixel or redirect: "opened" may be a mail scanner, and the page
//! says so.
//! Requirements: BIZ-045, OPS-037.

use std::collections::HashMap;

use askama::Template;
use jiff::Timestamp;
use laftly_core::api::arizona_time;
use laftly_messaging::api::{NoticeEntry, NoticeKind, ProviderStatus, Sending, notice_log};
use laftly_quotes::api::card_holders;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::session::PortalsError;

/// The page's answer (BIZ-045).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeLogPage {
    /// The rendered page.
    Shown(String),
    /// The business holds no card for the job: nothing is read or shown.
    NotFound,
}

struct Row {
    what: &'static str,
    when: String,
    to: String,
    server_said: &'static str,
    opened: Option<String>,
    acted: Option<String>,
}

#[derive(Template)]
#[template(path = "notice_log.html")]
struct NoticeLogView {
    job: u32,
    rows: Vec<Row>,
}

/// "Nov 9, 5:00 p.m.", Arizona time.
fn when(at: Timestamp) -> String {
    let t = arizona_time(at);
    let half = if t.hour() < 12 { "a.m." } else { "p.m." };
    format!("{} {half}", t.strftime("%b %-d, %-I:%M"))
}

fn what(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::Card => "Job card",
        NoticeKind::OpenCards => "Open job requests email",
        NoticeKind::Pick => "Pick notice",
        NoticeKind::Reminder => "Confirm reminder",
        NoticeKind::CardFix => "Payment card update",
        NoticeKind::Release => "Homeowner details ready",
        NoticeKind::Account => "Account notice",
    }
}

fn acted(e: &NoticeEntry) -> Option<String> {
    let label = match e.kind {
        NoticeKind::Card | NoticeKind::OpenCards => "You quoted",
        NoticeKind::Pick | NoticeKind::Reminder => "You confirmed",
        _ => return None,
    };
    e.acted.map(|at| format!("{label} {}", when(at)))
}

fn row(e: &NoticeEntry, addresses: &HashMap<Uuid, &str>) -> Row {
    let to = addresses.get(&e.mailbox);
    Row {
        what: what(e.kind),
        when: match e.sending {
            Sending::Sent(at) => format!("Sent {}", when(at)),
            Sending::Held(until) => format!("Held by quiet hours until {}", when(until)),
        },
        to: to.map_or_else(|| "an address you removed".to_owned(), |a| (*a).to_owned()),
        server_said: e
            .status
            .map_or("No word from your mail server yet", ProviderStatus::line),
        opened: e
            .first_opened
            .map(|at| format!("Link first opened {} (may be a mail scanner)", when(at))),
        acted: acted(e),
    }
}

/// The whole page in one call. Only tests call this; the server reads with [`notice_log_entries`]
/// and shows with [`notice_log_view`]. `NotFound` unless `business` holds a card for the job
/// (BIZ-045, OPS-037, SEC-024).
///
/// # Errors
/// [`PortalsError::Database`], also when the page does not render.
pub async fn notice_log_page(
    db: &mut PgConnection,
    business: Uuid,
    (job, number): (Uuid, u32),
    addresses: &[(Uuid, String)],
) -> Result<NoticeLogPage, PortalsError> {
    match notice_log_entries(db, business, job).await? {
        Some(entries) => notice_log_view(number, &entries, addresses).map(NoticeLogPage::Shown),
        None => Ok(NoticeLogPage::NotFound),
    }
}

/// BIZ-045, SEC-047: the rows [`notice_log_view`] shows, read first so the composition opens
/// only the addresses they name; `None` unless `business` holds a card for `job`.
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn notice_log_entries(
    db: &mut PgConnection,
    business: Uuid,
    job: Uuid,
) -> Result<Option<Vec<NoticeEntry>>, PortalsError> {
    let holders = card_holders(db, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    if !holders.contains(&business) {
        return Ok(None);
    }
    let entries = notice_log(db, business, job).await;
    entries.map(Some).map_err(|_| PortalsError::Database)
}

/// BIZ-045, OPS-037: the page of job `number`'s `entries` ([`notice_log_entries`]), each address
/// from `addresses` by mailbox ID.
///
/// # Errors
/// [`PortalsError::Database`] when the page does not render.
pub fn notice_log_view(
    number: u32,
    entries: &[NoticeEntry],
    addresses: &[(Uuid, String)],
) -> Result<String, PortalsError> {
    // Reversed, so a mailbox listed twice keeps its first address.
    let addresses = addresses.iter().rev().map(|(id, a)| (*id, a.as_str()));
    let addresses: HashMap<Uuid, &str> = addresses.collect();
    let rows = entries.iter().map(|e| row(e, &addresses)).collect();
    NoticeLogView { job: number, rows }
        .render()
        .map_err(|_| PortalsError::Database)
}
