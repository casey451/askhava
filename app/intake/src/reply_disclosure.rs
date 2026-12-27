//! Answers who is texting before repeating the open question without counting a miss.
//!
//! Requirements: CON-027, CON-021, INT-015, INT-025, INT-027, TXT-001.

use std::borrow::Cow;
use std::cell::Cell;

use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::consent_guard::{TextKind, may_queue};
use crate::conversation::name_address_open_for_request;
use crate::handlers::queue_body;
use crate::models::{self, IntakeError};
use crate::order_dispatch::ask_open_again;
use crate::rules::{DISCLOSURE_TEMPLATE, NAME_ADDRESS_TEMPLATE, Settings};
use crate::service::{Queued, TextIn, disclosure, request_language};

struct Prefix {
    recipient: Uuid,
    question: Cell<Option<String>>,
}

tokio::task_local! {
    static DISCLOSURE: Prefix;
}

/// Only the first question rendered by this turn gets the disclosure, before
/// enqueue. Its own template, consent checks and idempotency key stay unchanged.
pub(crate) fn before_question(recipient: Uuid, body: &str) -> Cow<'_, str> {
    let prefix = DISCLOSURE.try_with(|p| {
        if p.recipient == recipient {
            p.question.take()
        } else {
            None
        }
    });
    match prefix {
        Ok(Some(line)) => Cow::Owned(format!("{line}\n{body}")),
        _ => Cow::Borrowed(body),
    }
}

/// This reply is not the name, address, trade or ZIP the question asks for.
pub(crate) async fn answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, id): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    if models::release_state(tx, id).await?.waiting_safe
        || !may_queue(tx, id, TextKind::Request).await?
    {
        return Ok(Vec::new());
    }
    let language = request_language(tx, id).await?;
    let on = settings.spanish_conversations_on;
    let line = disclosure(language, on)?;
    let subject = [id, msg.inbox_id];
    if name_address_open_for_request(tx, id).await? {
        let question = laftly_messaging::api::render(NAME_ADDRESS_TEMPLATE, language, on, &[])
            .map_err(|_| IntakeError::Template)?;
        let body = format!("{line}\n{}", question.body);
        let to = (msg.contact, NAME_ADDRESS_TEMPLATE);
        return Ok(vec![queue_body(tx, secret, to, &subject, &body).await?]);
    }
    let prefix = Prefix {
        recipient: msg.contact,
        question: Cell::new(Some(line)),
    };
    let work = async {
        let mut texts = ask_open_again(tx, secret, (msg, id), settings).await?;
        if let Some(body) = DISCLOSURE.with(|p| p.question.take()) {
            let to = (msg.contact, DISCLOSURE_TEMPLATE);
            texts.push(queue_body(tx, secret, to, &subject, &body).await?);
        }
        crate::request_wait::schedule(tx, id).await?;
        Ok(texts)
    };
    DISCLOSURE.scope(prefix, work).await
}
