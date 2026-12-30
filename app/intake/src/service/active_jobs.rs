//! Handles picks and cancellations for active jobs.
//! Requirements: AI-008, AI-021, AI-028, AI-029, CON-001, CON-005, CON-008, CON-009, CON-012, CON-028, CON-029, INT-004, INT-005, INT-021, JOB-020, PICK-015, PICK-016, PICK-031, PICK-032, PICK-036, TERMS-016, TERMS-033.

use super::*;

/// What [`on_opt_out`] did for an opt-out from a number with a live job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptOutJobs {
    /// The open request.
    pub conversation: Uuid,
    /// Its live jobs (any status before a final one), none of which changed status (CON-012).
    pub jobs: Vec<Uuid>,
    /// Whether the text was a sole-word CANCEL or CANCELAR, which paused them (CON-029).
    pub paused: bool,
    /// The [`OPTED_OUT_LIVE_KIND`] task, `None` when this inbox row already queued it.
    pub task: Option<i64>,
}

/// Whether `words` is only CANCEL or CANCELAR, in any case or punctuation (CON-029), read
/// by `messaging`'s own opt-out detector, so every text it lists as the sole word CANCEL or
/// CANCELAR ("C A N C E L", a hidden character inside the word) also pauses her jobs: one
/// normalization, never a second one that drifts from the listing (CON-008).
#[must_use]
pub fn sole_cancel(words: &str) -> bool {
    matches!(
        detect_opt_out(words),
        Some(Detected::Word("cancel" | "cancelar"))
    )
}

/// Handles an opt-out text `messaging` has already listed and confirmed (CON-012, CON-028, CON-029,
/// JOB-020). With no open request or no live job it does nothing (`None`). Otherwise,
/// in one transaction under the homeowner lock, it changes no job status, sends no text (the
/// confirmation stays bare, CON-009), marks every live job paused by the homeowner on a sole-word
/// CANCEL or CANCELAR, and enqueues one [`OPTED_OUT_LIVE_KIND`] task per inbox row. A text that is
/// not an opt-out does nothing.
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Audit`] or [`IntakeError::Database`].
pub async fn on_opt_out(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
) -> Result<Option<OptOutJobs>, IntakeError> {
    let found = models::open_conversation(db, msg.contact).await?;
    let Some(conversation) = found.filter(|_| msg.inbound.opt_out) else {
        return Ok(None);
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let jobs = live_jobs(&mut tx, conversation).await?;
    if jobs.is_empty() {
        return Ok(None);
    }
    let paused = sole_cancel(msg.inbound.words);
    if paused {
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
    }
    let payload = serde_json::json!({
        "conversation": conversation, "jobs": jobs, "paused": paused, "inbox": msg.inbox_id,
    });
    let mut task = NewTask::new(OPTED_OUT_LIVE_KIND, payload, msg.received_at);
    task.dedupe_key = Some(format!("{OPTED_OUT_LIVE_KIND}.{}", msg.inbox_id));
    let task = enqueue_task(&mut tx, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(Some(OptOutJobs {
        conversation,
        jobs,
        paused,
        task,
    }))
}

/// The request's jobs before a final status (CON-028's "live job"), as `on_opt_out` and
/// `resubscribe`'s repeat-cancel pause read them.
pub(crate) async fn live_jobs(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<Uuid>, IntakeError> {
    let mut live = Vec::new();
    for job in models::request_jobs(db, conversation).await? {
        let status = current(db, job).await.map_err(|_| IntakeError::Job)?.status;
        if !status.is_final() {
            live.push(job);
        }
    }
    Ok(live)
}

/// Whether job `job` is paused by the homeowner (CON-029): while it is, no new pick, Confirm,
/// charge or release happens for it; quotes still arrive and timers keep running.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn paused_by_homeowner(db: &mut PgConnection, job: Uuid) -> Result<bool, IntakeError> {
    models::is_paused(db, job).await
}

/// The published homeowner Terms a text pick accepts: its version and exact text (TERMS-016).
#[derive(Debug, Clone, Copy)]
pub struct PublishedTerms<'a> {
    /// The published version.
    pub version: &'a str,
    /// The exact published text; only its SHA256 is stored.
    pub text: &'a str,
}

/// Handles a "<number> YES" text from the homeowner's own phone (PICK-015, PICK-016, PICK-031,
/// PICK-032, PICK-036, CON-029): under the homeowner lock, `picks` plans and acts on her open
/// request's live jobs, each with its CANCEL pause, so a paused job takes no new pick; a pick
/// stores one terms acceptance with channel `text_pick` and this inbound text (TERMS-016,
/// TERMS-033). `None` for a text that is not a pick, an opt-out or HELP, a number with no open
/// request (another phone gets nothing), or a pick the job moved away from.
///
/// # Errors
///
/// [`IntakeError::Job`], [`IntakeError::Template`], [`IntakeError::Outbox`],
/// [`IntakeError::Audit`] or [`IntakeError::Database`]; nothing is kept on an error.
pub async fn answer_text_pick(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (settings, terms): (Settings, &PublishedTerms<'_>),
) -> Result<Option<TextPickDone>, IntakeError> {
    let found = models::open_conversation(db, msg.contact).await?;
    let in_scope = !msg.inbound.opt_out && !msg.inbound.help;
    let Some(conversation) = found.filter(|_| in_scope) else {
        return Ok(None);
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let mut jobs = Vec::new();
    for job in live_jobs(&mut tx, conversation).await? {
        jobs.push((job, models::is_paused(&mut tx, job).await?));
    }
    let language = request_language(&mut tx, conversation).await?;
    let input = TextPickIn {
        contact: msg.contact,
        inbox: msg.inbox_id,
        words: msg.inbound.words,
        jobs: &jobs,
        language: (language, settings.spanish_conversations_on),
        actor: Actor::Homeowner(homeowner),
        at: msg.received_at,
    };
    let done = match text_pick(&mut tx, secret, &input).await {
        Ok(Some(done)) => done,
        Ok(None) | Err(PicksError::MovedOn) => return Ok(None),
        Err(e) => return Err(pick_error(&e)),
    };
    if let Some(pick) = done.pick {
        let acceptance = TermsAcceptance {
            conversation,
            pick,
            document: "homeowner_terms",
            version: terms.version,
            published_text: terms.text,
            language,
            channel: TermsChannel::TextPick {
                inbox_id: msg.inbox_id,
            },
            assent_line: terms_line(language),
            accepted_at: msg.received_at,
        };
        record_terms_acceptance(&mut tx, &acceptance).await?;
    }
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(Some(done))
}

/// The intake error for a `picks` failure.
pub(crate) fn pick_error(e: &PicksError) -> IntakeError {
    match e {
        PicksError::Job | PicksError::Quotes | PicksError::MovedOn => IntakeError::Job,
        PicksError::Template => IntakeError::Template,
        PicksError::Outbox => IntakeError::Outbox,
        PicksError::Audit => IntakeError::Audit,
        PicksError::Database | PicksError::Verify => IntakeError::Database,
    }
}

/// One inbound message to read (AI-028, AI-029): the request, the message and when it came, the
/// web-chat session it came from (none for a text), her scrubbed words and the open trades.
#[derive(Debug)]
pub struct MessageCall<'a> {
    /// The request (conversation) the message belongs to.
    pub conversation: Uuid,
    /// The inbound message's ID: the call's subject and its reading budget.
    pub message: Uuid,
    /// When the message came; a later answer in the request means its step moved on.
    pub received_at: Timestamp,
    /// The web-chat session, or none for a text.
    pub web_chat: Option<Uuid>,
    /// Her scrubbed words.
    pub text: &'a ScrubbedText,
    /// The trades open in the catalog.
    pub open: &'a OpenTrades,
}

/// What reading one inbound message came to (AI-028, AI-029).
#[derive(Debug, Clone, PartialEq)]
pub enum MessageReading {
    /// The consent text has not gone or the ZIP and area check has not passed: no AI call.
    NotYet,
    /// The step runs on the AI-off path (INT-021), nothing said about why.
    AiOff(AiOff),
    /// A reading for a step that is still current: the caller applies it.
    Current(IntakeReading),
    /// A reading that came back after its step moved on: recorded, never applied.
    Discarded,
}

/// What a request holds before a reading may be asked for (AI-028, AI-021).
struct ReadFacts {
    pub(super) contact: Uuid,
    pub(super) job: Option<Uuid>,
    pub(super) ready: bool,
    pub(super) verified: bool,
}

/// The request's facts on one short connection (AI-028, AI-029): consent text gone (an `sms`
/// record, or for web chat the `web_chat` record made at code check), the area check passed (a
/// property with a ZIP), the newest job, the homeowner's vault contact and whether the session's
/// code is verified.
async fn read_facts(
    db: &mut PgConnection,
    msg: &MessageCall<'_>,
) -> Result<Option<ReadFacts>, IntakeError> {
    let row = sqlx::query!(
        r#"SELECT h.contact_id,
             COALESCE(c.job_id, (SELECT j.job_id FROM intake.request_job j
               WHERE j.conversation_id = c.id ORDER BY j.opened_at DESC LIMIT 1)) AS job_id,
             (c.closed_at IS NULL
              AND EXISTS (SELECT 1 FROM intake.consent_record r WHERE r.conversation_id = c.id
                AND r.channel = CASE WHEN $2::uuid IS NULL THEN 'sms' ELSE 'web_chat' END)
              AND EXISTS (SELECT 1 FROM intake.property p
                WHERE p.homeowner_id = c.homeowner_id AND p.zip IS NOT NULL)) AS "ready!",
             EXISTS (SELECT 1 FROM intake.web_chat_session s WHERE s.id = $2
               AND s.conversation_id = c.id AND s.verified_at IS NOT NULL) AS "verified!"
           FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id
           WHERE c.id = $1"#,
        msg.conversation,
        msg.web_chat
    )
    .fetch_optional(db)
    .await
    .map_err(dberr(IntakeError::Database))?;
    Ok(row.map(|r| ReadFacts {
        contact: r.contact_id,
        job: r.job_id,
        ready: r.ready,
        verified: r.verified,
    }))
}

/// Whether the step a reading was asked for is still current (AI-029): the request is open and
/// has no answer newer than the message.
///
/// AI-028: the second opinion on a keyword trade reads her first description, which no later
/// message replaces, so its reading also stands while its own hand-off waits, untaken, and the trade
/// is unsettled; `ai_turn::claim` still lets one turn take the step.
async fn still_current(db: &mut PgConnection, msg: &MessageCall<'_>) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.conversation c WHERE c.id = $1
             AND c.closed_at IS NULL AND (NOT EXISTS (SELECT 1 FROM intake.intake_answer a
               WHERE a.conversation_id = c.id AND a.answered_at > $2)
             OR (EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
                 AND a.question_id = 'trade_reading')
               AND EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
                 AND a.question_id = $3)
               AND NOT EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
                 AND (a.question_id = 'trade_opinion'
                   OR (a.question_id = $3 AND a.choice = 'taken')))))) AS "current!""#,
        msg.conversation,
        msg.received_at.to_sqlx() as _,
        format!("ai_turn.{}", msg.message.simple())
    )
    .fetch_one(db)
    .await
    .map_err(dberr(IntakeError::Database))
}

/// Reads one inbound message through the gated pool entry (AI-008, AI-021, AI-028, AI-029):
/// no AI call before the consent text and the area check; the call is scoped
/// to the request, its job, her vault contact (which a verified web chat shares with her texts)
/// and the message's reading budget; no connection is held while the AI answers; the reading is
/// returned only if its step is still current on a new connection, otherwise discarded.
/// `ai_turn` calls it for both the texts and the web chat.
///
/// # Errors
///
/// [`IntakeError::Database`] when a read, a reservation or the call record fails.
pub async fn read_message<T: Transport>(
    pool: &PgPool,
    ai: (&T, &AiConfig, Environment),
    msg: &MessageCall<'_>,
) -> Result<MessageReading, IntakeError> {
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    let facts = read_facts(&mut db, msg).await?;
    drop(db);
    let Some(facts) = facts.filter(|f| f.ready) else {
        return Ok(MessageReading::NotYet);
    };
    let origin = match msg.web_chat {
        None => Origin::Text,
        Some(_) => Origin::WebChat {
            code_verified: facts.verified,
        },
    };
    let call = IntakeCall {
        subject: msg.message,
        origin,
        text: msg.text,
        open: msg.open,
    };
    let scope = CallScope {
        conversation: msg.conversation,
        job: facts.job,
        contact: Some(facts.contact),
        step: laftly_ai::api::Step::Reading {
            message: msg.message,
        },
    };
    let reading = match read_scoped(pool, ai, &call, &scope)
        .await
        .map_err(|_| IntakeError::Database)?
    {
        Intake::Reading(reading) => reading,
        Intake::AiOff(off) => return Ok(MessageReading::AiOff(off)),
    };
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    Ok(if still_current(&mut db, msg).await? {
        MessageReading::Current(reading)
    } else {
        MessageReading::Discarded
    })
}

/// INT-005: stores the hold event of [`start_hold`] with request `conversation`'s
/// row locked for the caller's transaction, the lock `cards_out`'s send takes before it reads the
/// hold again, so a hold and a card send never pass each other.
pub(super) async fn hold_event(
    tx: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
    matched: &str,
    (at, warned): (Timestamp, Warned),
) -> Result<(), IntakeError> {
    models::lock_conversation(tx, conversation).await?;
    crate::quote_callback::hazard(tx, (conversation, inbox), matched, Some((at, warned)), at).await
}

/// CON-001, CON-005, INT-004: a text into open request `id`, the same choice for
/// the first try and the retry after losing the race to open one: a first carrier text into a
/// request with no `sms` record ([`first_text_in`]: the consent text, the record and, on a
/// 911-list match, the INT-004 text first), otherwise a reply ([`screen_reply`]).
pub(super) async fn into_open(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    (id, sent): (Uuid, bool),
    (inbound, then): (&Inbound<'_>, Then),
) -> Result<Handled, IntakeError> {
    if sent {
        screen_reply(tx, step, id, then).await
    } else {
        first_text_in(tx, step, id, inbound).await
    }
}
