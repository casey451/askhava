//! Offers urgent help and records the homeowner's release choice.
//! Requirements: CARD-007, INT-004, INT-005, INT-006, INT-029, INT-030, INT-033, INT-037, PICK-043, PICK-044, TXT-034.

use super::*;

/// The `core.task` kind `quotes` handles: an emergency job released for cards (INT-029).
pub const EMERGENCY_RELEASED_KIND: &str = "intake.emergency_released";
/// The "How soon?" question (INT-030).
pub const HOW_SOON_TEMPLATE: &str = "how_soon";
/// The question after answer 4, "By a certain day" (INT-030).
pub const NEEDED_BY_TEMPLATE: &str = "needed_by_day";
const HOW_SOON_QUESTION: &str = "how_soon";
const CHOICE_QUESTION: &str = "emergency_choice";

/// The trade and town a request is in, for the INT-033 count.
#[derive(Debug, Clone, Copy)]
pub struct Trade<'a> {
    /// The catalog category code, such as `hvac_repair`.
    pub category: &'a str,
    /// The catalog town code.
    pub town: &'a str,
    /// The trade as the homeowner reads it, such as "HVAC".
    pub label: &'a str,
}

/// What an answer to "How soon?" or to the emergency-or-regular choice did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// The texts queued now, in order.
    pub texts: Vec<Queued>,
    /// The urgency or choice read, `None` when the reply was neither (the question is the
    /// conversation's to ask again).
    pub read: Option<&'static str>,
    /// Whether the job was released for cards now (INT-029).
    pub released: bool,
    /// Whether the choice is due but waits for the SAFE reply: the conversation then calls
    /// [`offer_emergency_choice`] once SAFE is in (INT-005, INT-006).
    pub choice_after_safe: bool,
}

/// Asks "How soon do you need this?" in request `conversation` (INT-030); the conversation asks it
/// right after the category check.
///
/// # Errors
///
/// [`IntakeError::Database`], [`IntakeError::Template`] or [`IntakeError::Outbox`].
pub async fn ask_how_soon(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Queued, IntakeError> {
    let step = plain_step(secret, msg, settings);
    let language = request_language(db, conversation).await?;
    let subject = [conversation, msg.inbox_id];
    queue(db, &step, (HOW_SOON_TEMPLATE, language), &subject, &[]).await
}

/// [`ask_how_soon`] on the web chat page of chat session `session` (INT-030, TXT-034):
/// the same question, shown through `handlers::page_reply`; nothing is queued.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for another session or a request that is not a web request,
/// [`IntakeError::Database`] or [`IntakeError::Template`].
pub async fn ask_how_soon_for_page(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<PageReply, IntakeError> {
    let none = SecretString::from(String::new());
    let step = page_step(&none, msg, settings, session);
    let language = request_language(db, conversation).await?;
    match say(db, &step, conversation, (HOW_SOON_TEMPLATE, language), &[]).await? {
        Said::Page(reply) => Ok(reply),
        Said::Text(_) => Err(IntakeError::Outbox),
    }
}

/// Stores the "How soon?" answer as the urgent flag and card field (INT-030, CARD-007). Answer 4
/// asks the day, whatever came before; answer 1, or any other answer once a 911 text was answered
/// SAFE, leads to the emergency-or-regular choice ([`offer_choice`], INT-006); 2 and 3 send
/// nothing. While a 911 text still waits for SAFE the choice is never offered (INT-005):
/// `Answered::choice_after_safe` is then true and the conversation calls
/// [`offer_emergency_choice`] once the safe reply is in.
///
/// # Errors
///
/// As [`ask_how_soon`]; nothing is kept on an error.
pub async fn answer_how_soon(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    trade: &Trade<'_>,
    settings: Settings,
) -> Result<Answered, IntakeError> {
    let step = plain_step(secret, msg, settings);
    let (said, done) = answer_soon(db, &step, conversation, trade).await?;
    Ok(Answered {
        texts: queued(said),
        ..done
    })
}

/// What a page variant of the timing steps showed (INT-030, INT-006, INT-033): the
/// replies for the page in order, and what was read, as [`Answered`] says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageAnswered {
    /// The replies for the page, in order; never an outbox row.
    pub replies: Vec<PageReply>,
    /// As `Answered::read`.
    pub read: Option<&'static str>,
    /// As `Answered::choice_after_safe`: the conversation calls
    /// [`offer_emergency_choice_for_page`] once SAFE is in.
    pub choice_after_safe: bool,
}

/// [`answer_how_soon`] on the web chat page of chat session `session` (INT-030, INT-006, INT-033,
/// TXT-034): the same transitions (urgency, answer 4 and the day question, the night
/// count 0 and above, no choice while a SAFE hold waits), its words shown on the page; nothing is
/// queued.
///
/// # Errors
///
/// As [`ask_how_soon_for_page`]; nothing is kept on an error.
pub async fn answer_how_soon_for_page(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    (trade, settings): (&Trade<'_>, Settings),
) -> Result<PageAnswered, IntakeError> {
    page_ok(db, (session, conversation)).await?;
    let none = SecretString::from(String::new());
    let step = page_step(&none, msg, settings, session);
    let (said, done) = answer_soon(db, &step, conversation, trade).await?;
    Ok(PageAnswered {
        replies: shown(said),
        read: done.read,
        choice_after_safe: done.choice_after_safe,
    })
}

/// [`answer_how_soon`]'s transitions, whichever way the words go (INT-030, INT-006).
async fn answer_soon(
    db: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    trade: &Trade<'_>,
) -> Result<(Vec<Said>, Answered), IntakeError> {
    let msg = step.msg;
    let Some(urgency) = emergency::urgency(msg.inbound.words) else {
        return Ok((Vec::new(), answered(Vec::new(), None, false)));
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let ids = (conversation, msg.inbox_id);
    let answer = (HOW_SOON_QUESTION, urgency.code());
    crate::quote_callback::timing(&mut tx, ids, answer, msg.received_at).await?;
    let events = models::events(&mut tx, conversation).await?;
    let waiting = events
        .iter()
        .any(|e| e.text_queued_at.is_some() && e.safe_at.is_none());
    let had_911 = events.iter().any(|e| e.text_queued_at.is_some());
    let wants_choice = urgency != Urgency::ByDay && (urgency == Urgency::Today || had_911);
    let said = if urgency == Urgency::ByDay {
        let language = request_language(&mut tx, conversation).await?;
        let template = (NEEDED_BY_TEMPLATE, language);
        vec![say(&mut tx, step, conversation, template, &[]).await?]
    } else if wants_choice && !waiting {
        offer_choice(&mut tx, step, conversation, trade).await?
    } else {
        Vec::new()
    };
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    let mut done = answered(Vec::new(), Some(urgency.code()), false);
    done.choice_after_safe = wants_choice && waiting;
    Ok((said, done))
}

/// Offers the emergency-or-regular choice (INT-006, INT-033) to a request whose "How soon?" answer
/// came while a 911 text waited for SAFE (`Answered::choice_after_safe`); the conversation calls
/// it once the safe reply is in. Nothing is sent while the hold is still on (INT-005).
///
/// # Errors
///
/// As [`ask_how_soon`]; nothing is kept on an error.
pub async fn offer_emergency_choice(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    trade: &Trade<'_>,
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let step = plain_step(secret, msg, settings);
    Ok(queued(
        offer_after_safe(db, &step, conversation, trade).await?,
    ))
}

/// [`offer_emergency_choice`] on the web chat page of chat session `session` (INT-006, INT-033,
/// TXT-034): nothing while the hold is still on; nothing is queued.
///
/// # Errors
///
/// As [`ask_how_soon_for_page`]; nothing is kept on an error.
pub async fn offer_emergency_choice_for_page(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    (trade, settings): (&Trade<'_>, Settings),
) -> Result<Vec<PageReply>, IntakeError> {
    page_ok(db, (session, conversation)).await?;
    let none = SecretString::from(String::new());
    let step = page_step(&none, msg, settings, session);
    Ok(shown(
        offer_after_safe(db, &step, conversation, trade).await?,
    ))
}

/// The choice once no SAFE hold waits (INT-005, INT-006), whichever way the words go.
async fn offer_after_safe(
    db: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    trade: &Trade<'_>,
) -> Result<Vec<Said>, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    if models::release_state(&mut tx, conversation)
        .await?
        .waiting_safe
    {
        return Ok(Vec::new());
    }
    let said = offer_choice(&mut tx, step, conversation, trade).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(said)
}

/// Says the INT-006 choice, at night after the INT-033 count; with a night count of 0 only the
/// zero text goes and the job is stored as regular (INT-033).
async fn offer_choice(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    trade: &Trade<'_>,
) -> Result<Vec<Said>, IntakeError> {
    let at = step.msg.received_at;
    let n = emergency_count::count(tx, (trade.category, trade.town), at).await?;
    let offer = emergency_count::offer(at, n);
    let language = request_language(tx, conversation).await?;
    let n_text = n.to_string();
    let values = [("count", n_text.as_str()), ("trade", trade.label)];
    let mut texts = Vec::with_capacity(offer.templates.len());
    for template in offer.templates {
        texts.push(say(tx, step, conversation, (template, language), &values).await?);
    }
    if !offer.offered {
        let ids = (conversation, step.msg.inbox_id);
        let answer = (CHOICE_QUESTION, Choice::Regular.code());
        models::insert_answer(tx, ids, answer, at).await?;
    }
    Ok(texts)
}

/// Stores the emergency-or-regular choice (INT-006); on emergency every job the request has
/// opened (the first and each ALSO or SPLIT job) is marked one in `jobs` in the same transaction
/// ([`mark_jobs`], PICK-044, PICK-043), and released for cards at once when its other
/// conditions are met ([`release_emergency`], INT-029). Regular changes no job.
///
/// # Errors
///
/// [`IntakeError::Database`], [`IntakeError::UnknownRequest`] or [`IntakeError::Audit`].
pub async fn answer_choice(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
    conversation: Uuid,
) -> Result<Answered, IntakeError> {
    let Some(choice) = emergency::choice(msg.inbound.words) else {
        return Ok(answered(Vec::new(), None, false));
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let ids = (conversation, msg.inbox_id);
    let answer = (CHOICE_QUESTION, choice.code());
    crate::quote_callback::timing(&mut tx, ids, answer, msg.received_at).await?;
    if choice == Choice::Emergency {
        mark_jobs(&mut tx, conversation, msg.received_at).await?;
    }
    let released = choice == Choice::Emergency
        && release_emergency(&mut tx, conversation, msg.received_at).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(answered(Vec::new(), Some(choice.code()), released))
}

/// Releases an emergency job for cards (INT-029): once consent is recorded, no 911 text
/// waits for SAFE (INT-005), the homeowner chose emergency and the ZIP and area check stored her
/// town, it enqueues one [`EMERGENCY_RELEASED_KIND`] event for `quotes` per job with a stored
/// emergency card (one request-wide event while none is stored; [`enqueue_release`]),
/// before the trade questions, photos and the name-and-address question. `true` only when released by this call;
/// the conversation calls it again once the ZIP is in.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`], [`IntakeError::Database`] or [`IntakeError::Audit`].
pub async fn release_emergency(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let s = models::release_state(db, conversation).await?;
    if !(s.consented && !s.waiting_safe && s.emergency && s.property.is_some()) {
        return Ok(false);
    }
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let jobs = crate::cards_out::emergency_jobs(&mut tx, conversation).await?;
    let mut released = jobs.is_empty() && enqueue_release(&mut tx, conversation, None, at).await?;
    for job in jobs {
        released |= enqueue_release(&mut tx, conversation, Some(job), at).await?;
    }
    if released {
        audit_action(
            &mut tx,
            Actor::System,
            "intake.emergency_released",
            conversation,
        )
        .await?;
    }
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(released)
}

/// INT-029, PICK-044, PICK-043: marks every job request `conversation` has opened an
/// emergency in `jobs` (false to true only; a final job or one already marked is unchanged).
async fn mark_jobs(
    tx: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    for job in models::request_jobs(tx, conversation).await? {
        mark_emergency(tx, job, at)
            .await
            .map_err(|_| IntakeError::Job)?;
    }
    Ok(())
}

/// Enqueues one [`EMERGENCY_RELEASED_KIND`] event (INT-029): for job `job` under a key per
/// job, so each emergency job of a request (a SPLIT's two) is released once; with no job (the
/// request has no stored emergency card yet) one event for the whole request.
/// `true` when queued by this call.
async fn enqueue_release(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Option<Uuid>,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let (payload, key) = match job {
        Some(job) => (
            serde_json::json!({ "conversation": conversation, "job": job }),
            format!("{EMERGENCY_RELEASED_KIND}.{conversation}.{job}"),
        ),
        None => (
            serde_json::json!({ "conversation": conversation }),
            format!("{EMERGENCY_RELEASED_KIND}.{conversation}"),
        ),
    };
    let mut task = NewTask::new(EMERGENCY_RELEASED_KIND, payload, at);
    task.dedupe_key = Some(key);
    let queued = enqueue_task(tx, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(queued.is_some())
}

/// Whether request `conversation` has a 911 text still waiting for SAFE; while it does no job card
/// may go (INT-005). Card tasks check this as well as [`card_allowed`].
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] or [`IntakeError::Database`].
pub async fn safe_hold(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    Ok(models::release_state(db, conversation).await?.waiting_safe)
}

/// The stored "How soon?" answer code of a request, for the card field (INT-030, CARD-007).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn how_soon(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<String>, IntakeError> {
    models::latest_answer(db, conversation, HOW_SOON_QUESTION).await
}

/// The emergency events of a request, oldest first (INT-004, INT-005, INT-037).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn emergency_events(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<EmergencyEventRow>, IntakeError> {
    models::events(db, conversation).await
}

pub(super) fn answered(texts: Vec<Queued>, read: Option<&'static str>, released: bool) -> Answered {
    Answered {
        texts,
        read,
        released,
        choice_after_safe: false,
    }
}

pub(super) fn plain_step<'s, 'm>(
    secret: &'s SecretString,
    msg: &'s TextIn<'m>,
    settings: Settings,
) -> Step<'s, 'm> {
    Step {
        secret,
        msg,
        settings,
        check: Check::Clear,
        out: Out::Text,
        safety: TextKind::Request,
    }
}

/// A step whose words go to the page of chat session `session`. `none` is an empty
/// outbox key: a page step queues nothing, so it is never used.
pub(super) fn page_step<'s, 'm>(
    none: &'s SecretString,
    msg: &'s TextIn<'m>,
    settings: Settings,
    session: Uuid,
) -> Step<'s, 'm> {
    Step {
        out: Out::Page(session),
        ..plain_step(none, msg, settings)
    }
}
