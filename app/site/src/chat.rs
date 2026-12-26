//! The request page and its web chat at `/request` (T489; CON-025, WEB-014, WEB-006, AI-026,
//! A11Y-035, SEC-014, PRIV-008; D-3144, D-3189, D-3744, D-3878, D-3882, D-4044, D-4120).
//!
//! [`chat_routes`] serves `GET` and `POST` [`REQUEST_PATH`] (the path the footer's "Get quotes"
//! link uses, never `/chat`, WEB-003). The page shows `intake::api::web_chat_consent_text`, the
//! English above the Spanish draft (`lang="es"`, marked for review, D-7088), with no agree
//! button, then, unless the AI switch is read as off (`routes::ai_line_shown`), AI-026's line, then one question per
//! server-rendered page with the chat so far above it (A11Y-035): the job, then the mobile number,
//! then the Verify code. Each form carries a fresh message ID that T103's `chat_message` keeps as
//! the PRIV-008 message ID, so a retried `POST` stores nothing twice (D-3189). The typed words are
//! scrubbed by the composition before anything reads them: with keys by [`ChatKeys::read`] (after
//! the code with her vault name and stated names, T649, D-4294), else by [`Scrub`]
//! (`privacy::api::scrub`, which `site` may not call); after the code her raw words go only to
//! [`ChatKeys::turn`], so her name-and-address answer reaches the vault (INT-027). The typed number goes back
//! only into this `no-store` page, in the code form's hidden field (D-4044) and, after a refused number, in its field; it is never logged, stored here or put in a URL.
//! A refusing notice is a focused error summary first in `main` linking to the field, and a refused message step refills her words (A11Y-030, T656). The code step is the composition's [`ChatKeys`] (T103's `send_code` and
//! `check_code` over the vault and Verify, D-963, D-3144); without it (dev and `Ci`) the code step sends and stores nothing and
//! says codes can't be sent right now, answering 200 (D-3744). A new request SEC-014's limit
//! refuses opens nothing and the page says to try again later. The cross-site and CSRF checks are `server`'s layer, which hands the page its token as [`ChatCsrf`] (D-3882) and a `POST` its client IP as [`ChatClientIp`] (SEC-040, D-4292); [`carry`] takes the home request box's post (T593).
//!
//! T976 (SEC-014, SEC-040, SEC-042, D-6342): every chat and photo `POST` first passes intake's
//! `admit_chat` with [`ChatCsrf`] as the browser proof: no proof is a 403, another browser's or
//! an expired session a fresh chat, a spent IP allowance [`TRY_LATER`], and a spent pre-code
//! allowance only the local pre-code screen.

use std::future::Future;
use std::net::IpAddr;
use std::sync::Arc;

use askama::Template;
use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{MethodRouter, get};
use axum::{Extension, Form, Router};
use jiff::Timestamp;
use laftly_businesses::api::WEB_SOURCE;
use laftly_core::api::{Environment, brand};
use laftly_intake::api::rules::{
    Settings as IntakeSettings, is_safety_template, language_from_code,
};
use laftly_intake::api::{
    ChatAdmit, ChatAnswer, ChatBrowser, ChatError, ChatIn, ChatPost, ChatSettings, Checked,
    IntakeError, PagePhoto, PagePhotoAction, PagePhotoPost, PageReply, WebTurn, admit_chat,
    chat_contact, chat_existing_text, chat_message, chat_opt_out, chat_web_open, request_source,
    start_chat, web_chat_consent_text, web_chat_screen,
};
use rand::TryRng;
use rand::rngs::SysRng;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sqlx::postgres::PgConnection;
use sqlx::types::Uuid;
use sqlx::types::uuid::Builder;
use sqlx::{PgPool, Postgres, pool::PoolConnection};

use crate::routes::{ai_line_shown, banner_shown};

/// WEB-003, D-3878: the request page and web chat.
pub const REQUEST_PATH: &str = "/request";
/// INT-044, D-6575: the guarded step-9 form's path; T539 mounts it in production.
pub const REQUEST_PHOTOS: &str = "/request/photos";

/// SEC-042: a bounded, parsed, CSRF-checked photo form from the composition guard.
#[derive(Clone)]
pub struct CheckedPhotoPost {
    /// Secret key of the verified session, not a caller-selected session UUID.
    pub key: SecretString,
    /// Exact form binding.
    pub binding: PagePhotoPost,
    /// File or explicit preview press.
    pub action: PagePhotoAction,
}

/// The most chat lines a page carries forward.
const MAX_SAID: usize = 20;

/// SEC-042, D-3882: the page's CSRF token, which `server`'s chat layer puts in the request's
/// extensions; the form posts it as `csrf`. No `Debug`, so it cannot reach a log (R6).
#[derive(Clone)]
pub struct ChatCsrf(pub String);

/// SEC-014, SEC-040, D-4292: the client IP `server`'s chat layer read with
/// `portals::api::security_event_client` (the edge's header, never the socket peer), put in a
/// `POST`'s extensions only when it is not unspecified; [`post`] keys intake's new-request limit
/// on it, and without it the limit gets no IP. No `Debug`, so it cannot reach a log (R6).
#[derive(Clone, Copy)]
pub struct ChatClientIp(pub IpAddr);

/// AI-002, PRIV-001: the composition's scrubber (`privacy::api::scrub` with no vault name), used
/// when there are no [`ChatKeys`] (dev and `Ci`: no session passes the code).
pub type Scrub = fn(&str) -> String;

/// AI-003, AI-020, D-2088, D-4294: one chat message as [`ChatKeys::read`] scrubbed it, and
/// whether its turn goes on (`false` after a vault error that fell back to the empty-context
/// scrub: only the opt-out check runs).
pub struct ChatRead {
    /// The scrubbed words, never the raw text.
    pub words: String,
    /// Whether the turn goes on to intake.
    pub go_on: bool,
}

/// D-963, D-3144, D-3744: the code step, implemented by `server` over T103's `send_code` and
/// `check_code` with the vault, Verify and `LAFTLY_ID_SECRET`. A full number is never logged.
pub trait ChatKeys: Send + Sync + 'static {
    /// CON-025: Verify credentials and the public texting switch are independent.
    fn has_codes(&self) -> bool {
        true
    }

    /// INT-050, D-6925: the instant the chat stamps its turns, its number and code steps and the
    /// card's render with: the web binary's composed clock (system time unless the keys hold one).
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    /// CON-025, D-5989: the current public number; errors must not admit a web turn.
    fn live_number(
        &self,
        _db: &mut PgConnection,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async { Ok(None) }
    }

    /// D-6101: the page turn receives the resolved live number. While live, only the
    /// bound opt-out runs here, without a vault read or legacy text dispatch.
    fn turn_with_texting(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        said: (&ChatIn<'_>, &SecretString),
        intake: IntakeSettings,
        number: Option<String>,
    ) -> impl Future<Output = Result<Option<ChatAnswer>, ChatError>> + Send {
        async move {
            if number.is_some() {
                chat_opt_out(db, key, said.0).await
            } else {
                self.turn(db, key, said, intake).await.map(Some)
            }
        }
    }

    /// INT-041, CON-025, AI-029 (T1000): render a verified turn before committing its effects, on
    /// connections from `pool` per phase (`render` once each). `None`: the regular page path.
    fn rendered_turn(
        &self,
        _pool: &PgPool,
        _key: &SecretString,
        _input: (Uuid, &SecretString),
        _settings: IntakeSettings,
        _render: impl FnMut(&str, &WebTurn) -> Result<String, IntakeError> + Send,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async { Ok(None) }
    }

    /// `LAFTLY_ID_SECRET`, for the text path's outbox keys (SEC-018).
    fn secret(&self) -> &SecretString;
    /// INT-043, D-6458: verified page dispatch (fixture before T801, no legacy fallback).
    fn page_turn(
        &self,
        _db: &mut PgConnection,
        _key: &SecretString,
        _msg: &ChatIn<'_>,
        _intake: IntakeSettings,
    ) -> impl Future<Output = Result<WebTurn, ChatError>> + Send {
        async { Err(ChatError::UnknownSession) }
    }
    /// INT-044, D-6526: the guarded photo action on the verified page.
    fn photo_turn(
        &self,
        _db: &mut PgConnection,
        _post: CheckedPhotoPost,
        _intake: IntakeSettings,
    ) -> impl Future<Output = Result<WebTurn, ChatError>> + Send {
        async { Err(ChatError::UnknownSession) }
    }
    /// T103's `send_code` for the session of `key`, on `pool` (none held across Verify), counted
    /// for the client's address (SEC-014, D-7638): whether a code went.
    fn send(
        &self,
        pool: &PgPool,
        key: &SecretString,
        to: (&SecretString, Option<IpAddr>),
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, ChatError>> + Send;
    /// T103's `check_code` for the session of `key`, the number and the typed code.
    fn check(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        typed: (&SecretString, &str),
        at: (ChatSettings, Timestamp),
    ) -> impl Future<Output = Result<Checked, ChatError>> + Send;
    /// Verify and replay the bounded description. Production uses pooled Verify.
    fn check_replay(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (number, typed, _said): (&SecretString, &str, &SecretString),
        at: (ChatSettings, Timestamp),
    ) -> impl Future<Output = Result<(Checked, Vec<PageReply>), ChatError>> + Send {
        async move {
            let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
            let done = self.check(&mut db, key, (number, typed), at).await?;
            Ok((done, Vec::new()))
        }
    }
    /// AI-003, AI-020, D-2088, D-4294: `raw` scrubbed for the session of `key`: after the code
    /// with her vault name and stated names (`privacy::api::read_inbound_for`), before it with
    /// none. A vault database or audit error is an error (nothing kept); any other vault error
    /// gives the empty-context scrub with `go_on` false.
    fn read(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        raw: &SecretString,
    ) -> impl Future<Output = Result<ChatRead, ChatError>> + Send;
    /// INT-027, D-4294: intake's chat turn (`chat_raw_message`) with `raw`, the vault and the
    /// LIST's public names; `raw` is never logged, stored or shown back.
    fn turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        said: (&ChatIn<'_>, &SecretString),
        intake: IntakeSettings,
    ) -> impl Future<Output = Result<ChatAnswer, ChatError>> + Send;
}

/// The one question a page asks (A11Y-035).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Message,
    Number,
    Code,
    Live,
}

/// A line the page shows, and whether it is an error: a focused summary first in `main` (A11Y-030).
type Notice = (&'static str, bool);

const NO_CODES: Notice = (
    "We can't send codes right now. Please try again later.",
    true,
);
const EMPTY: Notice = ("Please tell us about the job first, then press Send.", true);
const BAD_NUMBER: Notice = ("Please enter a US cell number, like 928-555-0100.", true);
const OPTED_OUT: Notice = (
    "That number has opted out of our texts. Text START to us from that phone, then try again.",
    true,
);
const WRONG_CODE: Notice = (
    "That code doesn't match. Check the text and try again.",
    true,
);
const TOO_MANY: Notice = ("Too many tries. Please wait a bit and try again.", true);
const TRY_LATER: Notice = (
    "We can't take new requests right now. Please try again later.",
    true,
);
const OPEN: Notice = ("Thanks, we've got your request.", false);
const FAILED: Notice = ("Something went wrong on our side. Please try again.", true);

/// One line of the chat so far: ours or hers.
#[derive(Clone)]
struct Said {
    ours: bool,
    text: String,
    leading_warning: bool,
}

impl Said {
    /// INT-004: apostrophes are literal in a text node; each part is still HTML-escaped.
    fn warning_parts(&self) -> Vec<&str> {
        self.shown().split('\'').collect()
    }
}

/// A posted chat form; every field may be absent (SEC-042's token was checked in `server`).
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Posted {
    csrf: String,
    chat: String,
    message: String,
    g: String,
    said: String,
    step: String,
    words: String,
    number: String,
    code: String,
}

/// The page's query: the INT-047 `g` code.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Link {
    g: String,
}

/// The request page (WEB-014, WEB-006, AI-026, A11Y-035).
#[derive(Template)]
#[template(path = "request.html")]
struct RequestPage {
    banner_shown: bool,
    ai_on: bool,
    live_number: String,
    verified: bool,
    consent_es: String,
    consent_en: String,
    turn: Turn,
    /// D-5997 ruling 5: the `web_existing_text_request` line and its language code, set only on
    /// the existing-text-request screen (live state, no live number).
    existing: (&'static str, String),
    ask: Ask,
    notice: &'static str,
    error: bool,
    message: String,
    words: String,
}

/// What a page carries from one turn to the next.
#[derive(Clone)]
struct Turn {
    csrf: String,
    chat: String,
    g: String,
    said: Vec<Said>,
    number: String,
    photo: Option<PhotoView>,
}

#[derive(Clone)]
struct PhotoView {
    request: Uuid,
    form: PagePhoto,
}

impl Turn {
    /// The posted turn, or `None` without a session key.
    fn posted(form: &Posted, csrf: String) -> Option<Self> {
        let chat = form.chat.as_str();
        let hex = chat.bytes().all(|b| b.is_ascii_hexdigit());
        let ok = chat.len() == 32 && hex && chat.bytes().any(|b| b != b'0');
        ok.then(|| Self {
            csrf,
            chat: chat.to_owned(),
            g: form.g.clone(),
            said: recent_said(&form.said),
            number: form.number.trim().to_owned(),
            photo: None,
        })
    }

    /// The chat so far as the one hidden `said` field: a line each, `us ` or `you ` first.
    fn said_field(&self) -> String {
        let line = |s: &Said| format!("{} {}", if s.ours { "us" } else { "you" }, s.text);
        self.said.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    fn key(&self) -> SecretString {
        SecretString::from(self.chat.clone())
    }

    /// Keep the signed path out of the carried `said` field (PRIV-014).
    fn show_page(&mut self, page: &WebTurn) {
        for (index, reply) in page.replies.iter().enumerate() {
            self.said.push(Said {
                ours: true,
                text: reply.body.replace(['\r', '\n'], " "),
                leading_warning: index == 0 && is_safety_template(reply.template),
            });
        }
        self.photo = page.photo.clone().map(|form| PhotoView {
            request: page.conversation,
            form,
        });
    }

    /// INT-004: the current server warning leads the display, not the carried history.
    fn displayed_said(&self) -> Vec<&Said> {
        self.said
            .iter()
            .filter(|s| s.leading_warning)
            .chain(self.said.iter().filter(|s| !s.leading_warning))
            .collect()
    }

    fn add(&mut self, ours: bool, text: &str) {
        self.said.push(Said {
            ours,
            text: text.replace(['\r', '\n'], " "),
            leading_warning: false,
        });
    }
}

/// The routes' state: the pool, the AI switch's environment, the intake settings the SMS path
/// uses and the optional code-step keys.
struct Chat<C> {
    pool: PgPool,
    env: Environment,
    intake: IntakeSettings,
    scrub: Scrub,
    keys: Option<Arc<C>>,
    page_dispatch: bool,
}

impl<C> Clone for Chat<C> {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            env: self.env,
            intake: self.intake,
            scrub: self.scrub,
            keys: self.keys.clone(),
            page_dispatch: self.page_dispatch,
        }
    }
}

/// CON-025, D-3144, D-3878: `GET` and `POST` [`REQUEST_PATH`] over `pool`, the AI switch read in
/// `env`, `intake` the settings the SMS path uses, `scrub` the scrubber and `keys` the code step
/// (none: no code goes). INT-044, D-6651: also mount the guarded photo handler.
pub fn chat_routes<C: ChatKeys>(
    pool: PgPool,
    (env, intake): (Environment, IntakeSettings),
    (scrub, keys): (Scrub, Option<C>),
) -> Router {
    let keys = keys.map(Arc::new);
    let chat = Chat {
        pool,
        env,
        intake,
        scrub,
        keys,
        page_dispatch: false,
    };
    Router::new()
        .route(REQUEST_PATH, get(page::<C>).post(carry::<C>))
        .route(REQUEST_PHOTOS, axum::routing::post(photo_post::<C>))
        .with_state(chat)
}

/// D-6036, D-6325, D-6575, D-6602: prepared verified fixture only: the page-dispatch chat
/// handlers (for [`REQUEST_PATH`]) and, apart, the real upload handler (for [`REQUEST_PHOTOS`])
/// over the same state, both as `MethodRouter`s: the caller's test router mounts them inside
/// `server`'s photo guard (its bounded multipart CSRF check), so no router is built under `app/`.
/// The production router mounts the same handler through [`chat_routes`] (D-6651).
pub fn chat_photo_fixture<C: ChatKeys>(
    pool: PgPool,
    intake: IntakeSettings,
    scrub: Scrub,
    keys: C,
) -> (MethodRouter, MethodRouter) {
    let chat = Chat {
        pool,
        env: Environment::Ci,
        intake,
        scrub,
        keys: Some(Arc::new(keys)),
        page_dispatch: true,
    };
    let upload = axum::routing::post(photo_post::<C>).with_state(chat.clone());
    let page = get(page::<C>).post(carry::<C>).with_state(chat);
    (page, upload)
}

/// INT-044, SEC-042: only a form admitted by the composition guard can reach storage.
async fn photo_post<C: ChatKeys>(
    State(chat): State<Chat<C>>,
    csrf: Option<Extension<ChatCsrf>>,
    mut request: Request,
) -> Response {
    let Some(checked) = request.extensions_mut().remove::<CheckedPhotoPost>() else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Some(keys) = &chat.keys else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let db = chat.pool.acquire().await;
    let Ok(mut db) = db.inspect_err(|_| step_failed("photo", &IntakeError::Database)) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let csrf = token(csrf);
    let browser = ChatBrowser {
        proof: &csrf,
        ip: None,
        live: chat.env == Environment::Live,
    };
    let at = (ChatPost::Step, None, chat.now());
    let admitted = admit_chat(&mut db, &checked.key, browser, at).await;
    match admitted.inspect_err(|error| step_failed("photo admission", error)) {
        Ok(ChatAdmit::Go) => {}
        Ok(ChatAdmit::Refused) => return StatusCode::FORBIDDEN.into_response(),
        Ok(_) => return StatusCode::CONFLICT.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    let mut turn = Turn {
        csrf,
        chat: checked.key.expose_secret().to_owned(),
        g: String::new(),
        said: Vec::new(),
        number: String::new(),
        photo: None,
    };
    match keys.photo_turn(&mut db, checked, chat.intake).await {
        Ok(page) => {
            turn.show_page(&page);
            drop(db);
            chat.render(turn, (Ask::Message, None), String::new()).await
        }
        Err(
            ChatError::Intake(laftly_intake::api::IntakeError::UnknownRequest)
            | ChatError::UnknownSession,
        ) => StatusCode::CONFLICT.into_response(),
        Err(error) => {
            step_failed("photo", &error);
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// CON-025, PRIV-016, D-7652: the one warning for a failed step whose error the page can't show:
/// the step and the error's fixed text, never her words, a number or a code.
fn step_failed(step: &'static str, error: &dyn std::error::Error) {
    tracing::warn!(step, %error, "web-chat step failed");
}

/// Count raw lines before history truncation. Never replay a truncated prefix or suffix.
fn replay_said(said: &str) -> SecretString {
    let lines: Vec<_> = said.lines().collect();
    if lines.len() > MAX_SAID
        || lines
            .iter()
            .any(|line| line.chars().count() > SAID_LINE_MAX_CHARS)
    {
        return SecretString::from(String::new());
    }
    let hers: Vec<_> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("you "))
        .collect();
    SecretString::from(hers.join("\n"))
}

/// D-6342 (W06): the last [`MAX_SAID`] well-formed `said` lines, parsed in bounded memory (at
/// most `MAX_SAID + 1` lines held); a line over [`SAID_LINE_MAX_CHARS`] is dropped unread. Shown
/// only, never proof of anything (codes replay through [`replay_said`]).
fn recent_said(said: &str) -> Vec<Said> {
    let mut kept = std::collections::VecDeque::with_capacity(MAX_SAID + 1);
    let fits = |line: &&str| {
        line.len() <= 4 * SAID_LINE_MAX_CHARS && line.chars().count() <= SAID_LINE_MAX_CHARS
    };
    for line in said.lines().filter(fits).filter_map(said_line) {
        kept.push_back(line);
        if kept.len() > MAX_SAID {
            kept.pop_front();
        }
    }
    kept.into()
}

/// D-6342 (W06), WEB-006, D-7199, D-7200: whether her words fit, by raw UTF-8 bytes first (so
/// counting is bounded), then Unicode scalar values with each CRLF pair counted once, as the box's
/// `maxlength` counts a line break the browser sends as CRLF; a lone `\r` counts as one. Checked
/// before any scrub, database or provider work.
fn words_fit(words: &str) -> bool {
    words.len() <= WORDS_MAX_BYTES && box_chars(words) <= WORDS_MAX_CHARS
}

/// D-7199, D-7200: her words' length as the box counts it: a CRLF pair is one character, every
/// other scalar value (a lone `\r` too) is one.
fn box_chars(words: &str) -> usize {
    words.chars().count() - words.matches("\r\n").count()
}

/// D-7199, D-7200, A11Y-030: her first [`WORDS_MAX_CHARS`] as the box counts them; a CRLF pair is
/// kept or dropped whole, so the refill never ends on the CR of a line break.
fn box_first(words: &str) -> String {
    let mut kept = String::new();
    let mut counted = 0;
    let mut rest = words.chars().peekable();
    while let Some(c) = rest.next() {
        if counted == WORDS_MAX_CHARS {
            break;
        }
        counted += 1;
        kept.push(c);
        if c == '\r' && rest.next_if_eq(&'\n').is_some() {
            kept.push('\n');
        }
    }
    kept
}

/// D-6342 (W06), SEC-042: whether every one-line field is within [`FIELD_MAX_BYTES`]; a longer
/// one cannot come from the page's forms and is a 400.
fn fields_fit(form: &Posted) -> bool {
    let fields = [
        &form.csrf,
        &form.chat,
        &form.message,
        &form.g,
        &form.step,
        &form.number,
        &form.code,
    ];
    fields.iter().all(|field| field.len() <= FIELD_MAX_BYTES)
}

/// One `said` line: `us <text>` or `you <text>`; anything else is dropped.
fn said_line(line: &str) -> Option<Said> {
    let (ours, text) = match line.split_once(' ')? {
        ("us", text) => (true, text),
        ("you", text) => (false, text),
        _ => return None,
    };
    let text = text.to_owned();
    Some(Said {
        ours,
        text,
        leading_warning: false,
    })
}

impl Said {
    /// The words after the page's own "Laftly:" or "You:" label. A text template opens with the
    /// brand (WORD-008) because a text has no label; here that opening is left out.
    fn shown(&self) -> &str {
        let named = self.text.strip_prefix(brand().short_name());
        let words = named.and_then(|rest| rest.strip_prefix(": "));
        words.filter(|_| self.ours).unwrap_or(&self.text)
    }
}

fn token(csrf: Option<Extension<ChatCsrf>>) -> String {
    csrf.map(|Extension(ChatCsrf(t))| t).unwrap_or_default()
}

/// `GET` [`REQUEST_PATH`]: a new chat, its source the `g` query parameter (INT-047, D-4044).
async fn page<C: ChatKeys>(
    State(chat): State<Chat<C>>,
    csrf: Option<Extension<ChatCsrf>>,
    Query(link): Query<Link>,
) -> Response {
    let turn = Turn {
        csrf: token(csrf),
        chat: fresh_id().simple().to_string(),
        g: chat.carried_g(&link.g).await,
        said: Vec::new(),
        number: String::new(),
        photo: None,
    };
    chat.render(turn, (Ask::Message, None), String::new()).await
}

/// `POST` [`REQUEST_PATH`]: one turn of the chat; a form with no session key or message ID is a
/// 400 (SEC-042's checks ran in `server`'s layer).
async fn post<C: ChatKeys>(
    State(chat): State<Chat<C>>,
    csrf: Option<Extension<ChatCsrf>>,
    client: Option<Extension<ChatClientIp>>,
    Form(form): Form<Posted>,
) -> Response {
    let turn = Turn::posted(&form, token(csrf));
    let id = Uuid::try_parse(&form.message);
    let (Some(mut turn), Ok(id), true) = (turn, id, fields_fit(&form)) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !words_fit(&form.words) {
        turn.g.clear();
        return chat.too_long(turn, &form.words).await;
    }
    turn.g = chat.carried_g(&turn.g).await;
    let ip = client.map(|Extension(ChatClientIp(ip))| ip);
    match chat.admitted(&turn, &form, (id, ip)).await {
        Ok(ChatAdmit::Go) => {}
        Ok(ChatAdmit::Refused) => return StatusCode::FORBIDDEN.into_response(),
        Ok(ChatAdmit::Fresh) => return chat.fresh(turn).await,
        held => return chat.held(turn, &form, id, held).await,
    }
    if let Some(response) = chat.try_rendered(&turn, &form, id).await {
        return response;
    }
    let (ask, notice) = match chat.pool.acquire().await {
        Ok(db) => chat.turned(db, &mut turn, &form, (id, ip)).await,
        Err(_) => {
            step_failed("turn", &IntakeError::Database);
            (Ask::Message, Some(FAILED))
        }
    };
    let words = refill(&form, ask, notice);
    chat.render(turn, (ask, notice), words).await
}

/// A11Y-030 (T656): her words back in the chat box after a refused or failed message step, cut
/// to [`WORDS_MAX_CHARS`]; only escaped into this page, never stored, logged or added to `said`.
fn refill(form: &Posted, ask: Ask, notice: Option<Notice>) -> String {
    let message_step = !matches!(form.step.as_str(), "number" | "code");
    if message_step && ask == Ask::Message && notice.is_some_and(|n| n.1) {
        box_first(&form.words)
    } else {
        String::new()
    }
}

/// A11Y-030, D-4044: whether the page keeps the typed number: in the code form's hidden field,
/// or in the number field after a refused number; any other page drops it.
fn keeps_number(ask: Ask, notice: Option<Notice>) -> bool {
    match ask {
        Ask::Code => true,
        Ask::Number => notice.is_some_and(|n| n.1),
        Ask::Message | Ask::Live => false,
    }
}

/// D-6342 (W06), D-6928, A11Y-030: the error for words over [`WORDS_MAX_CHARS`].
const TOO_LONG: Notice = (
    "Your message is over 1,000 characters, so we didn't send it. The first 1,000 are back in the box. Check the ending, shorten it and press Send again.",
    true,
);

/// D-6342 (W06): the most characters of one carried `said` line; a longer line is untrusted.
const SAID_LINE_MAX_CHARS: usize = 2 * WORDS_MAX_CHARS;

/// D-6342 (W06): the most UTF-8 bytes her words may take (four per character at the limit).
const WORDS_MAX_BYTES: usize = 4 * WORDS_MAX_CHARS;

/// D-6342 (W06): the most bytes of any one-line field (`csrf`, `chat`, `message`, `g`, `step`,
/// `number`, `code`); every real value of each format is far shorter.
const FIELD_MAX_BYTES: usize = 256;

/// AI-021, A11Y-035, T593: the most characters the chat box takes (its `maxlength`, and the home
/// request box's); longer words, posted or carried, are refused, never cut (D-6342, D-6928).
pub const WORDS_MAX_CHARS: usize = 1000;

/// `POST` [`REQUEST_PATH`] (T593, D-4098): the home request box's post (its `words` field with
/// no `chat` key and no `step`) only carries her words to the start screen ([`Chat::carried`]):
/// nothing is stored (AI-021, A11Y-035). Any other post is a chat turn ([`post`]).
async fn carry<C: ChatKeys>(
    State(chat): State<Chat<C>>,
    csrf: Option<Extension<ChatCsrf>>,
    client: Option<Extension<ChatClientIp>>,
    Form(form): Form<Posted>,
) -> Response {
    if form.chat.is_empty() && form.step.is_empty() {
        if !fields_fit(&form) {
            return StatusCode::BAD_REQUEST.into_response();
        }
        return chat.carried(token(csrf), &form.words).await;
    }
    post(State(chat), csrf, client, Form(form)).await
}

type Step = Result<(Ask, Option<Notice>), ChatError>;

impl<C: ChatKeys> Chat<C> {
    /// INT-050, D-6925: the keys' composed instant; system time with no keys.
    fn now(&self) -> Timestamp {
        self.keys
            .as_ref()
            .map_or_else(Timestamp::now, |keys| keys.now())
    }

    /// INT-047, BIZ-053, D-6342: the `g` value the page may carry: an active registered code as
    /// stored, else empty (so the hidden field never echoes an unknown, retired, reserved or
    /// contact-shaped value); a failed read carries nothing.
    async fn carried_g(&self, raw: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let read = async {
            let mut db = self.pool.acquire().await;
            let db = db.as_mut().map_err(|_| IntakeError::Database)?;
            request_source(db, Some(raw)).await
        };
        match read.await.inspect_err(|e| step_failed("source code", e)) {
            Ok(code) if code != WEB_SOURCE => code,
            _ => String::new(),
        }
    }

    /// SEC-014, SEC-040, SEC-042, D-6342: intake's [`admit_chat`] for this `POST`, keyed on the
    /// guard's cookie-derived [`ChatCsrf`] (never the posted `csrf` field) and trusted IP, before
    /// any read, scrub, code, opt-out, vault or dispatch step.
    async fn admitted(
        &self,
        turn: &Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> Result<ChatAdmit, ChatError> {
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(|_| IntakeError::Database)?;
        let texting = match &self.keys {
            Some(keys) => keys.live_number(&mut db).await?.is_some(),
            None => false,
        };
        let post = match form.step.as_str() {
            "number" | "code" => ChatPost::Step,
            _ if texting => ChatPost::Screen(id),
            _ => ChatPost::Message(id),
        };
        let browser = ChatBrowser {
            proof: &turn.csrf,
            ip,
            live: self.env == Environment::Live,
        };
        let g = Some(turn.g.as_str()).filter(|g| !g.is_empty());
        admit_chat(&mut db, &turn.key(), browser, (post, g, self.now())).await
    }

    /// D-6342: a fresh chat (a new key, nothing carried) for a `POST` that is not this browser's
    /// live session; nothing of the post ran.
    async fn fresh(&self, turn: Turn) -> Response {
        let fresh = Turn {
            csrf: turn.csrf,
            chat: fresh_id().simple().to_string(),
            g: turn.g,
            said: Vec::new(),
            number: String::new(),
            photo: None,
        };
        self.render(fresh, (Ask::Message, None), String::new())
            .await
    }

    /// SEC-014, INT-004, INT-038, D-6342: a held `POST`: a spent session gets only the pre-code
    /// screen (911, opt-out and age words still answer, the age bar is kept; nothing is read by
    /// the keys), a refused new session [`TRY_LATER`], a failed admission [`FAILED`].
    async fn held(
        &self,
        mut turn: Turn,
        form: &Posted,
        id: Uuid,
        held: Result<ChatAdmit, ChatError>,
    ) -> Response {
        let (ask, notice) = match held {
            Ok(ChatAdmit::Spent) => self
                .spent(&mut turn, form, id)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "web-chat spent screen failed");
                    (Ask::Message, Some(FAILED))
                }),
            Ok(_) => (Ask::Message, Some(TRY_LATER)),
            Err(error) => {
                tracing::warn!(%error, "web-chat admission failed");
                (Ask::Message, Some(FAILED))
            }
        };
        let words = refill(form, ask, notice);
        self.render(turn, (ask, notice), words).await
    }

    /// INT-004, INT-038, D-6342: the spent session's message through T103's pre-code screen
    /// only, scrubbed by [`Scrub`]; a screen answer shows, anything else is [`TRY_LATER`].
    async fn spent(&self, turn: &mut Turn, form: &Posted, id: Uuid) -> Step {
        let words = (self.scrub)(&form.words);
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: self.now(),
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(|_| IntakeError::Database)?;
        let none = SecretString::from(String::new());
        match chat_message(&mut db, &none, &turn.key(), &msg, self.intake).await? {
            ChatAnswer::Shown(_, body) => {
                turn.add(true, &body);
                Ok((Ask::Message, None))
            }
            _ => Ok((Ask::Message, Some(TRY_LATER))),
        }
    }

    /// INT-041: prepare the actual page before taking the request locks; return precisely the HTML
    /// whose successful render allows the card/notice commit, not a second later render. AI-029
    /// (T1000): no connection is held here while the keys' turn runs; it takes its own from the
    /// pool, so an AI reading inside it never waits holding one.
    async fn try_rendered(&self, turn: &Turn, form: &Posted, id: Uuid) -> Option<Response> {
        let keys = self.keys.as_ref().filter(|keys| keys.has_codes())?;
        if matches!(form.step.as_str(), "number" | "code") || form.words.trim().is_empty() {
            return None;
        }
        let mut db = self.pool.acquire().await.ok()?;
        let verified = chat_contact(&mut db, &turn.key()).await.ok()?.is_some();
        drop(db);
        if !verified {
            return None;
        }
        let mut page = match self
            .build_page(
                turn.clone(),
                (Ask::Message, None),
                String::new(),
                (String::new(), true),
            )
            .await
            .inspect_err(|error| step_failed("page before the turn", error))
        {
            Ok(page) => page,
            Err(_) => return Some(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        };
        let raw = SecretString::from(form.words.clone());
        let render = move |words: &str, web: &WebTurn| {
            let base = page.turn.clone();
            page.turn.add(false, words);
            page.turn.show_page(web);
            let html = page.render().map_err(|_| IntakeError::Template);
            page.turn = base;
            html
        };
        let result = keys
            .rendered_turn(&self.pool, &turn.key(), (id, &raw), self.intake, render)
            .await;
        self.rendered_response(turn, form, result).await
    }

    /// Map the render transaction's result after releasing the database connection.
    async fn rendered_response(
        &self,
        turn: &Turn,
        form: &Posted,
        result: Result<Option<String>, ChatError>,
    ) -> Option<Response> {
        match result {
            Ok(Some(html)) => Some(Html(html).into_response()),
            Ok(None) => None,
            Err(ChatError::TextingLive) => {
                let mut handoff = turn.clone();
                handoff.said.clear();
                Some(self.render(handoff, (Ask::Live, None), String::new()).await)
            }
            Err(error) => {
                step_failed("verified turn", &error);
                let words = refill(form, Ask::Message, Some(FAILED));
                let failed = (Ask::Message, Some(FAILED));
                Some(self.render(turn.clone(), failed, words).await)
            }
        }
    }

    /// One turn for the posted form's step; a failed step asks for the job again with
    /// [`FAILED`].
    async fn turned(
        &self,
        db: PoolConnection<Postgres>,
        turn: &mut Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> (Ask, Option<Notice>) {
        let step = self.dispatch(db, turn, form, (id, ip)).await;
        step.unwrap_or_else(|error| {
            if error == ChatError::TextingLive {
                turn.said.clear();
                turn.number.clear();
                return (Ask::Live, None);
            }
            tracing::warn!(%error, "web-chat turn failed");
            (Ask::Message, Some(FAILED))
        })
    }

    /// CON-025, D-5989: refuse stale steps before a vault, Verify or intake write. Both code steps
    /// give `db` back first. Production takes connections as needed and holds none
    /// while Verify sends or checks (D-2349, D-3041; L-2461).
    async fn dispatch(
        &self,
        mut db: PoolConnection<Postgres>,
        turn: &mut Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> Step {
        if let Some(done) = self.stale_step(&mut db, turn, form, id).await? {
            return Ok(done);
        }
        match form.step.as_str() {
            "number" => {
                drop(db);
                self.number(turn, ip).await
            }
            "code" => {
                drop(db);
                self.code(turn, (&form.code, &form.said), ip).await
            }
            _ => self.message(&mut db, turn, id, &form.words).await,
        }
    }

    /// [`Self::dispatch`]'s checks before any step: an opt-out message, or live texting with no open
    /// web chat; `None` when the step goes on.
    async fn stale_step(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        form: &Posted,
        id: Uuid,
    ) -> Result<Option<(Ask, Option<Notice>)>, ChatError> {
        if !matches!(form.step.as_str(), "number" | "code")
            && let Some(answer) = chat_opt_out(
                db,
                &turn.key(),
                &ChatIn {
                    message_id: id,
                    words: &form.words,
                    received_at: self.now(),
                },
            )
            .await
            .or_else(|error| match error {
                ChatError::UnknownSession => Ok(None),
                other => Err(other),
            })?
            && let ChatAnswer::Shown(_, body) = answer
        {
            turn.said.clear();
            turn.add(true, &body);
            let live = match &self.keys {
                Some(keys) => keys.live_number(db).await?.is_some(),
                None => false,
            };
            return Ok(Some((if live { Ask::Live } else { Ask::Message }, None)));
        }
        if let Some(keys) = &self.keys
            && let Some(number) = keys.live_number(db).await?
            && !chat_web_open(db, &turn.key()).await?
        {
            turn.said.clear();
            turn.number.clear();
            if !matches!(form.step.as_str(), "number" | "code") {
                self.live_message(db, turn, id, &form.words, number).await?;
            }
            return Ok(Some((Ask::Live, None)));
        }
        Ok(None)
    }

    /// INT-004, INT-038, TD-CON-36: screen only; do not retain pre-code words or open a session.
    async fn live_message(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        id: Uuid,
        raw: &str,
        number: String,
    ) -> Result<(), ChatError> {
        let key = turn.key();
        let words = (self.scrub)(raw);
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: self.now(),
        };
        let answer = if let Some(keys) = &self.keys
            && chat_contact(db, &key).await?.is_some()
        {
            let raw = SecretString::from(raw.to_owned());
            keys.turn_with_texting(db, &key, (&msg, &raw), self.intake, Some(number))
                .await?
        } else {
            None
        };
        let answer = match answer {
            Some(answer) => answer,
            None => web_chat_screen(&words, self.intake)?,
        };
        if let ChatAnswer::Shown(template, body) = answer {
            if let Some(keys) = &self.keys
                && (is_safety_template(template)
                    || template == laftly_intake::api::rules::UNDER_18_TEMPLATE)
                && chat_contact(db, &key).await?.is_some()
            {
                return self
                    .live_stop(db, keys, turn, (&key, &msg), (template, &body))
                    .await;
            }
            turn.add(true, &body);
        }
        Ok(())
    }

    /// INT-004, INT-038, D-5989: a verified session's 911-list or under-18 message while live
    /// goes through the verified page dispatch, so the SAFE hold is placed (`warned_by` 'page')
    /// or the request is closed, cancelled and audited (under 13 purged) under the request lock;
    /// only its page replies are shown, never a text. A failed 911 dispatch still shows INT-004's
    /// words; a failed age stop is an error, so the age reply never shows without the stop.
    async fn live_stop(
        &self,
        db: &mut PgConnection,
        keys: &C,
        turn: &mut Turn,
        (key, msg): (&SecretString, &ChatIn<'_>),
        (template, body): (&str, &str),
    ) -> Result<(), ChatError> {
        match keys.page_turn(db, key, msg, self.intake).await {
            Ok(page) => page.replies.iter().for_each(|r| turn.add(true, &r.body)),
            Err(error) if is_safety_template(template) => {
                tracing::warn!(%error, "live 911 page dispatch failed");
                turn.add(true, body);
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// D-6458: on the page dispatch, her scrubbed words through the keys' secret-carrying
    /// [`ChatKeys::page_turn`]; a vault read that fell back is refused, never sent on.
    async fn page_message(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        (id, words, now): (Uuid, &str, Timestamp),
        go_on: bool,
    ) -> Step {
        let keys = self.keys.as_ref().ok_or(ChatError::UnknownSession)?;
        if !go_on {
            return Err(ChatError::Vault);
        }
        let msg = ChatIn {
            message_id: id,
            words,
            received_at: now,
        };
        let page = keys.page_turn(db, &turn.key(), &msg, self.intake).await?;
        turn.add(false, words);
        turn.show_page(&page);
        Ok((Ask::Message, None))
    }

    /// INT-002, PRIV-008, AI-003, D-4294: her words, scrubbed by the keys' [`ChatKeys::read`]
    /// (with no keys by [`Scrub`]), as T103's chat message under message ID `id`.
    async fn message(&self, db: &mut PgConnection, turn: &mut Turn, id: Uuid, raw: &str) -> Step {
        let (key, now) = (turn.key(), self.now());
        let raw = SecretString::from(raw.to_owned());
        let keys = self
            .keys
            .as_ref()
            .filter(|k| self.page_dispatch || k.has_codes());
        let read = match keys {
            Some(keys) => keys.read(db, &key, &raw).await?,
            None => ChatRead {
                words: (self.scrub)(raw.expose_secret()),
                go_on: true,
            },
        };
        let words = read.words;
        if words.trim().is_empty() {
            return Ok((Ask::Message, Some(EMPTY)));
        }
        if self.page_dispatch {
            return self
                .page_message(db, turn, (id, &words, now), read.go_on)
                .await;
        }
        start_chat(
            db,
            &key,
            Some(turn.g.as_str()).filter(|g| !g.is_empty()),
            now,
        )
        .await?;
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: now,
        };
        let Some(answer) = self.said(db, &key, (&msg, &raw), read.go_on).await? else {
            step_failed("message", &ChatError::Vault);
            return Ok((Ask::Message, Some(FAILED)));
        };
        // A11Y-030, D-7652: only an answered message joins the chat; a failed one is in the box.
        turn.add(false, &words);
        let bodies = match answer {
            ChatAnswer::Shown(_, text) => vec![text],
            ChatAnswer::AskNumber => return Ok((Ask::Number, None)),
            ChatAnswer::Page(replies) => replies.into_iter().map(|r| r.body).collect(),
        };
        for body in bodies {
            turn.add(true, &body);
        }
        Ok((Ask::Message, None))
    }

    /// The message's turn in intake: through the keys with the raw words (D-4294); after a vault
    /// read that fell back (`go_on` false) only the opt-out check, `None` when it took nothing
    /// (D-2088); with no keys T103's `chat_message`.
    async fn said(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        (msg, raw): (&ChatIn<'_>, &SecretString),
        go_on: bool,
    ) -> Result<Option<ChatAnswer>, ChatError> {
        match self.keys.as_ref().filter(|keys| keys.has_codes()) {
            Some(keys) if go_on => {
                keys.turn_with_texting(db, key, (msg, raw), self.intake, None)
                    .await
            }
            Some(_) => chat_opt_out(db, key, msg).await,
            None => {
                // Without keys no session passes the code, so the text path never reads it.
                let secret = SecretString::from(String::new());
                chat_message(db, &secret, key, msg, self.intake)
                    .await
                    .map(Some)
            }
        }
    }

    /// CON-025, D-3744: the typed number gets a Verify code; without keys nothing is sent,
    /// stored or shown back. A send past SEC-014's limits shows the same try-later line (D-7638).
    async fn number(&self, turn: &mut Turn, ip: Option<IpAddr>) -> Step {
        let Some(keys) = self.keys.as_ref().filter(|keys| keys.has_codes()) else {
            turn.number.clear();
            return Ok((Ask::Number, Some(NO_CODES)));
        };
        let number = SecretString::from(turn.number.clone());
        match keys
            .send(&self.pool, &turn.key(), (&number, ip), keys.now())
            .await
        {
            Ok(true) => Ok((Ask::Code, None)),
            Ok(false) => Ok((Ask::Message, None)),
            Err(ChatError::BadNumber) => Ok((Ask::Number, Some(BAD_NUMBER))),
            Err(ChatError::OptedOut) => Ok((Ask::Number, Some(OPTED_OUT))),
            Err(ChatError::SendLimitLive) => Ok((Ask::Code, Some(NO_CODES))),
            Err(ChatError::CodeStep | ChatError::SendLimit) => Ok((Ask::Number, Some(NO_CODES))),
            Err(error) => Err(error),
        }
    }

    /// CON-025, SEC-014, D-4044: the typed code for the number the code form posted back.
    async fn code(&self, turn: &mut Turn, (typed, said): (&str, &str), ip: Option<IpAddr>) -> Step {
        let Some(keys) = self.keys.as_ref().filter(|keys| keys.has_codes()) else {
            return Ok((Ask::Number, Some(NO_CODES)));
        };
        let number = SecretString::from(turn.number.clone());
        let settings = ChatSettings {
            language: language_from_code("en"),
            settings: self.intake,
            ip,
        };
        let said = replay_said(said);
        let both = (&number, typed.trim(), &said);
        match keys
            .check_replay(&self.pool, &turn.key(), both, (settings, keys.now()))
            .await
        {
            Ok((checked, replies)) => {
                if let Checked::Stopped(_, body) = &checked {
                    turn.add(true, body);
                }
                for reply in replies {
                    turn.add(true, &reply.body);
                }
                Ok(after_check(&checked))
            }
            Err(ChatError::CodeStep) => Ok((Ask::Code, Some(NO_CODES))),
            Err(error) => Err(error),
        }
    }

    /// CON-025, AI-021, A11Y-035, T593: the start screen of a new chat with the home request
    /// box's words in the chat box, for her to send; words over [`WORDS_MAX_CHARS`] are refused
    /// by [`Chat::too_long`] (D-6928). Nothing is written, queued, sent or logged: the words are
    /// only escaped into the page.
    async fn carried(&self, csrf: String, job: &str) -> Response {
        let mut turn = Turn {
            csrf,
            chat: fresh_id().simple().to_string(),
            g: String::new(),
            said: Vec::new(),
            number: String::new(),
            photo: None,
        };
        if !words_fit(job) {
            return self.too_long(turn, job).await;
        }
        let words = job.to_owned();
        let screened = self.screen_carry(&mut turn, &words).await;
        match screened.inspect_err(|error| step_failed("home box screen", error)) {
            Ok(true) => self.render(turn, (Ask::Live, None), String::new()).await,
            Ok(false) => self.render(turn, (Ask::Message, None), words).await,
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }

    /// D-6342 (W06), D-6928, A11Y-030: an over-limit message or carry, refused before any scrub,
    /// database or provider work: the error, and her first [`WORDS_MAX_CHARS`] back in the box,
    /// escaped. Nothing is stored, logged or added to `said`; she must send again.
    async fn too_long(&self, turn: Turn, words: &str) -> Response {
        let words = box_first(words);
        let state = (String::new(), false);
        self.render_page(turn, (Ask::Message, Some(TOO_LONG)), words, state)
            .await
    }

    /// CON-025: screen a carried message only while texting is live.
    async fn screen_carry(&self, turn: &mut Turn, words: &str) -> Result<bool, ChatError> {
        let Some(keys) = &self.keys else {
            return Ok(false);
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(|_| laftly_intake::api::IntakeError::Database)?;
        let Some(number) = keys.live_number(&mut db).await? else {
            return Ok(false);
        };
        self.live_message(&mut db, turn, fresh_id(), words, number)
            .await?;
        Ok(true)
    }

    /// The page for `turn` asking `ask` with `notice`, `words` already in the chat box (WEB-014,
    /// WEB-006, AI-026, WEB-007).
    async fn render(
        &self,
        mut turn: Turn,
        (mut ask, mut notice): (Ask, Option<Notice>),
        mut words: String,
    ) -> Response {
        let (number, verified) = match self.render_state(&turn, ask).await {
            Ok(state) => state,
            Err(error) => {
                // FAILED follows a step that was logged: one fault is one line (D-7652).
                if notice != Some(FAILED) {
                    step_failed("page state", &error);
                }
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
        };
        if number.is_some() || ask == Ask::Live {
            if ask != Ask::Live {
                turn.said.clear();
            }
            turn.number.clear();
            turn.g.clear();
            turn.photo = None;
            words.clear();
            notice = None;
            ask = if number.is_some() || (verified && ask == Ask::Live) {
                Ask::Live
            } else {
                Ask::Message
            };
        }
        self.render_page(
            turn,
            (ask, notice),
            words,
            (number.unwrap_or_default(), verified),
        )
        .await
    }

    /// CON-025: read the current switch and server-held verification state, not posted fields.
    async fn render_state(
        &self,
        turn: &Turn,
        ask: Ask,
    ) -> Result<(Option<String>, bool), ChatError> {
        let Some(keys) = &self.keys else {
            return Ok((None, false));
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(|_| laftly_intake::api::IntakeError::Database)?;
        let number = if ask != Ask::Live && chat_web_open(&mut db, &turn.key()).await? {
            None
        } else {
            keys.live_number(&mut db).await?
        };
        let verified = chat_contact(&mut db, &turn.key()).await?.is_some();
        Ok((number, verified))
    }

    /// Build the four render states with no stale phone or code values in the live states.
    async fn render_page(
        &self,
        turn: Turn,
        (ask, notice): (Ask, Option<Notice>),
        words: String,
        (live_number, verified): (String, bool),
    ) -> Response {
        let page = match self
            .build_page(turn, (ask, notice), words, (live_number, verified))
            .await
            .inspect_err(|error| step_failed("page", error))
        {
            Ok(page) => page,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        match page.render() {
            Ok(html) => Html(html).into_response(),
            Err(error) => {
                tracing::error!(%error, "request page render failed");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
    /// Build the page before rendering; no DB access in the prepared turn's renderer.
    async fn build_page(
        &self,
        mut turn: Turn,
        (ask, notice): (Ask, Option<Notice>),
        words: String,
        (live_number, verified): (String, bool),
    ) -> Result<RequestPage, ChatError> {
        if !keeps_number(ask, notice) {
            turn.number.clear();
        }
        let spanish = IntakeSettings {
            spanish_conversations_on: true,
            ..self.intake
        };
        let es = web_chat_consent_text(language_from_code("es"), spanish);
        let en = web_chat_consent_text(language_from_code("en"), self.intake);
        let (Ok(consent_es), Ok(consent_en)) = (es, en) else {
            return Err(IntakeError::Template.into());
        };
        let (notice, error) = notice.unwrap_or(("", false));
        let existing = if ask == Ask::Live && live_number.is_empty() {
            self.existing_text(&turn).await?
        } else {
            ("en", String::new())
        };
        Ok(RequestPage {
            banner_shown: banner_shown(&self.pool).await,
            ai_on: ai_line_shown(&self.pool, self.env).await,
            live_number,
            existing,
            verified,
            consent_es,
            consent_en,
            turn,
            ask,
            notice,
            error,
            message: fresh_id().to_string(),
            words,
        })
    }
}

impl<C: ChatKeys> Chat<C> {
    /// CON-025, D-5997 ruling 5: the existing-text-request line in the chat's language, read
    /// after the turn's own transaction has ended.
    async fn existing_text(&self, turn: &Turn) -> Result<(&'static str, String), ChatError> {
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(|_| IntakeError::Database)?;
        let (language, line) = chat_existing_text(&mut db, &turn.key(), self.intake).await?;
        Ok((laftly_intake::api::rules::language_code(language), line))
    }
}

impl RequestPage {
    /// A11Y-030: the id of the one field this page asks for, the error summary's link target.
    fn field(&self) -> &'static str {
        match self.ask {
            Ask::Message => "chat-words",
            Ask::Number => "chat-number",
            Ask::Code => "chat-code",
            Ask::Live => "chat-notice",
        }
    }
}

/// CON-025, SEC-014, D-1951: what the page asks after T103's code check. A refused new request
/// opens nothing and says to try again later.
fn after_check(checked: &Checked) -> (Ask, Option<Notice>) {
    match checked {
        Checked::Verified(..) => (Ask::Message, Some(OPEN)),
        Checked::Wrong => (Ask::Code, Some(WRONG_CODE)),
        Checked::TooManyTries => (Ask::Number, Some(TOO_MANY)),
        Checked::Refused => (Ask::Message, Some(TRY_LATER)),
        Checked::Stopped(..) => (Ask::Message, None),
    }
}

/// A random v4 UUID from the operating system's source: a chat's session key or a form's message
/// ID. Should the source fail, the nil ID makes the next post a 400 (no key) or keeps one ID.
fn fresh_id() -> Uuid {
    let mut bytes = [0_u8; 16];
    if SysRng.try_fill_bytes(&mut bytes).is_err() {
        tracing::error!("random source failed");
        return Uuid::nil();
    }
    Builder::from_random_bytes(bytes).into_uuid()
}

#[cfg(test)]
mod tests {
    //! T489's route checks. Fake data only.

    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header};
    use jiff::Timestamp;
    use laftly_businesses::api::register_source_code;
    use laftly_core::api::Environment;
    use laftly_intake::api::rules::Settings as IntakeSettings;
    use laftly_intake::api::{ChatAnswer, ChatError, ChatIn, ChatSettings, Checked};
    use secrecy::SecretString;
    use sqlx::PgPool;
    use sqlx::postgres::PgConnection;
    use tower::ServiceExt;

    use askama::Template;

    use super::{
        Ask, BAD_NUMBER, ChatKeys, ChatRead, EMPTY, FAILED, NO_CODES, Notice, OPEN, OPTED_OUT,
        Posted, RequestPage, Scrub, TOO_LONG, TOO_MANY, TRY_LATER, Turn, WORDS_MAX_CHARS,
        WRONG_CODE, after_check, chat_routes, keeps_number, refill,
    };

    /// AI-026's sentence, word for word (`docs/spec/ai.md:30`).
    const AI_LINE: &str = "An AI service helps word our questions.";

    /// A code step that must never be called.
    struct NoCalls;

    impl ChatKeys for NoCalls {
        fn secret(&self) -> &SecretString {
            unreachable!("no keys are given")
        }
        async fn send(
            &self,
            _: &PgPool,
            _: &SecretString,
            _: (&SecretString, Option<std::net::IpAddr>),
            _: Timestamp,
        ) -> Result<bool, ChatError> {
            unreachable!("no code is sent without the part")
        }
        async fn check(
            &self,
            _: &mut PgConnection,
            _: &SecretString,
            _: (&SecretString, &str),
            _: (ChatSettings, Timestamp),
        ) -> Result<Checked, ChatError> {
            unreachable!("no code is checked without the part")
        }
        async fn read(
            &self,
            _: &mut PgConnection,
            _: &SecretString,
            _: &SecretString,
        ) -> Result<ChatRead, ChatError> {
            unreachable!("nothing is read through keys that are not given")
        }
        async fn turn(
            &self,
            _: &mut PgConnection,
            _: &SecretString,
            _: (&ChatIn<'_>, &SecretString),
            _: IntakeSettings,
        ) -> Result<ChatAnswer, ChatError> {
            unreachable!("no turn runs through keys that are not given")
        }
    }

    /// A stand-in scrubber that drops digits, so the test's typed number never reaches T103.
    fn no_digits(raw: &str) -> String {
        raw.chars().filter(|c| !c.is_ascii_digit()).collect()
    }

    async fn call(pool: &PgPool, env: Environment, request: Request<Body>) -> (StatusCode, String) {
        let parts = (no_digits as Scrub, None::<NoCalls>);
        let app = chat_routes(pool.clone(), (env, IntakeSettings::default()), parts);
        let response = app.oneshot(request).await.expect("answer");
        let status = response.status();
        let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    fn get(env: Environment, g: &str) -> (Environment, Request<Body>) {
        let request = Request::get(format!("/request?g={g}")).body(Body::empty());
        (env, request.expect("request"))
    }

    /// A form `POST` as `server`'s guard passes it on: with its cookie-derived token (D-6342).
    fn post(body: &str) -> Request<Body> {
        let mut request = Request::post("/request")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.to_owned()))
            .expect("request");
        request
            .extensions_mut()
            .insert(super::ChatCsrf("fake-browser-token".to_owned()));
        request
    }

    /// AI-026 (TD-CON-10's off case), WEB-014, WEB-006: the AI line shows with the AI mode `Ai`
    /// (dev, no records) and not with it `KeywordOnly` (live, no records); the English consent
    /// sits above the Spanish draft, both above the chat box, with no agree button; a registered
    /// `g` code in any case is carried as stored (INT-047, D-6342).
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn ai_line_follows_the_switch_and_consent_comes_first(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let code = register_source_code(&mut db, Timestamp::now())
            .await
            .expect("registered code (D-6342)");
        drop(db);
        let (env, request) = get(Environment::Dev, &code.to_ascii_uppercase());
        let (status, on) = call(&pool, env, request).await;
        assert_eq!(status, StatusCode::OK);
        let (env, request) = get(Environment::Live, &code);
        let (status, off) = call(&pool, env, request).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "a live request still renders the page"
        );
        off.find("<form")
            .expect("the live page renders the chat form");
        assert!(on.contains(AI_LINE) && !off.contains(AI_LINE));
        let es = on.find("<div lang=\"es\"").expect("Spanish draft");
        let en = on.find("data-fixed=\"WEB-014\"").expect("English consent");
        let chat = on.find("<form").expect("chat box");
        assert!(en < es && es < on.find(AI_LINE).expect("AI line") && es < chat);
        assert!(on.contains(&format!("name=\"g\" value=\"{code}\"")));
        assert_eq!(on.matches("<button").count(), 1, "no agree button");
    }

    /// CON-025, D-3744: without the part the number step sends and stores nothing (the code step,
    /// which alone puts the number in the vault and sends, is never called: [`NoCalls`] would panic)
    /// and says codes can't be sent, answering 200; a form with no session key is a 400.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn number_step_without_the_part_sends_and_stores_nothing(pool: PgPool) {
        let chat = "0123456789abcdef0123456789abcdef";
        let id = "6f1c2a1e-1b7a-4c51-9a8e-2a3d4c5b6a71";
        let first = format!("chat={chat}&message={id}&step=message&words=My+sink+leaks");
        let (status, page) = call(&pool, Environment::Dev, post(&first)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(page.contains("name=\"number\""), "asks for the number");
        assert!(
            page.contains("name=\"said\" value=\"you My sink leaks\""),
            "chat carried"
        );
        let number = format!("chat={chat}&message={id}&step=number&number=928-555-0100");
        let (status, page) = call(&pool, Environment::Dev, post(&number)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(NO_CODES.0.contains("codes right now") && page.contains("codes right now"));
        assert!(!page.contains("928-555-0100"));
        let (status, _) = call(&pool, Environment::Dev, post("step=message")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    /// D-6342 (W06), D-6928, A11Y-030: an over-limit chat message or home carry is refused with
    /// the focused error and her first 1,000 characters back; a too-long one-line field is a 400.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn over_limit_words_are_refused_with_the_error(pool: PgPool) {
        let chat = "0123456789abcdef0123456789abcdef";
        let id = "6f1c2a1e-1b7a-4c51-9a8e-2a3d4c5b6a71";
        let long = format!("{}Z", "a".repeat(WORDS_MAX_CHARS));
        let turn = format!("chat={chat}&message={id}&step=message&words={long}");
        for body in [turn, format!("words={long}")] {
            let (status, page) = call(&pool, Environment::Dev, post(&body)).await;
            assert_eq!(status, StatusCode::OK);
            assert!(page.contains("over 1,000 characters, so we didn") && TOO_LONG.1);
            assert!(page.contains("aria-invalid=\"true\""));
            assert!(page.contains(&format!(">\n{}</textarea>", "a".repeat(WORDS_MAX_CHARS))));
            assert!(!page.contains("aZ"), "never echoes past the limit");
        }
        let g = "g=".to_owned() + &"a".repeat(super::FIELD_MAX_BYTES + 1);
        for body in [
            format!("words=sink&{g}"),
            format!("chat={chat}&message={id}&{g}"),
        ] {
            let (status, _) = call(&pool, Environment::Dev, post(&body)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
    }

    /// SEC-014, CON-025: a refused new request asks again for the job with the try-later line,
    /// and each other check answer asks the right next question.
    #[test]
    fn check_answers_pick_the_next_question() {
        let refused = after_check(&Checked::Refused);
        assert!(refused.0 == Ask::Message && refused.1 == Some(TRY_LATER));
        assert!(TRY_LATER.0.contains("try again later"));
        let open = after_check(&Checked::Verified(sqlx::types::Uuid::nil(), Vec::new()));
        assert!(open.0 == Ask::Message && open.1 == Some(OPEN));
        assert!(after_check(&Checked::Wrong) == (Ask::Code, Some(WRONG_CODE)));
        assert!(after_check(&Checked::TooManyTries) == (Ask::Number, Some(TOO_MANY)));
    }

    /// Fake words and a fake number for the refill checks.
    const WORDS: &str = "The tap drips all night";
    const TYPED: &str = "+19285550101";

    /// The page asking `ask` with `notice`, her words and number given, rendered with no pool.
    fn shown(ask: Ask, notice: Option<Notice>) -> String {
        let (notice, error) = notice.unwrap_or(("", false));
        let turn = Turn {
            csrf: String::new(),
            chat: "0123456789abcdef0123456789abcdef".to_owned(),
            g: String::new(),
            said: super::said_line("you My sink leaks").into_iter().collect(),
            number: TYPED.to_owned(),
            photo: None,
        };
        let page = RequestPage {
            banner_shown: false,
            ai_on: false,
            live_number: String::new(),
            existing: ("en", String::new()),
            verified: false,
            consent_es: "es".to_owned(),
            consent_en: "en".to_owned(),
            turn,
            ask,
            notice,
            error,
            message: String::new(),
            words: WORDS.to_owned(),
        };
        page.render().expect("page")
    }

    /// The opening tag of the element with `id` in `html`.
    fn tag<'a>(html: &'a str, id: &str) -> &'a str {
        let at = html.find(&format!("id=\"{id}\"")).expect("element");
        let start = html[..at].rfind('<').expect("tag start");
        &html[start..at + html[at..].find('>').expect("tag end")]
    }

    /// TD-A11Y-04 (A11Y-030, A11Y-035): each notice that refuses her answer or sends her back a
    /// step is the focused error summary first in `main`, linking to the field, which carries
    /// `aria-invalid`; the title begins "Error: "; her words or number are back, never a code.
    #[test]
    fn td_a11y_04_refusing_notices_are_a_focused_summary_first_in_main() {
        let (message, number, code) = (Ask::Message, Ask::Number, Ask::Code);
        let cases = [
            (EMPTY, message, "chat-words"),
            (FAILED, message, "chat-words"),
            (TRY_LATER, message, "chat-words"),
            (BAD_NUMBER, number, "chat-number"),
            (OPTED_OUT, number, "chat-number"),
            (NO_CODES, number, "chat-number"),
            (TOO_MANY, number, "chat-number"),
            (WRONG_CODE, code, "chat-code"),
        ];
        for (notice, ask, field) in cases {
            let html = shown(ask, Some(notice));
            assert!(html.contains("<title>Error: "), "{}", notice.0);
            let (_, main) = html
                .split_once("<main id=\"main\" tabindex=\"-1\">")
                .expect("main");
            let summary = "<div id=\"chat-notice\" role=\"alert\" tabindex=\"-1\" autofocus>";
            assert!(main.trim_start().starts_with(summary), "{}", notice.0);
            assert!(main.contains(&format!("<p><a href=\"#{field}\">")));
            assert_eq!(html.matches("id=\"chat-notice\"").count(), 1);
            let input = tag(&html, field);
            assert!(input.contains("aria-invalid=\"true\""), "{field}");
            assert!(input.contains(&format!("aria-describedby=\"{field}-hint chat-notice\"")));
            let kept = match ask {
                Ask::Message => html.contains(&format!(">\n{WORDS}</textarea>")),
                Ask::Number => input.contains(&format!("value=\"{TYPED}\"")),
                Ask::Code => !input.contains("value="),
                Ask::Live => false,
            };
            assert!(kept, "{}", notice.0);
        }
    }

    /// TD-A11Y-04 (A11Y-030): the received notice stays in the status region after the
    /// chat so far, with no "Error: ", no focus and no field marked invalid.
    #[test]
    fn td_a11y_04_progress_notices_stay_in_the_status_region() {
        let html = shown(Ask::Message, Some(OPEN));
        assert!(!html.contains("Error: ") && !html.contains("autofocus"));
        let region = html
            .find("id=\"chat-notice\" role=\"status\"")
            .expect("status");
        let line = html.find(&OPEN.0.replace('\'', "&#39;")).expect("line");
        let h1 = html.find("<h1").expect("h1");
        assert!(h1 < html.find("<ol>").expect("chat") && html.find("<ol>") < Some(region));
        assert!(region < line && !html.contains("aria-invalid"));
    }

    /// A11Y-030, D-4044: the number is kept on the code step and after a refused number only;
    /// her words come back only after a refused or failed message step.
    #[test]
    fn refilled_values_follow_the_step() {
        assert!(keeps_number(Ask::Code, None) && keeps_number(Ask::Number, Some(BAD_NUMBER)));
        assert!(!keeps_number(Ask::Number, None) && !keeps_number(Ask::Message, Some(FAILED)));
        let form = |step: &str| Posted {
            step: step.to_owned(),
            words: "A".repeat(super::WORDS_MAX_CHARS + 5),
            ..Posted::default()
        };
        let back = refill(&form("message"), Ask::Message, Some(EMPTY));
        assert_eq!(back.chars().count(), super::WORDS_MAX_CHARS);
        assert!(!refill(&form(""), Ask::Message, Some(FAILED)).is_empty());
        assert!(refill(&form("message"), Ask::Message, Some(OPEN)).is_empty());
        assert!(refill(&form("message"), Ask::Number, None).is_empty());
        assert!(refill(&form("code"), Ask::Message, Some(TRY_LATER)).is_empty());
    }
}

#[cfg(test)]
mod replay_boundary {
    use super::{MAX_SAID, WORDS_MAX_CHARS, replay_said};
    use secrecy::ExposeSecret;

    #[test]
    fn raw_replay_cap_before_truncation() {
        for raw in ["", "us hello", "malformed", "you "] {
            assert!(replay_said(raw).expose_secret().trim().is_empty());
        }
        let exactly = vec!["you my sink leaks"; MAX_SAID].join("\n");
        assert_eq!(
            replay_said(&exactly).expose_secret().lines().count(),
            MAX_SAID
        );
        for first in ["you I smell gas", "you I am 12 years old", "malformed"] {
            let within = format!(
                "{first}\n{}",
                vec!["you my sink leaks"; MAX_SAID - 1].join("\n")
            );
            if let Some(words) = first.strip_prefix("you ") {
                assert!(replay_said(&within).expose_secret().starts_with(words));
            } else {
                let kept = replay_said(&within).expose_secret().lines().count();
                assert_eq!(kept, MAX_SAID - 1, "only the malformed line is skipped");
            }
            let capped = format!("{first}\n{exactly}");
            assert!(replay_said(&capped).expose_secret().is_empty());
        }
        let long = format!("you {}", "a".repeat(2 * WORDS_MAX_CHARS + 1));
        assert!(replay_said(&long).expose_secret().is_empty());
        assert_eq!(
            replay_said("us hello\nyou sink\ninvalid\nyou leaks").expose_secret(),
            "sink\nleaks"
        );
    }
}

#[cfg(test)]
mod field_limits {
    use super::{
        FIELD_MAX_BYTES, MAX_SAID, Posted, SAID_LINE_MAX_CHARS, WORDS_MAX_CHARS, box_first,
        fields_fit, recent_said, words_fit,
    };

    /// D-6342 (W06): 1,000 characters fit and 1,001 do not, for ASCII and four-byte Unicode.
    #[test]
    fn words_fit_by_characters_and_bytes() {
        for one in ["a", "é", "\u{1F6BF}"] {
            assert!(
                words_fit(&one.repeat(WORDS_MAX_CHARS)),
                "{one} at the limit"
            );
            assert!(
                !words_fit(&one.repeat(WORDS_MAX_CHARS + 1)),
                "{one} one over"
            );
        }
        assert!(words_fit(""));
        assert!(!words_fit(&"a".repeat(4 * WORDS_MAX_CHARS + 1)));
    }

    /// D-7199: a CRLF line break counts as one character, as the box's `maxlength` counts it.
    #[test]
    fn crlf_counts_as_one_character() {
        let crlf = format!("{}\r\n{}", "a".repeat(499), "a".repeat(499));
        assert!(words_fit(&crlf), "998 a and one CRLF fit");
        assert!(!words_fit(&"a".repeat(WORDS_MAX_CHARS + 1)), "1,001, no CR");
        assert!(!words_fit(&format!("{crlf}aa")), "1,001 with one CRLF");
        let breaks = "a\r\n".repeat(WORDS_MAX_CHARS);
        assert_eq!(
            box_first(&breaks).chars().filter(|&c| c != '\r').count(),
            WORDS_MAX_CHARS
        );
        assert_eq!(box_first(&format!("{crlf}aaa")), format!("{crlf}a"));
        let full = "a".repeat(WORDS_MAX_CHARS - 1);
        assert!(words_fit(&format!("{full}\r\n")), "999 a and one CRLF fit");
        let max = "a".repeat(WORDS_MAX_CHARS);
        assert!(!words_fit(&format!("{max}\r")), "1,000 a and a lone CR");
        assert!(!words_fit(&format!("{max}{}", "\r".repeat(3_000))));
        assert_eq!(box_first(&format!("{max}\r")), max);
        assert_eq!(box_first(&format!("{max}\r\nmore")), max);
        assert_eq!(box_first(&format!("{full}\r\nmore")), format!("{full}\r\n"));
    }

    /// D-6342 (W06): each one-line field is bounded on its own.
    #[test]
    fn every_one_line_field_is_bounded() {
        assert!(fields_fit(&Posted::default()));
        let fit = "a".repeat(FIELD_MAX_BYTES);
        let over = "a".repeat(FIELD_MAX_BYTES + 1);
        let setters: [fn(&mut Posted, &str); 7] = [
            |f, v| f.csrf = v.to_owned(),
            |f, v| f.chat = v.to_owned(),
            |f, v| f.message = v.to_owned(),
            |f, v| f.g = v.to_owned(),
            |f, v| f.step = v.to_owned(),
            |f, v| f.number = v.to_owned(),
            |f, v| f.code = v.to_owned(),
        ];
        for set in setters {
            let mut form = Posted::default();
            set(&mut form, &fit);
            assert!(fields_fit(&form));
            set(&mut form, &over);
            assert!(!fields_fit(&form));
        }
    }

    /// D-6342 (W06): only the last [`MAX_SAID`] lines are kept and an oversized line is dropped.
    #[test]
    fn transcript_keeps_recent_bounded_lines() {
        let many: Vec<String> = (0..MAX_SAID + 5).map(|n| format!("you line {n}")).collect();
        let kept = recent_said(&many.join("\n"));
        assert_eq!(kept.len(), MAX_SAID);
        assert_eq!(kept[0].text, "line 5");
        assert_eq!(kept[MAX_SAID - 1].text, format!("line {}", MAX_SAID + 4));
        let at = format!("you {}", "a".repeat(SAID_LINE_MAX_CHARS - 4));
        let over = format!("you {}", "a".repeat(SAID_LINE_MAX_CHARS - 3));
        assert_eq!(recent_said(&at).len(), 1);
        assert!(
            recent_said(&format!("{over}\nus hi"))
                .iter()
                .all(|s| s.ours)
        );
        assert!(recent_said("malformed\nthem hi").is_empty());
    }
}
