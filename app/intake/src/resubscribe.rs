//! START into a still-open request (CON-001, CON-015; T357, D-2629).
//!
//! A homeowner who opted out and texts the provider's START (`messaging`'s
//! `Outcome::Resubscribed`) while her request is still open is a new request as CON-015 says:
//! she gets the consent text again before anything else, and "START" is never heard as an
//! answer to the open question. [`restart_after_start`] queues the request's own consent text
//! once more under the START inbox row, records it as sent (the CON-005 record and the
//! `intake.consent_sent` audit row), then, in the same transaction and under the same homeowner
//! lock, hands the request to `order_dispatch::ask_open_again` (T691, D-4360), so her open
//! question follows as its own text (CON-031): the ZIP question, "How soon?" or the shown card
//! again; nothing while a 911 text waits for SAFE (INT-005) or when nothing is open, and nothing
//! before the ZIP question was first asked (the INT-037 alarm path, D-5149). The re-ask
//! queues the question's text only and writes no asked or answer row, so it is not counted as an
//! ask (the ZIP step's one re-ask is kept) and no row carries the START inbox ID. A resent START
//! delivery queues nothing more. With no open request it does nothing, and the caller's usual
//! path opens a new request from the consent text.
//!
//! [`pause_on_repeat_cancel`] (D-3480) is the other half of an opt-out from a number already
//! listed: a sole CANCEL or CANCELAR still pauses her live jobs and withdraws a waiting pick as
//! `on_opt_out` does, but queues no `intake.opted_out_live_job`.

use askhava_core::api::sha256_hex;
use askhava_messaging::api::{NewText, Relation, enqueue, render};
use askhava_ops::api::Actor;
use askhava_picks::api::withdraw_paused;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, IntakeError};
use crate::order_dispatch::ask_open_again;
use crate::rules::{CONSENT_CALL_TEMPLATE, CONSENT_TEMPLATE, Settings, language_from_code};
use crate::service::{OptOutJobs, TextIn, audit_action, live_jobs, pick_error, sole_cancel};

/// CON-001, CON-015, CON-005, TXT-011, D-2629: after the provider's START took contact
/// `msg.contact` off the opt-out list, queues her open request's consent text again (the
/// template and language the request was opened with) in one transaction under the homeowner
/// lock, subject the request and the START inbox row (so a resent delivery queues nothing more),
/// stores one consent record for that inbox row and the `intake.consent_sent` audit row, then
/// (CON-031, INT-043, INT-005, D-4360, T691) re-asks her open question through
/// `order_dispatch::ask_open_again`, text only, no row written. Answers the consent text's outbox
/// row on success. A request closed while waiting consumes START without any writes.
/// Only [`StartResult::NoRequest`] continues through the ordinary first-text path.
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`], [`IntakeError::Audit`],
/// [`IntakeError::Database`] or `ask_open_again`'s; nothing is kept on an error.
pub async fn on_start(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<StartResult, IntakeError> {
    let Some(id) = models::open_conversation(db, msg.contact).await? else {
        return Ok(StartResult::NoRequest);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if !models::lock_homeowner_request(&mut tx, id).await? {
        return Ok(StartResult::Closed);
    }
    let row = models::conversation(&mut tx, id)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let template = if row.consent_template == CONSENT_CALL_TEMPLATE {
        CONSENT_CALL_TEMPLATE
    } else {
        CONSENT_TEMPLATE
    };
    let language = language_from_code(&row.language);
    let body = render(template, language, settings.spanish_conversations_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let text = NewText {
        template_id: template,
        subject: &[id, msg.inbox_id],
        recipient: msg.contact,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let (outbox, added) = enqueue(&mut tx, secret, &text)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    if added {
        let code = &row.language;
        let version = format!("{template}:{code}:{}", &sha256_hex(&body)[..12]);
        let ids = (row.homeowner_id, id, msg.inbox_id);
        models::record_consent(&mut tx, ids, &version, msg.received_at).await?;
        let actor = Actor::Homeowner(row.homeowner_id);
        audit_action(&mut tx, actor, "intake.consent_sent", id).await?;
        if zip_reached(&mut tx, id).await? {
            ask_open_again(&mut tx, secret, (msg, id), settings).await?;
        }
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(StartResult::Restarted(outbox))
}

/// INT-043, INT-037, TD-INT-51, D-5149: re-ask only after a ZIP question or property.
/// Before the alarm answer, START sends consent alone and never asks the first ZIP question.
///
/// # Errors
///
/// [`IntakeError::Database`].
async fn zip_reached(tx: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.intake_answer a
             WHERE a.conversation_id = $1 AND a.question_id = 'zip')
           OR EXISTS (SELECT 1 FROM intake.conversation c JOIN intake.property q
             ON q.homeowner_id = c.homeowner_id AND q.created_at >= c.opened_at
             WHERE c.id = $1) AS "reached!""#,
        conversation
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// A sole-word CANCEL or CANCELAR from a number an earlier opt-out already listed (CON-029,
/// D-3480): pauses her live jobs and withdraws a waiting pick as `on_opt_out` does (same
/// `intake.homeowner_pause` rows, `intake.paused_by_homeowner` audit row and
/// `picks::withdraw_paused`), but enqueues no `intake.opted_out_live_job` task, so the earlier
/// opt-out's "still open" email is not sent twice (`task` is `None`). Any other text, no open
/// request or no live job does nothing (`None`).
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Audit`] or [`IntakeError::Database`].
pub async fn pause_on_repeat_cancel(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
) -> Result<Option<OptOutJobs>, IntakeError> {
    if !msg.inbound.opt_out || !sole_cancel(msg.inbound.words) {
        return Ok(None);
    }
    let Some(conversation) = models::open_conversation(db, msg.contact).await? else {
        return Ok(None);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let jobs = live_jobs(&mut tx, conversation).await?;
    if jobs.is_empty() {
        return Ok(None);
    }
    let mut inserted = false;
    for job in &jobs {
        let ids = (conversation, *job);
        inserted |= models::insert_pause(&mut tx, ids, msg.inbox_id, msg.received_at).await?;
    }
    let actor = Actor::Homeowner(homeowner);
    if inserted {
        audit_action(&mut tx, actor, "intake.paused_by_homeowner", conversation).await?;
    }
    withdraw_paused(&mut tx, &jobs, actor, msg.received_at)
        .await
        .map_err(|err| pick_error(&err))?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Some(OptOutJobs {
        conversation,
        jobs,
        paused: true,
        task: None,
    }))
}

/// CON-015, L-1852: only a START with no request at the initial read may open one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartResult {
    /// No open request at the initial read.
    NoRequest,
    /// The selected request closed before both locks were held. Never answer a replacement.
    Closed,
    /// The consent text's outbox ID, including a resend.
    Restarted(Uuid),
}

/// Returns the consent text ID from [`on_start`], or `None` if no request could be restarted.
///
/// # Errors
///
/// As [`on_start`].
pub async fn restart_after_start(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<Option<Uuid>, IntakeError> {
    match on_start(db, secret, msg, settings).await? {
        StartResult::NoRequest | StartResult::Closed => Ok(None),
        StartResult::Restarted(id) => Ok(Some(id)),
    }
}
