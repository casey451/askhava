//! The alert emails to Casey's alert address, the email-limit check and the hourly webhook-silence
//! check (OPS-004, OPS-029, OPS-032, OPS-035, SEC-051; T204, D-218, D-277, D-314, D-381, D-2207,
//! D-3880, D-4044).
//!
//! `ops` decides what pushes (`ops::api::alerts_to_push`, `daytime_push_due`); this module sends.
//! Every push is an email to the OPS-035 alert address, which the owner guide sets to notify on
//! Casey's phone; nothing here sends a text, and an email can never break Do Not Disturb. A
//! critical safety alert also queues one `core.task` of [`OWNER_ALERT_CALL_KIND`] holding the alert
//! ID only, for T484's automated call. [`ALERT_PUSH_KIND`] runs every minute: it emails each alert
//! that pushes now and records its push (T487's safe-mode clock), then the 9 a.m. or 3 p.m. push
//! when one is due; an alert email the provider holds (OPS-038) is not recorded and goes on a later
//! run once the hold ends, and the run itself does not fail (D-7418). [`HOURLY_CHECKS_KIND`] runs `check_webhook_silence` (SEC-051) and
//! [`check_email_use`] (OPS-004). With no sender (no provider or no alert address, dev and Ci only)
//! both still run their checks and send nothing. The emails hold kind code names, record IDs and
//! times only, never a homeowner detail (PRIV-006); the alert address is never logged.

use std::sync::Arc;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::EmailAdapter;
use laftly_core::api::{Clock, HandlerError, NewTask, Ran, Registry, TaskError, enqueue};
use laftly_ops::api::{
    DaytimePush, EMAIL_LIMIT_ALERT, HEALTH_ALERT, OWNER_RECOVERY_ALERT, OWNER_RESET_ALERT,
    PushAlert, Severity, alerts_to_push, daytime_push_due, raise_alert_once_a_day,
    record_daytime_push, record_push,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::api::{
    DailyLimit, EmailError, EmailSent, EmailTo, MailboxKind, PostalAddress, check_webhook_silence,
    emails_sent, next_reset, queue_account_email, short_name,
};
use crate::email::{EmailPlan, prepare_email};
use crate::templates::Language;

/// The every-minute task that emails due pushes (OPS-029, OPS-032, OPS-035).
pub const ALERT_PUSH_KIND: &str = "messaging.alert_push";
/// The hourly task that runs the webhook-silence and email-use checks (SEC-051, OPS-004).
pub const HOURLY_CHECKS_KIND: &str = "messaging.hourly_checks";
/// OPS-035, D-3880: the task kind of a critical safety alert's automated call (T484 places it).
pub const OWNER_ALERT_CALL_KIND: &str = "calls.owner_alert_call";
/// The email key template of one alert's push email.
pub const ALERT_EMAIL_TEMPLATE: &str = "owner_alert_push";
/// The email key template of one 9 a.m. or 3 p.m. push email.
pub const DAYTIME_EMAIL_TEMPLATE: &str = "owner_daytime_push";
/// The alert address's recipient ID in the email outbox; its address is given at send time only.
pub const ALERT_ADDRESS: Uuid = Uuid::from_u128(0x0a5c_4a7a_0000_4000_8000_0000_0000_0035);

/// L-2061: how long one run starts alert emails, on its clock. The rest wait for the next minute's
/// run, so a slow provider leaves time for the daytime push before the worker stops the handler.
const PUSH_BUDGET: SignedDuration = SignedDuration::from_secs(60);
const MINUTE: SignedDuration = SignedDuration::from_mins(1);
const HOUR: SignedDuration = SignedDuration::from_hours(1);
const FAILED: HandlerError = HandlerError("the alert email task failed");

/// OPS-004, D-381: the provider's daily and monthly email limits (T469's settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmailLimits {
    daily: u32,
    monthly: u32,
}

impl EmailLimits {
    /// The limits, or `None` when either is 0.
    #[must_use]
    pub fn new(daily: u32, monthly: u32) -> Option<Self> {
        (daily > 0 && monthly > 0).then_some(Self { daily, monthly })
    }

    /// OPS-004, D-381: the share of the plan limit in use, in whole percent, when the day's count
    /// is at 70% of the daily limit or more, or the month's at 80% of the monthly limit or more;
    /// `None` below both (69 of 100 a day is none, 70 is 70).
    #[must_use]
    pub fn alert_percent(self, today: i64, month: i64) -> Option<i64> {
        let day = today * 100 / i64::from(self.daily);
        let month = month * 100 / i64::from(self.monthly);
        (day >= 70 || month >= 80).then_some(day.max(month))
    }
}

/// The alert email sender: the email key, the provider, the footer's postal line, the shared
/// daily limit, the OPS-035 alert address and the email limits (SEC-025, OPS-035).
pub struct AlertEmailSender<E> {
    secret: SecretString,
    provider: E,
    postal: (String, MailboxKind),
    limit: DailyLimit,
    address: SecretString,
    limits: EmailLimits,
}

impl<E: EmailAdapter + Send + Sync> AlertEmailSender<E> {
    /// A sender to `address` through `provider`, keyed with `secret`.
    ///
    /// # Errors
    ///
    /// [`EmailError::PostalAddress`] for a postal line that is not that kind of mailbox.
    pub fn new(
        (secret, provider): (SecretString, E),
        (postal, kind): (&str, MailboxKind),
        limit: DailyLimit,
        (address, limits): (SecretString, EmailLimits),
    ) -> Result<Self, EmailError> {
        PostalAddress::new(postal, kind)?;
        Ok(Self {
            secret,
            provider,
            postal: (postal.trim().to_owned(), kind),
            limit,
            address,
            limits,
        })
    }

    /// Queues and sends one email to the alert address, keyed by `template` and `ids`;
    /// [`Ran::WaitUntil`] while the provider holds it (D-7418).
    async fn send(
        &self,
        pool: &PgPool,
        (template, ids): (&str, &[Uuid]),
        (subject, lines): (&str, &[String]),
        now: Timestamp,
    ) -> Result<Ran, EmailError> {
        let mut db = checkout(pool).await?;
        let postal = (self.postal.0.as_str(), self.postal.1);
        let keys = (&self.secret, postal);
        let (row, _) = queue_account_email(
            &mut db,
            keys,
            (template, ALERT_ADDRESS, ids),
            (subject, lines),
            now,
        )
        .await?;
        let to = EmailTo::Business(self.address.expose_secret());
        let plan = prepare_email(&mut db, &self.secret, self.limit, row, to, now).await?;
        drop(db);
        let result = match plan {
            EmailPlan::Done(result) => result,
            EmailPlan::Send(mail) => {
                let reply = mail.deliver(&self.provider).await;
                reply.record(&mut *checkout(pool).await?).await?
            }
        };
        match result {
            EmailSent::Sent(_) | EmailSent::AlreadySent => Ok(Ran::Done),
            EmailSent::Waiting(until) => Ok(Ran::WaitUntil(until)),
        }
    }
}

/// OPS-004: emails sent this provider day (from midnight UTC) and this UTC month, excluding `now`.
async fn email_use(db: &mut PgConnection, now: Timestamp) -> Result<(i64, i64), EmailError> {
    let day = next_reset(now) - SignedDuration::from_hours(24);
    let month = now
        .to_zoned(TimeZone::UTC)
        .first_of_month()
        .and_then(|d| d.start_of_day())
        .map_or(day, |d| d.timestamp());
    let today = emails_sent(db, day, now).await?;
    Ok((today, emails_sent(db, month, now).await?))
}

/// OPS-004, OPS-029, D-381, D-4000: raises the [`EMAIL_LIMIT_ALERT`] (Normal, so it never starts
/// safe mode) when email use at `now` is at 70% of the daily or 80% of the monthly limit, at most
/// once an Arizona day; the push then emails it once. Returns the new alert's ID.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn check_email_use(
    db: &mut PgConnection,
    limits: EmailLimits,
    now: Timestamp,
) -> Result<Option<Uuid>, EmailError> {
    let (today, month) = email_use(db, now).await?;
    if limits.alert_percent(today, month).is_none() {
        return Ok(None);
    }
    raise_alert_once_a_day(db, EMAIL_LIMIT_ALERT, Severity::Normal)
        .await
        .map_err(|_| EmailError::Database)
}

/// OPS-035: the subject and lines of one alert's email: its kind, record ID and what to do;
/// `percent` is the email-limit alert's share in use (D-381), `None` once use is back below the
/// alert levels (L-2060). No homeowner detail (PRIV-006).
#[must_use]
pub fn alert_lines(alert: &PushAlert, percent: Option<i64>) -> (String, Vec<String>) {
    let brand = short_name(Language::En);
    let mut lines = vec![format!("Alert: {}", alert.kind)];
    lines.extend(alert.subject_id.map(|id| format!("Record: {id}")));
    if alert.kind == EMAIL_LIMIT_ALERT {
        lines.extend(match percent {
            Some(p) => [
                format!("{brand} email use is at {p}% of the plan limit."),
                "Upgrade the email plan in the provider dashboard.".to_owned(),
            ],
            None => [
                format!("{brand} email use passed its alert level earlier and is below it now."),
                "If this happens often, upgrade the email plan in the provider dashboard."
                    .to_owned(),
            ],
        });
    }
    if alert.kind == HEALTH_ALERT {
        lines.push("The site hasn't answered its health check for 15 minutes.".to_owned());
        lines.push("Try pressing Restart in the host dashboard.".to_owned());
    }
    if alert.kind == OWNER_RECOVERY_ALERT {
        lines.push("A sign-in method was added to your account with recovery codes.".to_owned());
        lines.push("It starts to work 24 hours after it was added.".to_owned());
        lines.push(
            "If this wasn't you, open Sign-in methods in the owner portal and remove it."
                .to_owned(),
        );
    }
    if alert.kind == OWNER_RESET_ALERT {
        lines.push("Your owner password was reset on the server.".to_owned());
        lines.push("If this wasn't you, someone else can reach your server.".to_owned());
        lines.push(
            "Secure your hosting account first. Then reset the password again and make new \
             recovery codes."
                .to_owned(),
        );
    }
    lines.push("Open the owner portal to see it and mark it done.".to_owned());
    (format!("{brand} alert: {}", alert.kind), lines)
}

/// OPS-032: the subject and lines of one 9 a.m. or 3 p.m. push: each open item by kind and ID.
#[must_use]
pub fn daytime_lines(push: &DaytimePush) -> (String, Vec<String>) {
    let brand = short_name(Language::En);
    let mut lines = vec!["Still open, oldest first:".to_owned()];
    lines.extend(push.alerts.iter().map(|a| match a.subject_id {
        Some(id) => format!("{} (record {id})", a.kind),
        None => a.kind.clone(),
    }));
    lines.extend(
        push.items
            .iter()
            .map(|i| format!("{} (record {})", i.kind, i.subject_id)),
    );
    lines.push(
        "Open the owner portal to mark each one done. Until you do, it stays on this list."
            .to_owned(),
    );
    let count = push.alerts.len() + push.items.len();
    (format!("{brand}: {count} items still open"), lines)
}

/// OPS-029, OPS-035: for the alerts that push at `clock`'s now, queues every critical one's call
/// first, so no call waits on any email (L-2061), then emails each, oldest first, and records its
/// push, until [`PUSH_BUDGET`] is used up. A failed send does not stop the rest, and an alert whose
/// call was not queued is not emailed, so it stays due; returns how many were emailed.
///
/// # Errors
///
/// The first [`EmailError`] met, after the others were tried (the next run tries the failed ones
/// again with the same key).
pub async fn push_alerts<E: EmailAdapter + Send + Sync>(
    pool: &PgPool,
    sender: &AlertEmailSender<E>,
    clock: &dyn Clock,
) -> Result<usize, EmailError> {
    let now = clock.now();
    let due = alerts_to_push(&mut *checkout(pool).await?, now)
        .await
        .map_err(|_| EmailError::Database)?;
    let (mut sent, mut failed, mut ready) = (0, None, Vec::with_capacity(due.len()));
    for alert in &due {
        match queue_call(pool, alert, now).await {
            Ok(()) => ready.push(alert),
            Err(e) => failed = failed.or(Some(e)),
        }
    }
    for alert in ready {
        if clock.now().duration_since(now) > PUSH_BUDGET {
            break;
        }
        match push_one(pool, sender, alert, now).await {
            Ok(true) => sent += 1,
            Ok(false) => {}
            Err(e) => failed = failed.or(Some(e)),
        }
    }
    failed.map_or(Ok(sent), Err)
}

/// OPS-035, D-3880: queues a critical alert's [`OWNER_ALERT_CALL_KIND`] task (alert ID only, once
/// per alert by its dedupe key); any other alert has none.
async fn queue_call(pool: &PgPool, alert: &PushAlert, now: Timestamp) -> Result<(), EmailError> {
    if alert.severity != Severity::Critical.as_str() {
        return Ok(());
    }
    let mut task = NewTask::new(OWNER_ALERT_CALL_KIND, json!({ "alert": alert.id }), now);
    task.dedupe_key = Some(format!("{OWNER_ALERT_CALL_KIND}:{}", alert.id));
    enqueue(&mut *checkout(pool).await?, &task)
        .await
        .map(drop)
        .map_err(|_| EmailError::Database)
}

/// OPS-035: emails the alert and records its push (T487's clock); a held email records nothing, so
/// a later run pushes it once the hold ends (D-7418); returns whether it was emailed.
async fn push_one<E: EmailAdapter + Send + Sync>(
    pool: &PgPool,
    sender: &AlertEmailSender<E>,
    alert: &PushAlert,
    now: Timestamp,
) -> Result<bool, EmailError> {
    let percent = if alert.kind == EMAIL_LIMIT_ALERT {
        let (today, month) = email_use(&mut *checkout(pool).await?, now).await?;
        sender.limits.alert_percent(today, month)
    } else {
        None
    };
    let (subject, lines) = alert_lines(alert, percent);
    let ids = (ALERT_EMAIL_TEMPLATE, &[alert.id][..]);
    if let Ran::WaitUntil(_) = sender.send(pool, ids, (&subject, &lines), now).await? {
        return Ok(false);
    }
    record_push(&mut *checkout(pool).await?, alert.id, now)
        .await
        .map(|()| true)
        .map_err(|_| EmailError::Database)
}

/// OPS-032, D-277: emails the 9 a.m. or 3 p.m. push when one is due at `now` (none when nothing
/// is open) and records the slot; returns whether one was sent. A held email records nothing, so
/// the slot stays due (D-7418).
///
/// # Errors
///
/// [`EmailError::Database`], or a send error (the slot stays due and the next run tries again).
pub async fn push_daytime<E: EmailAdapter + Send + Sync>(
    pool: &PgPool,
    sender: &AlertEmailSender<E>,
    now: Timestamp,
) -> Result<bool, EmailError> {
    let Some(push) = daytime_push_due(&mut *checkout(pool).await?, now)
        .await
        .map_err(|_| EmailError::Database)?
    else {
        return Ok(false);
    };
    let (subject, lines) = daytime_lines(&push);
    let slot = u64::try_from(push.slot.as_second()).unwrap_or_default();
    let ids = [Uuid::from_u64_pair(0, slot)];
    let ids = (DAYTIME_EMAIL_TEMPLATE, &ids[..]);
    if let Ran::WaitUntil(_) = sender.send(pool, ids, (&subject, &lines), now).await? {
        return Ok(false);
    }
    record_daytime_push(&mut *checkout(pool).await?, &push, now)
        .await
        .map_err(|_| EmailError::Database)?;
    Ok(true)
}

/// Startup and the running task share a period key (JOB-006).
fn next_run(kind: &'static str, every: SignedDuration, now: Timestamp) -> NewTask {
    let run_at = now + every;
    let mut task = NewTask::new(kind, json!({}), run_at);
    let period = run_at.as_second().div_euclid(every.as_secs());
    task.dedupe_key = Some(format!("{kind}.{period}"));
    task
}

/// L-2068: the fast probe only skips a healthy chain. The locked insert
/// rechecks across concurrent seeds, including those in different minutes.
/// Preserve the first run's usual delay. After a dead letter, run immediately
/// with a fresh minute key, even if the lost hourly run still owns this hour.
async fn ensure_run(
    db: &mut PgConnection,
    kind: &'static str,
    every: SignedDuration,
    now: Timestamp,
) -> Result<(), TaskError> {
    use laftly_core::api::{enqueue_if_idle, has_live_task, unfinished};
    if has_live_task(db, kind).await? {
        return Ok(());
    }
    let task = if unfinished(db, kind, kind).await? {
        let minute = now.as_second().div_euclid(MINUTE.as_secs());
        let mut recovery = NewTask::new(kind, json!({}), now);
        recovery.dedupe_key = Some(format!("{kind}.recovery.{minute}"));
        recovery
    } else {
        next_run(kind, every, now)
    };
    enqueue_if_idle(db, &task).await
}

/// Start or repair the minute alert push without disturbing a live chain.
///
/// # Errors
/// [`TaskError::Db`] if the schedule cannot be checked or seeded.
pub async fn ensure_alert_push(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    ensure_run(db, ALERT_PUSH_KIND, MINUTE, now).await
}

/// Start or repair the hourly checks, including when email is disabled.
///
/// # Errors
/// [`TaskError::Db`] if the schedule cannot be checked or seeded.
pub async fn ensure_hourly_checks(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    ensure_run(db, HOURLY_CHECKS_KIND, HOUR, now).await
}

/// Queues the next [`ALERT_PUSH_KIND`] run, one minute after `now` (the worker's start queues the first).
///
/// # Errors
///
/// The queue's [`TaskError`].
pub async fn schedule_alert_push(db: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    enqueue(db, &next_run(ALERT_PUSH_KIND, MINUTE, now))
        .await
        .map(drop)
}

/// Queues the next [`HOURLY_CHECKS_KIND`] run, one hour after `now` (SEC-051).
///
/// # Errors
///
/// The queue's [`TaskError`].
pub async fn schedule_hourly_checks(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<(), TaskError> {
    enqueue(db, &next_run(HOURLY_CHECKS_KIND, HOUR, now))
        .await
        .map(drop)
}

/// OPS-029, OPS-032, OPS-035, SEC-051, D-2207: registers [`ALERT_PUSH_KIND`] and
/// [`HOURLY_CHECKS_KIND`] on `clock`; each queues its next run first. With no `sender` the push
/// sends nothing and the hourly task runs only the webhook-silence check.
pub fn register_alert_emails<E>(
    registry: &mut Registry,
    sender: Option<Arc<AlertEmailSender<E>>>,
    clock: &Arc<dyn Clock>,
) where
    E: EmailAdapter + Send + Sync + 'static,
{
    let (push_sender, push_clock) = (sender.clone(), Arc::clone(clock));
    registry.register(ALERT_PUSH_KIND, move |pool, _task| {
        let (sender, clock) = (push_sender.clone(), Arc::clone(&push_clock));
        async move { run_alert_push(&pool, sender.as_deref(), clock.as_ref()).await }
    });
    let check_clock = Arc::clone(clock);
    registry.register(HOURLY_CHECKS_KIND, move |pool, _task| {
        let (limits, now) = (sender.as_ref().map(|s| s.limits), check_clock.now());
        async move { run_hourly_checks(&pool, limits, now).await }
    });
}

/// The [`ALERT_PUSH_KIND`] handler: the next run first, then each due alert and the daytime push;
/// a failed or slow alert email never holds back the daytime push.
async fn run_alert_push<E: EmailAdapter + Send + Sync>(
    pool: &PgPool,
    sender: Option<&AlertEmailSender<E>>,
    clock: &dyn Clock,
) -> Result<(), HandlerError> {
    let now = clock.now();
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_alert_push(&mut conn, now)
        .await
        .map_err(|_| FAILED)?;
    drop(conn);
    let Some(sender) = sender else {
        return Ok(());
    };
    let alerts = push_alerts(pool, sender, clock).await.map(drop);
    let daytime = push_daytime(pool, sender, now).await.map(drop);
    alerts.and(daytime).map_err(|_| FAILED)
}

/// The [`HOURLY_CHECKS_KIND`] handler: the next run first, then SEC-051's webhook-silence check
/// and, with the email limits, OPS-004's email-use check.
async fn run_hourly_checks(
    pool: &PgPool,
    limits: Option<EmailLimits>,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    schedule_hourly_checks(&mut conn, now)
        .await
        .map_err(|_| FAILED)?;
    // Each check runs whatever the other did (L-2066).
    let silence = check_webhook_silence(&mut conn, now).await.map(drop);
    let used = match limits {
        Some(limits) => check_email_use(&mut conn, limits, now).await.map(drop),
        None => Ok(()),
    };
    silence.map_err(|_| FAILED).and(used.map_err(|_| FAILED))
}

/// L-2067: acquire only for the database operation. Never hold a checkout across alert delivery.
async fn checkout(pool: &PgPool) -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>, EmailError> {
    pool.acquire().await.map_err(|_| EmailError::Database)
}
