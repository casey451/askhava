//! Web dispatch after the Verify code (INT-043, INT-022, INT-016, INT-017, TXT-034; D-5848, D-6091).
//! [`web_dispatch`] runs a verified page turn through `order_dispatch`'s page sink, from the ZIP
//! and area check to the coverage line; every reply is a `PageReply`, never an outbox row.
//! [`replay`] reads the pre-code description on a fresh open, inside the opening transaction:
//! the 911 list (INT-002) and INT-038 before anything is kept, the vault scrub in a savepoint
//! (PRIV-008), then the first-message steps; the server never keeps the pre-code words (D-4292).
use crate::emergency::{Check, check};
use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::order_dispatch::{first_for_page, page_steps};
use crate::rules::{AgeStop, Inbound, SAFETY_TEMPLATE, Settings, age_stop, wanted_language};
use crate::service::TextIn;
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

/// Run the shared ZIP and trade steps for the verified page.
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
    if !models::lock_conversation(&mut tx, conversation).await? {
        return Err(IntakeError::UnknownRequest);
    }
    // The web request check alone (D-6038): this session's web request with no `sms` record.
    page_reply(
        &mut tx,
        (conversation, session),
        (WEB_DESCRIBE_AGAIN_TEMPLATE, String::new()),
    )
    .await?;
    if models::recipient(&mut tx, conversation).await?.map(|r| r.0) != Some(msg.contact) {
        return Err(IntakeError::UnknownRequest);
    }
    let replies = page_steps(&mut tx, session, (msg, conversation), settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(WebTurn {
        conversation,
        replies,
    })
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

/// The outer opening transaction owns all writes, including the vault scrub.
pub(crate) async fn replay(
    tx: &mut PgConnection,
    (vault, session, contact): (&Vault, Uuid, Uuid),
    (conversation, first): (Uuid, Uuid),
    (raw, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let ids = (conversation, session);
    if matches!(check(raw, false), Check::Match(_)) {
        return reply(tx, ids, SAFETY_TEMPLATE, raw, settings).await;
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
    let stop = if matches!(check(&words, false), Check::Match(_)) {
        Some(SAFETY_TEMPLATE)
    } else if words.trim().is_empty() {
        Some(WEB_DESCRIBE_AGAIN_TEMPLATE)
    } else {
        None
    };
    if let Some(template) = stop {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
        return reply(tx, ids, template, raw, settings).await;
    }
    sp.commit().await.map_err(|_| IntakeError::Database)?;
    let inbound = Inbound {
        words: &words,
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
