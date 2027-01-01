//! The web chat's conversation, from the first message to the request it opens.
//!
//! Before the phone code is right, a message is only screened: for danger, for age and for a
//! business asking to join. Nothing is queued, and no AI is called.
//! A right code opens or joins the request and records the consent the page showed. Codes and tries
//! are claimed in the database before Verify is called, so two tabs can't spend one twice. The
//! typed number lives in the vault only.
//! Requirements: AI-003, AI-020, AI-021, CON-008, CON-009, CON-010, CON-013, CON-022, CON-025,
//! CON-035, INT-001, INT-004, INT-020, INT-027, INT-038, INT-043, INT-047, PRIV-001, PRIV-005,
//! PRIV-008, SEC-014, SEC-040, SEC-042, SEC-055, TXT-002, TXT-041.

use std::net::IpAddr;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::resolve_source_code;
use laftly_core::api::database_failure as dberr;
use laftly_messaging::api::{
    CONFIRMATION_TEMPLATE, Detected, Language, RevokeChannel, SendWindow, detect_opt_out, render,
    send_window, suppress_indexed,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{
    UsPhone, Vault, VaultError, find_by_phone, keep_typed_contact, phone_digests,
    verify_web_contact,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, PgPool, types::Uuid};
use thiserror::Error;

use crate::conversation::{BUSINESS_SIGNUP_TEMPLATE, shows_business_intent};
use crate::emergency::{Check, check};
use crate::handlers::{PageReply, page_reply};
use crate::limits::{
    Admission, PRE_CODE_TURNS, WEB_CHATS_PER_IP, admit_new_request, admit_web_chat,
};
use crate::models::{self, IntakeError};
use crate::order::{Path, SPANISH_NOT_YET_TEMPLATE, Step, order};
use crate::replies::RawReply;
use crate::rules::{
    AgeStop, Inbound, Settings, UNDER_18_TEMPLATE, age_stop, consent_language, consent_template,
    language_code, language_from_code, wanted_language,
};
use crate::safety_text::safety_language;
use crate::service::{Queued, TextIn, audit_action, consent_version};
use crate::web_dispatch::{Replay, replay, unrendered_turn, web_dispatch_with_secret};

mod code_limits;

use code_limits::{admit_send, number_has_tries};

/// Code tries one challenge may reserve; past it [`check_code`] calls nothing (CON-025, SEC-055).
/// `code_limits` counts the tries on the number too, across every chat, so opening a new chat
/// gives no new tries.
pub const MAX_CODE_TRIES: i32 = 5;

/// SEC-055: a challenge lives ten minutes from its first successful send. Sending the code again
/// does not make it live longer, so the tries on one code stay few.
const CODE_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_mins(10);

/// The page's calls to Twilio Verify. `server` implements them over `adapters::api::VerifyAdapter`,
/// since this crate may not call `adapters`. A full number is never logged.
///
/// A session holds one code challenge at a time: its purpose, contact, generation, first
/// successful send, ten-minute life, Verify SID and time of use. [`send_code`] claims it before it
/// calls Verify, and a send completes only its own generation. [`check_code`] reserves one of the
/// tries on that exact challenge before it calls Verify, and uses the challenge up in the
/// transaction that opens the request. So two tabs, or a retry, can't share a try or open two
/// requests. No row lock is held while Verify answers (SEC-055).
pub trait CodeStep: Sync {
    /// CON-025: read the live homeowner number before Verify or opening a request.
    /// Legacy callers without texting configuration remain on the web path.
    fn live_number(
        &self,
        _db: &mut PgConnection,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async { Ok(None) }
    }

    /// Sends a code to `number` under the idempotency `key` (no personal data in it, SEC-018).
    fn send(
        &self,
        number: &SecretString,
        key: &str,
    ) -> impl Future<Output = Result<(), ChatError>> + Send;
    /// SEC-055: [`CodeStep::send`], answering the Verify SID when the step has one
    /// ([`send_code`] stores it on the challenge); by default `send` and no SID.
    fn send_sid(
        &self,
        number: &SecretString,
        key: &str,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async move { self.send(number, key).await.map(|()| None) }
    }
    /// SEC-014: counts one code send and answers whether it may go: first with no contact,
    /// for the client's address alone, then for her `contact`. No default, so none is uncounted.
    fn admit_send(
        &self,
        db: &mut PgConnection,
        contact: Option<Uuid>,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, ChatError>> + Send;
    /// Whether `code` is the one sent to `number`. An error means that Verify gave no answer. It
    /// never means yes, and the try stays spent, or a visitor could make failures on purpose to get
    /// more tries.
    fn check(
        &self,
        number: &SecretString,
        code: &str,
    ) -> impl Future<Output = Result<bool, ChatError>> + Send;
}

/// Why a web-chat call failed; no variant carries a value (SEC-001).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ChatError {
    /// An intake step failed.
    #[error(transparent)]
    Intake(#[from] IntakeError),
    /// No session has this key.
    #[error("web-chat session not found")]
    UnknownSession,
    /// The typed number is not a US mobile number.
    #[error("the typed number is not a usable phone number")]
    BadNumber,
    /// The vault failed.
    #[error("the vault failed")]
    Vault,
    /// The code step (Verify) failed.
    #[error("the code step failed")]
    CodeStep,
    /// The number is on the suppression list: no code goes and nothing opens until it texts
    /// START (CON-013, CON-015).
    #[error("the number has opted out of texts")]
    OptedOut,
    /// CON-025: the homeowner must now text the public number instead of using Verify.
    #[error("homeowner texting is live")]
    TextingLive,
    /// The new-request, code-send or code-try limit could not be checked.
    #[error("a web-chat limit could not be checked")]
    Limit,
    /// SEC-014: a code-send limit is full, so no code went.
    #[error("a code-send limit is full")]
    SendLimit,
    /// As [`ChatError::SendLimit`], while the code this chat was last sent still works.
    #[error("a code-send limit is full and the last code is live")]
    SendLimitLive,
}

/// One chat message: its page-sent ID (the PRIV-008 message ID), scrubbed words and time.
///
/// The ID and the session's source stay with the request the message opens. The source is a
/// registered link code, or `web` without one, so the owner can see where requests come from
/// (INT-047).
#[derive(Debug, Clone, Copy)]
pub struct ChatIn<'a> {
    /// One UUID per chat message, sent again by a retried POST.
    pub message_id: Uuid,
    /// The scrubbed words, never the raw text. Words from before the code are not kept by the
    /// server: the page sends them again with the code, and they are screened and scrubbed anew.
    pub words: &'a str,
    /// When it arrived.
    pub received_at: Timestamp,
}

/// What [`chat_message`] did.
///
/// Before the code is checked, a message only gets the 911 screen, the age stop and the check for a
/// business that wants to join, in that order. Each answer is shown in the chat. Nothing is queued
/// and no AI or adapter is called, because nobody has proved who is writing (AI-021, CON-025). The
/// 911 words are shown even while texting is switched off.
///
/// After the code, an opt-out word lists the session's number at once and nothing else runs
/// (CON-008, CON-010). An answer to the open name-and-address question goes to the vault and never
/// into the kept description (INT-027). Any other message runs the next intake step. Once the
/// request closes, the next message starts again before the code, so a new request always
/// needs a new code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatAnswer {
    /// A text for the chat to show (`template`, rendered): before the code, with nothing queued;
    /// at any time, an opt-out's CON-009 confirmation (on screen, never texted, CON-035); and
    /// after the code, a page-only reply.
    Shown(&'static str, String),
    /// Before the code, nothing to show: the page asks for her mobile number.
    AskNumber,
    /// CON-025: after the code, the page dispatch's replies for the page, never a
    /// homeowner outbox row; the site shows each reply's body in the chat with no notice.
    /// Also an age-stopped session's INT-004 words then INT-038's line (a
    /// detached marker's replies carry the nil request ID).
    Page(Vec<PageReply>),
}

/// The raw words of one chat message, the vault its name-and-address answer goes to and the
/// public names a LIST reads (INT-027, TXT-031); held only while
/// [`chat_raw_message`] runs. No `Debug`: it holds the raw text.
pub type ChatRaw<'a> = (RawReply<'a>, &'a [(Uuid, String)]);

/// What [`check_code`] did.
///
/// Verify is called only when the typed number is the one the code went to. A right code opens a
/// request or joins the open web request of that number. It records the consent the page showed
/// (channel `web_chat`), which never allows a text (CON-005, CON-021). Only a new request counts
/// against the limit on new requests (SEC-014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// The right code: the request and an empty queue (CON-025).
    Verified(Uuid, Vec<Queued>),
    /// A wrong or missing code, or another number: nothing sent, no consent.
    Wrong,
    /// [`MAX_CODE_TRIES`] used up by this chat, or by every chat on the number: nothing called.
    TooManyTries,
    /// SEC-014's new-request limit is full: nothing opened.
    Refused,
    /// INT-038, CON-009 or an existing SMS request: a page-only notice; no request opened.
    Stopped(&'static str, String),
}

/// The page's settings for one chat: its language, the intake switches and the client IP.
#[derive(Debug, Clone, Copy)]
pub struct ChatSettings {
    /// The page's language.
    pub language: Language,
    /// The intake switches the text path also reads.
    pub settings: Settings,
    /// The client IP, for SEC-014's per-IP limit.
    pub ip: Option<IpAddr>,
}

/// One session row: IDs, codes and flags only (PRIV-001).
///
/// It is found by the SHA256 digest of the page's key, so the table holds no key that opens a chat.
/// It is also bound to the browser that started it: every later `POST` must come from that
/// browser ([`admit_chat`], SEC-042).
struct Session {
    id: Uuid,
    source: String,
    first: Option<Uuid>,
    contact: Option<Uuid>,
    sent: bool,
    age_stopped: bool,
    tries: i32,
    /// SEC-055: the current challenge's generation; every completion is fenced on it.
    generation: i32,
    conversation: Option<Uuid>,
    /// The first message's language code (`en` or `es`), never its words (PRIV-008).
    language: Option<String>,
}

/// CON-025, CON-026: the consent text the request page shows above the chat box,
/// the wording presented and recorded by [`check_code`] for the same `settings`: the template
/// [`consent_template`] picks, in `language` while Spanish conversations are on and in English
/// while they are off (a Spanish page then shows the English text that is presented).
///
/// # Errors
///
/// [`IntakeError::Template`].
pub fn web_chat_consent_text(
    language: Language,
    settings: Settings,
) -> Result<String, IntakeError> {
    let spanish = settings.spanish_conversations_on;
    let language = consent_language(language, spanish);
    render(
        consent_template(settings.safety_call_on),
        language,
        spanish,
        &[],
    )
    .map(|r| r.body)
    .map_err(|_| IntakeError::Template)
}

/// INT-047, BIZ-053: the source to record for the link's `g` code: the stored
/// code when it is an active code in `businesses`' registry, else `web` (missing, unknown,
/// retired, reserved or contact-shaped); the raw value is never stored or logged.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn request_source(
    db: &mut PgConnection,
    g_code: Option<&str>,
) -> Result<String, IntakeError> {
    resolve_source_code(db, g_code)
        .await
        .map_err(|_| IntakeError::Database)
}

/// INT-001, INT-047, CON-025: starts (or finds) the session of `key` from `g_code`'s link;
/// records no consent.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn start_chat(
    db: &mut PgConnection,
    key: &SecretString,
    g_code: Option<&str>,
    now: Timestamp,
) -> Result<Uuid, IntakeError> {
    let source = request_source(&mut *db, g_code).await?;
    sqlx::query_scalar!(
        "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at) \
         VALUES ($1, $2, $3) ON CONFLICT (key_digest) \
         DO UPDATE SET key_digest = EXCLUDED.key_digest RETURNING id",
        digest(key),
        source,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(dberr(IntakeError::Database))
}

fn digest(key: &SecretString) -> Vec<u8> {
    Sha256::digest(key.expose_secret().as_bytes()).to_vec()
}

/// What one web-chat `POST` is to [`admit_chat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatPost {
    /// A chat message under its page-sent ID: it may start a session bound to this browser and
    /// spends one of the session's [`PRE_CODE_TURNS`] (a resent ID spends none).
    Message(Uuid),
    /// CON-025, TD-CON-36: a message while homeowner texting is live: screened only, so it never
    /// creates a session (a new key goes on with none); an existing one is checked as `Message`.
    Screen(Uuid),
    /// The number, code or photo step: only this browser's existing live session.
    Step,
}

/// SEC-040, SEC-042: the browser behind one `POST`, as `server`'s guard vouched for it.
/// No `Debug`, so the proof cannot reach a log.
#[derive(Clone, Copy)]
pub struct ChatBrowser<'a> {
    /// The guard's cookie-derived `ChatCsrf` token, never a posted field; empty when missing.
    pub proof: &'a str,
    /// The trusted client IP, when the guard read one.
    pub ip: Option<IpAddr>,
    /// The live environment, where a `POST` with no trusted IP starts no session.
    pub live: bool,
}

/// What [`admit_chat`] lets one `POST` do; every answer but `Go` ran nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatAdmit {
    /// The post goes on.
    Go,
    /// The session spent its [`PRE_CODE_TURNS`]: only the local safety screen may run.
    Spent,
    /// Not this browser's live session (another browser, a lost cookie, a changed portal
    /// session, expired, purged or an unbound old row): the page starts a fresh chat.
    Fresh,
    /// No new session now: [`WEB_CHATS_PER_IP`] is spent, live had no trusted IP, or a number
    /// or code step names no session (its first message was refused; a step creates none).
    Busy,
    /// No browser proof at all.
    Refused,
}

/// Unverified bindings end this long after the first admitted `POST`.
const UNVERIFIED_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);
/// Verified bindings end this long after verification.
const VERIFIED_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// SEC-014, SEC-040, SEC-042: admit one web-chat `POST` before any read, scrub, code,
/// opt-out, vault or dispatch step. A message whose key is new creates the session bound to the
/// SHA256 digest of `browser.proof` and counts it in [`WEB_CHATS_PER_IP`] in the same transaction
/// (refused: the row is removed, the count and alert stay); any other `POST` must match the
/// stored digest within the binding's life (an hour from the first admission, 24 hours from
/// verification, never renewed). An unverified message then spends one of [`PRE_CODE_TURNS`].
///
/// # Errors
///
/// [`IntakeError::Database`] or [`ChatError::Limit`]; nothing of the call is kept.
pub async fn admit_chat(
    db: &mut PgConnection,
    key: &SecretString,
    browser: ChatBrowser<'_>,
    (post, g_code, now): (ChatPost, Option<&str>, Timestamp),
) -> Result<ChatAdmit, ChatError> {
    if browser.proof.is_empty() {
        return Ok(ChatAdmit::Refused);
    }
    let proof = Sha256::digest([b"laftly.web_chat.browser\0", browser.proof.as_bytes()].concat());
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let admit = admit_in(&mut tx, key, (browser, &proof), (post, g_code, now)).await;
    match admit {
        Ok(_) => tx.commit().await.map_err(dberr(IntakeError::Database))?,
        Err(_) => tx.rollback().await.map_err(dberr(IntakeError::Database))?,
    }
    admit
}

/// [`admit_chat`]'s steps inside its transaction.
async fn admit_in(
    tx: &mut PgConnection,
    key: &SecretString,
    (browser, proof): (ChatBrowser<'_>, &[u8]),
    (post, g_code, now): (ChatPost, Option<&str>, Timestamp),
) -> Result<ChatAdmit, ChatError> {
    let source = request_source(&mut *tx, g_code).await?;
    if let ChatPost::Message(turn) = post
        && let Some(id) = sqlx::query_scalar!(
            "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, \
             browser_digest, pre_code_turns, last_turn_id) VALUES ($1, $2, $3, $4, 1, $5) \
             ON CONFLICT (key_digest) DO NOTHING RETURNING id",
            digest(key),
            source,
            now.to_sqlx() as _,
            proof,
            turn
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(dberr(IntakeError::Database))?
    {
        return new_session(tx, id, browser, now).await;
    }
    bound(tx, key, proof, (post, now)).await
}

/// SEC-014, SEC-040: count the session just created in [`WEB_CHATS_PER_IP`]; refused (or
/// no trusted IP in live) removes it again.
async fn new_session(
    tx: &mut PgConnection,
    id: Uuid,
    browser: ChatBrowser<'_>,
    now: Timestamp,
) -> Result<ChatAdmit, ChatError> {
    let admitted = match browser.ip {
        None if browser.live => Admission::Refused(WEB_CHATS_PER_IP),
        ip => admit_web_chat(tx, ip, now)
            .await
            .map_err(|_| ChatError::Limit)?,
    };
    if admitted == Admission::Admitted {
        return Ok(ChatAdmit::Go);
    }
    sqlx::query!("DELETE FROM intake.web_chat_session WHERE id = $1", id)
        .execute(tx)
        .await
        .map_err(dberr(IntakeError::Database))?;
    Ok(ChatAdmit::Busy)
}

/// SEC-042: the existing session of `key`, locked, only when `proof` is its browser and
/// its binding is live; an unverified message then spends one pre-code turn.
async fn bound(
    tx: &mut PgConnection,
    key: &SecretString,
    proof: &[u8],
    (post, now): (ChatPost, Timestamp),
) -> Result<ChatAdmit, ChatError> {
    let row = sqlx::query!(
        "SELECT id, browser_digest IS NOT DISTINCT FROM $2 AS \"mine!\", \
         CASE WHEN verified_at IS NULL THEN started_at > $4 ELSE verified_at > $3 END \
         AS \"live!\", \
         conversation_id IS NULL AS \"pre_code!\", pre_code_turns, last_turn_id \
         FROM intake.web_chat_session WHERE key_digest = $1 FOR UPDATE",
        digest(key),
        proof,
        (now - VERIFIED_LIFE).to_sqlx() as _,
        (now - UNVERIFIED_LIFE).to_sqlx() as _
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(IntakeError::Database))?;
    let Some(row) = row else {
        return Ok(match post {
            ChatPost::Screen(_) => ChatAdmit::Go,
            ChatPost::Step => ChatAdmit::Busy,
            ChatPost::Message(_) => ChatAdmit::Fresh,
        });
    };
    if !(row.mine && row.live) {
        return Ok(ChatAdmit::Fresh);
    }
    let (ChatPost::Message(turn) | ChatPost::Screen(turn)) = post else {
        return Ok(ChatAdmit::Go);
    };
    if !row.pre_code || row.last_turn_id == Some(turn) {
        return Ok(ChatAdmit::Go);
    }
    if row.pre_code_turns >= PRE_CODE_TURNS {
        return Ok(ChatAdmit::Spent);
    }
    sqlx::query!(
        "UPDATE intake.web_chat_session SET pre_code_turns = pre_code_turns + 1, \
         last_turn_id = $2 WHERE id = $1",
        row.id,
        turn
    )
    .execute(tx)
    .await
    .map_err(dberr(IntakeError::Database))?;
    Ok(ChatAdmit::Go)
}

async fn session(db: &mut PgConnection, key: &SecretString) -> Result<Session, ChatError> {
    let row = sqlx::query!(
        "SELECT id, request_source, first_message_id, contact_id, wrong_tries, conversation_id, \
         language, age_stopped, code_generation, code_sent_at IS NOT NULL AS \"sent!\" \
         FROM intake.web_chat_session WHERE key_digest = $1",
        digest(key)
    )
    .fetch_optional(db)
    .await
    .map_err(dberr(IntakeError::Database))?
    .ok_or(ChatError::UnknownSession)?;
    Ok(Session {
        id: row.id,
        source: row.request_source,
        first: row.first_message_id,
        contact: row.contact_id,
        sent: row.sent,
        age_stopped: row.age_stopped,
        tries: row.wrong_tries,
        generation: row.code_generation,
        conversation: row.conversation_id,
        language: row.language,
    })
}

/// INT-002, INT-020, INT-038, CON-008, CON-010, CON-025, CON-035, AI-021, PRIV-008: one
/// chat message. Before the code it is screened only ([`ChatAnswer::Shown`] or
/// [`ChatAnswer::AskNumber`]) and its language code kept. After it, an opt-out word or phrase
/// lists the session's number at once ([`ChatAnswer::Shown`] with CON-009's words, nothing texted,
/// no job changed); any other verified message runs through page dispatch, with its own
/// request lock, screening, and age-stop handling.
///
/// # Errors
///
/// [`ChatError::UnknownSession`], [`ChatError::Vault`], or the text path's errors.
pub async fn chat_message(
    db: &mut PgConnection,
    secret: &SecretString,
    key: &SecretString,
    msg: &ChatIn<'_>,
    settings: Settings,
) -> Result<ChatAnswer, ChatError> {
    chat_turn(db, (secret, key), (msg, None), settings).await
}

mod turns;
pub(crate) use turns::{bar_for_stop, has_sms};
pub use turns::{
    chat_contact, chat_opt_out, chat_raw_message, chat_web_open, lock_chat_page, lock_homeowner_of,
    screen,
};
use turns::{chat_turn, lock_session, opt_out, shown, stopped_answer};

mod verification;
pub use verification::{
    check_code, check_code_replay, check_code_replay_pooled, send_code, send_code_pooled,
};
use verification::{first_message, verify_to};

// TXT-011: opening a verified turn records consent and retires the temporary contact mark.
mod opening;
use opening::same_contact;
pub use opening::{ChatStep, EXISTING_TEXT_TEMPLATE, chat_existing_text};
use opening::{live, open_checked, opted_out, require_web, reserve_check, stopped_checked};

/// The web-chat column of the "Intake order" table for `path`, for tests that compare the page's
/// steps with it (INT-043).
#[must_use]
pub fn web_chat_order(path: Path, emergency: bool) -> Vec<ChatStep> {
    let page = [
        ChatStep::ChatStarted,
        ChatStep::SafetyCheck,
        ChatStep::ConsentShown,
        ChatStep::CodeChecked,
    ];
    let shown = [
        Step::FirstText,
        Step::SafetyCheck,
        Step::SafetyText,
        Step::FirstReply,
    ];
    let rest = order(path, emergency)
        .into_iter()
        .filter(|s| !shown.contains(s));
    page.into_iter().chain(rest.map(ChatStep::Then)).collect()
}

#[cfg(test)]
#[path = "tests/web_chat_admission.rs"]
mod admission_tests;
