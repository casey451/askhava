//! The request page at `/request`: the web chat a homeowner starts with.
//!
//! It shows the consent wording, then asks one question per page: the job, the mobile number, the
//! texted code, then the trade's questions. It works without JavaScript.
//! Never break: typed words are scrubbed before anything reads them, and the number is never logged
//! or put in an address. Every `POST` passes `admit_chat` first. A post repeated with the same
//! message ID stores nothing twice. Without [`ChatKeys`] no code is sent and the page says so.
//! Requirements: CON-025, WEB-003, WEB-006, WEB-014, AI-026, A11Y-030, A11Y-035, SEC-014, SEC-040,
//! SEC-042, PRIV-008, INT-027.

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
use laftly_core::api::database_failure;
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
use rand::{TryRng, rngs::SysRng};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sqlx::postgres::PgConnection;
use sqlx::types::Uuid;
use sqlx::types::uuid::Builder;
use sqlx::{PgPool, Postgres, pool::PoolConnection};

use crate::routes::{ai_line_shown, banner_shown};

/// WEB-003: the request page and web chat.
pub const REQUEST_PATH: &str = "/request";
/// Where the photo step posts, inside the server's photo guard (INT-044).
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

/// SEC-042: the page's CSRF token, which `server`'s chat layer puts in the request's
/// extensions; the form posts it as `csrf`. No `Debug`, so it cannot reach a log (R6).
#[derive(Clone)]
pub struct ChatCsrf(pub String);

/// SEC-014, SEC-040: the client IP `server`'s chat layer read with
/// `portals::api::security_event_client` (the edge's header, never the socket peer), put in a
/// `POST`'s extensions only when it is not unspecified; [`post`] keys intake's new-request limit
/// on it, and without it the limit gets no IP. No `Debug`, so it cannot reach a log (R6).
#[derive(Clone, Copy)]
pub struct ChatClientIp(pub IpAddr);

/// AI-002, PRIV-001: the composition's scrubber (`privacy::api::scrub` with no vault name), used
/// when there are no [`ChatKeys`] (dev and `Ci`: no session passes the code).
pub type Scrub = fn(&str) -> String;

/// AI-003, AI-020: one chat message as [`ChatKeys::read`] scrubbed it, and
/// whether its turn goes on (`false` after a vault error that fell back to the empty-context
/// scrub: only the opt-out check runs).
pub struct ChatRead {
    /// The scrubbed words, never the raw text.
    pub words: String,
    /// Whether the turn goes on to intake.
    pub go_on: bool,
}

// --- What the server plugs in -------------------------------------------------------------------
// This crate can't reach the vault or Twilio, so `server` implements
// [`ChatKeys`] and hands it to [`chat_routes`]. The default bodies are the
// answers of a chat without that part, which is what the tests of the bare
// page run on. No full phone number may be logged by what implements it,
// and nothing may hold a database connection while Twilio is asked, since
// the pool is small and a slow vendor would empty it.

/// The code step, implemented by `server` over `send_code` and
/// `check_code` with the vault, Verify and `LAFTLY_ID_SECRET`. A full number is never logged.
pub trait ChatKeys: Send + Sync + 'static {
    /// CON-025: Verify credentials and the public texting switch are independent.
    fn has_codes(&self) -> bool {
        true
    }

    /// INT-050: the instant the chat stamps its turns, its number and code steps and the
    /// card's render with: the web binary's composed clock (system time unless the keys hold one).
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    /// CON-025: the current public number; errors must not admit a web turn.
    fn live_number(
        &self,
        _db: &mut PgConnection,
    ) -> impl Future<Output = Result<Option<String>, ChatError>> + Send {
        async { Ok(None) }
    }

    /// The page turn receives the resolved live number. While live, only the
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

    /// INT-041, CON-025, AI-029: render a verified turn before committing its effects, on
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
    /// One turn after the number is proven; by default there is no such session (INT-043).
    fn page_turn(
        &self,
        _db: &mut PgConnection,
        _key: &SecretString,
        _msg: &ChatIn<'_>,
        _intake: IntakeSettings,
    ) -> impl Future<Output = Result<WebTurn, ChatError>> + Send {
        async { Err(ChatError::UnknownSession) }
    }
    /// INT-044: the guarded photo action on the verified page.
    fn photo_turn(
        &self,
        _db: &mut PgConnection,
        _post: CheckedPhotoPost,
        _intake: IntakeSettings,
    ) -> impl Future<Output = Result<WebTurn, ChatError>> + Send {
        async { Err(ChatError::UnknownSession) }
    }
    /// `send_code` for the session of `key`, on `pool` (none held across Verify), counted
    /// for the client's address (SEC-014): whether a code went.
    fn send(
        &self,
        pool: &PgPool,
        key: &SecretString,
        to: (&SecretString, Option<IpAddr>),
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, ChatError>> + Send;
    /// `check_code` for the session of `key`, the number and the typed code.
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
            let mut db = pool
                .acquire()
                .await
                .map_err(database_failure(IntakeError::Database))?;
            let done = self.check(&mut db, key, (number, typed), at).await?;
            Ok((done, Vec::new()))
        }
    }
    /// AI-003, AI-020: `raw` scrubbed for the session of `key`: after the code
    /// with her vault name and stated names (`privacy::api::read_inbound_for`), before it with
    /// none. A vault database or audit error is an error (nothing kept); any other vault error
    /// gives the empty-context scrub with `go_on` false.
    fn read(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        raw: &SecretString,
    ) -> impl Future<Output = Result<ChatRead, ChatError>> + Send;
    /// INT-027: intake's chat turn (`chat_raw_message`) with `raw`, the vault and the
    /// LIST's public names; `raw` is never logged, stored or shown back.
    fn turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        said: (&ChatIn<'_>, &SecretString),
        intake: IntakeSettings,
    ) -> impl Future<Output = Result<ChatAnswer, ChatError>> + Send;
}

// --- What a page carries ------------------------------------------------------------------------
// The page keeps no session of its own. What was said, which question
// comes next and the message's ID travel in the form, so a repeated post
// is recognized and stores nothing twice. After the code is right, a
// session token travels with them, and only then can a turn reach the
// vault.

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
    warning: bool,
    current_only: bool,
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
    /// The `web_existing_text_request` line and its language code, set only on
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

    /// Keep the live callback number out of the history posted on the next turn.
    fn said_field(&self) -> String {
        let line = |s: &Said| format!("{} {}", if s.ours { "us" } else { "you" }, s.text);
        self.said
            .iter()
            .filter(|s| !s.current_only)
            .map(line)
            .collect::<Vec<_>>()
            .join("\n")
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
                warning: is_safety_template(reply.template),
                current_only: reply.template == laftly_intake::api::WEB_CALL_NOTICE,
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
            .chain(self.said.iter().filter(|s| s.current_only))
            .chain(
                self.said
                    .iter()
                    .filter(|s| !s.leading_warning && !s.current_only),
            )
            .collect()
    }

    /// A leading emergency warning is never a question for the homeowner.
    fn answering(&self) -> bool {
        self.said
            .iter()
            .rev()
            .find(|s| !s.leading_warning && !s.current_only)
            .is_some_and(|s| s.ours && !s.warning)
    }

    /// A warning can also be the only answer before verification. Preserve its position.
    fn reply(&mut self, template: &str, text: &str) {
        self.add(true, text);
        if let Some(last) = self.said.last_mut() {
            last.warning = is_safety_template(template);
        }
    }

    fn add(&mut self, ours: bool, text: &str) {
        self.said.push(Said {
            ours,
            text: text.replace(['\r', '\n'], " "),
            leading_warning: false,
            warning: false,
            current_only: false,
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

/// CON-025: `GET` and `POST` [`REQUEST_PATH`] over `pool`, the AI switch read in
/// `env`, `intake` the settings the SMS path uses, `scrub` the scrubber and `keys` the code step
/// (none: no code goes). INT-044: also mount the guarded photo handler.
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

/// For tests only: the page-dispatch chat
/// handlers (for [`REQUEST_PATH`]) and, apart, the real upload handler (for [`REQUEST_PHOTOS`])
/// over the same state, both as `MethodRouter`s: the caller's test router mounts them inside
/// `server`'s photo guard (its bounded multipart CSRF check), so no router is built under `app/`.
/// The production router mounts the same handler through [`chat_routes`].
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

mod photos;
use photos::{photo_post, recent_said, replay_said, step_failed};

/// WEB-006: whether her words fit, by raw UTF-8 bytes first (so
/// counting is bounded), then Unicode scalar values with each CRLF pair counted once, as the box's
/// `maxlength` counts a line break the browser sends as CRLF; a lone `\r` counts as one. Checked
/// before any scrub, database or provider work.
fn words_fit(words: &str) -> bool {
    words.len() <= WORDS_MAX_BYTES && box_chars(words) <= WORDS_MAX_CHARS
}

/// Her words' length as the box counts it: a CRLF pair is one character, every
/// other scalar value (a lone `\r` too) is one.
fn box_chars(words: &str) -> usize {
    words.chars().count() - words.matches("\r\n").count()
}

/// A11Y-030: her first [`WORDS_MAX_CHARS`] as the box counts them; a CRLF pair is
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

/// SEC-042: whether every one-line field is within [`FIELD_MAX_BYTES`]; a longer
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
        warning: false,
        current_only: false,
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

/// `GET` [`REQUEST_PATH`]: a new chat, its source the `g` query parameter (INT-047).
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

/// A11Y-030: her words back in the chat box after a refused or failed message step, cut
/// to [`WORDS_MAX_CHARS`]; only escaped into this page, never stored, logged or added to `said`.
fn refill(form: &Posted, ask: Ask, notice: Option<Notice>) -> String {
    let message_step = !matches!(form.step.as_str(), "number" | "code");
    if message_step && ask == Ask::Message && notice.is_some_and(|n| n.1) {
        box_first(&form.words)
    } else {
        String::new()
    }
}

/// A11Y-030: whether the page keeps the typed number: in the code form's hidden field,
/// or in the number field after a refused number; any other page drops it.
fn keeps_number(ask: Ask, notice: Option<Notice>) -> bool {
    match ask {
        Ask::Code => true,
        Ask::Number => notice.is_some_and(|n| n.1),
        Ask::Message | Ask::Live => false,
    }
}

/// A11Y-030: the error for words over [`WORDS_MAX_CHARS`].
const TOO_LONG: Notice = (
    "Your message is over 1,000 characters, so we didn't send it. The first 1,000 are back in the box. Check the ending, shorten it and press Send again.",
    true,
);

/// The most characters of one carried `said` line; a longer line is untrusted.
const SAID_LINE_MAX_CHARS: usize = 2 * WORDS_MAX_CHARS;

/// The most UTF-8 bytes her words may take (four per character at the limit).
const WORDS_MAX_BYTES: usize = 4 * WORDS_MAX_CHARS;

/// The most bytes of any one-line field (`csrf`, `chat`, `message`, `g`, `step`,
/// `number`, `code`); every real value of each format is far shorter.
const FIELD_MAX_BYTES: usize = 256;

/// AI-021, A11Y-035: the most characters the chat box takes (its `maxlength`, and the home
/// request box's); longer words, posted or carried, are refused, never cut.
pub const WORDS_MAX_CHARS: usize = 1000;

/// `POST` [`REQUEST_PATH`]: the home request box's post (its `words` field with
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

mod turns;

impl<C: ChatKeys> Chat<C> {
    /// CON-025: the existing-text-request line in the chat's language, read
    /// after the turn's own transaction has ended.
    async fn existing_text(&self, turn: &Turn) -> Result<(&'static str, String), ChatError> {
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(database_failure(IntakeError::Database))?;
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

/// CON-025, SEC-014: what the page asks after the code check. A refused new request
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
#[path = "tests/chat.rs"]
mod tests;

#[cfg(test)]
mod replay_boundary;

#[cfg(test)]
mod field_limits;

#[cfg(test)]
mod caller_notice;
