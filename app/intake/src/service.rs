//! The first reply to a request, the 911-list screen on every message, its consent record and the
//! terms acceptance at a pick (CON-001, CON-005, CON-007, CON-021, CON-026, CON-027, CON-031,
//! INT-002 to INT-005, INT-025, INT-026, INT-037, TERMS-001, TERMS-016, TERMS-033; rust brain R11).
//!
//! [`receive_text`] runs after `messaging` has handled dedupe, opt-outs and HELP
//! (`docs/architecture.md` section 8). The 911-list stem match ([`crate::emergency::check`]) runs
//! first on every message and alone decides the INT-004 text; the AI's reading never does
//! (INT-026). For a contact with no open request it opens one and queues, in one transaction with
//! its consent record, emergency event and audit rows, the 911 text on a match and then the
//! consent text, each under a key derived from the request (TXT-011). A reply in an open request
//! gets the 911 text on a match, the INT-037 question on a beeping alarm, or ends the SAFE hold
//! (INT-005, INT-025); nothing waits for a consent reply (CON-004, D-419). The urgency, choice and
//! release steps follow: [`ask_how_soon`], [`answer_how_soon`] (with the INT-033 night count),
//! [`answer_choice`] and [`release_emergency`], which enqueues the event `quotes` turns into cards.
//! A would-be first message the D-132 phrase list reads as business intent gets only
//! `business_signup_reply` and opens nothing (INT-020, [`business_reply`]; T103).
//! [`on_opt_out`] runs after `messaging` has listed an opted-out number: it changes no job status
//! (CON-012, JOB-020, D-005), marks the live jobs paused by the homeowner on a sole-word CANCEL or
//! CANCELAR (CON-029) and enqueues [`OPTED_OUT_LIVE_KIND`] for the CON-028 notice (D-129, D-372).

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ai::api::{
    AiConfig, AiOff, CallScope, Intake, IntakeCall, IntakeReading, OpenTrades, Origin, Transport,
    read_scoped,
};
use laftly_core::api::{
    Claimed, Environment, HandlerError, NewTask, enqueue as enqueue_task, sha256_hex,
};
use laftly_jobs::api::{current, mark_emergency};
use laftly_messaging::api::{
    CALL_BACK_ALERT, Detected, EmergencyFacts, Exemption, Language, Line, NewText, Relation,
    detect_opt_out, emergency_plan, enqueue, enqueue_exempt, load_lines, queue_paused_safety,
    queued_consent_digest, raise_emergency, render,
};
use laftly_ops::api::{
    Actor, AuditEntry, BannerBy, Change, Severity, Switch, audit, is_paused, raise_alert_once,
    show_banner,
};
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
/// The banner cause subject of a web chat page message, not a task kind (TXT-024, WEB-007, D-6784).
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
    /// The texts queued now, in the order they must be sent (D-908).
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
    /// call-back alert raised, D-5989) and cards wait for SAFE (INT-004, INT-005).
    Matched(Hazard),
    /// A smoke or CO alarm said only to beep: the INT-037 question is queued.
    BeepAsked,
    /// The safe reply to a 911 text that was waiting for it (INT-025): the request continues
    /// (INT-024).
    Safe,
}

/// Which question a reply answers, as the conversation knows it (INT-002, D-165).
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

/// Where a step's words go (D-5989): queued as texts, or shown on the web chat page of a chat
/// session, through `handlers::page_reply` (no outbox or email row, TXT-034, D-5997).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    /// Queued in the outbox, as before.
    Text,
    /// Shown on the page of this web chat session.
    Page(Uuid),
}

/// One reply a step made: a queued text or words for the page (D-5989).
enum Said {
    Text(Queued),
    Page(PageReply),
}

/// One message being handled, with what the 911-list screen found, where its replies go and the
/// guard kind of its INT-004 text (D-6101: `CarrierSafety` only from [`first_text_in`] and
/// [`open_request`], `Request` otherwise).
struct Step<'s, 'm> {
    secret: &'s SecretString,
    msg: &'s TextIn<'m>,
    settings: Settings,
    check: Check,
    out: Out,
    safety: TextKind,
}

/// The screen and first reply (INT-002, INT-003, CON-001, D-008): the 911-list stem match runs
/// first and alone decides the 911 text (the caller's `emergency` flag is replaced, INT-026); a new
/// request gets the 911 text on a match, then the consent text; a reply in an open request goes
/// to [`screen_reply`]. Opt-outs and HELP were answered by `messaging` and get nothing. The plan's
/// consent input is [`consent_sent`] (D-5848): a carrier text into a request with no `sms` record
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let done = match open {
        None => open_request(&mut tx, &step, &decided).await?,
        Some(id) => Some(into_open(&mut tx, &step, (id, sent), (&inbound, decided.then)).await?),
    };
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    if let Some(done) = done {
        return Ok(done);
    }
    // Lost the race to open one: the winner's request takes this text as any open request does,
    // a first carrier text into a web-opened one included (CON-001; Hermes L-1890).
    let id = models::open_conversation(db, msg.contact)
        .await?
        .ok_or(IntakeError::Database)?;
    let sent = consent_sent(db, Some(id)).await?;
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let then = plan(sent, &inbound, settings).then;
    let done = into_open(&mut tx, &step, (id, sent), (&inbound, then)).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(done)
}

/// `rules::plan`'s consent input (CON-001, CON-005, CON-027, D-5848): whether the open request has
/// an `sms` record of its own ([`may_text_request`]), so a web-opened request (`web_chat` records
/// only) gets the consent text and its record from her first text. A request with no record at
/// all, which only this crate's tests' [`on_text`] opens (every other opening writes its record in
/// its own transaction), keeps "consent sent" (D-5891).
async fn consent_sent(db: &mut PgConnection, open: Option<Uuid>) -> Result<bool, IntakeError> {
    match open {
        None => Ok(false),
        Some(id) => Ok(models::sms_consented(db, id).await?
            || models::consent_records(db, id).await?.is_empty()),
    }
}

/// Her first carrier text into an open request with no `sms` record, a web-opened one (CON-001,
/// CON-005, INT-004, D-5848, Fable's b): the conversation row is locked (`SELECT ... FOR UPDATE`)
/// and the record checked again, so of two racing first texts only one queues the consent text
/// (under this text's ID, after the INT-004 text on a 911-list match) and gets the `sms` record
/// [`receive_answer`] appends; then the text goes on as a reply. The loser is a plain reply.
/// Its INT-004 text (a match, or alarm answer 2 to an INT-037 question) is screened before the
/// `sms` record exists, so it asks the guard as `TextKind::CarrierSafety` (D-5989, D-6101).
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

/// Handles one inbound homeowner text: [`on_text`] and, when this text opened the request, its
/// consent record (this text's ID and time, channel `sms`, the consent-text version), in one
/// transaction (CON-005, D-419). A reply in an open request, an opt-out and a HELP keyword record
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
/// question is never checked against the 911 list (INT-002, D-165).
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let handled = handle(&mut tx, secret, msg, settings, asked).await?;
    let sent = handled.texts.iter().find(|q| is_consent(q.template));
    if let (Some(consent), Some(id)) = (sent, handled.conversation) {
        record_sms(&mut tx, *consent, (id, msg)).await?;
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(handled)
}

/// The `sms` consent record of carrier text `msg` in request `id` (CON-005, D-419): this text's ID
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
/// screen (a LIST, an under-18 stop, a close, a "<n> YES" pick, a check-in or HELP-window answer;
/// D-5893): as [`first_text_in`], with the row locked and the record checked again, the consent
/// text is queued under this text's ID and the `sms` record appended, so the request can be texted
/// from then on. `None` when the request has its `sms` record (or no record at all, D-5891), is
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
        || models::consent_records(tx, id).await?.is_empty()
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

/// INT-020, CON-001, D-132: a would-be first message showing business intent gets one text, the
/// sign-up link with the brand and the STOP/HELP line, and opens no request, queues no consent
/// text and records no consent (`Then::Nothing`).
async fn business_reply(
    db: &mut PgConnection,
    step: &Step<'_, '_>,
) -> Result<Handled, IntakeError> {
    let inbound = step.msg.inbound;
    let wanted = wanted_language(inbound.words, inbound.ai_spanish);
    let language = consent_language(wanted, step.settings.spanish_conversations_on);
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    request_text(&mut tx, None, TextKind::BusinessSignup).await?;
    let subject = [step.msg.inbox_id];
    let text = (BUSINESS_SIGNUP_TEMPLATE, language);
    let queued = queue(&mut tx, step, text, &subject, &[]).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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

/// The 911 text of what the screen found (INT-004, D-7690).
fn check_template(found: Check) -> &'static str {
    match found {
        Check::Match(hazard) => hazard.template(),
        Check::BeepQuestion | Check::Clear => SAFETY_TEMPLATE,
    }
}

/// CON-001, QH-004, D-6192 TR-08: the consent text that opens a request is a direct reply to her
/// own first text, so it goes at any hour for 15 minutes from `inbound_at`, right after a night
/// 911 text instead of the next morning; every other text of the plan is stored as before.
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
/// (`messaging::api::enqueue_exempt`), as for the consent text of a new request (D-6192 TR-08).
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

/// Renders one reply to the message's sender in request `conversation` under the subject
/// `[conversation, inbox]` (TXT-011): queued as a text, or for the page through
/// `handlers::page_reply`, which shows it only on this session's web request (D-5989).
async fn say(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    text: (&'static str, Language),
    values: &[(&str, &str)],
) -> Result<Said, IntakeError> {
    let subject = [conversation, step.msg.inbox_id];
    let Out::Page(session) = step.out else {
        return Ok(Said::Text(queue(tx, step, text, &subject, values).await?));
    };
    let body = render(
        text.0,
        text.1,
        step.settings.spanish_conversations_on,
        values,
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    let ids = (conversation, session);
    Ok(Said::Page(page_reply(tx, ids, (text.0, body)).await?))
}

/// The queued texts of `said`, in order.
fn queued(said: Vec<Said>) -> Vec<Queued> {
    said.into_iter()
        .filter_map(|s| match s {
            Said::Text(q) => Some(q),
            Said::Page(_) => None,
        })
        .collect()
}

/// The page replies of `said`, in order.
fn shown(said: Vec<Said>) -> Vec<PageReply> {
    said.into_iter()
        .filter_map(|s| match s {
            Said::Page(p) => Some(p),
            Said::Text(_) => None,
        })
        .collect()
}

/// Records a 911-list match that starts a SAFE hold (INT-004, INT-005): the event, stamped now
/// with how the INT-004 warning went (`warned`, D-5989), and its audit row (JOB-005, IDs only);
/// a hold whose text the guard refused (`Warned::None`) also raises the call-back alert.
async fn record_match(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    hazard: Hazard,
    warned: Warned,
) -> Result<Screened, IntakeError> {
    let msg = step.msg;
    let hold = (conversation, msg.inbox_id, msg.contact);
    start_hold(tx, hold, (hazard.code(), warned), msg.received_at).await?;
    Ok(Screened::Matched(hazard))
}

/// INT-004, INT-005, TXT-023 (D-5989, D-5997, D-6101): starts the SAFE hold of inbound text
/// `inbox` in `conversation`: the event stamped at `at` with `warned`, the
/// `intake.emergency_matched` audit row and, for `Warned::None`, the High call-back alert on her
/// contact ([`call_back`]); `order_dispatch`'s gas or burning answer shares it.
pub(crate) async fn start_hold(
    tx: &mut PgConnection,
    (conversation, inbox, contact): (Uuid, Uuid, Uuid),
    (matched, warned): (&str, Warned),
    at: Timestamp,
) -> Result<(), IntakeError> {
    hold_event(tx, (conversation, inbox), matched, (at, warned)).await?;
    audit_action(tx, Actor::System, "intake.emergency_matched", conversation).await?;
    if warned == Warned::None {
        call_back(tx, (contact, inbox), at).await?;
    }
    Ok(())
}

/// The `core.task` kind that raises the call-back alert of a refused INT-004 text again when
/// raising it with the hold failed (TXT-023, D-5989, D-6101); payload `{"inbox": <event inbox>}`.
pub const SAFETY_CALL_BACK_KIND: &str = "intake.safety_call_back";

/// TXT-023, D-5989, D-6101: raises the High [`CALL_BACK_ALERT`] on her contact once
/// (`ops::api::raise_alert_once`) in a savepoint; when that fails only the savepoint rolls back,
/// one fixed line with the event's inbox ID is logged and one [`SAFETY_CALL_BACK_KIND`] task,
/// keyed by that inbox ID, is queued in the hold's transaction so the queue retries it.
async fn call_back(
    tx: &mut PgConnection,
    (contact, inbox): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    let mut sp = tx.begin().await.map_err(|_| IntakeError::Database)?;
    let subject = ("privacy.contact", contact);
    if raise_alert_once(&mut sp, CALL_BACK_ALERT, Severity::High, subject)
        .await
        .is_ok()
    {
        return sp.commit().await.map_err(|_| IntakeError::Database);
    }
    sp.rollback().await.map_err(|_| IntakeError::Database)?;
    tracing::warn!(%inbox, "intake: a refused 911 text's call-back alert failed; retry queued");
    let payload = serde_json::json!({ "inbox": inbox });
    let mut task = NewTask::new(SAFETY_CALL_BACK_KIND, payload, at);
    task.dedupe_key = Some(format!("{SAFETY_CALL_BACK_KIND}.{inbox}"));
    enqueue_task(tx, &task)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Database)
}

/// The [`SAFETY_CALL_BACK_KIND`] handler (TXT-023, D-6101): raises the High call-back alert on
/// the contact of the request whose hold is the payload's inbox ID, once per open alert.
///
/// # Errors
///
/// [`HandlerError`] for a bad payload, an unknown hold or a failed raise (the queue retries).
pub async fn run_safety_call_back(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("safety call-back alert not raised");
    let inbox = task
        .payload
        .get("inbox")
        .and_then(serde_json::Value::as_str);
    let inbox = inbox
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(HandlerError("bad safety call-back payload"))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let contact = models::event_contact(&mut db, inbox)
        .await
        .map_err(|_| FAILED)?;
    let subject = ("privacy.contact", contact.ok_or(FAILED)?);
    raise_alert_once(&mut db, CALL_BACK_ALERT, Severity::High, subject)
        .await
        .map(|_| ())
        .map_err(|_| FAILED)
}

/// Asks the INT-037 question in the request's language (as a text or on the page) and records
/// that it was asked (the `beep_question` event, no hold).
async fn ask_beep(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    language: Language,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    said.push(say(tx, step, conversation, (BEEP_TEMPLATE, language), &[]).await?);
    let at = step.msg.received_at;
    let ids = (conversation, step.msg.inbox_id);
    models::insert_event(tx, ids, BEEP_EVENT, None, at).await?;
    Ok(Screened::BeepAsked)
}

/// Screens a reply in open request `id` (INT-002, INT-025, INT-037): a 911-list match issues the
/// INT-004 warning (in the message's language; its Spanish stays on); a beeping alarm gets the
/// INT-037 question; the safe reply ends a waiting SAFE hold; the answer to an open INT-037
/// question is stored, and answer 2 issues the INT-004 warning and holds the cards.
async fn screen_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    then: Then,
) -> Result<Handled, IntakeError> {
    let (screened, said) = screen(tx, step, id).await?;
    Ok(handled(Some(id), queued(said), then, screened))
}

/// [`screen_reply`]'s screen, whichever way its replies go (D-5989, D-5997 (a)).
async fn screen(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
) -> Result<(Screened, Vec<Said>), IntakeError> {
    let mut said = Vec::new();
    let screened = match step.check {
        Check::Match(hazard) => match_reply(tx, step, id, hazard, &mut said).await?,
        Check::BeepQuestion => {
            let row = models::conversation(tx, id)
                .await?
                .ok_or(IntakeError::Database)?;
            let language = language_from_code(&row.language);
            ask_beep(tx, step, id, language, &mut said).await?
        }
        Check::Clear => clear_reply(tx, step, id, &mut said).await?,
    };
    Ok((screened, said))
}

/// A reply with no 911-list words: the safe reply while a 911 text waits for it (INT-025), or the
/// answer to an open INT-037 question (D-361).
async fn clear_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    let msg = step.msg;
    if is_safe_reply(msg.inbound.words) && models::mark_safe(tx, id, msg.received_at).await? {
        crate::safe_again::expire_asks(tx, id).await?;
        audit_action(tx, Actor::System, "intake.safe_reply", id).await?;
        return Ok(Screened::Safe);
    }
    if !beep_open(tx, id).await? {
        return Ok(Screened::Clear);
    }
    let alarm = beep_is_alarm(msg.inbound.words);
    let answer = (BEEP_QUESTION, if alarm { "alarm" } else { "chirp" });
    models::insert_answer(tx, (id, msg.inbox_id), answer, msg.received_at).await?;
    if !alarm {
        return Ok(Screened::Clear);
    }
    match_reply(tx, step, id, Hazard::CoAlarm, said).await
}

/// A 911-list match in a reply (INT-004, INT-005, D-982): the INT-004 warning goes once per hold,
/// so while an earlier one still waits for SAFE (by text, on the page or refused) the match is
/// recorded unstamped and the hold stays ("we're safe outside but still smell gas" keeps the cards
/// held and gets nothing more), except that gas, fire and the like after the person-hurt text alone
/// still get the general text (D-7690); otherwise the warning goes and the new hold is recorded. On the
/// page it is shown (`warned_by` 'page'); a text first asks the guard with the step's kind
/// (D-5989, D-6101), and a refusal is a value, not an error: the hold, its audit row and the
/// call-back alert are kept with `warned_by` 'none' and no text.
async fn match_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    hazard: Hazard,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    let waiting = models::release_state(tx, id).await?.waiting_safe;
    if waiting && !needs_general_text(tx, id, hazard).await? {
        let at = step.msg.received_at;
        models::insert_event(tx, (id, step.msg.inbox_id), hazard.code(), None, at).await?;
        return Ok(Screened::Matched(hazard));
    }
    let warned = match step.out {
        Out::Page(_) => Warned::Page,
        Out::Text => warning(tx, id, step.safety).await?,
    };
    if warned != Warned::None {
        let msg = &step.msg.inbound;
        let stored = stored_language(tx, id).await?;
        let language = safety_language(msg.words, msg.ai_spanish, stored);
        if warned == Warned::Page {
            keep_page_language(tx, id, language, step.msg.received_at).await?;
        }
        said.push(say(tx, step, id, (hazard.template(), language), &[]).await?);
    }
    record_match(tx, step, id, hazard, warned).await
}

/// INT-004, D-7690: whether `hazard` needs the general text though request `id` waits for SAFE: the
/// hold has only sent the person-hurt text, which does not say to get everyone out.
async fn needs_general_text(
    tx: &mut PgConnection,
    id: Uuid,
    hazard: Hazard,
) -> Result<bool, IntakeError> {
    let events = models::events(tx, id).await?;
    let told = events
        .iter()
        .filter(|e| e.text_queued_at.is_some() && e.safe_at.is_none())
        .any(|e| e.matched != Hazard::PersonHurt.code());
    Ok(hazard != Hazard::PersonHurt && !told)
}

/// The guard's answer for an INT-004 text of `kind` in request `id` (CON-021, D-5989):
/// `Warned::Text` when it may be queued, `Warned::None` on `NoConsent`; other errors are kept.
pub(crate) async fn warning(
    tx: &mut PgConnection,
    id: Uuid,
    kind: TextKind,
) -> Result<Warned, IntakeError> {
    match request_text(tx, Some(id), kind).await {
        Ok(Delivery::Outbox) => Ok(Warned::Text),
        Err(IntakeError::NoConsent) => Ok(Warned::None),
        Err(e) => Err(e),
    }
}

/// What the page screen did with one page turn (D-5989, D-5997 (a)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageScreened {
    /// What the 911-list screen did.
    pub screened: Screened,
    /// The replies for the page, in order; never an outbox or email row.
    pub replies: Vec<PageReply>,
}

/// The 911-list screen of a web chat page turn in web request `conversation` of chat session
/// `session` (INT-002, INT-004, INT-005, INT-025, INT-037, TXT-034; D-5989, D-5997 (a)): every
/// `Check` outcome as a text reply gets it, its words shown on the page. A match starts the SAFE
/// hold stamped `warned_by` 'page' with the INT-004 words, in this transaction, and no outbox or
/// email row (a match while a hold waits records an unstamped event and shows nothing more); a
/// beeping alarm gets the INT-037 question, whose answer 2 holds as a match does and 1 or any
/// other answer goes on; SAFE ends the hold. `asked` as for [`receive_answer`]. A 911-list match
/// while the homeowner line is paused also gets, in this transaction, what a text gets
/// ([`paused_page_emergency`], TXT-024, WEB-007, D-6774).
///
/// # Errors
///
/// As [`ask_how_soon_for_page`], or [`IntakeError::Alert`] when `ops` cannot record the paused
/// emergency; nothing is kept on an error.
pub async fn screen_for_page(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    (msg, asked): (&TextIn<'_>, Asked),
    settings: Settings,
) -> Result<PageScreened, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    page_ok(&mut tx, (session, conversation)).await?;
    let none = SecretString::from(String::new());
    let step = Step {
        check: emergency::check(msg.inbound.words, asked == Asked::NameAndAddress),
        ..page_step(&none, msg, settings, session)
    };
    let (screened, said) = screen(&mut tx, &step, conversation).await?;
    if matches!(step.check, Check::Match(_)) {
        paused_page_emergency(&mut tx, conversation, msg, settings).await?;
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(PageScreened {
        screened,
        replies: shown(said),
    })
}

/// TXT-024, WEB-007, INT-004, CALL-019, CALL-022, D-6774, D-6784: a web chat page message `msg`
/// that matched the 911 list while the homeowner line is paused ([`paused_line`]) gets, in the
/// caller's transaction, what `server`'s `paused_emergency` gives a text: `messaging`'s
/// `emergency_plan`, `raise_emergency` (one critical `messaging.paused_emergency` alert, claimed
/// once per page message, so a replayed turn raises nothing more), the banner on by
/// `BannerBy::System`, the INT-004 email or call-list follow-up (`queue_paused_safety`) and the
/// safety call only when the plan keeps it. The page cannot read her number's listing inside this
/// transaction (`send_window` reads the vault outside one), so `opted_out` is false here and the
/// call's own `automated_call_gate` refuses a listed number before dialing (CON-035, D-6785). An
/// open line changes nothing.
async fn paused_page_emergency(
    tx: &mut PgConnection,
    conversation: Uuid,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<(), IntakeError> {
    let Some(line) = paused_line(tx).await? else {
        return Ok(());
    };
    let words = msg.inbound.words;
    let facts = EmergencyFacts {
        matched: true,
        call_trigger: safety_call_trigger(words),
        arrived_at: msg.received_at,
        has_email: false,
        opted_out: false,
        safety_switch_on: settings.safety_call_on,
    };
    let Some(plan) = emergency_plan(&line, &facts) else {
        return Ok(());
    };
    let pair = (msg.contact, msg.inbox_id);
    let alert = |_| IntakeError::Alert;
    let Some(raised) = raise_emergency(tx, (&plan, &line), pair)
        .await
        .map_err(alert)?
    else {
        return Ok(());
    };
    if plan.banner_on {
        let cause = BannerBy::System(PAGE_MESSAGE_SUBJECT, msg.inbox_id);
        show_banner(tx, cause, msg.received_at)
            .await
            .map_err(alert)?;
    }
    let stored = stored_language(tx, conversation).await?;
    let language = safety_language(words, None, stored);
    let text = (check_template(emergency::check(words, false)), language);
    queue_paused_safety(tx, pair, text, msg.received_at)
        .await
        .map_err(|_| IntakeError::Database)?;
    let Some(alert) = raised.alert else {
        return Ok(());
    };
    let ask = SafetyCallAsk {
        contact: msg.contact,
        message: msg.inbox_id,
        arrived_at: msg.received_at,
        alert,
    };
    enqueue_safety_call(tx, words, ask, raised.voice_call)
        .await
        .map(|_| ())
}

/// TXT-021, TXT-024, OPS-003: the homeowner line when it is paused (switched off, suspended,
/// restored and waiting for Casey, or the `ops` `texting` or `all` pause on), else `None`. A page
/// message has no `To` number, so only the switch, the number's state and the pause decide.
async fn paused_line(tx: &mut PgConnection) -> Result<Option<Line>, IntakeError> {
    let mut line = load_lines(tx, (None, None))
        .await
        .map_err(|_| IntakeError::Database)?
        .homeowner;
    for switch in [Switch::Texting, Switch::All] {
        line.texting_on &= !is_paused(tx, switch)
            .await
            .map_err(|_| IntakeError::Alert)?;
    }
    Ok((!line.texting_on || line.state.paused()).then_some(line))
}

/// Whether web request `conversation` has a SAFE hold whose INT-004 warning was shown on the page
/// and still waits for SAFE (`warned_by` 'page', D-5989, D-6036): T858 then leads every page
/// reply with the INT-004 words.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn page_warned(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    models::page_warned(db, conversation).await
}

/// Refuses a page step for any request but chat session `session`'s web request (D-5989), before
/// anything is kept: `handlers::page_reply`'s check, its reply unused.
async fn page_ok(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
) -> Result<(), IntakeError> {
    let ids = (conversation, session);
    page_reply(db, ids, (SAFETY_TEMPLATE, String::new()))
        .await
        .map(|_| ())
}

/// Whether the newest INT-037 question asked in `id` is not yet answered: a second beeping-alarm
/// text asks again, and the reply after that ask is its answer though an earlier ask's answer is
/// stored (D-7405, L-1901).
async fn beep_open(tx: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    let asked = models::events(tx, id)
        .await?
        .iter()
        .filter(|e| e.matched == BEEP_EVENT)
        .map(|e| e.created_at)
        .max();
    let answered = models::latest_answer_time(tx, id, BEEP_QUESTION).await?;
    Ok(models::asked_since_answer(asked, answered))
}

/// The consent-text version (CON-005): template, language and the first 12 hex digits of the
/// SHA256 of the exact text sent, so any wording change is a new version.
pub(crate) fn consent_version(template: &str, language: Language, body: &str) -> String {
    version_from_digest(template, language, &sha256_hex(body))
}

fn version_from_digest(template: &str, language: Language, hash: &str) -> String {
    format!("{template}:{}:{}", language_code(language), &hash[..12])
}

/// The consent template and language of a plan that sends the consent text.
fn consent_of(decided: &Plan) -> (&'static str, Language) {
    decided
        .texts
        .iter()
        .find_map(|s| match *s {
            Send::Consent { template, language } => Some((template, language)),
            Send::Safety(_) => None,
        })
        .unwrap_or((CONSENT_TEMPLATE, Language::En))
}

/// One audit row about request `conversation` (JOB-005, PRIV-028: IDs only).
pub(crate) async fn audit_action(
    tx: &mut PgConnection,
    actor: Actor,
    action: &'static str,
    conversation: Uuid,
) -> Result<(), IntakeError> {
    let entry = AuditEntry {
        actor,
        action,
        subject_kind: "intake.conversation",
        subject_id: conversation,
        change: Change::Action,
    };
    audit(tx, &entry)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Audit)
}

/// The `core.task` kind `quotes` handles: an emergency job released for cards (INT-029, D-491).
pub const EMERGENCY_RELEASED_KIND: &str = "intake.emergency_released";
/// The "How soon?" question (INT-030).
pub const HOW_SOON_TEMPLATE: &str = "how_soon";
/// The question after answer 4, "By a certain day" (INT-030, D-292).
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
    /// conversation's to ask again, T040).
    pub read: Option<&'static str>,
    /// Whether the job was released for cards now (INT-029).
    pub released: bool,
    /// Whether the choice is due but waits for the SAFE reply: the conversation then calls
    /// [`offer_emergency_choice`] once SAFE is in (INT-005, INT-006, D-982).
    pub choice_after_safe: bool,
}

/// Asks "How soon do you need this?" in request `conversation` (INT-030); the conversation asks it
/// right after the category check (T040).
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

/// [`ask_how_soon`] on the web chat page of chat session `session` (INT-030, TXT-034, D-5989):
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
/// nothing. While a 911 text still waits for SAFE the choice is never offered (INT-005, D-982):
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

/// What a page variant of the timing steps showed (INT-030, INT-006, INT-033, D-5989): the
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
/// TXT-034, D-5989): the same transitions (urgency, answer 4 and the day question, the night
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

/// [`answer_how_soon`]'s transitions, whichever way the words go (INT-030, INT-006, D-982).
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let ids = (conversation, msg.inbox_id);
    let answer = (HOW_SOON_QUESTION, urgency.code());
    models::insert_answer(&mut tx, ids, answer, msg.received_at).await?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    let mut done = answered(Vec::new(), Some(urgency.code()), false);
    done.choice_after_safe = wants_choice && waiting;
    Ok((said, done))
}

/// Offers the emergency-or-regular choice (INT-006, INT-033) to a request whose "How soon?" answer
/// came while a 911 text waited for SAFE (`Answered::choice_after_safe`); the conversation calls
/// it once the safe reply is in. Nothing is sent while the hold is still on (INT-005, D-982).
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
/// TXT-034, D-5989): nothing while the hold is still on; nothing is queued.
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

/// The choice once no SAFE hold waits (INT-005, INT-006, D-982), whichever way the words go.
async fn offer_after_safe(
    db: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    trade: &Trade<'_>,
) -> Result<Vec<Said>, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if models::release_state(&mut tx, conversation)
        .await?
        .waiting_safe
    {
        return Ok(Vec::new());
    }
    let said = offer_choice(&mut tx, step, conversation, trade).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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
/// ([`mark_jobs`], PICK-044, PICK-043, D-4748), and released for cards at once when its other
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let ids = (conversation, msg.inbox_id);
    let answer = (CHOICE_QUESTION, choice.code());
    models::insert_answer(&mut tx, ids, answer, msg.received_at).await?;
    if choice == Choice::Emergency {
        mark_jobs(&mut tx, conversation, msg.received_at).await?;
    }
    let released = choice == Choice::Emergency
        && release_emergency(&mut tx, conversation, msg.received_at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(answered(Vec::new(), Some(choice.code()), released))
}

/// Releases an emergency job for cards (INT-029, D-164): once consent is recorded, no 911 text
/// waits for SAFE (INT-005), the homeowner chose emergency and the ZIP and area check stored her
/// town, it enqueues one [`EMERGENCY_RELEASED_KIND`] event for `quotes` per job with a stored
/// emergency card (one request-wide event while none is stored; [`enqueue_release`], D-4748),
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(released)
}

/// INT-029, PICK-044, PICK-043, D-4748: marks every job request `conversation` has opened an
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

/// Enqueues one [`EMERGENCY_RELEASED_KIND`] event (INT-029, D-4748): for job `job` under a key per
/// job, so each emergency job of a request (a SPLIT's two) is released once; with no job (the
/// request has no stored emergency card yet) the request-wide event and key used before T747.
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

fn answered(texts: Vec<Queued>, read: Option<&'static str>, released: bool) -> Answered {
    Answered {
        texts,
        read,
        released,
        choice_after_safe: false,
    }
}

fn plain_step<'s, 'm>(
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

/// A step whose words go to the page of chat session `session` (D-5989). `none` is an empty
/// outbox key: a page step queues nothing, so it is never used.
fn page_step<'s, 'm>(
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

/// The stored conversation row (for later intake tasks and tests).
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
/// an unknown ID is left out (PRIV-031, D-7660).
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
/// (CON-005, CON-022, PRIV-031, D-7660).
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
/// is the card task's to allow (T103), not this gate's.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn card_allowed(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    Ok(!models::consent_records(db, conversation).await?.is_empty())
}

/// Whether vault contact `contact` may be texted as a homeowner: only someone who wrote first and
/// so has an `sms` consent record (a `web_chat` record never counts, D-5848 R1-01); a tenant or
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

/// Whether request `conversation` may be texted (CON-005, CON-007, CON-021, D-5848): only with an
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
/// text for a text pick (TERMS-001, TERMS-016, TERMS-033, D-492). Only a pick calls this; no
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

/// The event an opt-out from a number with a live job enqueues (CON-028, CON-029, D-129, D-372):
/// its handlers send the "still open" line by email (T094), show it on the quote page (T052) and
/// withdraw a paused job's waiting pick (T054). Payload: `conversation`, `jobs`, `paused`, `inbox`.
pub const OPTED_OUT_LIVE_KIND: &str = "intake.opted_out_live_job";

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

/// Whether `words` is only CANCEL or CANCELAR, in any case or punctuation (CON-029, D-129), read
/// by `messaging`'s own opt-out detector, so every text it lists as the sole word CANCEL or
/// CANCELAR ("C A N C E L", a hidden character inside the word) also pauses her jobs: one
/// normalization, never a second one that drifts from the listing (CON-008, D-6192 TR-13).
#[must_use]
pub fn sole_cancel(words: &str) -> bool {
    matches!(
        detect_opt_out(words),
        Some(Detected::Word("cancel" | "cancelar"))
    )
}

/// Handles an opt-out text `messaging` has already listed and confirmed (CON-012, CON-028, CON-029,
/// JOB-020, D-005, D-129). With no open request or no live job it does nothing (`None`). Otherwise,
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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
    contact: Uuid,
    job: Option<Uuid>,
    ready: bool,
    verified: bool,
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
    .map_err(|_| IntakeError::Database)?;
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
/// AI-028, D-7602: the second opinion on a keyword trade reads her first description, which no later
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
    .map_err(|_| IntakeError::Database)
}

/// Reads one inbound message through the gated pool entry (AI-008, AI-021, AI-028, AI-029,
/// D-2038, D-7244): no AI call before the consent text and the area check; the call is scoped
/// to the request, its job, her vault contact (which a verified web chat shares with her texts)
/// and the message's reading budget; no connection is held while the AI answers; the reading is
/// returned only if its step is still current on a new connection, otherwise discarded. Wiring
/// it into the text and web-chat paths is T299's (IC-23, D-2065).
///
/// # Errors
///
/// [`IntakeError::Database`] when a read, a reservation or the call record fails.
pub async fn read_message<T: Transport>(
    pool: &PgPool,
    ai: (&T, &AiConfig, Environment),
    msg: &MessageCall<'_>,
) -> Result<MessageReading, IntakeError> {
    let db_err = |_| IntakeError::Database;
    let mut db = pool.acquire().await.map_err(db_err)?;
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
    let mut db = pool.acquire().await.map_err(db_err)?;
    Ok(if still_current(&mut db, msg).await? {
        MessageReading::Current(reading)
    } else {
        MessageReading::Discarded
    })
}

/// INT-005 (Hermes L-1621): stores the hold event of [`start_hold`] with request `conversation`'s
/// row locked for the caller's transaction, the lock `cards_out`'s send takes before it reads the
/// hold again, so a hold and a card send never pass each other.
async fn hold_event(
    tx: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
    matched: &str,
    (at, warned): (Timestamp, Warned),
) -> Result<(), IntakeError> {
    models::lock_conversation(tx, conversation).await?;
    models::insert_event(tx, (conversation, inbox), matched, Some((at, warned)), at).await
}

/// CON-001, CON-005, INT-004 (Hermes L-1890): a text into open request `id`, the same choice for
/// the first try and the retry after losing the race to open one: a first carrier text into a
/// request with no `sms` record ([`first_text_in`]: the consent text, the record and, on a
/// 911-list match, the INT-004 text first), otherwise a reply ([`screen_reply`]).
async fn into_open(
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
