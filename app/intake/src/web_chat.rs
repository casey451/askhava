//! The web-chat conversation (T103; INT-001, INT-020, INT-043, INT-047, CON-025, AI-021, SEC-014,
//! PRIV-001, PRIV-008; D-132, D-419, D-470, D-963, D-1951, D-3144, D-3189, D-4044).
//!
//! T489's site pages call these through `intake::api`. [`start_chat`] keeps a session by the
//! SHA256 digest of its key and its INT-047 source (an active registered `g` code, else `web`;
//! D-6342), and records no consent. Before the code is checked, [`chat_message`] only screens: a 911-list match answers
//! the INT-004 text for the chat to show (also with the texting number suspended, D-492), a
//! business-intent message `business_signup_reply` (shown, never texted, CON-025); nothing is
//! queued and no AI or adapter is called (AI-021). [`send_code`] puts the typed number in the vault
//! (`privacy::api`, which gives the contact ID) and sends only the Verify code through the
//! [`CodeStep`] trait T489's composition implements over `adapters` (D-3144, D-963).
//! [`check_code`] calls [`CodeStep::check`] only when the number's blind index is the session's
//! own contact. After verification, only a new request spends SEC-014 admission. Each browser
//! opens or joins a web request (the first message ID and source stay with that request),
//! records the presented consent (channel `web_chat`, this session) and audits it as shown.
//! No consent text is queued (D-5848). Verified messages use the page sink under the request
//! lock; a carrier consent record transfers the request away from browser dispatch. Once the
//! session's request closes, its next message sends it back to before the code, so a new request
//! opens only through [`check_code`] (D-4056). A number on the suppression list gets
//! [`ChatError::OptedOut`] and no code (CON-013, D-4056). The page's consent text is the text the
//! switch sends (D-4057). No number is logged, stored outside the vault or put in an error.
//!
//! T645 (INT-038, CON-008, CON-010, CON-022, CON-035, TXT-002, TXT-041, D-4292, D-4473): after
//! the code an opt-out word or phrase lists the session's number by its stored blind-index digests
//! (`privacy::api::phone_digests`, `messaging::api::suppress_indexed`, channel `web_chat`) and
//! shows CON-009's words; nothing else runs. INT-038's stop runs on the pre-code screen (after the
//! 911 check) and inside page dispatch (under 13 the current session is detached in the stop transaction). The first message's language code is kept on the session and
//! decides the consent text's language, and TXT-041's line, in [`check_code`].
//!
//! T649 (INT-027, PRIV-005, PRIV-008, AI-003, AI-020, D-4294): [`chat_raw_message`], the
//! composition's entry, also holds the raw words, the vault and the LIST's names; while her
//! name-and-address question is open the turn goes to the page address handler, so her answer
//! lands on her vault contact and never in the kept description. [`chat_contact`] gives the
//! composition the verified session's contact for its vault-name scrub, and [`chat_opt_out`] is
//! the turn after a vault read that failed (D-2088).
//!
//! T975 (SEC-055, D-2348, D-6342, D-6930, D-7071): the session holds one code challenge at a time
//! (purpose, contact, generation, first successful send, ten-minute expiry, Verify SID, used
//! time; `wrong_tries` is its reserved-try count). [`send_code`] claims it before Verify and a
//! successful send completes only its own generation; [`check_code`] reserves one of five tries
//! on the exact live challenge before Verify, then revalidates and uses it once in the opening
//! transaction. No row lock is held across Verify.
//!
//! T976 (SEC-014, SEC-040, SEC-042, D-6342): [`admit_chat`] runs first on every route `POST`.
//! A new key's first message creates the session bound to the digest of the guard's
//! cookie-derived token and counts it per trusted IP; every later `POST` must come from that
//! browser within the binding's life, and unverified messages spend [`PRE_CODE_TURNS`].

use std::net::IpAddr;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::resolve_source_code;
use laftly_messaging::api::{
    CONFIRMATION_TEMPLATE, Detected, Language, RevokeChannel, SendWindow, detect_opt_out, render,
    send_window, suppress_indexed,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{
    UsPhone, Vault, VaultError, find_by_phone, keep_typed_contact, phone_digests,
    store_typed_contact,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};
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
    AgeStop, Inbound, SAFETY_TEMPLATE, Settings, UNDER_18_TEMPLATE, age_stop, consent_language,
    consent_template, language_code, language_from_code, wanted_language,
};
use crate::safety_text::safety_language;
use crate::service::{Queued, TextIn, audit_action, consent_version};
use crate::web_dispatch::{Replay, replay, unrendered_turn, web_dispatch_with_secret};

mod code_limits;

use code_limits::{admit_send, number_has_tries};

/// Code tries one challenge may reserve; past it [`check_code`] calls nothing (CON-025, SEC-055).
pub const MAX_CODE_TRIES: i32 = 5;

/// SEC-055, D-2348: a challenge lives ten minutes from its first successful send.
const CODE_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_mins(10);

/// The page's two calls to Twilio Verify, implemented by T489's composition over
/// `adapters::api::VerifyAdapter` (D-3144, D-4044); a full number is never logged.
pub trait CodeStep: Sync {
    /// CON-025, D-5989: read the live homeowner number before Verify or opening a request.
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
    /// SEC-055, D-6930: [`CodeStep::send`], answering the Verify SID when the step has one
    /// ([`send_code`] stores it on the challenge); by default `send` and no SID.
    fn send_sid(
        &self,
        number: &SecretString,
        key: &str,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async move { self.send(number, key).await.map(|()| None) }
    }
    /// SEC-014, D-7638: counts one code send and answers whether it may go: first with no contact,
    /// for the client's address alone, then for her `contact`. No default, so none is uncounted.
    fn admit_send(
        &self,
        db: &mut PgConnection,
        contact: Option<Uuid>,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, ChatError>> + Send;
    /// Whether `code` is the one sent to `number`.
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
    /// START (CON-013, CON-015, D-4056).
    #[error("the number has opted out of texts")]
    OptedOut,
    /// CON-025: the homeowner must now text the public number instead of using Verify.
    #[error("homeowner texting is live")]
    TextingLive,
    /// The new-request, code-send or code-try limit could not be checked.
    #[error("a web-chat limit could not be checked")]
    Limit,
    /// SEC-014, D-7638: a code-send limit is full, so no code went.
    #[error("a code-send limit is full")]
    SendLimit,
    /// As [`ChatError::SendLimit`], while the code this chat was last sent still works.
    #[error("a code-send limit is full and the last code is live")]
    SendLimitLive,
}

/// One chat message: its page-sent ID (the PRIV-008 message ID), scrubbed words and time.
#[derive(Debug, Clone, Copy)]
pub struct ChatIn<'a> {
    /// One UUID per chat message, sent again by a retried POST.
    pub message_id: Uuid,
    /// The scrubbed words, never the raw text.
    pub words: &'a str,
    /// When it arrived.
    pub received_at: Timestamp,
}

/// What [`chat_message`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatAnswer {
    /// A text for the chat to show (`template`, rendered): before the code, with nothing queued;
    /// at any time, an opt-out's CON-009 confirmation (on screen, never texted, CON-035); and
    /// after the code, a page-only reply (D-5848).
    Shown(&'static str, String),
    /// Before the code, nothing to show: the page asks for her mobile number.
    AskNumber,
    /// CON-025, D-5848: after the code, the page dispatch's replies for the page, never a
    /// homeowner outbox row; the site shows each reply's body in the chat with no notice
    /// (D-6673). Also an age-stopped session's INT-004 words then INT-038's line (D-6716; a
    /// detached marker's replies carry the nil request ID).
    Page(Vec<PageReply>),
}

/// The raw words of one chat message, the vault its name-and-address answer goes to and the
/// public names a LIST reads (INT-027, TXT-031, D-4294); held only while
/// [`chat_raw_message`] runs. No `Debug`: it holds the raw text.
pub type ChatRaw<'a> = (RawReply<'a>, &'a [(Uuid, String)]);

/// What [`check_code`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// The right code: the request and an empty queue (CON-025).
    Verified(Uuid, Vec<Queued>),
    /// A wrong or missing code, or another number: nothing sent, no consent.
    Wrong,
    /// [`MAX_CODE_TRIES`] used up by this chat, or by every chat on the number: nothing called.
    TooManyTries,
    /// SEC-014's new-request limit is full: nothing opened (D-1951).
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
    /// The first message's language code (`en` or `es`), never its words (PRIV-008, D-4292).
    language: Option<String>,
}

/// CON-025, CON-026, D-4044, D-4057: the consent text the request page shows above the chat box,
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

/// INT-047, BIZ-053, D-457, D-6342: the source to record for the link's `g` code: the stored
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
    .map_err(|_| IntakeError::Database)
}

fn digest(key: &SecretString) -> Vec<u8> {
    Sha256::digest(key.expose_secret().as_bytes()).to_vec()
}

/// D-6342: what one web-chat `POST` is to [`admit_chat`].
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

/// SEC-040, SEC-042, D-6342: the browser behind one `POST`, as `server`'s guard vouched for it.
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

/// D-6342: what [`admit_chat`] lets one `POST` do; every answer but `Go` ran nothing else.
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

/// Unverified bindings end this long after the first admitted `POST` (D-6342).
const UNVERIFIED_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);
/// Verified bindings end this long after verification (D-6342).
const VERIFIED_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// SEC-014, SEC-040, SEC-042, D-6342: admit one web-chat `POST` before any read, scrub, code,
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let admit = admit_in(&mut tx, key, (browser, &proof), (post, g_code, now)).await;
    match admit {
        Ok(_) => tx.commit().await.map_err(|_| IntakeError::Database)?,
        Err(_) => tx.rollback().await.map_err(|_| IntakeError::Database)?,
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
        .map_err(|_| IntakeError::Database)?
    {
        return new_session(tx, id, browser, now).await;
    }
    bound(tx, key, proof, (post, now)).await
}

/// SEC-014, SEC-040, D-6342: count the session just created in [`WEB_CHATS_PER_IP`]; refused (or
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
        .map_err(|_| IntakeError::Database)?;
    Ok(ChatAdmit::Busy)
}

/// SEC-042, D-6342: the existing session of `key`, locked, only when `proof` is its browser and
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
    .map_err(|_| IntakeError::Database)?;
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
    .map_err(|_| IntakeError::Database)?;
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
    .map_err(|_| IntakeError::Database)?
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

/// INT-002, INT-020, INT-038, CON-008, CON-010, CON-025, CON-035, AI-021, PRIV-008, D-4292: one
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

/// INT-027, PRIV-001, PRIV-005, D-4294, D-5387: [`chat_message`] with her raw words, the vault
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

/// The one body of [`chat_message`] and [`chat_raw_message`]. CON-008, CON-010, INT-038, D-6716:
/// a session still holding a contact and request (a 13 to 17 stop keeps them) opts out first, so
/// the age bar never blocks an opt-out; then an age-stopped session gets [`stopped_answer`].
async fn chat_turn(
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
        tx.commit().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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

/// INT-038, INT-002, INT-004, D-385, D-6716: a stopped session's answer in its kept language,
/// retaining neither the age nor the message: the age line, after INT-004's safety words when
/// `words` hit the 911 list (emergency first, as [`screen`]).
fn stopped_answer(s: &Session, words: &str, settings: Settings) -> Result<ChatAnswer, IntakeError> {
    let language = s
        .language
        .as_deref()
        .map(language_from_code)
        .unwrap_or(Language::En);
    let spanish_on = settings.spanish_conversations_on;
    let age = rendered(UNDER_18_TEMPLATE, language, spanish_on)?;
    if !matches!(check(words, false), Check::Match(_)) {
        return Ok(ChatAnswer::Shown(UNDER_18_TEMPLATE, age));
    }
    let safety = safety_language(words, None, Some(language));
    let safety = rendered(SAFETY_TEMPLATE, safety, spanish_on)?;
    let conversation = s.conversation.unwrap_or_default();
    let reply = |template, body| PageReply {
        conversation,
        template,
        body,
    };
    Ok(ChatAnswer::Page(vec![
        reply(SAFETY_TEMPLATE, safety),
        reply(UNDER_18_TEMPLATE, age),
    ]))
}

/// INT-038, PRIV-007, D-6717: the turn of an age-stopped session. A later under-13 statement on a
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let homeowner = lock_homeowner_of(&mut tx, contact).await?;
    let current = lock_session(&mut tx, key).await?;
    if current.age_stopped && current.contact == Some(contact) {
        bar_for_stop(&mut tx, current.id, AgeStop::Under13).await?;
        if let Some(homeowner) = homeowner {
            crate::age_purge::purge_sender(&mut tx, (homeowner, contact), msg.received_at).await?;
        }
        tx.commit().await.map_err(|_| IntakeError::Database)?;
    }
    stopped_answer(&current, msg.words, settings).map_err(ChatError::from)
}

/// Locks the homeowner row of `contact` (the first lock of every turn that changes her rows) and
/// returns its ID; `None` when she has none. "Delete my data" takes it too, so no turn in flight
/// stores her words after the delete looked for them (PRIV-011, L-3052).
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
    .map_err(|_| IntakeError::Database)
}

/// Lock the session and read its current state, never the pre-Verify snapshot.
async fn lock_session(tx: &mut PgConnection, key: &SecretString) -> Result<Session, ChatError> {
    sqlx::query_scalar!(
        "SELECT id FROM intake.web_chat_session WHERE key_digest = $1 FOR UPDATE",
        digest(key)
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(answer)
}

/// Whether `request` is still `contact`'s open request, read in the turn's transaction with its
/// conversation row locked (`SELECT ... FOR UPDATE`, D-5848), so it cannot close under the turn.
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

/// D-2088, CON-008, D-4294: the turn of a message whose vault read failed (a value that will not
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

/// AI-003, AI-020, D-4294: the vault contact of the session of `key` once its code was checked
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
/// since T645's opt-out check ran first (D-4292, D-4294).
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

/// INT-038, PRIV-007, PRIV-008, D-6047, D-6716: keep only a detached marker (the flag and the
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
    .map_err(|_| IntakeError::Database)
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
    .map_err(|_| IntakeError::Database)
}

/// INT-038, PRIV-007, D-6047, D-6683: bars a verified page session for its age stop before the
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

/// CON-008, CON-010, CON-022, CON-035, D-4418, D-4473: an opt-out typed after the code lists the
/// session contact's number by its stored blind-index digests (no vault, no plaintext read, no
/// contact row lock) with channel `web_chat` at `now`, and answers CON-009's words on screen,
/// never by text; no job or request changes (JOB-020). A contact with no digest lists nothing.
async fn opt_out(
    db: &mut PgConnection,
    (contact, s): (Uuid, &Session),
    how: Detected,
    now: Timestamp,
) -> Result<ChatAnswer, ChatError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    let kept = s.language.as_deref().map(language_from_code);
    confirmation(how, kept.unwrap_or(Language::En)).map_err(ChatError::from)
}

/// CON-009, CON-035: the opt-out confirmation's words for the page, in Spanish for a Spanish word
/// or phrase or a Spanish chat.
fn confirmation(how: Detected, language: Language) -> Result<ChatAnswer, IntakeError> {
    let spanish = how.spanish() || language == Language::Es;
    let language = if spanish { Language::Es } else { Language::En };
    shown(CONFIRMATION_TEMPLATE, language, false)
}

/// `template` rendered in `language` (as the registry allows) for the chat to show.
fn shown(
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
fn rendered(
    template: &'static str,
    language: Language,
    spanish_on: bool,
) -> Result<String, IntakeError> {
    render(template, language, spanish_on, &[])
        .map(|r| r.body)
        .map_err(|_| IntakeError::Template)
}

/// SEC-014, INT-047, CON-005, D-1951, D-4056: the session's request has closed, so the session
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
    .map_err(|_| IntakeError::Database)
}

/// The pre-code screen (INT-002, INT-004, INT-020, INT-038, CON-008, CON-010, D-4292): the stem
/// match first, then an opt-out (CON-009's words, nothing listed: no number yet), a stated age
/// under 18 (INT-038's reply), then the phrase list; only a message with none asks the number.
/// Live callers interpret `AskNumber` as the public texting instruction, without writes.
///
/// # Errors
/// A reply template could not be rendered.
pub fn screen(words: &str, settings: Settings) -> Result<ChatAnswer, IntakeError> {
    let wanted = wanted_language(words, None);
    let spanish_on = settings.spanish_conversations_on;
    if matches!(check(words, false), Check::Match(_)) {
        return shown(
            SAFETY_TEMPLATE,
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

/// PRIV-008, TXT-002, D-4292: the session's first message ID and its language code (never its
/// words), both kept from the first message on.
async fn first_message(
    db: &mut PgConnection,
    id: Uuid,
    msg: &ChatIn<'_>,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET first_message_id = COALESCE(first_message_id, $2), \
         language = CASE WHEN first_message_id IS NULL THEN $3 ELSE language END WHERE id = $1",
        id,
        msg.message_id,
        language_code(wanted_language(msg.words, None))
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(|_| IntakeError::Database)
}

/// CON-025, TXT-038, PRIV-001, SEC-055: the typed `number` goes into the vault (or is found there
/// by its blind index) and gets only the Verify code; the session keeps the contact ID alone. A
/// verified session sends nothing more. The challenge is claimed before Verify ([`claim_send`])
/// and only a successful send of that generation makes it checkable ([`sent`]). L-0107, D-7402:
/// the number is read once ([`UsPhone`]); its `+1` and ten digits find or store the contact and
/// are the number the code step texts.
///
/// # Errors
///
/// [`ChatError::BadNumber`], [`ChatError::Vault`], [`ChatError::CodeStep`] or a database error.
pub async fn send_code<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let claimed = claim_for_send(db, (vault, code), key, number, now).await?;
    let Some((ids, number, idempotency)) = claimed else {
        return Ok(false);
    };
    let sid = code.send_sid(&verify_to(&number), &idempotency).await?;
    Ok(sent(db, ids, sid.as_deref(), now).await?)
}

/// As [`send_code`], for a request handler: the steps before Verify take a connection from `pool`
/// and give it back, and recording the send takes another, so none is held while Verify sends
/// (D-2349, D-3041; L-2461).
///
/// # Errors
///
/// As [`send_code`].
pub async fn send_code_pooled<C: CodeStep>(
    pool: &PgPool,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
    let claimed = claim_for_send(&mut db, (vault, code), key, number, now).await?;
    drop(db);
    let Some((ids, number, idempotency)) = claimed else {
        return Ok(false);
    };
    let sid = code.send_sid(&verify_to(&number), &idempotency).await?;
    let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
    Ok(sent(&mut db, ids, sid.as_deref(), now).await?)
}

/// [`send_code`]'s database steps before Verify, on one connection the caller gives back before
/// the send (D-2349, D-3041; L-2461): the session, contact and generation claimed, her number and
/// the send's idempotency label; `None` when nothing is to be sent.
async fn claim_for_send<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<Option<((Uuid, i32, Uuid), UsPhone, String)>, ChatError> {
    let s = session(db, key).await?;
    if s.age_stopped {
        return Ok(None);
    }
    require_web(db, code).await?;
    if s.conversation.is_some() {
        return Ok(None);
    }
    let number = UsPhone::parse(number.expose_secret()).map_err(|_| ChatError::BadNumber)?;
    let sender = (code, vault, &s, &number);
    admit_send(db, sender, None, now).await?;
    let contact = contact_of(db, vault, &number).await?;
    if opted_out(db, vault, contact, now).await? {
        return Err(ChatError::OptedOut);
    }
    admit_send(db, sender, Some(contact), now).await?;
    let Some(generation) = claim_send(db, s.id, contact, now).await? else {
        return Ok(None);
    };
    let idempotency = format!(
        "web-chat-{}-{generation}-{}",
        s.id.simple(),
        now.as_second()
    );
    require_web(db, code).await?;
    if session(db, key).await?.age_stopped {
        return Ok(None);
    }
    Ok(Some(((s.id, generation, contact), number, idempotency)))
}

/// SEC-055, D-6342: claims the session's challenge for `contact` before Verify is called, in a
/// short transaction (no lock held across the network). A live challenge (same contact, sent,
/// unused, unexpired at `now`) keeps its generation, expiry and tries; anything else opens a new
/// generation with no send and no proof. D-7178: while the replaced challenge is unused and its
/// ten minutes run (or nothing was ever sent), the new generation keeps its tries and that expiry
/// as the fence, so switching numbers buys no guess; after expiry or use they reset. `None` once
/// verified or age-stopped.
async fn claim_send(
    db: &mut PgConnection,
    id: Uuid,
    contact: Uuid,
    now: Timestamp,
) -> Result<Option<i32>, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let Some(row) = sqlx::query!(
        "SELECT code_generation, (contact_id = $2 AND code_sent_at IS NOT NULL \
         AND code_used_at IS NULL AND code_expires_at > $3) IS TRUE AS \"live!\", \
         (code_used_at IS NULL AND (code_expires_at IS NULL OR code_expires_at > $3)) \
         AS \"carry!\" \
         FROM intake.web_chat_session WHERE id = $1 AND NOT age_stopped \
         AND conversation_id IS NULL AND verified_at IS NULL FOR UPDATE",
        id,
        contact,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?
    else {
        return Ok(None);
    };
    let generation = if row.live {
        row.code_generation
    } else {
        sqlx::query_scalar!(
            "UPDATE intake.web_chat_session SET contact_id = $2, code_generation = \
             code_generation + 1, code_sent_at = NULL, code_sid = NULL, code_used_at = NULL, \
             code_expires_at = CASE WHEN $3::boolean THEN code_expires_at END, \
             wrong_tries = CASE WHEN $3 THEN wrong_tries ELSE 0 END \
             WHERE id = $1 RETURNING code_generation",
            id,
            contact,
            row.carry
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| IntakeError::Database)?
    };
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Some(generation))
}

/// SEC-055, D-6930, D-7071: a successful send completes only its own generation (fenced on
/// generation, contact, unused, not verified, not age-stopped): the first sets `code_sent_at` to
/// `now` and the expiry ten minutes on (replacing a carried fence, D-7178); a live resend keeps
/// both. `false` for a stale completion.
async fn sent(
    db: &mut PgConnection,
    (id, generation, contact): (Uuid, i32, Uuid),
    sid: Option<&str>,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let expires = now
        .checked_add(CODE_LIFE)
        .map_err(|_| IntakeError::Database)?;
    sqlx::query!(
        "UPDATE intake.web_chat_session SET code_sent_at = COALESCE(code_sent_at, $4), \
         code_expires_at = CASE WHEN code_sent_at IS NULL THEN $5 ELSE code_expires_at END, \
         code_sid = COALESCE($6, code_sid) \
         WHERE id = $1 AND code_generation = $2 AND contact_id = $3 AND code_used_at IS NULL \
         AND NOT age_stopped AND conversation_id IS NULL AND verified_at IS NULL",
        id,
        generation,
        contact,
        now.to_sqlx() as _,
        expires.to_sqlx() as _,
        sid
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(|_| IntakeError::Database)
}

/// L-0107: the number the code step is given, the same `+1` and ten digits the vault indexes.
fn verify_to(number: &UsPhone) -> SecretString {
    SecretString::from(number.e164().to_owned())
}

/// PRIV-001, PRIV-032: the vault contact of the typed `number`, stored now when there is none; a
/// contact stored here is marked as typed, so it goes after 48 hours unless a right code or a record
/// keeps it.
async fn contact_of(
    db: &mut PgConnection,
    vault: &Vault,
    number: &UsPhone,
) -> Result<Uuid, ChatError> {
    let vault_err = |e: VaultError| match e {
        VaultError::BadPhone => ChatError::BadNumber,
        _ => ChatError::Vault,
    };
    if let Some(id) = find_by_phone(db, vault, number.e164())
        .await
        .map_err(vault_err)?
    {
        return Ok(id);
    }
    match store_typed_contact(db, vault, number).await {
        // Another first message from this number stored it since the lookup (D-1751, L-1933).
        Err(VaultError::PhoneTaken) => find_by_phone(db, vault, number.e164())
            .await
            .map_err(vault_err)?
            .ok_or(ChatError::Vault),
        stored => stored.map_err(vault_err),
    }
}

/// CON-025, TXT-038, SEC-014, D-1951, D-4044: checks the typed `code` for `number`. A missing
/// code, a session with no code sent, or a number whose blind index is not the session's contact
/// is a wrong try with nothing called; the right code opens the request ([`open_verified`]).
///
/// # Errors
///
/// [`ChatError::CodeStep`], [`ChatError::Limit`], [`ChatError::Vault`] or an intake error.
pub async fn check_code<C: CodeStep>(
    db: &mut PgConnection,
    (secret, vault, code): (&SecretString, &Vault, &C),
    key: &SecretString,
    (number, typed): (&SecretString, &str),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<Checked, ChatError> {
    check_code_inner(
        db,
        (secret, vault, code),
        key,
        (number, typed, None),
        (chat, now),
        false,
    )
    .await
    .map(|(done, _)| done)
}

/// Check a page code and replay its untrusted pre-code description only on a fresh open.
/// Missing words ask for the description again; legacy `check_code` does not replay.
///
/// # Errors
/// The code check, vault or intake transaction may fail; no partial open is committed.
pub async fn check_code_replay<C: CodeStep>(
    db: &mut PgConnection,
    parts: (&SecretString, &Vault, &C),
    key: &SecretString,
    typed: (&SecretString, &str, Option<&SecretString>),
    at: (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    check_code_inner(db, parts, key, typed, at, true).await
}

async fn check_code_inner<C: CodeStep>(
    db: &mut PgConnection,
    (_secret, vault, code): (&SecretString, &Vault, &C),
    key: &SecretString,
    (number, typed, said): (&SecretString, &str, Option<&SecretString>),
    (chat, now): (ChatSettings, Timestamp),
    replay_page: bool,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let parts = (vault, code);
    let at = (chat, now);
    let (s, to) = match reserve_check(db, parts, key, (number, typed), at).await? {
        Ok(attempt) => attempt,
        Err(done) => return Ok((done, Vec::new())),
    };
    let answer = code.check(&to, typed.trim()).await;
    finish_check(db, parts, key, (s, answer), (said, replay_page), at).await
}

/// D-2349, D-3041, L-2461: as [`check_code_replay`], but with no connection held
/// during Verify. The attempt stays spent even if the handler is cancelled.
///
/// # Errors
/// As [`check_code_replay`], including an intake database error on either checkout.
pub async fn check_code_replay_pooled<C: CodeStep>(
    pool: &PgPool,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    (number, typed, said): (&SecretString, &str, Option<&SecretString>),
    at: (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let parts = (vault, code);
    let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
    let (s, to) = match reserve_check(&mut db, parts, key, (number, typed), at).await? {
        Ok(attempt) => attempt,
        Err(done) => return Ok((done, Vec::new())),
    };
    drop(db);
    let answer = code.check(&to, typed.trim()).await;
    let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
    finish_check(&mut db, parts, key, (s, answer), (said, true), at).await
}

/// SEC-055, CON-013: recheck eligibility after Verify, then relock the same generation
/// before opening or replaying anything. A provider failure does not restore the attempt.
/// PRIV-032: a right code proves the number before anything else can end the check, so its contact
/// is kept also when no request opens: a full new-request limit, a stated age, texting gone live.
async fn finish_check<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    (s, checked): (Session, Result<bool, ChatError>),
    (said, replay_page): (Option<&SecretString>, bool),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    if let (Ok(true), Some(contact)) = (&checked, s.contact) {
        let kept = keep_typed_contact(db, contact).await;
        kept.map_err(|_| ChatError::Vault)?;
    }
    require_web(db, code).await?;
    let accepted = checked?;
    let current = session(db, key).await?;
    if current.age_stopped {
        return Ok((stopped_checked(&current, chat.settings)?, Vec::new()));
    }
    if !accepted {
        return Ok((Checked::Wrong, Vec::new()));
    }
    // CON-013: vault reads refuse a transaction, so read the list again before relocking.
    if opted_out(db, vault, s.contact.ok_or(IntakeError::Database)?, now).await? {
        return Err(ChatError::OptedOut);
    }
    open_checked(db, (vault, code), key, s, (said, replay_page), (chat, now)).await
}

/// D-6036: only the still-current, verified challenge may open and replay the page.
async fn open_checked<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    s: Session,
    (said, replay_page): (Option<&SecretString>, bool),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let raw = capped(said);
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let s = match relock(&mut tx, key, s, (chat.settings, now)).await? {
        Ok(s) => s,
        Err(done) => return rolled_back(tx, done).await,
    };
    require_web(&mut tx, code).await?;
    // D-6036: an attaching browser must not replay forged age or opt-out words.
    let attaching = replay_page && attaches(&mut tx, &s).await?;
    if replay_page
        && !attaching
        && let Some(done) = replay_stop(&mut tx, &s, raw, chat, now).await?
    {
        tx.commit().await.map_err(|_| IntakeError::Database)?;
        return Ok((done, Vec::new()));
    }
    require_web(&mut tx, code).await?;
    let (done, fresh) = open_verified(&mut tx, &s, chat, now).await?;
    if !(replay_page && fresh) {
        tx.commit().await.map_err(|_| IntakeError::Database)?;
        return Ok((done, Vec::new()));
    }
    if attaching && (age_stop(raw).is_some() || detect_opt_out(raw).is_some()) {
        tx.rollback().await.map_err(|_| IntakeError::Database)?;
        return stop_alone(db, &s, raw, (chat, now)).await;
    }
    match replay_fresh(&mut tx, (vault, &s), &done, (raw, now), chat.settings).await? {
        Replay::Page(page) => {
            tx.commit().await.map_err(|_| IntakeError::Database)?;
            Ok((done, page))
        }
        Replay::Age(stop) => {
            tx.rollback().await.map_err(|_| IntakeError::Database)?;
            Ok((under_age(db, &s, raw, chat, stop).await?, Vec::new()))
        }
    }
}

/// D-6091: ends the opening transaction (and its row locks) at once when the relock refuses.
async fn rolled_back(
    tx: sqlx::Transaction<'_, sqlx::Postgres>,
    done: Checked,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    tx.rollback().await.map_err(|_| IntakeError::Database)?;
    Ok((done, Vec::new()))
}

/// D-6036: the precheck saw her open request but the open made a fresh one (it closed in
/// between), so the fresh open is rolled back and the replayed stop runs on its own.
async fn stop_alone(
    db: &mut PgConnection,
    s: &Session,
    raw: &str,
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let stopped = replay_stop(&mut tx, s, raw, chat, now).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok((stopped.ok_or(IntakeError::Database)?, Vec::new()))
}

/// The capped raw `said` (at most 20 lines of at most 2,000 characters each, INT-038, D-6091);
/// anything longer counts as no description, so the page asks for it again.
fn capped(said: Option<&SecretString>) -> &str {
    let raw = said.map_or("", |value| value.expose_secret());
    let fits = raw.lines().count() <= 20 && raw.lines().all(|line| line.chars().count() <= 2000);
    if fits { raw } else { "" }
}

/// D-6091, SEC-055: locks the session row so two code POSTs at once serialise, then rereads it; a
/// changed contact, unsent code, other generation or used or expired challenge is `Wrong` and an
/// already verified session returns at once (no replay).
async fn relock(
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
async fn live(tx: &mut PgConnection, s: &Session, now: Timestamp) -> Result<bool, IntakeError> {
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
    .map_err(|_| IntakeError::Database)
}

/// D-6036: whether `open_verified` would attach this session to the contact's open request. The
/// homeowner row is locked first (as `models::lock_homeowner` and `homeowner_for` lock it), so no
/// other session or text can open or close her request between this check and the open.
async fn attaches(tx: &mut PgConnection, s: &Session) -> Result<bool, ChatError> {
    let contact = s.contact.ok_or(IntakeError::Database)?;
    lock_homeowner_of(tx, contact).await?;
    Ok(models::open_conversation(tx, contact).await?.is_some())
}

/// D-6091: the replay on a fresh open, inside the opening transaction (the caller commits a page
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

/// INT-038, CON-009, D-6036: a stop in the replayed raw `said`: a stated age under 18 shows INT-038's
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

/// INT-038, D-6047: INT-038's words for the page and the persisted session bar.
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

fn stopped_checked(s: &Session, settings: Settings) -> Result<Checked, IntakeError> {
    let ChatAnswer::Shown(template, body) = stopped_answer(s, "", settings)? else {
        return Err(IntakeError::Template);
    };
    Ok(Checked::Stopped(template, body))
}

/// CON-025, SEC-014, SEC-055: reserve the try before contacting Verify. Return only the
/// matching session and normalized destination, or the page result if no check is due.
async fn reserve_check<C: CodeStep>(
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

/// CON-025, L-0107: `number` read once ([`UsPhone`]) when its blind index is the session's
/// `contact`, else `None` (a number that is not a US one included); Verify checks that reading.
async fn same_contact(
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

/// SEC-055, D-2348: reserves one of [`MAX_CODE_TRIES`] on the session's exact challenge (its
/// generation and contact, sent, unused, unexpired at `now`) before Verify is called; the try
/// stays spent whatever Verify answers, an error or a right final code included.
async fn reserve(db: &mut PgConnection, s: &Session, now: Timestamp) -> Result<bool, IntakeError> {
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
    .map_err(|_| IntakeError::Database)
}

/// SEC-055: the answer when no try could be reserved: an existing result, the cap, or `Wrong`.
fn refused(current: &Session) -> Checked {
    match current.conversation {
        Some(id) => Checked::Verified(id, Vec::new()),
        None if current.tries >= MAX_CODE_TRIES => Checked::TooManyTries,
        None => Checked::Wrong,
    }
}

/// CON-025, D-5989: a live or unreadable switch is never permission to use web Verify.
async fn require_web<C: CodeStep>(db: &mut PgConnection, code: &C) -> Result<(), ChatError> {
    if code.live_number(db).await?.is_some() {
        return Err(ChatError::TextingLive);
    }
    Ok(())
}

/// CON-013, CON-015, D-4056: whether `contact`'s number is on the suppression list.
async fn opted_out(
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
    .map_err(|_| IntakeError::Database)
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

/// SEC-014, D-1951, L-1936: only charge a new request. The caller already locked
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
    let mut attempt = tx.begin().await.map_err(|_| IntakeError::Database)?;
    let admitted = admit_new_request(&mut *attempt, (contact, ip), now)
        .await
        .map_err(|_| ChatError::Limit)?;
    if admitted == Admission::Admitted {
        let homeowner = models::homeowner_for(&mut attempt, contact, now).await?;
        let ids = (homeowner, first);
        if let Some(request) = models::open(&mut attempt, ids, names, now).await? {
            attempt.commit().await.map_err(|_| IntakeError::Database)?;
            return Ok(Opening::Fresh { homeowner, request });
        }
    } else if models::open_conversation(&mut attempt, contact)
        .await?
        .is_none()
    {
        attempt.commit().await.map_err(|_| IntakeError::Database)?;
        return Ok(Opening::Refused);
    }
    attempt
        .rollback()
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(Opening::Existing)
}

/// CON-025, D-5989: admit, open or attach, and record presented web consent atomically.
/// Attaching to an SMS request is refused; no consent text and no TXT-041 line is queued (the
/// line shows on the page once per request through `replay_fresh`, TXT-011, D-6673).
async fn open_verified(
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

/// D-5997 ruling 5: the page-only line for a request already open by text, never queued.
pub const EXISTING_TEXT_TEMPLATE: &str = "web_existing_text_request";

/// D-5997 ruling 5: the code step's [`EXISTING_TEXT_TEMPLATE`] line, in `language` already chosen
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

/// CON-025, D-5997 ruling 5: the page's [`EXISTING_TEXT_TEMPLATE`] line after a later turn meets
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

/// INT-047, D-6342: record the request's source, re-resolved when the request opens (a code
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
    .map_err(|_| IntakeError::Database)
}

/// CON-005, D-5989: one genuine consent presentation per verified session and conversation.
async fn record(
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
    .map_err(|_| IntakeError::Database)?;
    audit_action(tx, Actor::Homeowner(homeowner), "intake.consent_shown", id).await?;
    Ok(())
}

/// SEC-055: marks the session verified and uses its challenge, once, in the opening transaction;
/// a used or replaced challenge fails the open.
async fn verified(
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
    .map_err(|_| IntakeError::Database)?;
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

/// INT-043, D-446: the web-chat column of the "Intake order" table for `path` (the path it's on).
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
mod admission_tests {
    //! T976 (SEC-014, SEC-040, SEC-042, D-6342): [`admit_chat`]'s binding life, browser match,
    //! per-IP clock hour, shared missing-IP bucket, live refusal and pre-code turns. Fake data.
    use super::*;
    use sqlx::PgPool;

    const A: &str = "fake-proof-browser-a";
    const B: &str = "fake-proof-browser-b";

    fn key(n: u8) -> SecretString {
        SecretString::from(format!("{:032x}", 0xfe00 + u32::from(n)))
    }

    fn at(minutes: i64) -> Timestamp {
        "2026-06-01T15:00:00Z".parse::<Timestamp>().expect("time")
            + jiff::SignedDuration::from_mins(minutes)
    }

    fn browser(proof: &str, ip: u8, live: bool) -> ChatBrowser<'_> {
        let ip = (ip > 0).then(|| IpAddr::from([198, 51, 100, ip]));
        ChatBrowser { proof, ip, live }
    }

    async fn admit(
        pool: &PgPool,
        n: u8,
        (b, post): (ChatBrowser<'_>, ChatPost),
        now: i64,
    ) -> ChatAdmit {
        let mut db = pool.acquire().await.expect("db");
        admit_chat(&mut db, &key(n), b, (post, None, at(now)))
            .await
            .expect("admit")
    }

    async fn rows(pool: &PgPool) -> i64 {
        let n = sqlx::query_scalar!("SELECT count(*) AS \"n!\" FROM intake.web_chat_session");
        n.fetch_one(pool).await.expect("rows")
    }

    fn message() -> ChatPost {
        ChatPost::Message(Uuid::new_v4())
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn binding_is_this_browser_and_ends_without_renewal(pool: PgPool) {
        assert_eq!(
            admit(&pool, 1, (browser(A, 1, false), message()), 0).await,
            ChatAdmit::Go
        );
        assert_eq!(
            admit(&pool, 1, (browser("", 1, false), ChatPost::Step), 1).await,
            ChatAdmit::Refused
        );
        assert_eq!(
            admit(&pool, 1, (browser(B, 1, false), ChatPost::Step), 1).await,
            ChatAdmit::Fresh
        );
        assert_eq!(
            admit(&pool, 1, (browser(B, 1, false), message()), 1).await,
            ChatAdmit::Fresh
        );
        assert_eq!(
            admit(&pool, 1, (browser(A, 2, false), ChatPost::Step), 59).await,
            ChatAdmit::Go
        );
        assert_eq!(
            admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), 60).await,
            ChatAdmit::Fresh
        );
        assert_eq!(
            admit(&pool, 2, (browser(A, 1, false), ChatPost::Step), 0).await,
            ChatAdmit::Busy
        );
        assert_eq!(rows(&pool).await, 1, "a step never creates a session");
        let verified = sqlx::query!(
            "UPDATE intake.web_chat_session SET contact_id = gen_random_uuid(), \
             code_sent_at = $1, verified_at = $1",
            at(50).to_sqlx() as _
        );
        verified.execute(&pool).await.expect("verify");
        let day = 50 + 24 * 60;
        assert_eq!(
            admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), day - 1).await,
            ChatAdmit::Go
        );
        assert_eq!(
            admit(&pool, 1, (browser(A, 1, false), ChatPost::Step), day).await,
            ChatAdmit::Fresh
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn ten_sessions_per_ip_per_clock_hour(pool: PgPool) {
        for n in 1..=10 {
            assert_eq!(
                admit(&pool, n, (browser(A, 1, true), message()), 5).await,
                ChatAdmit::Go
            );
        }
        assert_eq!(
            admit(&pool, 11, (browser(A, 1, true), message()), 59).await,
            ChatAdmit::Busy
        );
        assert_eq!(rows(&pool).await, 10);
        assert_eq!(
            admit(&pool, 12, (browser(A, 2, true), message()), 59).await,
            ChatAdmit::Go
        );
        assert_eq!(
            admit(&pool, 11, (browser(A, 1, true), message()), 60).await,
            ChatAdmit::Go
        );
        assert_eq!(rows(&pool).await, 12);
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn missing_ip_is_refused_live_and_shared_elsewhere(pool: PgPool) {
        assert_eq!(
            admit(&pool, 1, (browser(A, 0, true), message()), 0).await,
            ChatAdmit::Busy
        );
        assert_eq!(rows(&pool).await, 0);
        for n in 1..=10 {
            let proof = if n % 2 == 0 { A } else { B };
            assert_eq!(
                admit(&pool, n, (browser(proof, 0, false), message()), 0).await,
                ChatAdmit::Go
            );
        }
        assert_eq!(
            admit(&pool, 11, (browser(B, 0, false), message()), 0).await,
            ChatAdmit::Busy
        );
        assert_eq!(
            admit(&pool, 12, (browser(B, 3, false), message()), 0).await,
            ChatAdmit::Go
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn ten_pre_code_turns_and_a_resent_turn_counts_once(pool: PgPool) {
        let first = Uuid::new_v4();
        let a = browser(A, 1, false);
        assert_eq!(
            admit(&pool, 1, (a, ChatPost::Message(first)), 0).await,
            ChatAdmit::Go
        );
        assert_eq!(
            admit(&pool, 1, (a, ChatPost::Message(first)), 0).await,
            ChatAdmit::Go
        );
        for _ in 2..=10 {
            assert_eq!(
                admit(&pool, 1, (a, ChatPost::Screen(Uuid::new_v4())), 1).await,
                ChatAdmit::Go
            );
        }
        assert_eq!(admit(&pool, 1, (a, message()), 2).await, ChatAdmit::Spent);
        assert_eq!(admit(&pool, 1, (a, ChatPost::Step), 2).await, ChatAdmit::Go);
        assert_eq!(
            admit(&pool, 2, (a, ChatPost::Screen(Uuid::new_v4())), 2).await,
            ChatAdmit::Go
        );
        assert_eq!(
            rows(&pool).await,
            1,
            "a live-texting screen creates no session"
        );
    }
}
