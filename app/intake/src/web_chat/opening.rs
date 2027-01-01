//! Opens the verified conversation and binds it to the contact.
//! Requirements: CON-005, CON-009, CON-013, CON-015, CON-025, CON-031, INT-002, INT-004, INT-038, INT-043, INT-047, SEC-014, SEC-055, TXT-011, TXT-041.

use super::*;

/// Only the still-current, verified challenge may open and replay the page.
pub(super) async fn open_checked<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    s: Session,
    (said, replay_page): (Option<&SecretString>, bool),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let raw = capped(said);
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let s = match relock(&mut tx, key, s, (chat.settings, now)).await? {
        Ok(s) => s,
        Err(done) => return rolled_back(tx, done).await,
    };
    require_web(&mut tx, code).await?;
    // An attaching browser must not replay forged age or opt-out words.
    let attaching = replay_page && attaches(&mut tx, &s).await?;
    if replay_page
        && !attaching
        && let Some(done) = replay_stop(&mut tx, &s, raw, chat, now).await?
    {
        tx.commit().await.map_err(dberr(IntakeError::Database))?;
        return Ok((done, Vec::new()));
    }
    require_web(&mut tx, code).await?;
    let (done, fresh) = open_verified(&mut tx, &s, chat, now).await?;
    if !(replay_page && fresh) {
        tx.commit().await.map_err(dberr(IntakeError::Database))?;
        return Ok((done, Vec::new()));
    }
    if attaching && (age_stop(raw).is_some() || detect_opt_out(raw).is_some()) {
        tx.rollback().await.map_err(dberr(IntakeError::Database))?;
        return stop_alone(db, &s, raw, (chat, now)).await;
    }
    match replay_fresh(&mut tx, (vault, &s), &done, (raw, now), chat.settings).await? {
        Replay::Page(page) => {
            tx.commit().await.map_err(dberr(IntakeError::Database))?;
            Ok((done, page))
        }
        Replay::Age(stop) => {
            tx.rollback().await.map_err(dberr(IntakeError::Database))?;
            Ok((under_age(db, &s, raw, chat, stop).await?, Vec::new()))
        }
    }
}

/// Ends the opening transaction (and its row locks) at once when the relock refuses.
async fn rolled_back(
    tx: sqlx::Transaction<'_, sqlx::Postgres>,
    done: Checked,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    tx.rollback().await.map_err(dberr(IntakeError::Database))?;
    Ok((done, Vec::new()))
}

/// The precheck saw her open request but the open made a fresh one (it closed in
/// between), so the fresh open is rolled back and the replayed stop runs on its own.
async fn stop_alone(
    db: &mut PgConnection,
    s: &Session,
    raw: &str,
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let stopped = replay_stop(&mut tx, s, raw, chat, now).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok((stopped.ok_or(IntakeError::Database)?, Vec::new()))
}

/// The capped raw `said` (at most 20 lines of at most 2,000 characters each, INT-038);
/// anything longer counts as no description, so the page asks for it again.
fn capped(said: Option<&SecretString>) -> &str {
    let raw = said.map_or("", |value| value.expose_secret());
    let fits = raw.lines().count() <= 20 && raw.lines().all(|line| line.chars().count() <= 2000);
    if fits { raw } else { "" }
}

/// SEC-055: locks the session row so two code POSTs at once serialise, then rereads it; a
/// changed contact, unsent code, other generation or used or expired challenge is `Wrong` and an
/// already verified session returns at once (no replay).
pub(super) async fn relock(
    tx: &mut PgConnection,
    key: &SecretString,
    checked: Session,
    (settings, now): (Settings, Timestamp),
) -> Result<Result<Session, Checked>, ChatError> {
    if let Some(contact) = checked.contact {
        lock_homeowner_of(tx, contact).await?;
    }
    let s = lock_session(tx, key).await?;
    if s.age_stopped {
        return Ok(Err(stopped_checked(&s, settings)?));
    }
    if s.contact != checked.contact || !s.sent {
        return Ok(Err(Checked::Wrong));
    }
    if let Some(id) = s.conversation {
        return Ok(Err(Checked::Verified(id, Vec::new())));
    }
    if s.generation != checked.generation || !live(tx, &s, now).await? {
        return Ok(Err(Checked::Wrong));
    }
    Ok(Ok(s))
}

/// SEC-055: whether the session's challenge of `s`'s generation is sent, unused and unexpired.
pub(super) async fn live(
    tx: &mut PgConnection,
    s: &Session,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.web_chat_session WHERE id = $1 \
         AND code_generation = $2 AND code_sent_at IS NOT NULL AND code_used_at IS NULL \
         AND code_expires_at > $3) AS \"live!\"",
        s.id,
        s.generation,
        now.to_sqlx() as _
    )
    .fetch_one(tx)
    .await
    .map_err(dberr(IntakeError::Database))
}

/// Whether `open_verified` would attach this session to the contact's open request. The
/// homeowner row is locked first (as `models::lock_homeowner` and `homeowner_for` lock it), so no
/// other session or text can open or close her request between this check and the open.
async fn attaches(tx: &mut PgConnection, s: &Session) -> Result<bool, ChatError> {
    let contact = s.contact.ok_or(IntakeError::Database)?;
    lock_homeowner_of(tx, contact).await?;
    Ok(models::open_conversation(tx, contact).await?.is_some())
}

/// The replay on a fresh open, inside the opening transaction (the caller commits a page
/// result and rolls back on a scrubbed-words age stop); anything but `Verified` replays nothing.
async fn replay_fresh(
    tx: &mut PgConnection,
    (vault, s): (&Vault, &Session),
    done: &Checked,
    (raw, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let (Checked::Verified(id, _), Some(contact)) = (done, s.contact) else {
        return Ok(Replay::Page(Vec::new()));
    };
    let ids = (*id, s.first.unwrap_or(s.id));
    let mut result = replay(tx, (vault, s.id, contact), ids, (raw, now), settings).await?;
    if let Replay::Page(page) = &mut result
        && !settings.spanish_conversations_on
        && s.language.as_deref() == Some("es")
    {
        let template = SPANISH_NOT_YET_TEMPLATE;
        page.retain(|reply| reply.template != template);
        let body = render(template, Language::Es, false, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        let line = page_reply(tx, (*id, s.id), (template, body)).await?;
        page.insert(if page.is_empty() { 0 } else { 1 }, line);
    }
    Ok(result)
}

/// INT-038, CON-009: a stop in the replayed raw `said`: a stated age under 18 shows INT-038's
/// words (an under-13 stop forgets the session); an opt-out lists her number as `opt_out` does.
async fn replay_stop(
    tx: &mut PgConnection,
    s: &Session,
    raw: &str,
    chat: ChatSettings,
    now: Timestamp,
) -> Result<Option<Checked>, ChatError> {
    if let Some(stop) = age_stop(raw) {
        return under_age(tx, s, raw, chat, stop).await.map(Some);
    }
    if let Some(how) = detect_opt_out(raw) {
        let contact = s.contact.ok_or(IntakeError::Database)?;
        let ChatAnswer::Shown(template, body) = opt_out(tx, (contact, s), how, now).await? else {
            return Err(IntakeError::Template.into());
        };
        return Ok(Some(Checked::Stopped(template, body)));
    }
    Ok(None)
}

/// INT-038: INT-038's words for the page and the persisted session bar.
async fn under_age(
    db: &mut PgConnection,
    s: &Session,
    raw: &str,
    chat: ChatSettings,
    stop: AgeStop,
) -> Result<Checked, ChatError> {
    bar_for_stop(db, s.id, stop).await?;
    let language = wanted_language(raw, None);
    let ChatAnswer::Shown(template, body) = shown(
        UNDER_18_TEMPLATE,
        language,
        chat.settings.spanish_conversations_on,
    )?
    else {
        return Err(IntakeError::Template.into());
    };
    Ok(Checked::Stopped(template, body))
}

pub(super) fn stopped_checked(s: &Session, settings: Settings) -> Result<Checked, IntakeError> {
    let ChatAnswer::Shown(template, body) = stopped_answer(s, "", settings)? else {
        return Err(IntakeError::Template);
    };
    Ok(Checked::Stopped(template, body))
}

/// CON-025, SEC-014, SEC-055: reserve the try before contacting Verify. Return only the
/// matching session and normalized destination, or the page result if no check is due.
pub(super) async fn reserve_check<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    (number, typed): (&SecretString, &str),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<Result<(Session, SecretString), Checked>, ChatError> {
    let s = session(db, key).await?;
    if s.age_stopped {
        return Ok(Err(stopped_checked(&s, chat.settings)?));
    }
    require_web(db, code).await?;
    if let Some(id) = s.conversation {
        return Ok(Err(Checked::Verified(id, Vec::new())));
    }
    if s.tries >= MAX_CODE_TRIES {
        return Ok(Err(Checked::TooManyTries));
    }
    if let Some(contact) = s.contact
        && opted_out(db, vault, contact, now).await?
    {
        return Err(ChatError::OptedOut);
    }
    let typed = typed.trim();
    let ready = s.sent && !typed.is_empty();
    let found = if ready {
        same_contact(db, vault, number, s.contact).await?
    } else {
        None
    };
    let Some(number) = found else {
        wrong_try(db, s.id).await?;
        return Ok(Err(Checked::Wrong));
    };
    if !reserve(db, &s, now).await? {
        return Ok(Err(refused(&session(db, key).await?)));
    }
    if !number_has_tries(db, &s, now).await? {
        return Ok(Err(Checked::TooManyTries));
    }
    Ok(Ok((s, verify_to(&number))))
}

/// CON-025: `number` read once ([`UsPhone`]) when its blind index is the session's
/// `contact`, else `None` (a number that is not a US one included); Verify checks that reading.
pub(super) async fn same_contact(
    db: &mut PgConnection,
    vault: &Vault,
    number: &SecretString,
    contact: Option<Uuid>,
) -> Result<Option<UsPhone>, ChatError> {
    let Ok(number) = UsPhone::parse(number.expose_secret()) else {
        return Ok(None);
    };
    match find_by_phone(db, vault, number.e164()).await {
        Ok(found) if found.is_some() && found == contact => Ok(Some(number)),
        Ok(_) => Ok(None),
        Err(_) => Err(ChatError::Vault),
    }
}

/// SEC-055: reserves one of [`MAX_CODE_TRIES`] on the session's exact challenge (its
/// generation and contact, sent, unused, unexpired at `now`) before Verify is called; the try
/// stays spent whatever Verify answers, an error or a right final code included.
pub(super) async fn reserve(
    db: &mut PgConnection,
    s: &Session,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET wrong_tries = wrong_tries + 1 WHERE id = $1 \
         AND code_generation = $2 AND contact_id = $3 AND code_sent_at IS NOT NULL \
         AND code_used_at IS NULL AND code_expires_at > $4 AND wrong_tries < $5 \
         AND NOT age_stopped AND conversation_id IS NULL",
        s.id,
        s.generation,
        s.contact,
        now.to_sqlx() as _,
        MAX_CODE_TRIES
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(dberr(IntakeError::Database))
}

/// SEC-055: the answer when no try could be reserved: an existing result, the cap, or `Wrong`.
pub(super) fn refused(current: &Session) -> Checked {
    match current.conversation {
        Some(id) => Checked::Verified(id, Vec::new()),
        None if current.tries >= MAX_CODE_TRIES => Checked::TooManyTries,
        None => Checked::Wrong,
    }
}

/// CON-025: a live or unreadable switch is never permission to use web Verify.
pub(super) async fn require_web<C: CodeStep>(
    db: &mut PgConnection,
    code: &C,
) -> Result<(), ChatError> {
    if code.live_number(db).await?.is_some() {
        return Err(ChatError::TextingLive);
    }
    Ok(())
}

/// CON-013, CON-015: whether `contact`'s number is on the suppression list.
pub(super) async fn opted_out(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let window = send_window(db, vault, contact, now)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    Ok(window == SendWindow::OptedOut)
}

async fn wrong_try(db: &mut PgConnection, id: Uuid) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET wrong_tries = wrong_tries + 1 WHERE id = $1 \
         AND NOT age_stopped AND wrong_tries < $2",
        id,
        MAX_CODE_TRIES
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// Whether this session made a new request, needs to join an existing one,
/// or hit a new-request limit.
enum Opening {
    /// The request and homeowner created or selected by the opening transaction.
    Fresh { homeowner: Uuid, request: Uuid },
    /// A request exists. Recheck its channel while holding its row lock.
    Existing,
    /// There is no existing request and the new-request limit was reached.
    Refused,
}

/// SEC-014: only charge a new request. The caller already locked
/// any existing homeowner. Two first sessions may both have seen no homeowner,
/// so discard provisional admission if the other session opened the request.
/// Keep refusal counters and alerts when there really is no request to join.
async fn try_open(
    tx: &mut PgConnection,
    (contact, first): (Uuid, Uuid),
    names: (&str, &str),
    ip: Option<IpAddr>,
    now: Timestamp,
) -> Result<Opening, ChatError> {
    if models::open_conversation(tx, contact).await?.is_some() {
        return Ok(Opening::Existing);
    }
    let mut attempt = tx.begin().await.map_err(dberr(IntakeError::Database))?;
    let admitted = admit_new_request(&mut *attempt, (contact, ip), now)
        .await
        .map_err(|_| ChatError::Limit)?;
    if admitted == Admission::Admitted {
        let homeowner = models::homeowner_for(&mut attempt, contact, now).await?;
        let ids = (homeowner, first);
        if let Some(request) = models::open(&mut attempt, ids, names, now).await? {
            attempt
                .commit()
                .await
                .map_err(dberr(IntakeError::Database))?;
            return Ok(Opening::Fresh { homeowner, request });
        }
    } else if models::open_conversation(&mut attempt, contact)
        .await?
        .is_none()
    {
        attempt
            .commit()
            .await
            .map_err(dberr(IntakeError::Database))?;
        return Ok(Opening::Refused);
    }
    attempt
        .rollback()
        .await
        .map_err(dberr(IntakeError::Database))?;
    Ok(Opening::Existing)
}

/// CON-025, TXT-011: admit, record web consent and retire the temporary contact mark atomically.
/// No attachment to SMS requests or queued consent texts. TXT-041 is shown once by `replay_fresh`.
pub(super) async fn open_verified(
    tx: &mut PgConnection,
    s: &Session,
    chat: ChatSettings,
    now: Timestamp,
) -> Result<(Checked, bool), ChatError> {
    if s.age_stopped {
        return Ok((stopped_checked(s, chat.settings)?, false));
    }
    let contact = s.contact.ok_or(IntakeError::Database)?;
    let template = consent_template(chat.settings.safety_call_on);
    let language = opening_language(s, chat);
    let first = (contact, s.first.unwrap_or(s.id));
    let names = (language_code(language), template);
    let (homeowner, id, fresh) = match try_open(tx, first, names, chat.ip, now).await? {
        Opening::Fresh { homeowner, request } => (homeowner, request, true),
        Opening::Refused => return Ok((Checked::Refused, false)),
        Opening::Existing => {
            let homeowner = lock_homeowner_of(tx, contact)
                .await?
                .ok_or(IntakeError::Database)?;
            let id = models::open_conversation(tx, contact)
                .await?
                .ok_or(IntakeError::Database)?;
            if !models::lock_conversation(tx, id).await? {
                return Err(IntakeError::UnknownRequest.into());
            }
            if has_sms(tx, id).await? {
                return Ok((existing_text_request(language)?, false));
            }
            (homeowner, id, false)
        }
    };
    let body = render(
        template,
        language,
        chat.settings.spanish_conversations_on,
        &[],
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    let version = consent_version(template, language, &body);
    if fresh {
        let source = request_source(&mut *tx, Some(&s.source)).await?;
        set_source(tx, id, &source).await?;
    }
    record(tx, (homeowner, id, s), &version, now).await?;
    verified(tx, s, id, now).await?;
    let kept = keep_typed_contact(tx, contact).await;
    kept.map_err(|_| ChatError::Vault)?;
    Ok((Checked::Verified(id, Vec::new()), fresh))
}

/// CON-031, TXT-041: the consent language of the opening, Spanish when the session's first
/// message was, else the page's, as the Spanish switch allows.
fn opening_language(s: &Session, chat: ChatSettings) -> Language {
    let wanted = if s.language.as_deref() == Some("es") {
        Language::Es
    } else {
        chat.language
    };
    consent_language(wanted, chat.settings.spanish_conversations_on)
}

/// The page-only line for a request already open by text; it is never queued.
pub const EXISTING_TEXT_TEMPLATE: &str = "web_existing_text_request";

/// The code step's [`EXISTING_TEXT_TEMPLATE`] line, in `language` already chosen
/// by [`consent_language`].
fn existing_text_request(language: Language) -> Result<Checked, IntakeError> {
    Ok(Checked::Stopped(
        EXISTING_TEXT_TEMPLATE,
        existing_text_line(language)?,
    ))
}

/// The [`EXISTING_TEXT_TEMPLATE`] text in `language`, already chosen by [`consent_language`].
fn existing_text_line(language: Language) -> Result<String, IntakeError> {
    Ok(render(
        EXISTING_TEXT_TEMPLATE,
        language,
        language == Language::Es,
        &[],
    )
    .map_err(|_| IntakeError::Template)?
    .body)
}

/// CON-025: the page's [`EXISTING_TEXT_TEMPLATE`] line after a later turn meets
/// the request's text consent, in the chat's language while Spanish conversations are on and in
/// English while they are off (English for an unknown session); returned with its language.
/// # Errors
/// A failed session read or an unrenderable template.
pub async fn chat_existing_text(
    db: &mut PgConnection,
    key: &SecretString,
    settings: Settings,
) -> Result<(Language, String), ChatError> {
    let code = match session(db, key).await {
        Ok(s) => s.language,
        Err(ChatError::UnknownSession) => None,
        Err(error) => return Err(error),
    };
    let wanted = language_from_code(code.as_deref().unwrap_or("en"));
    let language = consent_language(wanted, settings.spanish_conversations_on);
    Ok((language, existing_text_line(language)?))
}

/// INT-047: record the request's source, re-resolved when the request opens (a code
/// retired since the chat started becomes `web`); later web-session attachments keep it.
async fn set_source(tx: &mut PgConnection, id: Uuid, source: &str) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.conversation SET request_source = $2 WHERE id = $1",
        id,
        source
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// CON-005: one genuine consent presentation per verified session and conversation.
pub(super) async fn record(
    tx: &mut PgConnection,
    (homeowner, id, s): (Uuid, Uuid, &Session),
    version: &str,
    now: Timestamp,
) -> Result<(), IntakeError> {
    if models::consent_records(tx, id)
        .await?
        .iter()
        .any(|r| r.channel == "web_chat" && r.web_chat_session == Some(s.id))
    {
        return Ok(());
    }
    sqlx::query!(
        "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, \
         web_chat_session, consent_version, consented_at) VALUES ($1, $2, 'web_chat', $3, $4, $5)",
        homeowner,
        id,
        s.id,
        version,
        now.to_sqlx() as _
    )
    .execute(&mut *tx)
    .await
    .map_err(dberr(IntakeError::Database))?;
    audit_action(tx, Actor::Homeowner(homeowner), "intake.consent_shown", id).await?;
    Ok(())
}

/// SEC-055: marks the session verified and uses its challenge, once, in the opening transaction;
/// a used or replaced challenge fails the open.
pub(super) async fn verified(
    tx: &mut PgConnection,
    s: &Session,
    id: Uuid,
    now: Timestamp,
) -> Result<(), IntakeError> {
    let done = sqlx::query!(
        "UPDATE intake.web_chat_session SET verified_at = $2, conversation_id = $3, \
         code_used_at = $2 WHERE id = $1 AND code_generation = $4 AND code_used_at IS NULL",
        s.id,
        now.to_sqlx() as _,
        id,
        s.generation
    )
    .execute(tx)
    .await
    .map_err(dberr(IntakeError::Database))?;
    if done.rows_affected() != 1 {
        return Err(IntakeError::Database);
    }
    Ok(())
}

/// One step of INT-043's web-chat column: steps 1 to 3 shown on the page, CON-025's code, then
/// the text path's steps from 4 on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatStep {
    /// 1: chat started (CON-025).
    ChatStarted,
    /// 2: the 911 check, its INT-004 text shown on the page (INT-002).
    SafetyCheck,
    /// 3: the consent text shown above the chat box (CON-031).
    ConsentShown,
    /// CON-025: the number and its Verify code, then the consent text as the first text.
    CodeChecked,
    /// 4 to 13: as the path the chat is on.
    Then(Step),
}
