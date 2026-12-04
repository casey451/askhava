//! Web dispatch after the Verify code (INT-043, INT-022, INT-016, INT-017, TXT-034; D-5848, D-6091).
//! [`web_dispatch`] runs a verified page turn through `order_dispatch`'s page sink, from the ZIP
//! and area check through the remaining intake questions; every reply is a `PageReply`, never an outbox row.
//! [`replay`] reads the pre-code description on a fresh open, inside the opening transaction:
//! the 911 list (INT-002) and INT-038 before anything is kept, the vault scrub in a savepoint
//! (PRIV-008), then the first-message steps; the server never keeps the pre-code words (D-4292).
use crate::emergency::{Check, check};
use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::order_dispatch::{first_for_page, page_steps};
use crate::rules::{AgeStop, Inbound, SAFETY_TEMPLATE, Settings, age_stop, wanted_language};
use crate::service::{Asked, Screened, TextIn, request_language, screen_for_page};
use crate::web_chat::ChatError;
use askhava_messaging::api::{Language, render};
use askhava_privacy::api::{InboundWords, Vault, VaultError, read_inbound_for};
use jiff::Timestamp;
use sqlx::{Connection, PgConnection, types::Uuid};

/// The page-only key of the missing description reply (WORD-028, WORD-029 read by T864; no template).
pub const WEB_DESCRIBE_AGAIN_TEMPLATE: &str = "web_describe_again";
/// A page turn contains no outbox IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebTurn {
    /// Verified request.
    pub conversation: Uuid,
    /// Replies in display order.
    pub replies: Vec<PageReply>,
}

/// INT-043: run the shared ZIP, trade and subsequent question steps for the verified page.
///
/// # Errors
/// Rejects another session, contact or closed request, or a failed intake step.
pub async fn web_dispatch(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    lock_page_turn(&mut tx, (session, conversation), msg.contact).await?;
    let replies = dispatch_steps(&mut tx, session, (msg, conversation), settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(WebTurn {
        conversation,
        replies,
    })
}

/// Authorize a page turn under the homeowner-then-request lock order (PRIV-007).
pub(crate) async fn lock_page_turn(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    contact: Uuid,
) -> Result<(), IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Err(IntakeError::UnknownRequest);
    };
    models::lock_homeowner(db, homeowner).await?;
    if !models::lock_conversation(db, conversation).await? {
        return Err(IntakeError::UnknownRequest);
    }
    page_reply(
        db,
        (conversation, session),
        (WEB_DESCRIBE_AGAIN_TEMPLATE, String::new()),
    )
    .await?;
    if models::recipient(db, conversation).await?.map(|r| r.0) != Some(contact) {
        return Err(IntakeError::UnknownRequest);
    }
    Ok(())
}

/// INT-043, D-6091: a durable marker per applied message, not a stored reply.
fn turn_marker(message: Uuid) -> String {
    format!("page_turn.{}", message.simple())
}

/// INT-043: identify retries, including older applied messages, before interpreting words.
async fn applied(
    db: &mut PgConnection,
    conversation: Uuid,
    message: Uuid,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer(db, conversation, &turn_marker(message))
            .await?
            .is_some(),
    )
}

/// INT-004, INT-005: prefix all replies while the page warning awaits SAFE.
pub(crate) async fn finish(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    mut replies: Vec<PageReply>,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if models::page_warned(db, ids.0).await?
        && !replies
            .first()
            .is_some_and(|r| r.template == SAFETY_TEMPLATE)
    {
        let language = request_language(db, ids.0).await?;
        let body = render(
            SAFETY_TEMPLATE,
            language,
            settings.spanish_conversations_on,
            &[],
        )
        .map_err(|_| IntakeError::Template)?
        .body;
        replies.insert(0, page_reply(db, ids, (SAFETY_TEMPLATE, body)).await?);
    }
    Ok(replies)
}

/// D-6091: render the current question in a rolled-back savepoint, never apply the retry.
async fn retry_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let mut sp = db.begin().await.map_err(|_| IntakeError::Database)?;
    let again = page_steps(&mut sp, session, request, settings, true).await;
    sp.rollback().await.map_err(|_| IntakeError::Database)?;
    finish(db, (request.1, session), again?, settings).await
}

/// INT-043, INT-038: a turn's screening, answer and page markers commit together.
async fn dispatch_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if applied(db, id, msg.inbox_id).await? {
        return retry_page(db, session, request, settings).await;
    }
    let screen = screen_for_page(db, (session, id), (msg, Asked::Other), settings).await?;
    let (screened, mut replies) = (screen.screened, screen.replies);
    if age_stop(msg.inbound.words).is_some() {
        replies = finish(db, (id, session), replies, settings).await?;
        if let Some((stop, page)) = crate::conversation::stop_if_under_18_for_page(
            db,
            session,
            msg,
            id,
            settings.spanish_conversations_on,
        )
        .await?
        {
            if stop == AgeStop::Under13 {
                crate::web_chat::forget_session(db, session).await?;
            }
            replies.extend(page);
            return Ok(replies);
        }
    }
    if !matches!(screened, Screened::Matched(_) | Screened::BeepAsked)
        && !models::release_state(db, id).await?.waiting_safe
    {
        replies
            .extend(page_steps(db, session, request, settings, screened == Screened::Safe).await?);
    }
    if models::lock_conversation(db, id).await? {
        models::insert_answer(
            db,
            (id, msg.inbox_id),
            (&turn_marker(msg.inbox_id), "yes"),
            msg.received_at,
        )
        .await?;
    }
    finish(db, (id, session), replies, settings).await
}

pub(crate) enum Replay {
    Page(Vec<PageReply>),
    Age(AgeStop),
}
const NO_WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &[],
    help: &[],
    start: &[],
};

/// INT-002, INT-038, PRIV-008: the outer opening transaction owns all writes, including the vault scrub.
pub(crate) async fn replay(
    tx: &mut PgConnection,
    (vault, session, contact): (&Vault, Uuid, Uuid),
    (conversation, first): (Uuid, Uuid),
    (raw, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let ids = (conversation, session);
    if matches!(check(raw, false), Check::Match(_)) {
        return replay_safety(
            tx,
            session,
            (contact, conversation, first),
            (raw, now),
            settings,
        )
        .await;
    }
    if raw.trim().is_empty() {
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    let mut sp = tx.begin().await.map_err(|_| IntakeError::Database)?;
    let words = match read_inbound_for(&mut sp, vault, contact, raw, &NO_WORDS).await {
        Ok(read) => read.text.as_str().to_owned(),
        Err(VaultError::Database | VaultError::Audit) => return Err(ChatError::Vault),
        Err(_) => String::new(),
    };
    if let Some(stop) = age_stop(&words) {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
        return Ok(Replay::Age(stop));
    }
    let safety = matches!(check(&words, false), Check::Match(_));
    if safety || words.trim().is_empty() {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
        if safety {
            return replay_safety(
                tx,
                session,
                (contact, conversation, first),
                (&words, now),
                settings,
            )
            .await;
        }
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    sp.commit().await.map_err(|_| IntakeError::Database)?;
    replay_first(
        tx,
        session,
        (contact, conversation, first),
        (&words, now),
        settings,
    )
    .await
}

/// INT-043, PRIV-008: dispatch only the scrubbed, age-checked description.
async fn replay_first(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, conversation, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    Ok(Replay::Page(
        first_for_page(tx, session, (&msg, conversation), settings).await?,
    ))
}

async fn reply(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    template: &'static str,
    raw: &str,
    settings: Settings,
) -> Result<Replay, ChatError> {
    let language = wanted_language(raw, None);
    // Page-only copy, English and Spanish; T801 serves it (cold read and copy panel: T864).
    let body = if template == WEB_DESCRIBE_AGAIN_TEMPLATE {
        if language == Language::Es && settings.spanish_conversations_on {
            "Su código funcionó. No pudimos usar lo que escribió antes. Por favor, cuéntenos otra vez \
             qué trabajo necesita en el cuadro de abajo.".to_owned()
        } else {
            "Your code worked. We couldn't use what you typed before it. Please tell us about the \
             job again in the box below."
                .to_owned()
        }
    } else {
        render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body
    };
    Ok(Replay::Page(vec![
        page_reply(tx, ids, (template, body)).await?,
    ]))
}

/// INT-004, PRIV-008: record a replay warning without retaining the raw description.
async fn replay_safety(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, id, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    let replies = screen_for_page(tx, (session, id), (&msg, Asked::Other), settings)
        .await?
        .replies;
    Ok(Replay::Page(
        finish(tx, (id, session), replies, settings).await?,
    ))
}
