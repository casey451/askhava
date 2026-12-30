//! The first reply to a request, the 911 screen, consent records and the pick's terms record.
//!
//! Every inbound text is screened against the 911 list first, and that match alone decides the 911
//! text. A new request, its consent text, consent record and audit rows are one transaction.
//! The consent text goes once per request and needs no reply. An opt-out changes no job's status.
//! Requirements: CON-001, CON-004, CON-005, CON-007, CON-012, CON-021, CON-026, CON-027, CON-028,
//! CON-029, CON-031, INT-002 to INT-005, INT-004, INT-020, INT-025, INT-026, INT-033, INT-037,
//! JOB-020, TERMS-001, TERMS-016, TERMS-033, TXT-011.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ai::api::{
    AiConfig, AiOff, CallScope, Intake, IntakeCall, IntakeReading, OpenTrades, Origin, Transport,
    read_scoped,
};
use laftly_core::api::database_failure as dberr;
use laftly_core::api::{Environment, NewTask, enqueue as enqueue_task, sha256_hex};
use laftly_jobs::api::{current, mark_emergency};
use laftly_messaging::api::{
    Detected, EmergencyFacts, Exemption, Language, Line, NewText, Relation, detect_opt_out,
    emergency_plan, enqueue, enqueue_exempt, load_lines, queue_paused_safety,
    queued_consent_digest, raise_emergency, render,
};
use laftly_ops::api::{Actor, AuditEntry, BannerBy, Change, Switch, audit, is_paused, show_banner};
use laftly_picks::api::{
    PicksError, TextPickDone, TextPickIn, terms_line, text_pick, withdraw_paused,
};
use laftly_privacy::api::ScrubbedText;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::consent_guard::{Delivery, TextKind, request_text};
use crate::conversation::{BUSINESS_SIGNUP_TEMPLATE, shows_business_intent};
use crate::emergency::{
    self, Check, Choice, Hazard, SafetyCallAsk, Urgency, beep_is_alarm, enqueue_safety_call,
    is_safe_reply, safety_call_trigger,
};
use crate::emergency_count;
use crate::handlers::{PageReply, page_reply};
use crate::models::{
    self, ConsentRecordRow, EmergencyEventRow, IntakeError, NewAcceptance, TermsAcceptanceRow,
    Warned,
};
use crate::rules::{
    CONSENT_CALL_TEMPLATE, CONSENT_TEMPLATE, DISCLOSURE_TEMPLATE, Inbound, Plan, SAFETY_TEMPLATE,
    Send, Settings, Then, consent_language, language_code, language_from_code, plan,
    wanted_language,
};
use crate::safety_text::{keep_page_language, safety_language, stored_language};

/// The INT-037 question to a smoke or CO alarm said only to beep.
pub const BEEP_TEMPLATE: &str = "beep_question";
/// The stored question ID of the INT-037 answer (`alarm` or `chirp`).
const BEEP_QUESTION: &str = "emergency_beep";
/// The `intake.emergency_event.matched` code of an INT-037 question asked.
const BEEP_EVENT: &str = "beep_question";
/// The banner cause subject of a web chat page message, not a task kind (TXT-024, WEB-007).
const PAGE_MESSAGE_SUBJECT: &str = "intake.web_chat_message";

/// One inbound text from a homeowner's number, as `messaging` passes it on (IDs and flags only).
#[derive(Debug, Clone, Copy)]
pub struct TextIn<'a> {
    /// Its `messaging.inbox` row.
    pub inbox_id: Uuid,
    /// The sender's vault contact ID, to whom texts go.
    pub contact: Uuid,
    /// The flags and scrubbed words.
    pub inbound: Inbound<'a>,
    /// When it arrived, from the caller's clock.
    pub received_at: Timestamp,
}

/// One text [`on_text`] queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Queued {
    /// Its `messaging.outbox` row.
    pub outbox_id: Uuid,
    /// The template it was rendered from.
    pub template: &'static str,
}

/// What [`on_text`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handled {
    /// The open request, if there is one.
    pub conversation: Option<Uuid>,
    /// The texts queued now, in the order they must be sent.
    pub texts: Vec<Queued>,
    /// What the conversation does next (CON-027).
    pub then: Then,
    /// What the 911-list screen did with this message (INT-002, INT-025, INT-037).
    pub screened: Screened,
}

/// What the 911-list screen did with one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screened {
    /// Nothing on the list.
    Clear,
    /// A 911-list match: the INT-004 warning is issued (by text, on the page, or refused and the
    /// call-back alert raised) and cards wait for SAFE (INT-004, INT-005).
    Matched(Hazard),
    /// A smoke or CO alarm said only to beep: the INT-037 question is queued.
    BeepAsked,
    /// The safe reply to a 911 text that was waiting for it (INT-025): the request continues
    /// (INT-024).
    Safe,
}

/// Which question a reply answers, as the conversation knows it (INT-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Any question but the name-and-address one, or none.
    Other,
    /// The name-and-address question, whose answer is never checked against the 911 list.
    NameAndAddress,
}

/// Handles one inbound text as [`receive_answer`] does with [`Asked::Other`], without the consent
/// record (CON-001, CON-027, INT-002). `secret` is the `ID_SECRET`. Other crates reach only
/// [`receive_text`] and [`receive_answer`].
///
/// # Errors
///
/// [`IntakeError::Database`], [`IntakeError::Template`], [`IntakeError::Outbox`] or
/// [`IntakeError::Audit`]; nothing is kept on an error.
#[cfg(test)]
pub async fn on_text(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<Handled, IntakeError> {
    handle(db, secret, msg, settings, Asked::Other).await
}

/// Where a step's words go: queued as texts, or shown on the web chat page of a chat
/// session, through `handlers::page_reply` (no outbox or email row, TXT-034).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    /// Queued in the outbox.
    Text,
    /// Shown on the page of this web chat session.
    Page(Uuid),
}

/// One reply a step made: a queued text or words for the page.
enum Said {
    Text(Queued),
    Page(PageReply),
}

/// One message being handled, with what the 911-list screen found, where its replies go and the
/// guard kind of its INT-004 text: `CarrierSafety` only from [`first_text_in`] and
/// [`open_request`], which run before there is a consent record, and `Request` otherwise.
struct Step<'s, 'm> {
    secret: &'s SecretString,
    msg: &'s TextIn<'m>,
    settings: Settings,
    check: Check,
    out: Out,
    safety: TextKind,
}

/// The screen and first reply (INT-002, INT-003, CON-001): the 911-list stem match runs
/// first and alone decides the 911 text (the caller's `emergency` flag is replaced, INT-026); a new
/// request gets the 911 text on a match, then the consent text; a reply in an open request goes
/// to [`screen_reply`]. Opt-outs and HELP were answered by `messaging` and get nothing. The plan's
/// consent input is [`consent_sent`]: a carrier text into a request with no `sms` record
/// of its own goes to [`first_text_in`].
async fn handle(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
    asked: Asked,
) -> Result<Handled, IntakeError> {
    let check = emergency::check(msg.inbound.words, asked == Asked::NameAndAddress);
    let inbound = Inbound {
        emergency: matches!(check, Check::Match(_)),
        ..msg.inbound
    };
    let open = models::open_conversation(db, msg.contact).await?;
    let sent = consent_sent(db, open).await?;
    let decided = plan(sent, &inbound, settings);
    if decided.then == Then::Nothing {
        return Ok(handled(open, Vec::new(), decided.then, Screened::Clear));
    }
    let step = Step {
        secret,
        msg,
        settings,
        check,
        out: Out::Text,
        safety: TextKind::Request,
    };
    if open.is_none() && check == Check::Clear && shows_business_intent(msg.inbound.words) {
        return business_reply(db, &step).await;
    }
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let done = match open {
        None => open_request(&mut tx, &step, &decided).await?,
        Some(id) => Some(into_open(&mut tx, &step, (id, sent), (&inbound, decided.then)).await?),
    };
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    if let Some(done) = done {
        return Ok(done);
    }
    // Lost the race to open one: the winner's request takes this text as any open request does,
    // a first carrier text into a web-opened one included (CON-001).
    let id = models::open_conversation(db, msg.contact)
        .await?
        .ok_or(IntakeError::Database)?;
    let sent = consent_sent(db, Some(id)).await?;
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let then = plan(sent, &inbound, settings).then;
    let done = into_open(&mut tx, &step, (id, sent), (&inbound, then)).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(done)
}

/// `rules::plan`'s consent input (CON-001, CON-005, CON-027): whether the open request has
/// an `sms` record of its own ([`may_text_request`]), so a web-opened request (`web_chat` records
/// only) gets the consent text and its record from her first text. A request with no record at
/// all, which only this crate's tests' [`on_text`] opens (every other opening writes its record in
/// its own transaction), keeps "consent sent".
async fn consent_sent(db: &mut PgConnection, open: Option<Uuid>) -> Result<bool, IntakeError> {
    match open {
        None => Ok(false),
        Some(id) => Ok(models::sms_consented(db, id).await? || !has_consent_record(db, id).await?),
    }
}

/// The homeowner's first text into a request opened on the web, which has no `sms` record yet
/// (CON-001, CON-005, INT-004). The conversation row is locked (`SELECT ... FOR UPDATE`)
/// and the record checked again, so of two racing first texts only one queues the consent text
/// (under this text's ID, after the INT-004 text on a 911-list match) and gets the `sms` record
/// [`receive_answer`] appends; then the text goes on as a reply. The loser is a plain reply.
/// Its INT-004 text (a match, or alarm answer 2 to an INT-037 question) is screened before the
/// `sms` record exists, so it asks the guard as `TextKind::CarrierSafety`.
async fn first_text_in(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    inbound: &Inbound<'_>,
) -> Result<Handled, IntakeError> {
    if !models::lock_conversation(tx, id).await? {
        return Err(IntakeError::UnknownRequest);
    }
    let then = plan(true, inbound, step.settings).then;
    if models::sms_consented(tx, id).await? {
        return screen_reply(tx, step, id, then).await;
    }
    let step = &Step {
        safety: TextKind::CarrierSafety,
        ..*step
    };
    let consent = plan(false, inbound, step.settings);
    let (template, language) = consent_of(&consent);
    let matched = matches!(step.check, Check::Match(_));
    let mut done = if matched {
        screen_reply(tx, step, id, then).await?
    } else {
        handled(Some(id), Vec::new(), then, Screened::Clear)
    };
    request_text(tx, Some(id), TextKind::CarrierConsent).await?;
    let subject = [id, step.msg.inbox_id];
    done.texts
        .push(queue(tx, step, (template, language), &subject, &[]).await?);
    if !matched {
        let rest = screen_reply(tx, step, id, then).await?;
        done.texts.extend(rest.texts);
        done.screened = rest.screened;
    }
    Ok(done)
}

fn handled(conversation: Option<Uuid>, texts: Vec<Queued>, then: Then, s: Screened) -> Handled {
    Handled {
        conversation,
        texts,
        then,
        screened: s,
    }
}

/// For tests: a live text comes in through `replies::receive_raw_reply`, which calls
/// [`receive_answer`].
/// Handles one inbound homeowner text: [`on_text`] and, when this text opened the request, its
/// consent record (this text's ID and time, channel `sms`, the consent-text version), in one
/// transaction (CON-005). A reply in an open request, an opt-out and a HELP keyword record
/// nothing, so no reply is ever a consent event. The entry point for every inbound text whose
/// open question is not the name-and-address one.
///
/// # Errors
///
/// As [`on_text`]; nothing is kept on an error.
pub async fn receive_text(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<Handled, IntakeError> {
    receive_answer(db, secret, msg, settings, Asked::Other).await
}

/// As [`receive_text`], for a reply to question `asked`: the answer to the name-and-address
/// question is never checked against the 911 list (INT-002).
///
/// # Errors
///
/// As [`on_text`]; nothing is kept on an error.
pub async fn receive_answer(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    settings: Settings,
    asked: Asked,
) -> Result<Handled, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let handled = handle(&mut tx, secret, msg, settings, asked).await?;
    let sent = handled.texts.iter().find(|q| is_consent(q.template));
    if let (Some(consent), Some(id)) = (sent, handled.conversation) {
        record_sms(&mut tx, *consent, (id, msg)).await?;
    }
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(handled)
}

/// The `sms` consent record of carrier text `msg` in request `id` (CON-005): this text's ID
/// and time and the version of the queued SMS. Its language can differ from the web chat's.
async fn record_sms(
    tx: &mut PgConnection,
    consent: Queued,
    (id, msg): (Uuid, &TextIn<'_>),
) -> Result<(), IntakeError> {
    let row = models::conversation(tx, id)
        .await?
        .ok_or(IntakeError::Database)?;
    let (language, digest) = queued_consent_digest(tx, consent.outbox_id)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    let version = version_from_digest(consent.template, language, &digest);
    let ids = (row.homeowner_id, id, msg.inbox_id);
    models::record_consent(tx, ids, &version, msg.received_at).await
}

/// Her first carrier text into web-opened request `id` that a reply step answers before the
/// screen (a LIST, an under-18 stop, a close, a "<n> YES" pick, a check-in or HELP-window answer):
/// as [`first_text_in`], with the row locked and the record checked again, the consent
/// text is queued under this text's ID and the `sms` record appended, so the request can be texted
/// from then on. `None` when the request has its `sms` record (or no record at all), is
/// closed, or another text won the race. The caller skips opt-outs, HELP and 911-list matches,
/// which keep their own order (INT-002, INT-004).
///
/// # Errors
///
/// As [`on_text`]; nothing is kept on an error.
pub(crate) async fn consent_on_first_reply(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (id, settings): (Uuid, Settings),
) -> Result<Option<Queued>, IntakeError> {
    if !models::lock_conversation(tx, id).await?
        || models::sms_consented(tx, id).await?
        || !has_consent_record(tx, id).await?
    {
        return Ok(None);
    }
    let inbound = Inbound {
        emergency: false,
        ..msg.inbound
    };
    let (template, language) = consent_of(&plan(false, &inbound, settings));
    let step = plain_step(secret, msg, settings);
    request_text(tx, Some(id), TextKind::CarrierConsent).await?;
    let queued = queue(tx, &step, (template, language), &[id, msg.inbox_id], &[]).await?;
    record_sms(tx, queued, (id, msg)).await?;
    Ok(Some(queued))
}

/// INT-020, CON-001: a would-be first message showing business intent gets one text, the
/// sign-up link with the brand and the STOP/HELP line, and opens no request, queues no consent
/// text and records no consent (`Then::Nothing`).
async fn business_reply(
    db: &mut PgConnection,
    step: &Step<'_, '_>,
) -> Result<Handled, IntakeError> {
    let inbound = step.msg.inbound;
    let wanted = wanted_language(inbound.words, inbound.ai_spanish);
    let language = consent_language(wanted, step.settings.spanish_conversations_on);
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    request_text(&mut tx, None, TextKind::BusinessSignup).await?;
    let subject = [step.msg.inbox_id];
    let text = (BUSINESS_SIGNUP_TEMPLATE, language);
    let queued = queue(&mut tx, step, text, &subject, &[]).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(handled(None, vec![queued], Then::Nothing, Screened::Clear))
}

/// Whether `template` is a consent text template.
fn is_consent(template: &str) -> bool {
    template == CONSENT_TEMPLATE || template == CONSENT_CALL_TEMPLATE
}

/// Opens the request and queues the plan's texts in order, then the INT-037 question on a
/// beeping alarm, and records a 911-list match; `None` when another message opened it first, so
/// its consent text is not sent twice (CON-027).
async fn open_request(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    decided: &Plan,
) -> Result<Option<Handled>, IntakeError> {
    let msg = step.msg;
    let (template, language) = consent_of(decided);
    let homeowner = models::homeowner_for(tx, msg.contact, msg.received_at).await?;
    let ids = (homeowner, msg.inbox_id);
    let names = (language_code(language), template);
    let Some(id) = models::open(tx, ids, names, msg.received_at).await? else {
        return Ok(None);
    };
    let mut texts = Vec::with_capacity(decided.texts.len() + 1);
    for send in &decided.texts {
        let (template, language, subject, kind) = match *send {
            Send::Safety(language) => (
                check_template(step.check),
                language,
                vec![id, msg.inbox_id],
                TextKind::CarrierSafety,
            ),
            Send::Consent { template, language } => {
                (template, language, vec![id], TextKind::CarrierConsent)
            }
        };
        request_text(tx, Some(id), kind).await?;
        let reply = consent_exemption(template, msg.received_at);
        texts.push(queue_as(tx, step, (template, language), (&subject, &[]), reply).await?);
    }
    let screened = match step.check {
        Check::Match(hazard) => record_match(tx, step, id, hazard, Warned::Text).await?,
        Check::BeepQuestion => {
            let mut said = Vec::new();
            let asked = ask_beep(tx, step, id, language, &mut said).await?;
            texts.extend(queued(said));
            asked
        }
        Check::Clear => Screened::Clear,
    };
    audit_action(tx, Actor::Homeowner(homeowner), "intake.consent_sent", id).await?;
    Ok(Some(handled(Some(id), texts, decided.then, screened)))
}

/// The 911 text of what the screen found (INT-004).
fn check_template(found: Check) -> &'static str {
    match found {
        Check::Match(hazard) => hazard.template(),
        Check::BeepQuestion | Check::Clear => SAFETY_TEMPLATE,
    }
}

/// CON-001, QH-004: the consent text that opens a request is a direct reply to her
/// own first text, so it goes at any hour for 15 minutes from `inbound_at`, right after a night
/// 911 text instead of the next morning; every other text of the plan waits for 8 a.m.
fn consent_exemption(template: &str, inbound_at: Timestamp) -> Option<Exemption> {
    is_consent(template).then_some(Exemption::DirectReply { inbound_at })
}

/// Renders and queues one text to the message's sender under `subject` (TXT-011).
async fn queue(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    (template, language): (&'static str, Language),
    subject: &[Uuid],
    values: &[(&str, &str)],
) -> Result<Queued, IntakeError> {
    queue_as(tx, step, (template, language), (subject, values), None).await
}

/// [`queue`] with the QH-004 exemption `exemption` stored on the row when set
/// (`messaging::api::enqueue_exempt`), as for the consent text of a new request.
async fn queue_as(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    (template, language): (&'static str, Language),
    (subject, values): (&[Uuid], &[(&str, &str)]),
    exemption: Option<Exemption>,
) -> Result<Queued, IntakeError> {
    let spanish_on = step.settings.spanish_conversations_on;
    let body = render(template, language, spanish_on, values)
        .map_err(|_| IntakeError::Template)?
        .body;
    let body = crate::reply_disclosure::before_question(step.msg.contact, &body);
    let text = NewText {
        template_id: template,
        subject,
        recipient: step.msg.contact,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = match exemption {
        Some(exemption) => enqueue_exempt(tx, step.secret, &text, exemption).await,
        None => enqueue(tx, step.secret, &text).await,
    };
    let (outbox_id, _) = queued.map_err(|_| IntakeError::Outbox)?;
    Ok(Queued {
        outbox_id,
        template,
    })
}

mod screening;
pub use screening::{PageScreened, page_warned, screen_for_page};
use screening::{
    ask_beep, consent_of, page_ok, queued, record_match, say, screen_reply, shown,
    version_from_digest,
};
pub(crate) use screening::{audit_action, consent_version, start_hold, warning};

mod urgency;
pub use urgency::{
    Answered, EMERGENCY_RELEASED_KIND, HOW_SOON_TEMPLATE, NEEDED_BY_TEMPLATE, PageAnswered, Trade,
    answer_choice, answer_how_soon, answer_how_soon_for_page, ask_how_soon, ask_how_soon_for_page,
    emergency_events, how_soon, offer_emergency_choice, offer_emergency_choice_for_page,
    release_emergency, safe_hold,
};
use urgency::{page_step, plain_step};

/// The language a request's texts use (CON-026); `zip_step` reads it too.
pub(crate) async fn request_language(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Language, IntakeError> {
    let row = models::conversation(db, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    Ok(language_from_code(&row.language))
}

/// The CON-027 line ("Laftly is a local service. Our texts are automated. ...") that goes before
/// the next intake question when a reply asks who this is, in the request's language.
///
/// # Errors
///
/// [`IntakeError::Template`] if the compiled-in texts are broken.
pub fn disclosure(
    language: Language,
    spanish_conversations_on: bool,
) -> Result<String, IntakeError> {
    render(DISCLOSURE_TEMPLATE, language, spanish_conversations_on, &[])
        .map(|t| t.body)
        .map_err(|_| IntakeError::Template)
}

/// The stored conversation row.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn conversation(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<models::ConversationRow>, IntakeError> {
    models::conversation(db, id).await
}

/// The stored rows of the requests `ids` ([`conversation`]), oldest first, read in one statement;
/// an unknown ID is left out (PRIV-031).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn conversations(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<models::ConversationRow>, IntakeError> {
    models::conversations(db, ids).await
}

/// The consent records of a request, oldest first (CON-005, CON-022).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn consent_records(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<ConsentRecordRow>, IntakeError> {
    models::consent_records(db, conversation).await
}

/// The consent records of every request of `conversations`, oldest first, read in one statement
/// (CON-005, CON-022, PRIV-031).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn consent_records_of(
    db: &mut PgConnection,
    conversations: &[Uuid],
) -> Result<Vec<ConsentRecordRow>, IntakeError> {
    models::consent_records_of(db, conversations).await
}

/// Whether a job card may go out for a request: only once its consent is recorded (CON-007). The
/// caller sending a card checks this first. This gates text-delivered cards only; CON-007's
/// web-chat request with no verified mobile number (no texts needed) has no consent record and
/// is the card task's to allow, not this gate's.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn card_allowed(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    Ok(!models::consent_records(db, conversation).await?.is_empty())
}

/// CON-005: either channel counts here. Only sms_consented permits a carrier text.
async fn has_consent_record(db: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.consent_record WHERE conversation_id = $1) AS \"ok!\"",
        id
    )
    .fetch_one(db)
    .await
    .map_err(dberr(IntakeError::Database))
}

/// Whether vault contact `contact` may be texted as a homeowner: only someone who wrote first and
/// so has an `sms` consent record (a `web_chat` record never counts); a tenant or
/// on-site contact never has one (CON-021). Only for a caller with no request in hand, the
/// owner's help reply; request texts use [`may_text_request`]. It covers
/// homeowner request texts only and ignores opt-outs: required HELP and opt-out confirmations
/// and the suppression list are decided by the send path, not by this gate.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn may_text(db: &mut PgConnection, contact: Uuid) -> Result<bool, IntakeError> {
    models::contact_consented(db, contact).await
}

/// Whether request `conversation` may be texted (CON-005, CON-007, CON-021): only with an
/// `sms` consent record of its own, from her own inbound text; a `web_chat` record never counts.
/// It decides `rules::plan`'s consent input.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn may_text_request(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    models::sms_consented(db, conversation).await
}

/// How a pick accepted the homeowner terms (TERMS-001, TERMS-033).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermsChannel {
    /// The Pick button on the private quote page (PICK-016).
    QuotePage,
    /// A "<number> YES" reply to a text ending with the terms line (PICK-046, TXT-031).
    TextPick {
        /// The inbound text that picked.
        inbox_id: Uuid,
    },
}

/// One homeowner terms acceptance at a pick, as the picks module records it (TERMS-033).
#[derive(Debug, Clone, Copy)]
pub struct TermsAcceptance<'a> {
    /// The request.
    pub conversation: Uuid,
    /// The pick that accepted.
    pub pick: Uuid,
    /// The document code, such as `homeowner_terms`.
    pub document: &'a str,
    /// The published version.
    pub version: &'a str,
    /// The exact published text of that version; only its SHA256 is stored.
    pub published_text: &'a str,
    /// The language the terms were shown in.
    pub language: Language,
    /// Quote page or text pick.
    pub channel: TermsChannel,
    /// The assent line shown beside the pick ("By picking, you agree to the Terms").
    pub assent_line: &'a str,
    /// When the pick was made.
    pub accepted_at: Timestamp,
}

/// Records a homeowner terms acceptance at a pick: one row holding the document, version, SHA256
/// of the published text, language, channel, assent line, time, request and pick, and the inbound
/// text for a text pick (TERMS-001, TERMS-016, TERMS-033). Only a pick calls this; no
/// consent text or reply does. Returns `false` when this pick's acceptance is already stored.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] when the request does not exist; [`IntakeError::Database`]
/// when a value breaks the table's checks or the call fails.
pub async fn record_terms_acceptance(
    db: &mut PgConnection,
    a: &TermsAcceptance<'_>,
) -> Result<bool, IntakeError> {
    let (channel, inbox) = match a.channel {
        TermsChannel::QuotePage => ("quote_page", None),
        TermsChannel::TextPick { inbox_id } => ("text_pick", Some(inbox_id)),
    };
    let text_sha256 = sha256_hex(a.published_text);
    let row = NewAcceptance {
        conversation: a.conversation,
        pick: a.pick,
        document: a.document,
        version: a.version,
        text_sha256: &text_sha256,
        language: language_code(a.language),
        channel,
        assent_line: a.assent_line,
        inbox,
        at: a.accepted_at,
    };
    if models::insert_acceptance(db, &row).await? {
        return Ok(true);
    }
    match models::conversation(db, a.conversation).await? {
        Some(_) => Ok(false),
        None => Err(IntakeError::UnknownRequest),
    }
}

/// The homeowner terms acceptances of a request, oldest first (TERMS-016).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn terms_acceptances(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<TermsAcceptanceRow>, IntakeError> {
    models::acceptances(db, conversation).await
}

/// The event an opt-out from a number with a live job enqueues (CON-028, CON-029):
/// its handlers send the "still open" line by email, show it on the quote page and
/// withdraw a paused job's waiting pick. Payload: `conversation`, `jobs`, `paused`, `inbox`.
pub const OPTED_OUT_LIVE_KIND: &str = "intake.opted_out_live_job";

mod active_jobs;
pub use active_jobs::{
    MessageCall, MessageReading, OptOutJobs, PublishedTerms, answer_text_pick, on_opt_out,
    paused_by_homeowner, read_message, sole_cancel,
};
use active_jobs::{hold_event, into_open};
pub(crate) use active_jobs::{live_jobs, pick_error};
