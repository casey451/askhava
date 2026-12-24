//! The web chat's code step and its request checks (T489; CON-025, SEC-042, SEC-048; D-963,
//! D-3144, D-3744, D-3882, D-4044).
//!
//! [`ChatCodes`] answers the Verify SID through `CodeStep::send_sid`, which T975's `send_code`
//! keeps on the session's challenge (SEC-055, D-6930).
//!
//! [`ChatCodes`] implements T103's `intake::api::CodeStep` over `adapters`' Twilio Verify client,
//! [`ChatParts`] implements `site::api::ChatKeys` with T103's `send_code` and `check_code` over the
//! vault and [`ChatCodes`] (D-963), and after the code scrubs the chat's words with her vault
//! name and stated names (`privacy::api::read_inbound_for`, D-2088's error rules) and hands her
//! raw words and the vault to `intake::api::chat_raw_message` (T649, INT-027, AI-003, D-4294);
//! [`chat_keys`] builds it from the settings for `main` to hand to `RouterParts::with_chat_codes` (none in dev and `Ci`, so no code goes), and [`scrubbed`] is
//! the chat's scrubber (`privacy::api::scrub`, which `site` may not call). [`guard`] puts the
//! request checks on `site`'s chat router, since `site` may not call `portals` (D-3882): every
//! response `no-store`; a cross-site `POST` is refused by `portals::api::refuse_cross_site`; a
//! same-site `POST` whose `csrf` field is not the cookie's token is a 403 and one `csrf_rejected`
//! security event. Only a `POST` is checked, so other methods reach the router as they are. Every
//! request gets a pre-session cookie (`ensure_pre_session`) and the page its token as
//! `site::api::ChatCsrf`; a passing `POST` gets the client IP `security_event_client` reads as
//! `site::api::ChatClientIp` for intake's new-request limit (SEC-014, SEC-040, D-4292). The typed number is never logged, stored here or put in an error.
//! [`home_guard`] gives the three home paths the same cookie and token for the home request box,
//! which posts to `/request`, and marks them `no-store` (T593, D-4098).

use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use super::chat_code_limits::CountedCodes;
use super::form_body::whole_body;
use crate::inbound_text::answer_words;
use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::MethodRouter;
use jiff::Timestamp;
use laftly_adapters::api::{
    CodeChannel, IdempotencyKey, LocalStorage, TwilioConfig, TwilioVerify, VerifyAdapter,
    twilio_clients,
};
use laftly_businesses::api::{homeowner_texting_number, public_names};
use laftly_core::api::{Clock, Environment, IdSecret, Settings, SystemClock};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    AiPick, ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, HandOff, IntakeError,
    PagePhotoAction, PagePhotoPost, PageReply, PageRetry, PageUpload, RawReply, SharedAi, TextIn,
    WebTurn, apply_page, chat_contact, chat_raw_message, check_code, check_code_replay_pooled,
    hides_as_address, list_ask, lock_chat_page, name_address_open, open_request_jobs, overdue_page,
    page_handing_off, page_retry, read_page, send_code_pooled, web_dispatch_rendered_with_number,
    web_dispatch_with_secret, web_photo_turn,
};
use laftly_messaging::api::{SendingNumber, detect_opt_out};
use laftly_portals::api::{
    CookieJar, Refusal, SecurityEventKind, WebSecurity, csrf_matches, csrf_token,
    ensure_pre_session, no_store, record_refusal, refuse_cross_site, security_event_client,
};
use laftly_privacy::api::{
    CommonWords, DEFAULT_MIN_SHORT_SIDE, InboundWords, Known, MAX_PHOTO_BYTES, NameMemory,
    PhotoError, PhotoSeal, PhotoTaken, Vault, VaultError, read_inbound_for, scrub, take_upload,
};
use laftly_quotes::api::quoted_prices;
use laftly_site::api::{
    ChatClientIp, ChatCsrf, ChatKeys, ChatRead, CheckedPhotoPost, HOME_PATH, OLD_CATEGORIES_PATH,
    OLD_EVENTS_PATH, REQUEST_PATH, REQUEST_PHOTOS, chat_photo_fixture,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::PgConnection;
use sqlx::types::Uuid;
use sqlx::{Connection, PgPool};

/// The largest chat form read (the chat lines carried forward included).
const FORM_LIMIT: usize = 64 * 1024;

/// D-3144, D-4044: T103's code step over Twilio Verify; the idempotency key is derived from the
/// session's key with `LAFTLY_ID_SECRET` (SEC-018). No `Debug` (R6).
pub struct ChatCodes {
    verify: TwilioVerify,
    secret: SecretString,
    texting: Texting,
}

/// CON-025: the configured public number and Gate C launch date, not a cached switch value.
type Texting = (Option<SendingNumber>, Option<Timestamp>);

/// CON-005, CON-025: use T725's one public-number predicate; read errors refuse the turn.
async fn live_number(
    db: &mut PgConnection,
    texting: &Texting,
) -> Result<Option<String>, ChatError> {
    homeowner_texting_number(db, texting.clone(), Timestamp::now())
        .await
        .map_err(|_| IntakeError::Database.into())
}

impl CodeStep for ChatCodes {
    async fn live_number(&self, db: &mut PgConnection) -> Result<Option<String>, ChatError> {
        live_number(db, &self.texting).await
    }

    async fn send(&self, number: &SecretString, key: &str) -> Result<(), ChatError> {
        self.send_sid(number, key).await.map(|_| ())
    }

    /// SEC-055, D-6930: the Verify SID `send_code` returns, kept on T975's challenge; never logged.
    async fn send_sid(
        &self,
        number: &SecretString,
        key: &str,
    ) -> Result<Option<String>, ChatError> {
        let key = IdempotencyKey::derive(&self.secret, "verify.web_chat", &[key]);
        let to = number.expose_secret();
        let sent = self.verify.send_code(&key, to, CodeChannel::Sms).await;
        sent.map(Some).map_err(|_| ChatError::CodeStep)
    }

    /// SEC-014, D-7638: no client address is known here, so no send goes; [`CountedCodes`] sends.
    async fn admit_send(
        &self,
        _: &mut PgConnection,
        _: Option<Uuid>,
        _: Timestamp,
    ) -> Result<bool, ChatError> {
        Ok(false)
    }

    async fn check(&self, number: &SecretString, code: &str) -> Result<bool, ChatError> {
        let checked = self.verify.check_code(number.expose_secret(), code).await;
        checked.map_err(|_| ChatError::CodeStep)
    }
}

/// D-963, D-3144: the chat's code step: T103's calls over the vault and [`ChatCodes`], with
/// `LAFTLY_ID_SECRET`. No `Debug` (R6).
pub struct ChatParts {
    code: Option<ChatCodes>,
    vault: Option<Vault>,
    secret: SecretString,
    photos: Option<ChatPhotoStore>,
    texting: Texting,
    /// D-6925: the clock the chat stamps its turns on; system time unless [`Self::with_clock`].
    clock: Arc<dyn Clock>,
    /// T1000, D-2065: the process's one AI client ([`Self::with_ai`]); `None` runs every page
    /// turn on the AI-off path as before.
    ai: Option<SharedAi>,
    /// AI-008: the environment the AI switch is read in ([`Self::with_environment`]).
    environment: Environment,
}

impl ChatParts {
    fn vault(&self) -> Result<&Vault, ChatError> {
        self.vault.as_ref().ok_or(ChatError::Vault)
    }

    /// INT-050, D-6925: these parts on the web binary's composed `clock`
    /// (`crate::build_router_with_clock`), so a turn, the code steps and the card's render share it.
    #[must_use]
    pub(crate) fn with_clock(self, clock: Arc<dyn Clock>) -> Self {
        Self { clock, ..self }
    }

    /// AI-021, AI-029, D-2065 (T1000): these parts with the web process's one AI client, built
    /// once at start-up (`crate::ai_client::ai_from_settings`) and shared by reference; the
    /// verified page turn then hands its reading step off to it.
    #[must_use]
    pub fn with_ai(self, ai: SharedAi) -> Self {
        Self {
            ai: Some(ai),
            ..self
        }
    }

    /// AI-008 (T1000): these parts reading the AI switch in `environment` (the router's).
    #[must_use]
    pub(crate) fn with_environment(self, environment: Environment) -> Self {
        Self {
            environment,
            ..self
        }
    }
}

/// CON-025, D-6037: supply the public number and launch date, independently of Verify.
#[must_use]
pub fn with_live_texting(
    keys: Option<ChatParts>,
    texting: (Option<SendingNumber>, Option<Timestamp>),
) -> Option<ChatParts> {
    if keys.is_none() && (texting.0.is_none() || texting.1.is_none()) {
        return None;
    }
    let mut parts = keys.unwrap_or_else(|| ChatParts {
        code: None,
        vault: None,
        secret: SecretString::from(String::new()),
        photos: None,
        texting: (None, None),
        clock: Arc::new(SystemClock),
        ai: None,
        environment: Environment::Dev,
    });
    if let Some(code) = &mut parts.code {
        code.texting = texting.clone();
    }
    parts.texting = texting;
    Some(parts)
}

impl ChatKeys for ChatParts {
    fn has_codes(&self) -> bool {
        self.code.is_some()
    }

    async fn live_number(&self, db: &mut PgConnection) -> Result<Option<String>, ChatError> {
        live_number(db, &self.texting).await
    }

    fn secret(&self) -> &SecretString {
        &self.secret
    }

    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    async fn page_turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        msg: &ChatIn<'_>,
        intake: IntakeSettings,
    ) -> Result<WebTurn, ChatError> {
        web_dispatch_with_secret(db, &self.secret, key, msg, intake)
            .await
            .map_err(ChatError::from)
    }

    async fn photo_turn(
        &self,
        db: &mut PgConnection,
        post: CheckedPhotoPost,
        intake: IntakeSettings,
    ) -> Result<WebTurn, ChatError> {
        let storage = self.photos.as_ref().ok_or(ChatError::Vault)?;
        web_photo_turn(
            db,
            &self.secret,
            &post.key,
            post.binding,
            post.action,
            storage,
            intake,
        )
        .await
        .map_err(ChatError::from)
    }

    /// SEC-014, D-7638: with no trusted address every caller shares the unspecified address's
    /// count, as `admit_web_chat` shares one bucket.
    async fn send(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (number, ip): (&SecretString, Option<IpAddr>),
        now: Timestamp,
    ) -> Result<bool, ChatError> {
        let codes = self.code.as_ref().ok_or(ChatError::CodeStep)?;
        let ip = ip.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        let code = CountedCodes { codes, ip };
        send_code_pooled(pool, (self.vault()?, &code), key, number, now).await
    }

    async fn check(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        typed: (&SecretString, &str),
        at: (ChatSettings, Timestamp),
    ) -> Result<Checked, ChatError> {
        let code = self.code.as_ref().ok_or(ChatError::CodeStep)?;
        let parts = (&self.secret, self.vault()?, code);
        check_code(db, parts, key, typed, at).await
    }

    async fn check_replay(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (number, typed, said): (&SecretString, &str, &SecretString),
        at: (ChatSettings, Timestamp),
    ) -> Result<(Checked, Vec<PageReply>), ChatError> {
        let code = self.code.as_ref().ok_or(ChatError::CodeStep)?;
        check_code_replay_pooled(
            pool,
            (self.vault()?, code),
            key,
            (number, typed, Some(said)),
            at,
        )
        .await
    }

    /// AI-003, AI-020, INT-027, D-3705, D-4294: as the text route reads, her answer to the open
    /// name-and-address question that reads as an address is only `[removed]` from here on.
    async fn read(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        raw: &SecretString,
    ) -> Result<ChatRead, ChatError> {
        let Some(contact) = chat_contact(db, key).await? else {
            return Ok(plain(raw, true));
        };
        read_bound(db, self.vault()?, contact, raw).await
    }

    /// INT-041, CON-025: authorize before the vault scrub, then render inside the request lock.
    /// AI-029, AI-021, AI-028, AI-008, INT-021 (T1000, D-7271, D-7308): with the process's AI
    /// client the step that reads the request is handed off: this phase commits and releases its
    /// connection, the reading is awaited with none held, then [`Self::applied_page`] re-locks the
    /// page and applies it, and the page shows both phases' replies. A retried `POST` whose
    /// hand-off waits re-renders the committed page with no call, apply or step; once that hand-off
    /// is overdue (this process stopped between the phases) it shows the step, AI off (D-7602).
    async fn rendered_turn(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (id, raw): (Uuid, &SecretString),
        intake: IntakeSettings,
        mut render: impl FnMut(&str, &WebTurn) -> Result<String, IntakeError> + Send,
    ) -> Result<Option<String>, ChatError> {
        if detect_opt_out(raw.expose_secret()).is_some() {
            return Ok(None);
        }
        let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
        let number = self.live_number(&mut db).await?;
        let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
        let Some((session, request, contact)) = lock_chat_page(&mut tx, key).await? else {
            return Ok(None);
        };
        let vault = self.vault()?;
        let read = read_bound(&mut tx, vault, contact, raw).await?;
        if !read.go_on || read.words.trim().is_empty() {
            return Err(ChatError::Vault);
        }
        let retry = page_retry(&mut tx, request, id).await?;
        let msg = page_message(id, contact, &read.words, self.clock.now());
        if retry == PageRetry::Waiting {
            let page = waiting_page(&mut tx, (session, vault), (request, &msg), intake).await?;
            tx.commit().await.map_err(|_| IntakeError::Database)?;
            return Ok(Some(render(&read.words, &page)?));
        }
        let input = (&msg, RawReply { raw, vault }, &self.secret);
        let render_page = |page: &WebTurn| Ok((render(&read.words, page)?, self.clock.now()));
        let turn = web_dispatch_rendered_with_number(
            &mut tx,
            (session, request),
            input,
            intake,
            number.as_deref(),
            render_page,
        );
        let ai = self.ai.as_ref().filter(|_| retry == PageRetry::New);
        let (done, hand) = match ai {
            Some(_) => page_handing_off(turn).await,
            None => (turn.await, None),
        };
        let (mut page, html) = done?;
        tx.commit().await.map_err(|_| IntakeError::Database)?;
        drop(db);
        let (Some(ai), Some(hand)) = (ai, hand) else {
            return Ok(Some(html));
        };
        let pick = self.reading(pool, ai, session, &hand).await;
        let applied = self.applied_page(pool, key, (session, &hand, pick), intake);
        page.replies.extend(applied.await?.unwrap_or_default());
        Ok(Some(render(&read.words, &page)?))
    }

    async fn turn(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        (msg, raw): (&ChatIn<'_>, &SecretString),
        intake: IntakeSettings,
    ) -> Result<ChatAnswer, ChatError> {
        let names = list_names(db, key, msg.words).await?;
        let vault = self.vault()?;
        let raw = RawReply { raw, vault };
        let said = (msg, (raw, names.as_slice()));
        chat_raw_message(db, (&self.secret, key), said, intake).await
    }
}

impl ChatParts {
    /// AI-004, AI-021, AI-028, AI-029, AI-023 (T1000): T1006's page reading of `hand`, awaited
    /// with no connection held (`read_page` takes its own short ones); `None`, the fixed bank
    /// question (INT-021), when it comes back stale, refused or failed.
    async fn reading(
        &self,
        pool: &PgPool,
        ai: &SharedAi,
        session: Uuid,
        hand: &HandOff,
    ) -> Option<AiPick> {
        read_page(pool, (&**ai, self.environment), session, hand)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "web-chat AI reading failed");
                None
            })
    }

    /// INT-005, INT-038, CON-009, AI-029 (T1000, D-7308): the second phase on a new connection:
    /// `lock_chat_page` re-checks the age stop, the session and the texting handoff, then
    /// T1006's `apply_page` claims the marker once and re-checks the 911 hold and the opt-out.
    /// `None` when nothing new shows; committed before the page renders, so a failed render
    /// keeps the turn for the next load.
    async fn applied_page(
        &self,
        pool: &PgPool,
        key: &SecretString,
        (session, hand, pick): (Uuid, &HandOff, Option<AiPick>),
        intake: IntakeSettings,
    ) -> Result<Option<Vec<PageReply>>, ChatError> {
        let mut tx = pool.begin().await.map_err(|_| IntakeError::Database)?;
        match lock_chat_page(&mut tx, key).await? {
            Some((locked, _, _)) if locked == session => {}
            _ => return Ok(None),
        }
        let replies = apply_page(&mut tx, (session, self.vault()?), hand, (pick, intake)).await?;
        tx.commit().await.map_err(|_| IntakeError::Database)?;
        Ok(replies)
    }
}

/// INT-021, D-7308, D-7602: the page a retried `POST` gets while its hand-off waits: [`committed`],
/// with the step taken with the AI off once that hand-off is overdue.
async fn waiting_page(
    tx: &mut PgConnection,
    (session, vault): (Uuid, &Vault),
    (request, msg): (Uuid, &TextIn<'_>),
    intake: IntakeSettings,
) -> Result<WebTurn, IntakeError> {
    let mut page = committed(request);
    if let Some(hand) = overdue_page(tx, (request, session), msg).await? {
        let shown = apply_page(tx, (session, vault), &hand, (None, intake)).await?;
        page.replies = shown.unwrap_or_default();
    }
    Ok(page)
}

/// D-7308: the page a retried `POST` gets while its hand-off waits: her words and nothing new,
/// as the committed first phase showed them (the handed-off step shows nothing).
fn committed(conversation: Uuid) -> WebTurn {
    WebTurn {
        conversation,
        replies: Vec::new(),
        photo: None,
    }
}

/// Her scrubbed page message `words` under message ID `id` from `contact` at `now`, with no
/// keyword flags (the page reads them itself).
fn page_message(id: Uuid, contact: Uuid, words: &str, now: Timestamp) -> TextIn<'_> {
    TextIn {
        inbox_id: id,
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: now,
    }
}

/// PRIV-025: the actual photo API used by the guarded page routes.
struct ChatPhotoStore {
    seal: PhotoSeal,
    storage: LocalStorage,
    secret: SecretString,
}

impl PageUpload for ChatPhotoStore {
    async fn take(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> Result<PhotoTaken, IntakeError> {
        take_upload(
            db,
            (&self.seal, &self.storage, &self.secret),
            (job, bytes),
            DEFAULT_MIN_SHORT_SIDE,
            now,
        )
        .await
        .map_err(|error| match error {
            PhotoError::Database => IntakeError::Database,
            _ => IntakeError::Photo,
        })
    }
}

/// D-6325, D-6575, D-6602: the real page-dispatch chat handlers and, apart, its real upload
/// handler over a prepared verified session, for a test fixture's own router to mount at
/// `site::api::REQUEST_PATH` and `site::api::REQUEST_PHOTOS` and wrap in [`photo_guard`].
/// No Verify provider is installed; the production mount is in `site::api::chat_routes`.
pub fn photo_fixture_parts(
    pool: PgPool,
    intake: IntakeSettings,
    vault: Vault,
    secret: SecretString,
    (seal, storage): (PhotoSeal, LocalStorage),
) -> (MethodRouter, MethodRouter) {
    let photos = ChatPhotoStore {
        seal,
        storage,
        secret: secret.clone(),
    };
    let keys = ChatParts {
        code: None,
        vault: Some(vault),
        secret,
        photos: Some(photos),
        texting: (None, None),
        clock: Arc::new(SystemClock),
        ai: None,
        environment: Environment::Dev,
    };
    chat_photo_fixture(pool, intake, scrubbed, keys)
}

/// SEC-042, PRIV-025, D-5989 #6: the photo-aware guard used by production and fixtures: a `POST` to
/// `site::api::REQUEST_PHOTOS` is read as multipart under its own cap
/// (`MAX_PHOTO_BYTES + FORM_LIMIT`) and its CSRF field checked; every other chat `POST` keeps
/// `FORM_LIMIT` and its URL-encoded token, all inside the cross-site refusal.
pub fn photo_guard(chat: Router, pool: PgPool) -> Router {
    let security = WebSecurity::new(pool.clone(), Arc::new(SystemClock));
    chat.layer(from_fn_with_state(pool, check_token))
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

/// INT-027, AI-003, AI-020: scrub the bound contact, sealing stated names in its vault memory;
/// her answer to the open name-and-address question is only `[removed]` from here on unless it
/// states an age under 18, which the INT-038 stop then reads (`hides_as_address`, D-7414).
async fn read_bound(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &SecretString,
) -> Result<ChatRead, ChatError> {
    let mut read = read_for(db, vault, contact, raw).await?;
    if hides_as_address(raw.expose_secret(), &read.words) && name_address_open(db, contact).await? {
        read.words = answer_words(&read.words, true).to_owned();
    }
    Ok(read)
}

/// AI-003, AI-020, PRIV-026, D-2088, D-4294: `raw` read for vault `contact` as the SMS path's
/// `read` does, in its own transaction: her vault name and stated names removed, a newly stated
/// name sealed. A vault database or audit error is [`ChatError::Vault`] (nothing kept); any
/// other vault error falls back to the empty-context scrub, whose turn stops before intake.
async fn read_for(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &SecretString,
) -> Result<ChatRead, ChatError> {
    let words = InboundWords {
        emergency: &[],
        opt_out: &[],
        help: &[],
        start: &[],
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    match read_inbound_for(&mut tx, vault, contact, raw.expose_secret(), &words).await {
        Ok(read) => {
            tx.commit().await.map_err(|_| IntakeError::Database)?;
            let words = read.text.as_str().to_owned();
            Ok(ChatRead { words, go_on: true })
        }
        Err(VaultError::Database | VaultError::Audit) => Err(ChatError::Vault),
        Err(_) => Ok(plain(raw, false)),
    }
}

/// `raw` with the empty-context scrub ([`scrubbed`]), the turn going on when `go_on`.
fn plain(raw: &SecretString, go_on: bool) -> ChatRead {
    let words = scrubbed(raw.expose_secret());
    ChatRead { words, go_on }
}

/// TXT-031, D-1310, D-4294: for a LIST message after the code, the public names of every
/// business that quoted a job of her open request, as the text route reads them; else none.
async fn list_names(
    db: &mut PgConnection,
    key: &SecretString,
    words: &str,
) -> Result<Vec<(Uuid, String)>, ChatError> {
    if list_ask(words).is_none() {
        return Ok(Vec::new());
    }
    let Some(contact) = chat_contact(db, key).await? else {
        return Ok(Vec::new());
    };
    let jobs = open_request_jobs(db, contact).await?.unwrap_or_default();
    let mut quoted: Vec<Uuid> = Vec::new();
    for job in jobs {
        let prices = quoted_prices(db, job)
            .await
            .map_err(|_| IntakeError::Database)?;
        quoted.extend(prices.iter().map(|p| p.business));
    }
    quoted.sort_unstable();
    quoted.dedup();
    let names = public_names(db, &quoted).await;
    Ok(names.map_err(|_| IntakeError::Database)?)
}

/// AI-002, PRIV-001: `raw` with names, numbers, emails, links and street numbers removed (no
/// vault name: the chat before its code, or with no keys; after it [`ChatParts`] reads with her
/// vault name, D-4294).
#[must_use]
pub fn scrubbed(raw: &str) -> String {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(raw, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// D-3144, D-3744: the chat's code-step keys from `settings` and `pairs`: the vault, the Verify
/// client and `LAFTLY_ID_SECRET`; `None` where the vault is not configured (dev and `Ci`), as
/// [`crate::pick_code_keys`] does.
///
/// # Errors
///
/// A missing or bad key, named, never a value.
pub fn chat_keys<I>(settings: &Settings, pairs: I) -> io::Result<Option<ChatParts>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = crate::vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let secret = pairs
        .iter()
        .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    IdSecret::new(1, secret.clone()).map_err(io::Error::other)?;
    let photos = chat_photo_store(settings, &pairs, &secret)?;
    let twilio = TwilioConfig::from_settings(settings, pairs).map_err(io::Error::other)?;
    let (_, _, verify) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let code = ChatCodes {
        verify,
        secret: secret.clone(),
        texting: (None, None),
    };
    Ok(Some(ChatParts {
        code: Some(code),
        vault: Some(vault),
        secret,
        photos,
        texting: (None, None),
        clock: Arc::new(SystemClock),
        ai: None,
        environment: Environment::Dev,
    }))
}

/// PRIV-025, D-6714: the chat's photo store from the `VAULT_KEY` and `LAFTLY_STORAGE_BASE_URL`
/// the homeowner page's [`crate::homeowner_portal::photo_parts`] also reads; `None`, so the
/// mounted upload fails closed, when either is absent.
fn chat_photo_store(
    settings: &Settings,
    pairs: &[(String, String)],
    secret: &SecretString,
) -> io::Result<Option<ChatPhotoStore>> {
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(k, v)| k == name && !v.trim().is_empty())
            .map(|(_, v)| v.trim().to_owned())
    };
    let (Some(key), Some(base)) = (value("VAULT_KEY"), value(STORAGE_BASE_URL)) else {
        return Ok(None);
    };
    laftly_core::api::check_base_url(settings.environment(), STORAGE_BASE_URL, &base)
        .map_err(io::Error::other)?;
    let storage = LocalStorage::new(&base)
        .map_err(|_| io::Error::other("invalid LAFTLY_STORAGE_BASE_URL"))?;
    let seal = PhotoSeal::new(&SecretString::from(key)).map_err(io::Error::other)?;
    Ok(Some(ChatPhotoStore {
        seal,
        storage,
        secret: secret.clone(),
    }))
}

/// The storage base URL key, as [`crate::homeowner_portal::photo_parts`] names it.
const STORAGE_BASE_URL: &str = "LAFTLY_STORAGE_BASE_URL";

/// SEC-042, SEC-048, SEC-034, D-3882: `chat` behind the token check, `no-store` and the
/// cross-site refusal (outermost), recording refusals over `pool`. D-6651: the mounted photo
/// route uses the bounded multipart branch of [`photo_guard`].
pub fn guard(chat: Router, pool: PgPool) -> Router {
    photo_guard(chat, pool)
}

/// SEC-042, SEC-048: a `POST` whose `csrf` field is not the cookie's token is a 403 with one
/// `csrf_rejected` event; every request passes on with a pre-session cookie and its token, and a
/// passing `POST` with its client IP as `site::api::ChatClientIp` (SEC-014, SEC-040, D-4292),
/// unless that IP is unspecified (no peer and no edge header), so such posts share no bucket.
/// Not only a token peek: on the mounted `/request/photos` it reads the whole multipart body
/// (up to `PHOTO_FORM_LIMIT`, about 15 MiB) and hands it to [`check_photo_token`], whose
/// [`photo_fields`] closed list the TD-SEC-05 scan does not see (D-6561).
async fn check_token(State(pool): State<PgPool>, request: Request, next: Next) -> Response {
    let jar = CookieJar::from_headers(request.headers());
    let mut request = request;
    if request.method() == Method::POST {
        let ip = security_event_client(&request);
        let photo = request.uri().path() == REQUEST_PHOTOS;
        let limit = if photo { PHOTO_FORM_LIMIT } else { FORM_LIMIT };
        let (parts, body) = request.into_parts();
        let bytes = match whole_body(&parts, body, limit).await {
            Ok(bytes) => bytes,
            Err(status) => return status.into_response(),
        };
        if photo {
            let request = Request::from_parts(parts, Body::from(bytes));
            return check_photo_token(pool, jar, request, next, ip).await;
        }
        if !csrf_matches(&jar, &posted_csrf(bytes.clone()).await) {
            return refuse(&pool, ip, &parts.headers, REQUEST_PATH).await;
        }
        request = Request::from_parts(parts, Body::from(bytes));
        if !ip.is_unspecified() {
            request.extensions_mut().insert(ChatClientIp(ip));
        }
    }
    with_token(jar, request, next).await
}

/// SEC-042, PRIV-025: route-specific cap; ordinary chat POSTs still use FORM_LIMIT.
const PHOTO_FORM_LIMIT: usize = MAX_PHOTO_BYTES + FORM_LIMIT;

/// Why a photo post's body was not read to its end (SEC-010).
enum BrokenPost {
    /// Not multipart at all, or a `csrf` field no one could read: there is no token to judge.
    NoToken,
    /// Another field is unknown, repeated, too long or cut off.
    Field,
}

/// SEC-042: parse the multipart body [`check_token`] already read under `PHOTO_FORM_LIMIT`, then
/// check the same cookie token. A body that breaks at another field is judged by the token read
/// before the break, so a wrong or missing one is still the 403 and its event (SEC-048, L-3367) and
/// only the right one gets the bare 400.
async fn check_photo_token(
    pool: PgPool,
    jar: CookieJar,
    request: Request,
    next: Next,
    ip: IpAddr,
) -> Response {
    let (parts, body) = request.into_parts();
    let mut text = std::collections::BTreeMap::new();
    let read = photo_fields(Request::from_parts(parts.clone(), body), &mut text).await;
    if matches!(read, Err(BrokenPost::NoToken)) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if !csrf_matches(&jar, &text.remove("csrf").unwrap_or_default()) {
        return refuse(&pool, ip, &parts.headers, REQUEST_PHOTOS).await;
    }
    let Some(post) = read.ok().and_then(|file| photo_form(text, file)) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut request = Request::from_parts(parts, Body::empty());
    request.extensions_mut().insert(post);
    with_token(jar, request, next).await
}

/// SEC-010: `request`'s multipart fields, the text ones put in `text` as they are read and the photo
/// returned: no unknown or duplicate field, no truncated multipart body, no unbounded text field.
async fn photo_fields(
    mut request: Request,
    text: &mut std::collections::BTreeMap<String, String>,
) -> Result<Option<Vec<u8>>, BrokenPost> {
    DefaultBodyLimit::max(PHOTO_FORM_LIMIT).apply(&mut request);
    let mut parts = Multipart::from_request(request, &())
        .await
        .map_err(|_| BrokenPost::NoToken)?;
    let mut file = None;
    while let Some(field) = parts.next_field().await.map_err(|_| BrokenPost::Field)? {
        let name = field.name().ok_or(BrokenPost::Field)?.to_owned();
        if name == "photo" {
            if file.is_some() {
                return Err(BrokenPost::Field);
            }
            let bytes = field.bytes().await.map_err(|_| BrokenPost::Field)?;
            file = Some(Vec::from(bytes));
        } else {
            if ![
                "csrf", "chat", "request", "job", "message", "photo_id", "answer",
            ]
            .contains(&name.as_str())
                || text.contains_key(&name)
            {
                return Err(BrokenPost::Field);
            }
            let value = field.bytes().await.map_err(|_| BrokenPost::Field)?;
            let value = String::from_utf8(value.to_vec()).ok();
            let Some(value) = value.filter(|v| v.len() <= 256) else {
                return Err(match name.as_str() {
                    "csrf" => BrokenPost::NoToken,
                    _ => BrokenPost::Field,
                });
            };
            text.insert(name, value);
        }
    }
    Ok(file)
}

/// INT-044, SEC-019: exactly one upload or explicit photo press, with all binding fields present.
fn photo_form(
    mut fields: std::collections::BTreeMap<String, String>,
    file: Option<Vec<u8>>,
) -> Option<CheckedPhotoPost> {
    let chat = fields.remove("chat")?;
    if chat.len() != 32
        || !chat.bytes().all(|b| b.is_ascii_hexdigit())
        || chat.bytes().all(|b| b == b'0')
    {
        return None;
    }
    let key = SecretString::from(chat);
    let binding = PagePhotoPost {
        request: Uuid::parse_str(&fields.remove("request")?).ok()?,
        job: Uuid::parse_str(&fields.remove("job")?).ok()?,
        message: Uuid::parse_str(&fields.remove("message")?).ok()?,
        photo: Uuid::parse_str(&fields.remove("photo_id")?).ok()?,
    };
    let action = match (file, fields.remove("answer").as_deref()) {
        (Some(bytes), None) => PagePhotoAction::Upload(bytes),
        (None, Some("yes")) if !binding.photo.is_nil() => PagePhotoAction::Confirm,
        (None, Some("remove")) if !binding.photo.is_nil() => PagePhotoAction::Remove,
        _ => return None,
    };
    Some(CheckedPhotoPost {
        key,
        binding,
        action,
    })
}

/// SEC-042: `request` passed on with a pre-session cookie (set when `jar` has none) and its token
/// as `site::api::ChatCsrf`.
async fn with_token(jar: CookieJar, mut request: Request, next: Next) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        tracing::error!("web-chat pre-session cookie failed");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let token = csrf_token(&jar).unwrap_or_default();
    request.extensions_mut().insert(ChatCsrf(token));
    (jar, next.run(request).await).into_response()
}

/// SEC-042, WEB-009, WEB-012, T593, D-4098: `pages` with [`guard`]'s pre-session cookie and token
/// on a `GET` of the three home paths (`/`, `/categories`, `/events`), whose request box posts to
/// `/request`; each such answer is `no-store`, since it holds a per-visitor token. Every other
/// path and method passes as it is.
pub fn home_guard(pages: Router) -> Router {
    pages.layer(from_fn(home_token))
}

/// [`home_guard`]'s layer.
async fn home_token(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let home = [HOME_PATH, OLD_CATEGORIES_PATH, OLD_EVENTS_PATH].contains(&path);
    if !home || !matches!(*request.method(), Method::GET | Method::HEAD) {
        return next.run(request).await;
    }
    let jar = CookieJar::from_headers(request.headers());
    let mut response = with_token(jar, request, next).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

/// The posted form's `csrf` field, empty when absent or when the body is no form. The rebuilt
/// request is a `POST`: axum's `Form` reads a `GET`'s fields from the query string (SEC-042, T595).
async fn posted_csrf(bytes: axum::body::Bytes) -> String {
    let form = Request::builder()
        .method(Method::POST)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(bytes));
    let Ok(form) = form else {
        return String::new();
    };
    match axum::Form::<Vec<(String, String)>>::from_request(form, &()).await {
        Ok(axum::Form(fields)) => fields
            .into_iter()
            .find(|(k, _)| k == "csrf")
            .map(|(_, v)| v)
            .unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// SEC-048: the 403 for a wrong-token `POST`, with its security event (request ID and route, no
/// actor: there is no session on this page) while the per-minute cap admits it.
async fn refuse(pool: &PgPool, ip: IpAddr, headers: &HeaderMap, route: &'static str) -> Response {
    let request_id = headers
        .get("x-request-id")
        .and_then(|id| Uuid::try_parse_ascii(id.as_bytes()).ok());
    let refusal = Refusal {
        kind: SecurityEventKind::CsrfRejected,
        route: route.to_owned(),
        request_id,
        client: ip,
        actor_ref: None,
    };
    record_refusal(pool, refusal, Timestamp::now()).await;
    StatusCode::FORBIDDEN.into_response()
}

#[cfg(test)]
mod tests {
    //! PRIV-025, D-6714: [`chat_keys`] builds the chat's photo store exactly when both
    //! `VAULT_KEY` and `LAFTLY_STORAGE_BASE_URL` are set.

    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    /// The fake chat keys, with `VAULT_KEY` and the storage base URL only where asked.
    fn pairs(vault: bool, storage: bool) -> Vec<(String, String)> {
        let key = |b: u8| format!("1:{}", STANDARD.encode([b; 32]));
        let mut pairs = vec![
            ("LAFTLY_APP_ENV", "dev".to_owned()),
            (
                "LAFTLY_DATABASE_URL",
                "postgres://fake@127.0.0.1:1/none".to_owned(),
            ),
            (
                "LAFTLY_ID_SECRET",
                "fake-id-secret-0123456789abcdef0123456789".to_owned(),
            ),
            ("LAFTLY_TWILIO_ACCOUNT_SID", format!("AC{}", "0".repeat(32))),
            (
                "LAFTLY_TWILIO_AUTH_TOKEN",
                "fake_twilio_auth_token".to_owned(),
            ),
            (
                "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
                format!("VA{}1", "0".repeat(31)),
            ),
            ("LAFTLY_MASKED_POOL_SIZE", "1".to_owned()),
            ("LAFTLY_MASKED_NUMBERS", "+15005550100".to_owned()),
        ];
        if vault {
            pairs.push(("VAULT_KEY", key(0x49)));
            pairs.push(("VAULT_INDEX_KEY", key(0x64)));
        }
        if storage {
            pairs.push((
                STORAGE_BASE_URL,
                "file:///nonexistent/laftly-fake".to_owned(),
            ));
        }
        pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    /// Whether `chat_keys` over `pairs(vault, storage)` holds a photo store.
    fn has_store(vault: bool, storage: bool) -> bool {
        let pairs = pairs(vault, storage);
        let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
        chat_keys(&settings, pairs)
            .expect("chat keys")
            .is_some_and(|parts| parts.photos.is_some())
    }

    /// PRIV-025: both keys give a store; either one missing gives none.
    #[test]
    fn chat_keys_build_the_photo_store_only_with_both_keys() {
        assert!(has_store(true, true));
        assert!(!has_store(true, false));
        assert!(!has_store(false, true));
        assert!(!has_store(false, false));
    }
}
