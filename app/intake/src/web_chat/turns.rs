//! Handles verified turns, opt-outs and session cleanup.
//! Requirements: AI-003, AI-020, CON-005, CON-008, CON-009, CON-010, CON-022, CON-025, CON-035, INT-002, INT-004, INT-020, INT-027, INT-038, INT-047, JOB-020, PRIV-001, PRIV-005, PRIV-007, PRIV-008, PRIV-011, SEC-014.

use super::*;

/// INT-027, PRIV-001, PRIV-005: [`chat_message`] with her raw words, the vault
/// and the LIST's public names. After the code, while her name-and-address question is open
/// the raw address handler in page dispatch stores the answer only on her vault contact. The
/// opt-out check stays first and INT-038 is handled by the page sink. Otherwise exactly
/// [`chat_message`]. The served router instead uses the transactional HTML renderer.
///
/// # Errors
///
/// As [`chat_message`]; a page-dispatch error rolls back its transaction.
pub async fn chat_raw_message(
    db: &mut PgConnection,
    (secret, key): (&SecretString, &SecretString),
    (msg, raw): (&ChatIn<'_>, ChatRaw<'_>),
    settings: Settings,
) -> Result<ChatAnswer, ChatError> {
    chat_turn(db, (secret, key), (msg, Some(raw)), settings).await
}

/// The one body of [`chat_message`] and [`chat_raw_message`]. CON-008, CON-010, INT-038:
/// a session still holding a contact and request (a 13 to 17 stop keeps them) opts out first, so
/// the age bar never blocks an opt-out; then an age-stopped session gets [`stopped_answer`].
pub(super) async fn chat_turn(
    db: &mut PgConnection,
    (secret, key): (&SecretString, &SecretString),
    (msg, raw): (&ChatIn<'_>, Option<ChatRaw<'_>>),
    settings: Settings,
) -> Result<ChatAnswer, ChatError> {
    let s = session(db, key).await?;
    if let (Some(contact), Some(_)) = (s.contact, s.conversation)
        && let Some(how) = detect_opt_out(msg.words)
    {
        return opt_out(db, (contact, &s), how, msg.received_at).await;
    }
    if s.age_stopped {
        return stopped_turn(db, key, msg, settings).await;
    }
    let (Some(contact), Some(request)) = (s.contact, s.conversation) else {
        return pre_code_turn(db, key, msg, settings).await;
    };
    verified_turn(
        db,
        (secret, key),
        (msg, raw),
        settings,
        (s, contact, request),
    )
    .await
}

/// INT-038, CON-025: dispatch a verified turn under the homeowner/request/session locks.
async fn verified_turn(
    db: &mut PgConnection,
    (secret, key): (&SecretString, &SecretString),
    (msg, raw): (&ChatIn<'_>, Option<ChatRaw<'_>>),
    settings: Settings,
    (s, contact, request): (Session, Uuid, Uuid),
) -> Result<ChatAnswer, ChatError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    if !still_open(&mut tx, contact, request).await? {
        let current = lock_session(&mut tx, key).await?;
        if current.age_stopped {
            drop(tx);
            return stopped_turn(db, key, msg, settings).await;
        }
        if (current.contact, current.conversation) != (s.contact, s.conversation) {
            return Err(ChatError::UnknownSession);
        }
        start_again(&mut tx, s.id, msg).await?;
        tx.commit().await.map_err(dberr(IntakeError::Database))?;
        return pre_code_turn(db, key, msg, settings).await;
    }
    let current = lock_session(&mut tx, key).await?;
    if current.age_stopped {
        drop(tx);
        return stopped_turn(db, key, msg, settings).await;
    }
    if (current.contact, current.conversation) != (s.contact, s.conversation) {
        return Err(ChatError::UnknownSession);
    }
    if has_sms(&mut tx, request).await? {
        return Err(ChatError::TextingLive);
    }
    let answer = dispatch_verified(
        &mut tx,
        (secret, key),
        (msg, raw),
        settings,
        (s.id, contact, request),
    )
    .await?;
    if age_stop(msg.words).is_some() {
        mark_age_stopped(&mut tx, s.id).await?;
    }
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(answer)
}

/// CON-025: route the verified message through the existing page sink in the caller's transaction.
async fn dispatch_verified(
    tx: &mut PgConnection,
    (secret, key): (&SecretString, &SecretString),
    (msg, raw): (&ChatIn<'_>, Option<ChatRaw<'_>>),
    settings: Settings,
    (session, contact, request): (Uuid, Uuid, Uuid),
) -> Result<ChatAnswer, ChatError> {
    Ok(match raw {
        Some((raw, _)) => {
            let text = text_in(contact, msg);
            let page =
                unrendered_turn(tx, (session, request), (&text, raw, secret), settings).await?;
            ChatAnswer::Page(page.replies)
        }
        None => ChatAnswer::Page(
            web_dispatch_with_secret(tx, secret, key, msg, settings)
                .await?
                .replies,
        ),
    })
}

/// INT-038, INT-002, INT-004: a stopped session's answer in its kept language,
/// retaining neither the age nor the message: the age line, after INT-004's safety words when
/// `words` hit the 911 list (emergency first, as [`screen`]).
pub(super) fn stopped_answer(
    s: &Session,
    words: &str,
    settings: Settings,
) -> Result<ChatAnswer, IntakeError> {
    let language = s
        .language
        .as_deref()
        .map(language_from_code)
        .unwrap_or(Language::En);
    let spanish_on = settings.spanish_conversations_on;
    let age = rendered(UNDER_18_TEMPLATE, language, spanish_on)?;
    let Check::Match(hazard) = check(words, false) else {
        return Ok(ChatAnswer::Shown(UNDER_18_TEMPLATE, age));
    };
    let safety = safety_language(words, None, Some(language));
    let safety = rendered(hazard.template(), safety, spanish_on)?;
    let conversation = s.conversation.unwrap_or_default();
    let reply = |template, body| PageReply {
        conversation,
        template,
        body,
    };
    Ok(ChatAnswer::Page(vec![
        reply(hazard.template(), safety),
        reply(UNDER_18_TEMPLATE, age),
    ]))
}

/// INT-038, PRIV-007: the turn of an age-stopped session. A later under-13 statement on a
/// session a 13 to 17 stop left attached to her contact first makes the row the detached marker
/// ([`bar_for_stop`]) and purges sender-wide ([`crate::age_purge::purge_sender`]), homeowner row
/// locked before the session row (the existing lock order); then [`stopped_answer`].
async fn stopped_turn(
    db: &mut PgConnection,
    key: &SecretString,
    msg: &ChatIn<'_>,
    settings: Settings,
) -> Result<ChatAnswer, ChatError> {
    let s = session(db, key).await?;
    let (Some(contact), Some(AgeStop::Under13)) = (s.contact, age_stop(msg.words)) else {
        return stopped_answer(&s, msg.words, settings).map_err(ChatError::from);
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let homeowner = lock_homeowner_of(&mut tx, contact).await?;
    let current = lock_session(&mut tx, key).await?;
    if current.age_stopped && current.contact == Some(contact) {
        bar_for_stop(&mut tx, current.id, AgeStop::Under13).await?;
        if let Some(homeowner) = homeowner {
            crate::age_purge::purge_sender(&mut tx, (homeowner, contact), msg.received_at).await?;
        }
        tx.commit().await.map_err(dberr(IntakeError::Database))?;
    }
    stopped_answer(&current, msg.words, settings).map_err(ChatError::from)
}

/// Locks the homeowner row of `contact` (the first lock of every turn that changes her rows) and
/// returns its ID; `None` when she has none. "Delete my data" takes it too, so no turn in flight
/// stores her words after the delete looked for them (PRIV-011).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn lock_homeowner_of(
    tx: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE",
        contact
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(IntakeError::Database))
}

/// Lock the session and read its current state, never the pre-Verify snapshot.
pub(super) async fn lock_session(
    tx: &mut PgConnection,
    key: &SecretString,
) -> Result<Session, ChatError> {
    sqlx::query_scalar!(
        "SELECT id FROM intake.web_chat_session WHERE key_digest = $1 FOR UPDATE",
        digest(key)
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(IntakeError::Database))?
    .ok_or(ChatError::UnknownSession)?;
    session(tx, key).await
}

/// INT-038: the pre-code screen persists a stop before returning its reply.
async fn pre_code_turn(
    db: &mut PgConnection,
    key: &SecretString,
    msg: &ChatIn<'_>,
    settings: Settings,
) -> Result<ChatAnswer, ChatError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let s = lock_session(&mut tx, key).await?;
    if s.age_stopped {
        return stopped_answer(&s, msg.words, settings).map_err(ChatError::from);
    }
    if s.conversation.is_some() {
        return Err(ChatError::UnknownSession);
    }
    first_message(&mut tx, s.id, msg).await?;
    if age_stop(msg.words).is_some() {
        // The entered phone is not proof of ownership; detach only this browser.
        forget_session(&mut tx, s.id).await?;
    }
    let answer = screen(msg.words, settings)?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(answer)
}

/// Whether `request` is still `contact`'s open request, read in the turn's transaction with its
/// conversation row locked (`SELECT ... FOR UPDATE`), so it cannot close under the turn.
async fn still_open(
    tx: &mut PgConnection,
    contact: Uuid,
    request: Uuid,
) -> Result<bool, IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(tx, request).await? else {
        return Ok(false);
    };
    models::lock_homeowner(tx, homeowner).await?;
    Ok(
        models::open_conversation(tx, contact).await? == Some(request)
            && models::lock_conversation(tx, request).await?,
    )
}

/// CON-008: the turn of a message whose vault read failed (a value that will not
/// open, a contact not found): after the code an opt-out word or phrase still lists the
/// session's number ([`ChatAnswer::Shown`] with CON-009's words); anything else is `None` and
/// stops before the text path and the AI, keeping nothing.
///
/// # Errors
///
/// [`ChatError::UnknownSession`], [`ChatError::Vault`] or a database error.
pub async fn chat_opt_out(
    db: &mut PgConnection,
    key: &SecretString,
    msg: &ChatIn<'_>,
) -> Result<Option<ChatAnswer>, ChatError> {
    let Some(how) = detect_opt_out(msg.words) else {
        return Ok(None);
    };
    let s = session(db, key).await?;
    let (Some(contact), Some(_)) = (s.contact, s.conversation) else {
        return Ok(None);
    };
    opt_out(db, (contact, &s), how, msg.received_at)
        .await
        .map(Some)
}

/// AI-003, AI-020: the vault contact of the session of `key` once its code was checked
/// (a request opened), whose vault name and stated names the composition scrubs the chat's words
/// with; `None` before the code or for no session.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn chat_contact(
    db: &mut PgConnection,
    key: &SecretString,
) -> Result<Option<Uuid>, IntakeError> {
    match session(db, key).await {
        Ok(s) => Ok(s
            .contact
            .filter(|_| !s.age_stopped && s.conversation.is_some())),
        Err(ChatError::UnknownSession) => Ok(None),
        Err(_) => Err(IntakeError::Database),
    }
}

/// The chat message as the text path's inbound text from `contact`: opt-out and HELP are false,
/// since the opt-out check ran first.
fn text_in<'a>(contact: Uuid, msg: &ChatIn<'a>) -> TextIn<'a> {
    let inbound = Inbound {
        words: msg.words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    TextIn {
        inbox_id: msg.message_id,
        contact,
        inbound,
        received_at: msg.received_at,
    }
}

/// CON-025: a carrier consent record permanently excludes browser dispatch for this request.
pub(crate) async fn has_sms(db: &mut PgConnection, request: Uuid) -> Result<bool, IntakeError> {
    Ok(models::consent_records(db, request)
        .await?
        .iter()
        .any(|r| r.channel == "sms"))
}

/// CON-025: presentation hint only; authorization is repeated under locks for a write.
/// # Errors
/// A failed session or consent read.
pub async fn chat_web_open(db: &mut PgConnection, key: &SecretString) -> Result<bool, ChatError> {
    let s = match session(db, key).await {
        Ok(s) => s,
        Err(ChatError::UnknownSession) => return Ok(false),
        Err(error) => return Err(error),
    };
    if s.age_stopped {
        return Ok(false);
    }
    let (Some(contact), Some(request)) = (s.contact, s.conversation) else {
        return Ok(false);
    };
    Ok(
        models::open_conversation(db, contact).await? == Some(request)
            && !has_sms(db, request).await?,
    )
}

/// CON-025: obtain the verified page's IDs under the homeowner/request lock order.
/// The caller must keep its transaction open through scrubbing, dispatch and rendering.
/// # Errors
/// A carrier handoff or failed authorization/database read.
pub async fn lock_chat_page(
    tx: &mut PgConnection,
    key: &SecretString,
) -> Result<Option<(Uuid, Uuid, Uuid)>, ChatError> {
    let s = match session(tx, key).await {
        Ok(s) => s,
        Err(ChatError::UnknownSession) => return Ok(None),
        Err(error) => return Err(error),
    };
    if s.age_stopped {
        return Ok(None);
    }
    let (Some(contact), Some(request)) = (s.contact, s.conversation) else {
        return Ok(None);
    };
    if !still_open(tx, contact, request).await? {
        return Ok(None);
    }
    let current = lock_session(tx, key).await?;
    if current.age_stopped {
        return Ok(None);
    }
    if (current.id, current.contact, current.conversation) != (s.id, s.contact, s.conversation) {
        return Err(IntakeError::UnknownRequest.into());
    }
    if has_sms(tx, request).await? {
        return Err(ChatError::TextingLive);
    }
    Ok(Some((s.id, request, contact)))
}

/// INT-038, PRIV-007, PRIV-008: keep only a detached marker (the flag and the
/// first message's language code, neither words nor age), before sender-wide purge.
pub(crate) async fn forget_session(tx: &mut PgConnection, id: Uuid) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET age_stopped = true, contact_id = NULL, \
         conversation_id = NULL, first_message_id = NULL, code_sent_at = NULL, \
         verified_at = NULL, wrong_tries = 0, code_generation = code_generation + 1, \
         code_expires_at = NULL, code_sid = NULL, code_used_at = NULL WHERE id = $1",
        id
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// INT-038: persist the bar without changing the retained data of a 13–17 stop.
pub(crate) async fn mark_age_stopped(tx: &mut PgConnection, id: Uuid) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET age_stopped = true WHERE id = $1",
        id
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// INT-038, PRIV-007: bars a verified page session for its age stop before the
/// stop runs, in the caller's transaction: under 13 the row becomes the detached marker
/// ([`forget_session`]) so `age_purge::purge_sender` deletes only her other sessions; 13 to 17
/// keeps the row and sets the flag ([`mark_age_stopped`]).
pub(crate) async fn bar_for_stop(
    tx: &mut PgConnection,
    id: Uuid,
    stop: AgeStop,
) -> Result<(), IntakeError> {
    match stop {
        AgeStop::Under13 => forget_session(tx, id).await,
        AgeStop::Under18 => mark_age_stopped(tx, id).await,
    }
}

/// CON-008, CON-010, CON-022, CON-035: an opt-out typed after the code lists the
/// session contact's number by its stored blind-index digests (no vault, no plaintext read, no
/// contact row lock) with channel `web_chat` at `now`, and answers CON-009's words on screen,
/// never by text; no job or request changes (JOB-020). A contact with no digest lists nothing.
pub(super) async fn opt_out(
    db: &mut PgConnection,
    (contact, s): (Uuid, &Session),
    how: Detected,
    now: Timestamp,
) -> Result<ChatAnswer, ChatError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let digests = phone_digests(&mut tx, contact)
        .await
        .map_err(|_| ChatError::Vault)?;
    if digests.is_empty() {
        return Err(ChatError::Vault);
    }
    suppress_indexed(
        &mut tx,
        &digests,
        (RevokeChannel::WebChat, &how.label()),
        now,
    )
    .await
    .map_err(|_| IntakeError::Outbox)?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    let kept = s.language.as_deref().map(language_from_code);
    confirmation(how, kept.unwrap_or(Language::En)).map_err(ChatError::from)
}

/// CON-009, CON-035: the opt-out confirmation's words for the page, in Spanish for a Spanish word
/// or phrase or a Spanish chat.
pub(super) fn confirmation(how: Detected, language: Language) -> Result<ChatAnswer, IntakeError> {
    let spanish = how.spanish() || language == Language::Es;
    let language = if spanish { Language::Es } else { Language::En };
    shown(CONFIRMATION_TEMPLATE, language, false)
}

/// `template` rendered in `language` (as the registry allows) for the chat to show.
pub(super) fn shown(
    template: &'static str,
    language: Language,
    spanish_on: bool,
) -> Result<ChatAnswer, IntakeError> {
    Ok(ChatAnswer::Shown(
        template,
        rendered(template, language, spanish_on)?,
    ))
}

/// `template`'s words in `language` (as the registry allows).
pub(super) fn rendered(
    template: &'static str,
    language: Language,
    spanish_on: bool,
) -> Result<String, IntakeError> {
    render(template, language, spanish_on, &[])
        .map(|r| r.body)
        .map_err(|_| IntakeError::Template)
}

/// SEC-014, INT-047, CON-005: the session's request has closed, so the session
/// goes back to before the code (no contact, no code, no tries, no request, `message` its first
/// message, its language code kept): a new request opens only through [`check_code`], under the
/// new-request limit, with the session's source and a `web_chat` consent record, never through
/// the text path.
async fn start_again(db: &mut PgConnection, id: Uuid, msg: &ChatIn<'_>) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET first_message_id = $2, contact_id = NULL, \
         code_sent_at = NULL, wrong_tries = 0, verified_at = NULL, conversation_id = NULL, \
         language = $3, code_generation = code_generation + 1, code_expires_at = NULL, \
         code_sid = NULL, code_used_at = NULL WHERE id = $1",
        id,
        msg.message_id,
        language_code(wanted_language(msg.words, None))
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// The pre-code screen (INT-002, INT-004, INT-020, INT-038, CON-008, CON-010): the stem
/// match first, then an opt-out (CON-009's words, nothing listed: no number yet), a stated age
/// under 18 (INT-038's reply), then the phrase list; only a message with none asks the number.
/// Live callers interpret `AskNumber` as the public texting instruction, without writes.
///
/// # Errors
/// A reply template could not be rendered.
pub fn screen(words: &str, settings: Settings) -> Result<ChatAnswer, IntakeError> {
    let wanted = wanted_language(words, None);
    let spanish_on = settings.spanish_conversations_on;
    if let Check::Match(hazard) = check(words, false) {
        return shown(
            hazard.template(),
            safety_language(words, None, None),
            spanish_on,
        );
    }
    if let Some(how) = detect_opt_out(words) {
        return confirmation(how, wanted);
    }
    if age_stop(words).is_some() {
        return shown(UNDER_18_TEMPLATE, wanted, spanish_on);
    }
    if shows_business_intent(words) {
        let language = consent_language(wanted, spanish_on);
        return shown(BUSINESS_SIGNUP_TEMPLATE, language, spanish_on);
    }
    Ok(ChatAnswer::AskNumber)
}
