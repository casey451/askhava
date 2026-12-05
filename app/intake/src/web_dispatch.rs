//! Web dispatch after the Verify code (INT-043, INT-022, INT-016, INT-017, TXT-034; D-5848, D-6091).
//! [`web_dispatch`] runs a verified page turn through `order_dispatch`'s page sink, from the ZIP
//! and area check through the remaining intake questions; every reply is a `PageReply`, never an outbox row.
//! [`replay`] reads the pre-code description on a fresh open, inside the opening transaction:
//! the 911 list (INT-002) and INT-038 before anything is kept, the vault scrub in a savepoint
//! (PRIV-008), then the first-message steps; the server never keeps the pre-code words (D-4292).
use crate::emergency::{Check, check};
use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::order_dispatch::{first_for_page, page_steps, photo_job_of};
use crate::photos::{self, PHOTO_ANSWERED, PHOTO_ASK_TEMPLATE, PHOTO_REASKED, PHOTO_SHOWN};
use crate::rules::{AgeStop, Inbound, SAFETY_TEMPLATE, Settings, age_stop, wanted_language};
use crate::service::{Asked, Screened, TextIn, request_language, screen_for_page};
use crate::web_chat::{ChatError, ChatIn};
use askhava_core::api::IdSecret;
use askhava_messaging::api::{Language, render};
use askhava_privacy::api::{InboundWords, Vault, VaultError, read_inbound_for};
use askhava_privacy::api::{PhotoTaken, issue_link, photo_path};
use jiff::Timestamp;
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, types::Uuid};

/// The page-only key of the missing description reply (WORD-028, WORD-029 read by T864; no template).
pub const WEB_DESCRIBE_AGAIN_TEMPLATE: &str = "web_describe_again";
/// A page turn contains no outbox IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebTurn {
    /// Verified request.
    pub conversation: Uuid,
    /// Replies in display order.
    pub replies: Vec<PageReply>,
    /// Step 9 form, separate from carried chat history; never serialize its link into history.
    pub photo: Option<PagePhoto>,
}

/// INT-043: run the shared ZIP, trade and subsequent question steps for the verified page.
///
/// # Errors
/// Rejects another session, contact or closed request, or a failed intake step.
pub async fn web_dispatch(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    lock_page_turn(&mut tx, (session, conversation), msg.contact).await?;
    if let Some(job) = photo_job(&mut tx, conversation).await?
        && photos::photo_queue(&mut tx, conversation, job)
            .await?
            .0
            .is_some()
    {
        return Err(IntakeError::UnknownRequest);
    }
    let replies = dispatch_steps(&mut tx, session, (msg, conversation), settings, None).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(WebTurn {
        conversation,
        replies,
        photo: None,
    })
}

/// INT-044, PRIV-014: a step-9 form and its optional signed preview. The path is response-only.
#[derive(Clone, PartialEq, Eq)]
pub struct PagePhoto {
    /// Exact request's active job.
    pub job: Uuid,
    /// The pending photo, or the nil UUID before an upload.
    pub photo_id: Uuid,
    /// Short-lived signed path, empty before an upload. Never put this in carried history.
    pub path: String,
}

impl std::fmt::Debug for PagePhoto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PagePhoto")
            .field("job", &self.job)
            .field("photo_id", &self.photo_id)
            .finish_non_exhaustive()
    }
}

/// INT-044: exactly one photo action. Upload names the previous preview (nil for none).
#[derive(Clone)]
pub enum PagePhotoAction {
    /// Clean and store the file, or replay the action's existing photo.
    Upload(Vec<u8>),
    /// Confirm the named photo, then continue.
    Confirm,
    /// Remove the named photo, then continue.
    Remove,
}

/// INT-044: the form's nonsecret binding. The session is resolved from its secret separately.
#[derive(Clone, Copy)]
pub struct PagePhotoPost {
    /// Request named by the form.
    pub request: Uuid,
    /// Exact active job.
    pub job: Uuid,
    /// Idempotent form message ID.
    pub message: Uuid,
    /// Current preview ID (nil before any preview).
    pub photo: Uuid,
}

/// INT-044, PRIV-025: composition's real cleaner/storage operation, called only under the lock.
pub trait PageUpload: Sync {
    /// Take bytes using the shared photo API, never a second cleaner or storage path.
    fn take(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> impl std::future::Future<Output = Result<PhotoTaken, IntakeError>> + Send;
}

/// CON-025, SEC-019: resolve the actual verified session from its secret, never a posted UUID.
async fn verified_page(
    db: &mut PgConnection,
    key: &SecretString,
) -> Result<(Uuid, Uuid, Uuid), IntakeError> {
    // The existing web_chat::session query and digest; a conversation is set only by verified().
    let row = sqlx::query!(
        "SELECT id, request_source, first_message_id, contact_id, wrong_tries, conversation_id, \
         language, code_sent_at IS NOT NULL AS \"sent!\" FROM intake.web_chat_session \
         WHERE key_digest = $1",
        Sha256::digest(key.expose_secret().as_bytes()).to_vec()
    )
    .fetch_optional(db)
    .await
    .map_err(|_| IntakeError::Database)?
    .ok_or(IntakeError::UnknownRequest)?;
    Ok((
        row.id,
        row.conversation_id.ok_or(IntakeError::UnknownRequest)?,
        row.contact_id.ok_or(IntakeError::UnknownRequest)?,
    ))
}

/// PRIV-007, CON-021: re-read the exact proof after serializing with SMS handoff and close.
async fn lock_verified_page(
    db: &mut PgConnection,
    key: &SecretString,
) -> Result<(Uuid, Uuid, Uuid), IntakeError> {
    let ids = verified_page(db, key).await?;
    lock_page_turn(db, (ids.0, ids.1), ids.2).await?;
    if verified_page(db, key).await? != ids {
        return Err(IntakeError::UnknownRequest);
    }
    Ok(ids)
}

/// INT-044, D-6605: the request's active job (`order_dispatch::photo_job_of`: the first job, or
/// the second once the first job's path is done), only while that job's step 9 is open.
async fn photo_job(db: &mut PgConnection, request: Uuid) -> Result<Option<Uuid>, IntakeError> {
    let first = models::conversation(db, request)
        .await?
        .and_then(|c| c.job_id);
    let Some(first) = first else {
        return Ok(None);
    };
    let job = photo_job_of(db, request, first).await?;
    let card = format!("card.{}", job.simple());
    if !photos::photo_step_open(db, request, job).await?
        || models::latest_answer(db, request, &card).await?.is_some()
    {
        return Ok(None);
    }
    Ok(Some(job))
}

/// PRIV-014, D-6526: a new link for an existing photo, with no token or salt persisted here.
async fn preview(
    db: &mut PgConnection,
    secret: &SecretString,
    job: Uuid,
    photo: Uuid,
    at: Timestamp,
) -> Result<PagePhoto, IntakeError> {
    let path = if photo.is_nil() {
        String::new()
    } else {
        let key = IdSecret::new(1, secret.clone()).map_err(|_| IntakeError::Job)?;
        let token = issue_link(db, &key, photo, at)
            .await
            .map_err(|_| IntakeError::Database)?;
        photo_path(&token)
    };
    Ok(PagePhoto {
        job,
        photo_id: photo,
        path,
    })
}

/// INT-043, PRIV-014, D-6458: secret-carrying entry for the verified page; T875 reuses it.
///
/// # Errors
/// Invalid session, consent, or failed intake step. No text fallback.
pub async fn web_dispatch_with_secret(
    db: &mut PgConnection,
    secret: &SecretString,
    key: &SecretString,
    input: &ChatIn<'_>,
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let (session, conversation, contact) = lock_verified_page(&mut tx, key).await?;
    let msg = page_input(contact, input);
    let replies = dispatch_steps(
        &mut tx,
        session,
        (&msg, conversation),
        settings,
        Some(secret),
    )
    .await?;
    let mut photo = None;
    if replies
        .last()
        .is_some_and(|r| r.template == PHOTO_ASK_TEMPLATE)
        && !models::release_state(&mut tx, conversation)
            .await?
            .waiting_safe
        && let Some(job) = photo_job(&mut tx, conversation).await?
    {
        let waiting = photos::photo_queue(&mut tx, conversation, job)
            .await?
            .0
            .unwrap_or_default();
        photo = Some(preview(&mut tx, secret, job, waiting, input.received_at).await?);
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(WebTurn {
        conversation,
        replies,
        photo,
    })
}

fn page_input<'a>(contact: Uuid, input: &ChatIn<'a>) -> TextIn<'a> {
    TextIn {
        inbox_id: input.message_id,
        contact,
        received_at: input.received_at,
        inbound: Inbound {
            words: input.words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
    }
}

/// INT-044, SEC-019, CON-021, D-6526: check step and exact form binding before any storage or link.
///
/// # Errors
/// Stale or unauthorized form, or failed intake/privacy operation.
pub async fn web_photo_turn<S: PageUpload>(
    db: &mut PgConnection,
    secret: &SecretString,
    key: &SecretString,
    post: PagePhotoPost,
    action: PagePhotoAction,
    storage: &S,
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let (session, conversation, contact) = lock_verified_page(&mut tx, key).await?;
    if conversation != post.request
        || post.message.is_nil()
        || photo_job(&mut tx, conversation).await? != Some(post.job)
    {
        return Err(IntakeError::UnknownRequest);
    }
    let (replies, photo) = photo_turn_replies(
        &mut tx,
        secret,
        post,
        (session, contact),
        action,
        storage,
        settings,
    )
    .await?;
    let replies = finish(&mut tx, (conversation, session), replies, settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(WebTurn {
        conversation,
        replies,
        photo,
    })
}

/// INT-004, INT-044: while SAFE is pending no photo action or link may run.
async fn photo_turn_replies<S: PageUpload>(
    db: &mut PgConnection,
    secret: &SecretString,
    post: PagePhotoPost,
    (session, contact): (Uuid, Uuid),
    action: PagePhotoAction,
    storage: &S,
    settings: Settings,
) -> Result<(Vec<PageReply>, Option<PagePhoto>), IntakeError> {
    let input = ChatIn {
        message_id: post.message,
        words: "",
        received_at: Timestamp::now(),
    };
    let msg = page_input(contact, &input);
    if models::release_state(db, post.request).await?.waiting_safe {
        return Ok((Vec::new(), None));
    }
    // Read the same order walker in a rolled-back savepoint; a marker alone is not step 9.
    let again = retry_page(db, session, (&msg, post.request), settings).await?;
    if !again
        .last()
        .is_some_and(|r| r.template == PHOTO_ASK_TEMPLATE)
    {
        return Err(IntakeError::UnknownRequest);
    }
    photo_action(db, secret, post, (session, &msg), action, storage, settings).await
}

/// INT-044, CARD-013: only the current preview can be pressed; a retry cannot mutate a newer one.
async fn photo_action<S: PageUpload>(
    db: &mut PgConnection,
    secret: &SecretString,
    post: PagePhotoPost,
    (session, msg): (Uuid, &TextIn<'_>),
    action: PagePhotoAction,
    storage: &S,
    settings: Settings,
) -> Result<(Vec<PageReply>, Option<PagePhoto>), IntakeError> {
    let waiting = photos::photo_queue(db, post.request, post.job)
        .await?
        .0
        .unwrap_or_default();
    let marker = format!("page_photo.{}", post.message.simple());
    if let PagePhotoAction::Upload(bytes) = action {
        let (form, reply) = upload_photo(
            db,
            secret,
            post,
            (waiting, &marker, msg.received_at),
            bytes,
            storage,
            settings,
        )
        .await?;
        let replies = match reply {
            Some((template, body)) => {
                vec![page_reply(db, (post.request, session), (template, body)).await?]
            }
            None => Vec::new(),
        };
        return Ok((replies, Some(form)));
    }
    press_photo(db, post, (session, msg), waiting, action, settings).await
}

/// INT-044: confirm or remove only the exact current preview, then resume the order walker.
async fn press_photo(
    db: &mut PgConnection,
    post: PagePhotoPost,
    (session, msg): (Uuid, &TextIn<'_>),
    waiting: Uuid,
    action: PagePhotoAction,
    settings: Settings,
) -> Result<(Vec<PageReply>, Option<PagePhoto>), IntakeError> {
    if waiting.is_nil() || waiting != post.photo {
        return Err(IntakeError::UnknownRequest);
    }
    let words = if matches!(action, PagePhotoAction::Confirm) {
        "yes"
    } else {
        "remove"
    };
    let pressed = TextIn {
        inbound: Inbound {
            words,
            ..msg.inbound
        },
        ..*msg
    };
    photos::answer_shown(db, (post.request, post.job), waiting, &pressed).await?;
    let replies = page_steps(db, session, (&pressed, post.request), settings, false).await?;
    Ok((replies, None))
}

/// INT-044, D-6526: replay reissues exactly one link and never calls storage or writes markers.
async fn upload_photo<S: PageUpload>(
    db: &mut PgConnection,
    secret: &SecretString,
    post: PagePhotoPost,
    (waiting, marker, now): (Uuid, &str, Timestamp),
    bytes: Vec<u8>,
    storage: &S,
    settings: Settings,
) -> Result<(PagePhoto, Option<(&'static str, String)>), IntakeError> {
    if let Some(code) = models::latest_answer(db, post.request, marker).await? {
        if Uuid::parse_str(&code).ok() != Some(waiting) || waiting.is_nil() {
            return Err(IntakeError::UnknownRequest);
        }
        return Ok((preview(db, secret, post.job, waiting, now).await?, None));
    }
    if waiting != post.photo {
        return Err(IntakeError::UnknownRequest);
    }
    let taken = storage.take(db, post.job, bytes, now).await?;
    if let PhotoTaken::Stored(photo) = taken {
        mark_uploaded(db, post.request, (waiting, photo), marker, now).await?;
        return Ok((preview(db, secret, post.job, photo, now).await?, None));
    }
    rejected_photo(db, post, (waiting, now), taken, settings).await
}

/// INT-044: retire the previous preview and record the new one in the same transaction.
async fn mark_uploaded(
    db: &mut PgConnection,
    request: Uuid,
    (waiting, photo): (Uuid, Uuid),
    marker: &str,
    now: Timestamp,
) -> Result<(), IntakeError> {
    let code = photo.simple().to_string();
    if !waiting.is_nil() {
        models::insert_plain(
            db,
            request,
            (PHOTO_ANSWERED, &waiting.simple().to_string()),
            now,
        )
        .await?;
    }
    models::insert_plain(db, request, (PHOTO_SHOWN, &code), now).await?;
    models::insert_plain(db, request, (marker, &code), now).await?;
    Ok(())
}

/// INT-044: preserve the cleaner's re-ask and HEIC notices without issuing a preview link; a
/// photo left off re-shows the page photo ask (D-6520 words, no new copy, D-6545).
async fn rejected_photo(
    db: &mut PgConnection,
    post: PagePhotoPost,
    (waiting, now): (Uuid, Timestamp),
    taken: PhotoTaken,
    settings: Settings,
) -> Result<(PagePhoto, Option<(&'static str, String)>), IntakeError> {
    let language = request_language(db, post.request).await?;
    let reply = match photos::after_photo(taken, photos::reasked(db, post.request).await?) {
        photos::PhotoStep::ReAsk => {
            models::insert_plain(db, post.request, (PHOTO_REASKED, "yes"), now).await?;
            photos::photo_body(
                photos::PhotoText::ReAsk,
                language,
                settings.spanish_conversations_on,
            )
        }
        photos::PhotoStep::Heic => photos::photo_body(
            photos::PhotoText::Heic,
            language,
            settings.spanish_conversations_on,
        ),
        _ => {
            let trade = crate::picture_text::job_trade(db, (post.request, post.job))
                .await?
                .ok_or(IntakeError::UnknownRequest)?;
            let about = photos::PhotoJob {
                trade: &trade,
                job: post.job,
                spanish_on: settings.spanish_conversations_on,
            };
            photos::page_photo_body(&about, language)
        }
    };
    Ok((
        PagePhoto {
            job: post.job,
            photo_id: waiting,
            path: String::new(),
        },
        Some(reply),
    ))
}

/// Authorize a page turn under the homeowner-then-request lock order (PRIV-007).
pub(crate) async fn lock_page_turn(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    contact: Uuid,
) -> Result<(), IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Err(IntakeError::UnknownRequest);
    };
    models::lock_homeowner(db, homeowner).await?;
    if !models::lock_conversation(db, conversation).await? {
        return Err(IntakeError::UnknownRequest);
    }
    page_reply(
        db,
        (conversation, session),
        (WEB_DESCRIBE_AGAIN_TEMPLATE, String::new()),
    )
    .await?;
    if models::recipient(db, conversation).await?.map(|r| r.0) != Some(contact) {
        return Err(IntakeError::UnknownRequest);
    }
    Ok(())
}

/// INT-043, D-6091: a durable marker per applied message, not a stored reply.
fn turn_marker(message: Uuid) -> String {
    format!("page_turn.{}", message.simple())
}

/// INT-043: identify retries, including older applied messages, before interpreting words.
async fn applied(
    db: &mut PgConnection,
    conversation: Uuid,
    message: Uuid,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer(db, conversation, &turn_marker(message))
            .await?
            .is_some(),
    )
}

/// INT-004, INT-005: prefix all replies while the page warning awaits SAFE.
pub(crate) async fn finish(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    mut replies: Vec<PageReply>,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if models::page_warned(db, ids.0).await?
        && !replies
            .first()
            .is_some_and(|r| r.template == SAFETY_TEMPLATE)
    {
        let language = request_language(db, ids.0).await?;
        let body = render(
            SAFETY_TEMPLATE,
            language,
            settings.spanish_conversations_on,
            &[],
        )
        .map_err(|_| IntakeError::Template)?
        .body;
        replies.insert(0, page_reply(db, ids, (SAFETY_TEMPLATE, body)).await?);
    }
    Ok(replies)
}

/// D-6091: render the current question in a rolled-back savepoint, never apply the retry.
async fn retry_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let mut sp = db.begin().await.map_err(|_| IntakeError::Database)?;
    let again = page_steps(&mut sp, session, request, settings, true).await;
    sp.rollback().await.map_err(|_| IntakeError::Database)?;
    finish(db, (request.1, session), again?, settings).await
}

/// INT-043, INT-038: a turn's screening, answer and page markers commit together.
async fn dispatch_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if applied(db, id, msg.inbox_id).await? {
        return retry_page(db, session, request, settings).await;
    }
    let screen = screen_for_page(db, (session, id), (msg, Asked::Other), settings).await?;
    let (screened, mut replies) = (screen.screened, screen.replies);
    if age_stop(msg.inbound.words).is_some() {
        replies = finish(db, (id, session), replies, settings).await?;
        if let Some((stop, page)) = crate::conversation::stop_if_under_18_for_page(
            db,
            session,
            msg,
            id,
            settings.spanish_conversations_on,
        )
        .await?
        {
            if stop == AgeStop::Under13 {
                crate::web_chat::forget_session(db, session).await?;
            }
            replies.extend(page);
            return Ok(replies);
        }
    }
    if !matches!(screened, Screened::Matched(_) | Screened::BeepAsked) {
        replies.extend(answer_page_steps(db, session, request, settings, secret, screened).await?);
    }
    if models::lock_conversation(db, id).await? {
        models::insert_answer(
            db,
            (id, msg.inbox_id),
            (&turn_marker(msg.inbox_id), "yes"),
            msg.received_at,
        )
        .await?;
    }
    finish(db, (id, session), replies, settings).await
}

/// TXT-031: LIST precedes question parsing, including while waiting for SAFE.
async fn answer_page_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    screened: Screened,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if let Some(ask) = crate::handlers::list_ask(msg.inbound.words) {
        let (reply, none) = crate::handlers::answer_list_for_page(
            db,
            (session, id),
            ask,
            settings.spanish_conversations_on,
            secret,
            msg.received_at,
        )
        .await?;
        let mut replies = vec![reply];
        if none {
            replies.extend(
                crate::handlers::list_question_again(db, (session, id), msg, settings).await?,
            );
        }
        return Ok(replies);
    }
    if models::release_state(db, id).await?.waiting_safe {
        return Ok(Vec::new());
    }
    page_steps(db, session, request, settings, screened == Screened::Safe).await
}

pub(crate) enum Replay {
    Page(Vec<PageReply>),
    Age(AgeStop),
}
const NO_WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &[],
    help: &[],
    start: &[],
};

/// INT-002, INT-038, PRIV-008: the outer opening transaction owns all writes, including the vault scrub.
pub(crate) async fn replay(
    tx: &mut PgConnection,
    (vault, session, contact): (&Vault, Uuid, Uuid),
    (conversation, first): (Uuid, Uuid),
    (raw, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let ids = (conversation, session);
    if matches!(check(raw, false), Check::Match(_)) {
        return replay_safety(
            tx,
            session,
            (contact, conversation, first),
            (raw, now),
            settings,
        )
        .await;
    }
    if raw.trim().is_empty() {
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    let mut sp = tx.begin().await.map_err(|_| IntakeError::Database)?;
    let words = match read_inbound_for(&mut sp, vault, contact, raw, &NO_WORDS).await {
        Ok(read) => read.text.as_str().to_owned(),
        Err(VaultError::Database | VaultError::Audit) => return Err(ChatError::Vault),
        Err(_) => String::new(),
    };
    if let Some(stop) = age_stop(&words) {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
        return Ok(Replay::Age(stop));
    }
    let safety = matches!(check(&words, false), Check::Match(_));
    if safety || words.trim().is_empty() {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
        if safety {
            return replay_safety(
                tx,
                session,
                (contact, conversation, first),
                (&words, now),
                settings,
            )
            .await;
        }
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    sp.commit().await.map_err(|_| IntakeError::Database)?;
    replay_first(
        tx,
        session,
        (contact, conversation, first),
        (&words, now),
        settings,
    )
    .await
}

/// INT-043, PRIV-008: dispatch only the scrubbed, age-checked description.
async fn replay_first(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, conversation, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    Ok(Replay::Page(
        first_for_page(tx, session, (&msg, conversation), settings).await?,
    ))
}

async fn reply(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    template: &'static str,
    raw: &str,
    settings: Settings,
) -> Result<Replay, ChatError> {
    let language = wanted_language(raw, None);
    // Page-only copy, English and Spanish; T801 serves it (cold read and copy panel: T864).
    let body = if template == WEB_DESCRIBE_AGAIN_TEMPLATE {
        if language == Language::Es && settings.spanish_conversations_on {
            "Su código funcionó. No pudimos usar lo que escribió antes. Por favor, cuéntenos otra vez \
             qué trabajo necesita en el cuadro de abajo.".to_owned()
        } else {
            "Your code worked. We couldn't use what you typed before it. Please tell us about the \
             job again in the box below."
                .to_owned()
        }
    } else {
        render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body
    };
    Ok(Replay::Page(vec![
        page_reply(tx, ids, (template, body)).await?,
    ]))
}

/// INT-004, PRIV-008: record a replay warning without retaining the raw description.
async fn replay_safety(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, id, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    let replies = screen_for_page(tx, (session, id), (&msg, Asked::Other), settings)
        .await?
        .replies;
    Ok(Replay::Page(
        finish(tx, (id, session), replies, settings).await?,
    ))
}
