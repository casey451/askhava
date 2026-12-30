//! Stores whether each texting line is on, and follows up emergencies while texting is off.
//!
//! `messaging.mode_state` only grows: the newest row per audience is the line's state. With no row,
//! homeowner texting is on and business texting off. The owner records a suspension by hand,
//! because the provider announces one by email only; finding one from refused sends is not built.
//! Each change and its audit row share one transaction.
//! While texting is off, an emergency queues [`run_paused_safety`]: it emails the safety text when
//! an email is on file, else puts the homeowner on the owner's call list. It is a separate task
//! because the vault refuses a read inside the webhook's transaction.
//! Requirements: OPS-032, INT-004, PRIV-003, PRIV-006, TXT-021 to TXT-023, TXT-024, TXT-035.

use std::sync::Arc;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue};
use laftly_ops::api::{
    Actor, AuditEntry, Change, NewAlert, Severity, audit, audit_once, raise_alert,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};
use thiserror::Error;

use crate::business_eligibility::business_texting_allowed;
use crate::email::{
    EmailClass, MailboxKind, NewEmail, Notice, PostalAddress, Recipient, audience_kind,
    homeowner_email, queue_email,
};
use crate::mode::{LaunchChannel, Line, Lines, ModeError, NumberState, SendingNumber};
use crate::models::EmailError;
use crate::retries::CALL_BACK_ALERT;
use crate::templates::{Audience, Language, Registry};

/// The `core.task` kind of one paused-emergency follow-up: the INT-004 email or the call list.
pub const PAUSED_SAFETY_KIND: &str = "messaging.paused_safety";
/// The email key's template ID of the INT-004 text sent by email while texting is paused.
pub const PAUSED_SAFETY_EMAIL: &str = "paused_safety_email";
/// The INT-004 text's template (`intake::api::rules::SAFETY_TEMPLATE`).
pub(crate) const INT_004_TEMPLATE: &str = "emergency_911";
/// The INT-004 text's template for a person hurt or
/// trapped (`intake::api::rules::HURT_TEMPLATE`).
pub(crate) const INT_004_HURT_TEMPLATE: &str = "emergency_hurt";
/// The `ops.audit_log` action claiming one inbox message's follow-up.
const ROUTED_ACTION: &str = "messaging.paused_safety_routed";
/// The `ops.audit_log` action of one stored mode change.
const CHANGED_ACTION: &str = "messaging.mode_changed";

/// Why a stored mode change failed.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ModeStateError {
    /// The change is refused, such as switching on before the provider's restore.
    #[error(transparent)]
    Refused(#[from] ModeError),
    /// TXT-035, TERMS-014: the business line stays off; the newest filed provider answer does not
    /// say business texting is allowed or names no business campaign (none filed: the same).
    #[error("business texting needs an allowed provider answer and a campaign on file")]
    NotEligible,
    /// TXT-035: a provider-answer filing with an empty or over-long field; nothing stored.
    #[error("the provider answer filing is incomplete")]
    BadFiling,
    /// The database refused or dropped a statement.
    #[error("the mode state statement failed")]
    Database,
}

/// One audience's stored mode: its switch, its number's state and its launch channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stored {
    texting_on: bool,
    state: NumberState,
    launch: LaunchChannel,
}

/// TXT-021, TXT-022, TXT-035: both lines from their latest stored rows and the configured
/// `(homeowner, business)` numbers; a line never changed is on for homeowners, off for businesses.
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn load_lines(
    db: &mut PgConnection,
    (homeowner, business): (Option<SendingNumber>, Option<SendingNumber>),
) -> Result<Lines, ModeStateError> {
    let line = |s: Stored, number| Line {
        texting_on: s.texting_on,
        number,
        state: s.state,
    };
    Ok(Lines {
        homeowner: line(stored(db, Audience::Homeowner).await?, homeowner),
        business: line(stored(db, Audience::Business).await?, business),
    })
}

/// TXT-021: the stored launch channel of `audience` (SMS when never set).
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn launch_channel(
    db: &mut PgConnection,
    audience: Audience,
) -> Result<LaunchChannel, ModeStateError> {
    Ok(stored(db, audience).await?.launch)
}

/// TXT-021, TXT-024, TXT-035: the owner (`owner`) switches `audience`'s texting on; refused
/// while the number is suspended, and a restored number becomes working. The business line is
/// also refused unless the newest filed provider answer allows it and names a campaign.
/// True when anything changed.
///
/// # Errors
///
/// [`ModeStateError::Refused`] ([`ModeError::NotRestored`]), [`ModeStateError::NotEligible`] or
/// [`ModeStateError::Database`].
pub async fn switch_on(
    db: &mut PgConnection,
    audience: Audience,
    (owner, now): (Uuid, Timestamp),
) -> Result<bool, ModeStateError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(ModeStateError::Database))?;
    lock(&mut tx).await?;
    if audience == Audience::Business && !business_texting_allowed(&mut tx).await? {
        return Err(ModeStateError::NotEligible);
    }
    let changed = change(&mut tx, audience, (owner, now), |s| {
        let state = s.state.switch_on()?;
        Ok(Stored {
            texting_on: true,
            state,
            ..s
        })
    })
    .await?;
    tx.commit()
        .await
        .map_err(database_failure(ModeStateError::Database))?;
    Ok(changed)
}

/// TXT-021: the owner switches `audience`'s texting off (web-and-email mode); the other line is
/// untouched (TXT-035). True when it was on.
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn switch_off(
    db: &mut PgConnection,
    audience: Audience,
    (owner, now): (Uuid, Timestamp),
) -> Result<bool, ModeStateError> {
    let off = |s: Stored| {
        Ok(Stored {
            texting_on: false,
            ..s
        })
    };
    change(db, audience, (owner, now), off).await
}

/// TXT-022: the owner records the provider's suspension of `audience`'s number from `since`; one
/// already running keeps its start (`NumberState::suspend`).
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn record_suspension(
    db: &mut PgConnection,
    audience: Audience,
    since: Timestamp,
    (owner, now): (Uuid, Timestamp),
) -> Result<bool, ModeStateError> {
    let suspend = |s: Stored| {
        Ok(Stored {
            state: s.state.suspend(since),
            ..s
        })
    };
    change(db, audience, (owner, now), suspend).await
}

/// TXT-024: the owner records the provider's confirmation that the number is restored; texting
/// stays off until [`switch_on`].
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn record_restore(
    db: &mut PgConnection,
    audience: Audience,
    (owner, now): (Uuid, Timestamp),
) -> Result<bool, ModeStateError> {
    let restore = |s: Stored| {
        Ok(Stored {
            state: s.state.provider_restored(),
            ..s
        })
    };
    change(db, audience, (owner, now), restore).await
}

/// TXT-021: the owner sets `audience`'s launch channel; web-and-email also switches its texting
/// off, while SMS leaves the switch to [`switch_on`].
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn set_launch_channel(
    db: &mut PgConnection,
    audience: Audience,
    launch: LaunchChannel,
    (owner, now): (Uuid, Timestamp),
) -> Result<bool, ModeStateError> {
    let set = |s: Stored| {
        Ok(Stored {
            texting_on: s.texting_on && launch == LaunchChannel::Sms,
            launch,
            ..s
        })
    };
    change(db, audience, (owner, now), set).await
}

/// Applies `f` to `audience`'s latest stored mode under the table's advisory lock and appends the
/// result with its audit row, in one transaction; nothing is written when `f` changes nothing.
async fn change(
    db: &mut PgConnection,
    audience: Audience,
    (owner, now): (Uuid, Timestamp),
    f: impl FnOnce(Stored) -> Result<Stored, ModeError>,
) -> Result<bool, ModeStateError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(ModeStateError::Database))?;
    lock(&mut tx).await?;
    let now_stored = stored(&mut tx, audience).await?;
    let next = f(now_stored)?;
    if next == now_stored {
        return Ok(false);
    }
    let id = insert(&mut tx, audience, next, (owner, now)).await?;
    // OPS-032: only a new restoration belongs in the daytime push. The mode lock
    // serializes reports, and a failed alert rolls back the state change with it.
    if matches!(now_stored.state, NumberState::Suspended { .. })
        && matches!(next.state, NumberState::Restored { .. })
    {
        let alert = NewAlert {
            kind: laftly_ops::api::NUMBER_RESTORED_ALERT,
            severity: Severity::Normal,
            subject: Some(("messaging.mode_state", id)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| ModeStateError::Database)?;
    }
    let entry = AuditEntry {
        actor: Actor::Owner(owner),
        action: CHANGED_ACTION,
        subject_kind: "messaging.mode_state",
        subject_id: id,
        change: Change::Action,
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| ModeStateError::Database)?;
    tx.commit()
        .await
        .map_err(database_failure(ModeStateError::Database))?;
    Ok(true)
}

/// Takes `messaging.mode_state`'s advisory lock until the caller's transaction ends; the same
/// session may take it again (a provider-answer filing switching the business line off).
pub(crate) async fn lock(tx: &mut PgConnection) -> Result<(), ModeStateError> {
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended('messaging.mode_state', 0))) AS lock"#
    )
    .fetch_one(tx)
    .await
    .map_err(database_failure(ModeStateError::Database))?;
    Ok(())
}

/// `audience`'s latest stored mode, or its default.
async fn stored(db: &mut PgConnection, audience: Audience) -> Result<Stored, ModeStateError> {
    let row = sqlx::query!(
        "SELECT texting_on, line_state, suspended_since, launch_channel \
         FROM messaging.mode_state WHERE audience = $1 ORDER BY seq DESC LIMIT 1",
        audience_kind(audience)
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(ModeStateError::Database))?;
    let Some(row) = row else {
        return Ok(Stored {
            texting_on: audience == Audience::Homeowner,
            state: NumberState::Working,
            launch: LaunchChannel::Sms,
        });
    };
    let since = row.suspended_since.map(jiff_sqlx::Timestamp::to_jiff);
    let state = match (row.line_state.as_str(), since) {
        ("suspended", Some(since)) => NumberState::Suspended { since },
        ("restored", Some(since)) => NumberState::Restored { since },
        ("working", None) => NumberState::Working,
        _ => return Err(ModeStateError::Database),
    };
    let launch = match row.launch_channel.as_str() {
        "web_and_email" => LaunchChannel::WebAndEmail,
        _ => LaunchChannel::Sms,
    };
    Ok(Stored {
        texting_on: row.texting_on,
        state,
        launch,
    })
}

/// Appends `s` for `audience`; returns the new row's ID.
async fn insert(
    db: &mut PgConnection,
    audience: Audience,
    s: Stored,
    (owner, now): (Uuid, Timestamp),
) -> Result<Uuid, ModeStateError> {
    let (state, since) = match s.state {
        NumberState::Working => ("working", None),
        NumberState::Suspended { since } => ("suspended", Some(since.to_sqlx())),
        NumberState::Restored { since } => ("restored", Some(since.to_sqlx())),
    };
    let launch = match s.launch {
        LaunchChannel::Sms => "sms",
        LaunchChannel::WebAndEmail => "web_and_email",
    };
    sqlx::query_scalar!(
        "INSERT INTO messaging.mode_state (audience, texting_on, line_state, suspended_since, \
         launch_channel, actor_id, changed_at) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        audience_kind(audience),
        s.texting_on,
        state,
        since as _,
        launch,
        owner,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(ModeStateError::Database))
}

/// TXT-023, TXT-024: in the caller's transaction, asks once per inbox `message` for homeowner
/// `her`'s paused-emergency follow-up: the INT-004 text `template` by email in `language`, or the call
/// list.
///
/// # Errors
///
/// [`ModeStateError::Database`].
pub async fn queue_paused_safety(
    db: &mut PgConnection,
    (her, message): (Uuid, Uuid),
    (template, language): (&str, Language),
    now: Timestamp,
) -> Result<(), ModeStateError> {
    let code = if language == Language::Es { "es" } else { "en" };
    let payload =
        json!({ "contact": her, "message": message, "language": code, "template": template });
    let mut task = NewTask::new(PAUSED_SAFETY_KIND, payload, now);
    task.dedupe_key = Some(format!("{PAUSED_SAFETY_KIND}.{message}"));
    enqueue(db, &task)
        .await
        .map(|_| ())
        .map_err(|_| ModeStateError::Database)
}

/// What the [`PAUSED_SAFETY_KIND`] handler needs: the email keys when the composition has a
/// footer postal line, else none, and then every homeowner goes on the owner's call list.
pub struct SafetySender {
    email: Option<EmailKeys>,
}

/// The email key's secret, the checked footer postal line, the vault and the homeowner's
/// "Manage email notices" link (SEC-018, SEC-028).
struct EmailKeys {
    secret: SecretString,
    postal: PostalAddress,
    vault: Vault,
    manage_url: String,
}

impl SafetySender {
    /// A sender that emails the INT-004 text when she has an email; checks `postal` as `kind` of
    /// mailbox (SEC-028).
    ///
    /// # Errors
    ///
    /// [`EmailError::PostalAddress`].
    pub fn new(
        (secret, vault): (SecretString, Vault),
        (postal, kind): (&str, MailboxKind),
        manage_url: &str,
    ) -> Result<Self, EmailError> {
        let keys = EmailKeys {
            secret,
            postal: PostalAddress::new(postal, kind)?,
            vault,
            manage_url: manage_url.to_owned(),
        };
        Ok(Self { email: Some(keys) })
    }

    /// A sender with no email keys, which puts every homeowner on the owner's call list. The
    /// worker uses it only without the postal setting or the vault keys (dev and CI) (TXT-023).
    #[must_use]
    pub fn call_list_only() -> Self {
        Self { email: None }
    }
}

/// The sender's email keys when homeowner `her` has an email on file; none without keys, without
/// an email, or on any vault failure, so she is called rather than missed.
async fn email_on_file<'s>(
    conn: &mut PgConnection,
    sender: &'s SafetySender,
    her: Uuid,
) -> Option<&'s EmailKeys> {
    let keys = sender.email.as_ref()?;
    let found = homeowner_email(conn, &keys.vault, her).await;
    found.is_ok_and(|e| e.is_some()).then_some(keys)
}

/// TXT-023, TXT-024, INT-004: the [`PAUSED_SAFETY_KIND`] handler. Reads her email on a bare
/// connection (any vault failure counts as none, so she is called rather than missed), then in one
/// transaction claims the inbox message once and queues the INT-004 text by email, or raises the
/// High [`CALL_BACK_ALERT`] on her contact ID (no message detail, PRIV-006) that puts her on
/// the owner's call list; a [`SafetySender::call_list_only`] always does the latter, and so does an
/// email that can't be queued. A second run writes nothing.
///
/// # Errors
///
/// A fixed sentence for a malformed payload or a failed statement; the queue tries again.
pub async fn run_paused_safety(
    pool: PgPool,
    sender: Arc<SafetySender>,
    task: Claimed,
) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("paused safety follow-up could not be stored");
    let ids = |k: &str| {
        task.payload[k]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
    };
    let (Some(her), Some(message)) = (ids("contact"), ids("message")) else {
        return Err(HandlerError("paused safety event is malformed"));
    };
    let language = match task.payload["language"].as_str() {
        Some("es") => Language::Es,
        _ => Language::En,
    };
    // A task queued by an older version may name no template.
    let template = match task.payload["template"].as_str() {
        Some(INT_004_HURT_TEMPLATE) => INT_004_HURT_TEMPLATE,
        _ => INT_004_TEMPLATE,
    };
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    let on_file = email_on_file(&mut conn, &sender, her).await;
    let mut tx = conn.begin().await.map_err(|_| FAILED)?;
    let claim = AuditEntry {
        actor: Actor::System,
        action: ROUTED_ACTION,
        subject_kind: "messaging.inbox",
        subject_id: message,
        change: Change::Action,
    };
    if !audit_once(&mut tx, &claim).await.map_err(|_| FAILED)? {
        return Ok(());
    }
    let emailed = match on_file {
        Some(keys) => emailed(&mut tx, keys, (her, message), (template, language)).await?,
        None => false,
    };
    if !emailed {
        let alert = NewAlert {
            kind: CALL_BACK_ALERT,
            severity: Severity::High,
            subject: Some(("privacy.contact", her)),
        };
        raise_alert(&mut tx, &alert).await.map_err(|_| FAILED)?;
    }
    tx.commit().await.map_err(|_| FAILED)
}

/// Whether the INT-004 email was queued, under a savepoint: any failure undoes only the email, so
/// she is called instead (TXT-023).
async fn emailed(
    tx: &mut PgConnection,
    keys: &EmailKeys,
    ids: (Uuid, Uuid),
    words: (&str, Language),
) -> Result<bool, HandlerError> {
    const FAILED: HandlerError = HandlerError("paused safety email could not be stored");
    let mut save = tx.begin().await.map_err(|_| FAILED)?;
    if safety_email(&mut save, keys, ids, words).await.is_err() {
        save.rollback().await.map_err(|_| FAILED)?;
        tracing::warn!(message_id = %ids.1, "a paused 911 email could not be queued");
        return Ok(false);
    }
    save.commit().await.map_err(|_| FAILED)?;
    Ok(true)
}

/// Queues the INT-004 text, in `language` (its Spanish stays on), to homeowner `her` by email as
/// the existing text-by-email notice, keyed on the inbox `message`.
async fn safety_email(
    db: &mut PgConnection,
    sender: &EmailKeys,
    (her, message): (Uuid, Uuid),
    (template, language): (&str, Language),
) -> Result<(), EmailError> {
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    let text = registry
        .render(template, language, true, &[])
        .map_err(|_| EmailError::Template)?;
    let to = Recipient {
        id: her,
        audience: Audience::Homeowner,
        language,
        manage_url: &sender.manage_url,
    };
    let email = NewEmail {
        template_id: PAUSED_SAFETY_EMAIL,
        subject: &[message],
        class: EmailClass::Notice,
        notice: Notice::TextFailed(&text.body),
    };
    let keys = (&sender.secret, &sender.postal);
    queue_email(db, keys, &to, &email, Timestamp::now()).await?;
    Ok(())
}
