//! Sends the welcome email, and the email that says a phone texted STOP.
//!
//! [`run_welcome`] sends the welcome and only then marks it sent
//! ([`crate::consent::welcome_sent`]): a business gets no job cards before that. If the email
//! provider holds it, the task waits without using up a try ([`Ran::WaitUntil`]).
//! [`run_phone_stopped`] tells the owner which phone stopped, by its last 4 digits.
//! The handlers live here because `messaging` can't call `businesses`. Addresses come through
//! [`AccountDirectory`], which `server` implements, and are never stored or logged. A retried task
//! sends one email.
//!
//! Requirements: BIZ-017, CON-020, OPS-038, TXT-035.

use std::future::Future;
use std::sync::Arc;

use laftly_adapters::api::EmailAdapter;
use laftly_core::api::{Claimed, Clock, HandlerError, Ran, brand};
use laftly_messaging::api::{
    DailyLimit, EmailSent, EmailTo, MailboxKind, queue_account_email, send_email_pooled,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Postgres, pool::PoolConnection};

use crate::consent::{may_get_cards, stopped_email_line, welcome_lines, welcome_sent};
use crate::team::NoticePurpose;

/// The email template ID of the CON-020 welcome.
pub const WELCOME_EMAIL: &str = "business_welcome";
/// The email template ID of the BIZ-017 phone-stopped email.
pub const PHONE_STOPPED_EMAIL: &str = "business_phone_stopped";
/// The handler error while the composition has no account email sender: the task fails
/// and is tried again, so the welcome is never marked sent without an email.
pub const NO_ACCOUNT_SENDER: &str = "no business account email sender is configured";
const FAILED: HandlerError = HandlerError("business account email failed");

/// What the composition reads for these emails from the vault and the address directory; neither
/// value is stored or logged here.
///
/// This crate may not call `privacy`, so it never sees the vault: it asks for one address or 4
/// digits at a time.
pub trait AccountDirectory: Send + Sync + 'static {
    /// The address of sign-in mailbox `mailbox`, if one is on file.
    fn address(
        &self,
        db: &mut PgConnection,
        mailbox: Uuid,
    ) -> impl Future<Output = Result<Option<SecretString>, HandlerError>> + Send;
    /// The last 4 digits of the phone of business `business_inbox.0` that texted inbox row
    /// `business_inbox.1`, if known.
    fn last4(
        &self,
        db: &mut PgConnection,
        business_inbox: (Uuid, Uuid),
    ) -> impl Future<Output = Result<Option<String>, HandlerError>> + Send;
}

/// The account email sender: the email key, the footer's postal line, the provider, the daily
/// limit, the directory and the clock.
///
/// Each email is keyed by its template, the owner's mailbox and the business. The one about a STOP
/// adds the inbound text's ID, so two phones that stop give two emails. Both go while business
/// texting is off: they are emails, never texts.
pub struct AccountMailer<E, D> {
    /// `LAFTLY_ID_SECRET`, the email outbox key.
    pub secret: SecretString,
    /// The footer's postal line and its mailbox kind (SEC-028).
    pub postal: (String, MailboxKind),
    /// The email provider.
    pub provider: E,
    /// The OPS-038 daily limit.
    pub limit: DailyLimit,
    /// The owner's address and the stopped phone's last 4 digits.
    pub directory: D,
    /// The worker's clock.
    pub clock: Arc<dyn Clock>,
}

fn id(task: &Claimed, field: &str) -> Result<Uuid, HandlerError> {
    task.payload[field]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(HandlerError("business account email payload is malformed"))
}

/// CON-020: sends the welcome once and marks it sent only after the provider took it; a
/// held email waits until its hold ends and marks it then.
///
/// # Errors
/// [`NO_ACCOUNT_SENDER`] without a sender; a fixed sentence for a malformed payload, no owner
/// address or a failed read, store or send (the queue tries again).
pub async fn run_welcome<E: EmailAdapter + Send + Sync, D: AccountDirectory>(
    pool: PgPool,
    mailer: Option<Arc<AccountMailer<E, D>>>,
    task: Claimed,
) -> Result<Ran, HandlerError> {
    let business = id(&task, "business")?;
    let mailer = mailer.ok_or(HandlerError(NO_ACCOUNT_SENDER))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    if may_get_cards(&mut db, business).await.map_err(|_| FAILED)? {
        return Ok(Ran::Done);
    }
    let subject = format!(
        "{}: Welcome, you're signed up for job requests",
        brand().short_name()
    );
    let email = (WELCOME_EMAIL, [business], (subject, welcome_lines()));
    if let Ran::WaitUntil(until) = send_to_owner((&pool, db), &mailer, business, email).await? {
        return Ok(Ran::WaitUntil(until));
    }
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    welcome_sent(&mut db, business, mailer.clock.now())
        .await
        .map(|_| Ran::Done)
        .map_err(|_| FAILED)
}

/// BIZ-017: emails the owner that texts to the phone ending in its last 4 digits are off.
///
/// # Errors
/// As [`run_welcome`], and when the phone's digits are not known.
pub async fn run_phone_stopped<E: EmailAdapter + Send + Sync, D: AccountDirectory>(
    pool: PgPool,
    mailer: Option<Arc<AccountMailer<E, D>>>,
    task: Claimed,
) -> Result<Ran, HandlerError> {
    let (business, inbox) = (id(&task, "business")?, id(&task, "inbox")?);
    let mailer = mailer.ok_or(HandlerError(NO_ACCOUNT_SENDER))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let last4 = mailer.directory.last4(&mut db, (business, inbox)).await?;
    let last4 = last4
        .filter(|d| d.len() == 4 && d.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(HandlerError(
            "the stopped phone's last 4 digits are not known",
        ))?;
    let subject = format!(
        "{}: Texts to your phone ending {last4} are off",
        brand().short_name()
    );
    let lines = vec![stopped_email_line(&last4)];
    let email = (PHONE_STOPPED_EMAIL, [business, inbox], (subject, lines));
    send_to_owner((&pool, db), &mailer, business, email).await
}

/// Queues `email` to the owner's account address and sends it; [`Ran::Done`] once the provider
/// took it now or earlier (SEC-018: one row and one provider key per template, mailbox and
/// subjects), [`Ran::WaitUntil`] while the provider's hold lasts.
async fn send_to_owner<E: EmailAdapter + Send + Sync, D: AccountDirectory, const N: usize>(
    (pool, mut db): (&PgPool, PoolConnection<Postgres>),
    mailer: &AccountMailer<E, D>,
    business: Uuid,
    (template, subject_ids, (subject, lines)): (&str, [Uuid; N], (String, Vec<String>)),
) -> Result<Ran, HandlerError> {
    let owner = crate::backup_address::notice_addresses(&mut db, business, NoticePurpose::Account)
        .await
        .map_err(|_| FAILED)?;
    let mailbox = *owner
        .first()
        .ok_or(HandlerError("the business has no owner"))?;
    let to = mailer.directory.address(&mut db, mailbox).await?;
    let to = to.ok_or(HandlerError("the owner's address is not on file"))?;
    let now = mailer.clock.now();
    let (postal, kind) = (mailer.postal.0.as_str(), mailer.postal.1);
    let ids = (template, mailbox, subject_ids.as_slice());
    let words = (subject.as_str(), lines.as_slice());
    let (row, _) = queue_account_email(&mut db, (&mailer.secret, (postal, kind)), ids, words, now)
        .await
        .map_err(|_| FAILED)?;
    let keys = (&mailer.secret, &mailer.provider, mailer.limit);
    let to = EmailTo::Business(to.expose_secret());
    match send_email_pooled((pool, db), keys, row, to, now).await {
        Ok(EmailSent::Sent(_) | EmailSent::AlreadySent) => Ok(Ran::Done),
        Ok(EmailSent::Waiting(until)) => Ok(Ran::WaitUntil(until)),
        Err(_) => Err(FAILED),
    }
}
