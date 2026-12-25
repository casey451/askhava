//! Asks again for SAFE while the hold of a 911 text waits (INT-004, INT-005, INT-025, D-7635).
//!
//! A reply the reader cannot be sure of keeps the hold, so she has to be told that it did.
//! [`after_reply`] runs once per carrier reply, after everything else the reply does
//! (`replies::reply_in`), whichever path took it: the first reply of a hold that is neither SAFE nor a
//! new hazard gets the `safe_again` text. It goes once per hold, and a second time only when she
//! answers with a bare "ok" or "yes"; after that only the no-reply reminder names SAFE
//! ([`reminder_template`]). Each one is kept as a step row that names the hold and her reply, so the
//! same reply handled twice sends nothing more. The web chat page repeats its warning by itself
//! (`web_dispatch::finish`) and never comes here. No words are logged or stored.

use laftly_messaging::api::{Exemption, expire_answered_rows, render};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::consent_guard::{TextKind, may_queue};
use crate::emergency::is_bare_yes;
use crate::handlers::queue_body_as;
use crate::models::{self, IntakeError};
use crate::replies::Reply;
use crate::rules::Settings;
use crate::service::{Handled, Queued, Screened, TextIn, request_language};

/// The text that asks again for SAFE (INT-025).
pub const SAFE_AGAIN_TEMPLATE: &str = "safe_again";
/// The 24-hour reminder while a hold waits, in place of the usual one (INT-019, INT-025).
pub const SAFE_REMINDER_TEMPLATE: &str = "safe_reminder";
/// The step rows of the first and the second time it was asked in one hold.
const STEPS: [&str; 2] = ["safe_again", "safe_again_2"];

/// The 911 event whose SAFE hold waits in request `conversation`, if one does, and the text that
/// started it (INT-005): it stays the same for the whole hold, since a new hazard inside it starts no
/// other.
pub(crate) async fn open_hold(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<(Uuid, Uuid)>, IntakeError> {
    let events = models::events(db, conversation).await?;
    let waits = events
        .iter()
        .find(|e| e.text_queued_at.is_some() && e.safe_at.is_none());
    Ok(waits.map(|e| (e.id, e.inbox_id)))
}

/// INT-025: `reply` with the `safe_again` text added, when a hold that an earlier text started waits
/// after it and `msg` was no hazard and no alarm question. The request is `open`, or the one `reply`
/// names when none was open as she wrote. The hold is read here, under the homeowner's lock and after
/// every step, so a text that raced the hazard is asked too. A reply kind that lists no texts keeps it
/// only in the outbox, as `replies`' consent text.
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub(crate) async fn after_reply(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (open, settings): (Option<Uuid>, Settings),
    mut reply: Reply,
) -> Result<Reply, IntakeError> {
    let handled = match &reply {
        Reply::Handled(h) | Reply::NameAddress(_, h) => Some(h),
        _ => None,
    };
    let hazard = |h: &Handled| matches!(h.screened, Screened::Matched(_) | Screened::BeepAsked);
    let request = open.or_else(|| handled.and_then(|h| h.conversation));
    let Some(conversation) = request.filter(|_| !handled.is_some_and(hazard)) else {
        return Ok(reply);
    };
    let asked = ask(tx, secret, msg, conversation, settings).await?;
    match &mut reply {
        Reply::Handled(h) | Reply::NameAddress(_, h) => h.texts.extend(asked),
        Reply::Listed(texts) => texts.extend(asked),
        _ => {}
    }
    Ok(reply)
}

/// Queues the text if this hold may still get it (CON-021, TXT-002, QH-004): only in an open request
/// that may be texted, in its language, as a direct reply that may go at any hour for 15 minutes from
/// her own text and later waits for the window.
async fn ask(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Option<Queued>, IntakeError> {
    let Some((hold, _)) = open_hold(tx, conversation)
        .await?
        .filter(|(_, started_by)| *started_by != msg.inbox_id)
    else {
        return Ok(None);
    };
    let open = matches!(
        models::conversation_state(tx, conversation).await?,
        Some((_, true))
    );
    if !open || !may_queue(tx, conversation, TextKind::Request).await? {
        return Ok(None);
    }
    let Some(step) = next_step(tx, msg, (conversation, hold)).await? else {
        return Ok(None);
    };
    let language = request_language(tx, conversation).await?;
    let spanish_on = settings.spanish_conversations_on;
    let body = render(SAFE_AGAIN_TEMPLATE, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let direct = Exemption::DirectReply {
        inbound_at: msg.received_at,
    };
    let to = (msg.contact, SAFE_AGAIN_TEMPLATE);
    let subject = [conversation, msg.inbox_id];
    let queued = queue_body_as(tx, secret, to, (&subject, &body), Some(direct)).await?;
    let inbox = msg.inbox_id.simple().to_string();
    models::insert_plain(tx, conversation, (&step, &inbox), msg.received_at).await?;
    Ok(Some(queued))
}

/// The step row this reply's text would write: the first of the hold, or the second when the first
/// went to an earlier reply and this one is a bare "ok" or "yes"; `None` when it gets no text.
async fn next_step(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (conversation, hold): (Uuid, Uuid),
) -> Result<Option<String>, IntakeError> {
    let [first, second] = STEPS.map(|step| format!("{step}.{}", hold.simple()));
    let Some(asked_by) = models::latest_answer(tx, conversation, &first).await? else {
        return Ok(Some(first));
    };
    let again = is_bare_yes(msg.inbound.words)
        && asked_by != msg.inbox_id.simple().to_string()
        && models::latest_answer(tx, conversation, &second)
            .await?
            .is_none();
    Ok(again.then_some(second))
}

/// INT-005, INT-025, D-7649: she answered SAFE in request `conversation`, or it closed, so an asking
/// or a reminder for it that still waits in the outbox (held overnight, say) never goes. Runs in the
/// caller's own transaction.
///
/// # Errors
///
/// [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub(crate) async fn expire_asks(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<(), IntakeError> {
    let templates = [SAFE_AGAIN_TEMPLATE, SAFE_REMINDER_TEMPLATE];
    expire_answered_rows(tx, conversation, &templates)
        .await
        .map(drop)
        .map_err(|_| IntakeError::Outbox)
}

/// The template of request `conversation`'s 24-hour reminder: `usual`, or the one that names SAFE while
/// a hold waits, since her last question is then not what the request waits for (INT-019, INT-025).
/// With the latter comes the hold, which the text's subject names after the request, whichever job's
/// wait asks for it, so each hold of a request gets one reminder of its own (D-7649).
pub(crate) async fn reminder_template(
    db: &mut PgConnection,
    conversation: Uuid,
    usual: &'static str,
) -> Result<(&'static str, Option<Uuid>), IntakeError> {
    let hold = open_hold(db, conversation).await?.map(|(hold, _)| hold);
    let template = hold.map_or(usual, |_| SAFE_REMINDER_TEMPLATE);
    Ok((template, hold))
}
