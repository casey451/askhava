//! Emails the owner when a request comes in that no business covers.
//!
//! `intake` queues one task per request and trade.
//! [`run_coverage_notice`] stores the email through
//! `messaging::api::queue_coverage_email` and sends it to the address in
//! [`CoverageMailer`]. A rerun sends nothing more. The payload has no
//! homeowner detail.
//!
//! This crate can't name `intake`, so `server` registers the handler.
//! Contacting new businesses because of the count is not done here.
//!
//! Requirements: BIZ-048, OPS-041, SEC-018.

use std::sync::Arc;

use laftly_adapters::api::EmailAdapter;
use laftly_core::api::{Claimed, Clock, HandlerError, Ran};
use laftly_messaging::api::{
    CoverageFacts, DailyLimit, EmailSent, EmailTo, MailboxKind, queue_coverage_email,
    send_email_pooled,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::{PgPool, types::Uuid};

/// The handler error while the composition has no coverage email sender: the task fails and is
/// tried again, so no not-covered email is lost.
pub const NO_COVERAGE_SENDER: &str = "no owner-inbox email sender is configured";
/// The handler error for a payload that is not what `intake` writes.
pub const BAD_COVERAGE_PAYLOAD: &str = "not-covered payload is malformed";

const FAILED: HandlerError = HandlerError("not-covered email failed");

/// The owner-inbox sender: the email key, the footer's postal line, the provider, the daily
/// limit, the owner-inbox address and the clock. No `Debug` (the address, SEC-034).
pub struct CoverageMailer<E> {
    /// `LAFTLY_ID_SECRET`, the email outbox key.
    pub secret: SecretString,
    /// The footer's postal line and its mailbox kind (SEC-028).
    pub postal: (String, MailboxKind),
    /// The email provider.
    pub provider: E,
    /// The OPS-038 daily limit.
    pub limit: DailyLimit,
    /// The owner inbox's address; never stored or logged.
    pub owner_inbox: SecretString,
    /// The worker's clock.
    pub clock: Arc<dyn Clock>,
}

/// The not-covered payload as `intake` writes it, checked once, here.
struct Payload {
    request: Uuid,
    trade: String,
    town: String,
    number: Option<i64>,
    month_count: i64,
}

/// A lower-case code (`[a-z][a-z0-9_]{0,63}`), as `intake.recruiting_demand` stores it.
fn is_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 64
        && code.starts_with(|c: char| c.is_ascii_lowercase())
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A trade label, at most 64 characters, each one a space, `&`, `/`, `-`, `,` or a letter of any
/// script that Unicode does not also count as a number. So no digit or numeral of any script
/// (the Roman numerals from U+2160 are letters to `char::is_alphabetic` and are refused here)
/// and no `.`, `@` or `:`. Words that spell a number, a place or a site name, in any script, are
/// not screened: the label is the one `intake` writes.
fn is_label(label: &str) -> bool {
    !label.trim().is_empty()
        && label.chars().count() <= 64
        && label.chars().all(|c| {
            (c.is_alphabetic() && !c.is_numeric()) || matches!(c, ' ' | '&' | '/' | '-' | ',')
        })
}

/// OPS-041: reads the task payload; anything else is [`BAD_COVERAGE_PAYLOAD`].
fn payload(task: &Claimed) -> Result<Payload, HandlerError> {
    let p = &task.payload;
    let bad = HandlerError(BAD_COVERAGE_PAYLOAD);
    let request = p["conversation"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(bad)?;
    let text = |field: &str| p[field].as_str().map(str::to_owned).ok_or(bad);
    let (trade, town) = (text("label")?, text("town")?);
    let number = match &p["number"] {
        serde_json::Value::Null => None,
        n => Some(n.as_i64().filter(|n| *n > 0).ok_or(bad)?),
    };
    let month_count = p["month_count"].as_i64().filter(|n| *n > 0).ok_or(bad)?;
    if !is_label(&trade) || !is_code(&town) {
        return Err(bad);
    }
    Ok(Payload {
        request,
        trade,
        town,
        number,
        month_count,
    })
}

/// OPS-041: emails the owner inbox once per not-covered request and trade:
/// trade, town, request number and the month's count, no homeowner detail; [`Ran::Done`] once
/// the provider took it, now or on an earlier run, [`Ran::WaitUntil`] while the provider holds it
/// (the task waits with no attempt spent).
///
/// # Errors
///
/// [`BAD_COVERAGE_PAYLOAD`] for a malformed payload; [`NO_COVERAGE_SENDER`] without a sender; a
/// fixed sentence for a failed store or send (the queue tries again).
pub async fn run_coverage_notice<E: EmailAdapter + Send + Sync>(
    pool: PgPool,
    mailer: Option<Arc<CoverageMailer<E>>>,
    task: Claimed,
) -> Result<Ran, HandlerError> {
    let found = payload(&task)?;
    let mailer = mailer.ok_or(HandlerError(NO_COVERAGE_SENDER))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let facts = CoverageFacts {
        request: found.request,
        trade: &found.trade,
        town: &found.town,
        number: found.number,
        month_count: found.month_count,
    };
    let now = mailer.clock.now();
    let postal = (mailer.postal.0.as_str(), mailer.postal.1);
    let (row, _) = queue_coverage_email(&mut db, (&mailer.secret, postal), &facts, now)
        .await
        .map_err(|_| FAILED)?;
    let keys = (&mailer.secret, &mailer.provider, mailer.limit);
    let to = EmailTo::Business(mailer.owner_inbox.expose_secret());
    match send_email_pooled((&pool, db), keys, row, to, now).await {
        Ok(EmailSent::Sent(_) | EmailSent::AlreadySent) => Ok(Ran::Done),
        Ok(EmailSent::Waiting(until)) => Ok(Ran::WaitUntil(until)),
        Err(_) => Err(FAILED),
    }
}

#[cfg(test)]
mod label_tests {
    //! The trade label check: letters of any script pass, numerals of any script do not.

    use super::is_label;

    #[test]
    fn label_with_letterlike_numerals_is_refused() {
        assert!(!is_label("Plumbing \u{2160}\u{2161}"));
        assert!(!is_label("Roofing \u{216B}"));
        assert!(!is_label("Fencing \u{3007}"));
        assert!(!is_label("Plumbing 2"));
        assert!(!is_label("example.com"));
        assert!(is_label("Heating & Cooling"));
        assert!(is_label("Doors/Windows, Glass - Repair"));
        assert!(is_label("Plomer\u{ed}a"));
    }
}
