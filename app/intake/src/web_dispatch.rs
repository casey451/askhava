//! Runs a web chat turn through the intake steps once the phone code is right.
//!
//! It uses the same step walker as the texts, but every reply goes to the page, never to the
//! outbox. The words typed before the code are read when the request opens: danger and age first,
//! then scrubbed. Every entry checks that the request belongs to this chat session.
//! Requirements: INT-002, INT-016, INT-017, INT-022, INT-038, INT-043, PRIV-008, TXT-034.
use crate::cards_out::{CARDS_OUT_TEMPLATE, CARDS_OUT_WEB_TEMPLATE};
use crate::emergency::{Check, check};
use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::order_dispatch::{
    PageCard, first_for_page, page_preview, page_steps, photo_job_of, show_card_step_for_page,
};
use crate::photos::{self, PHOTO_ANSWERED, PHOTO_ASK_TEMPLATE, PHOTO_REASKED, PHOTO_SHOWN};
use crate::replies::RawReply;
use crate::rules::{AgeStop, Inbound, Settings, age_stop, is_safety_template, wanted_language};
use crate::service::{Asked, Screened, TextIn, request_language, screen_for_page};
use crate::summary_step::{self, AUTO_SEND_AFTER, CARD_SHOWN_TEMPLATE, CARD_SLOT};
use crate::web_chat::{ChatError, ChatIn};
use crate::web_update_choice::Choice;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::IdSecret;
use laftly_core::api::database_failure as dberr;
use laftly_messaging::api::{Language, render};
use laftly_privacy::api::{InboundWords, Vault, VaultError, read_inbound_for};
use laftly_privacy::api::{PhotoTaken, issue_link, photo_path};
use laftly_quotes::api::{
    CardsOut, JobCard, Reader, SLOW_AT_MOST, cards_out_text, sent_card, unsent_cards,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, types::Uuid};

mod commands;
mod delivery;
pub(crate) use delivery::approval_receipt;
pub use delivery::{PAGE_APPROVED, render_page_notices};

/// The page-only key of the missing description reply; no text template (WORD-028, WORD-029).
pub const WEB_DESCRIBE_AGAIN_TEMPLATE: &str = "web_describe_again";
mod caller_notice;

/// A current caller notice. The browser must not carry it into later turns.
pub const WEB_CALL_NOTICE: &str = "web_call_notice";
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

/// The same turn as [`web_dispatch_with_secret`] without the secret, for tests (INT-043).
///
/// # Errors
/// Rejects another session, contact or closed request, or a failed intake step.
pub async fn web_dispatch(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    lock_page_turn(&mut tx, (session, conversation), msg.contact).await?;
    if let Some(job) = photo_job(&mut tx, conversation).await?
        && photos::photo_queue(&mut tx, conversation, job)
            .await?
            .0
            .is_some()
    {
        return Err(IntakeError::UnknownRequest);
    }
    let replies =
        dispatch_steps(&mut tx, session, (msg, conversation), settings, None, None).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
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

/// INT-044, PRIV-025: cleans and stores a photo; `server` provides it. Called only under the lock.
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
    .map_err(dberr(IntakeError::Database))?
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

/// INT-044: the request's active job (`order_dispatch::photo_job_of`: the first job, or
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

/// PRIV-014: a new link for an existing photo, with no token or salt persisted here.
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

/// The live entry for a verified page turn without raw words; takes the secret (INT-043, PRIV-014).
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
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let (session, conversation, contact) = lock_verified_page(&mut tx, key).await?;
    let msg = page_input(contact, input);
    let replies = dispatch_steps(
        &mut tx,
        session,
        (&msg, conversation),
        settings,
        Some(secret),
        None,
    )
    .await?;
    let photo = page_photo(&mut tx, conversation, secret, input.received_at, &replies).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(WebTurn {
        conversation,
        replies,
        photo,
    })
}

async fn page_photo(
    db: &mut PgConnection,
    conversation: Uuid,
    secret: &SecretString,
    at: Timestamp,
    replies: &[PageReply],
) -> Result<Option<PagePhoto>, IntakeError> {
    if replies.iter().any(|r| r.template == PHOTO_ASK_TEMPLATE)
        && !models::release_state(db, conversation).await?.waiting_safe
        && let Some(job) = photo_job(db, conversation).await?
    {
        let waiting = photos::photo_queue(db, conversation, job)
            .await?
            .0
            .unwrap_or_default();
        return Ok(Some(preview(db, secret, job, waiting, at).await?));
    }
    Ok(None)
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

/// INT-044, SEC-019, CON-021: check step and exact form binding before any storage or link.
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
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let (session, conversation, contact) = lock_verified_page(&mut tx, key).await?;
    if conversation != post.request
        || !originating_photo_session(&mut tx, session, conversation).await?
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
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(WebTurn {
        conversation,
        replies,
        photo,
    })
}

/// SEC-019: attached sessions have their own consent, but not the originating
/// session's photo capability. Bind to the request's first message and server opening time.
async fn originating_photo_session(
    db: &mut PgConnection,
    session: Uuid,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.web_chat_session s
           JOIN intake.conversation c ON c.id = s.conversation_id
           WHERE s.id = $1 AND c.id = $2 AND s.verified_at = c.opened_at
             AND COALESCE(s.first_message_id, s.id) = c.first_inbox_id
             AND NOT EXISTS (SELECT 1 FROM intake.web_chat_session other
               WHERE other.conversation_id = c.id AND other.id <> s.id
                 AND other.verified_at = c.opened_at
                 AND COALESCE(other.first_message_id, other.id) = c.first_inbox_id)) AS "ok!""#,
        session,
        conversation
    )
    .fetch_one(db)
    .await
    .map_err(dberr(IntakeError::Database))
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

/// INT-044: replay reissues exactly one link and never calls storage or writes markers.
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
/// photo left off re-shows the page photo ask, in the same words.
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
    if !models::lock_conversation(db, conversation).await?
        || crate::web_chat::has_sms(db, conversation).await?
    {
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

/// INT-041, TXT-032: pending server-owned render effects. No client transcript is consulted.
#[derive(Default)]
struct RenderEffects<'a> {
    number: Option<&'a str>,
    card: Option<(Uuid, String)>,
    notices: Vec<Uuid>,
}

/// [`web_dispatch_rendered_with_number`] without a texting number, for tests. The raw address goes
/// only to the vault. The renderer returns its output and completion time only on success; a
/// failed render rolls back the turn and all its effects (INT-041, INT-027, TXT-032).
/// # Errors
/// Unauthorized request, failed intake, failed render or failed durable commit.
pub async fn web_dispatch_rendered<R>(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    (msg, raw, secret): (&TextIn<'_>, RawReply<'_>, &SecretString),
    settings: Settings,
    render_page: impl FnOnce(&WebTurn) -> Result<(R, Timestamp), IntakeError>,
) -> Result<(WebTurn, R), IntakeError> {
    web_dispatch_rendered_with_number(db, ids, (msg, raw, secret), settings, None, render_page)
        .await
}

/// Runs a page turn and renders its page, with the number homeowners text (INT-050, CON-025).
/// The composition caller must obtain the number from `homeowner_texting_number`.
/// # Errors
/// As `web_dispatch_rendered`.
pub async fn web_dispatch_rendered_with_number<R>(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    (msg, raw, secret): (&TextIn<'_>, RawReply<'_>, &SecretString),
    settings: Settings,
    number: Option<&str>,
    render_page: impl FnOnce(&WebTurn) -> Result<(R, Timestamp), IntakeError>,
) -> Result<(WebTurn, R), IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    lock_page_turn(&mut tx, ids, msg.contact).await?;
    let (turn, effects) = prepared_turn(&mut tx, ids, (msg, raw, secret), settings, number).await?;
    let (output, at) = render_page(&turn)?;
    commit_render_effects(&mut tx, ids, effects, at).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok((turn, output))
}

/// INT-041: a turn whose replies are returned as data, so it can't start the card's timer.
pub(crate) async fn unrendered_turn(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    input: (&TextIn<'_>, RawReply<'_>, &SecretString),
    settings: Settings,
) -> Result<WebTurn, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    lock_page_turn(&mut tx, ids, input.0.contact).await?;
    let (turn, _) = prepared_turn(&mut tx, ids, input, settings, None).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(turn)
}

/// INT-041, INT-050: prepare page replies and the still-uncommitted render effects.
async fn prepared_turn<'a>(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    (msg, raw, secret): (&TextIn<'_>, RawReply<'_>, &SecretString),
    settings: Settings,
    number: Option<&'a str>,
) -> Result<(WebTurn, RenderEffects<'a>), IntakeError> {
    if let Some(job) = photo_job(tx, ids.1).await?
        && photos::photo_queue(tx, ids.1, job).await?.0.is_some()
    {
        return Err(IntakeError::UnknownRequest);
    }
    let mut effects = RenderEffects {
        number,
        ..RenderEffects::default()
    };
    let mut replies = dispatch_steps(
        tx,
        ids.0,
        (msg, ids.1),
        settings,
        Some(secret),
        Some((raw, &mut effects)),
    )
    .await?;
    if models::conversation_state(tx, ids.1)
        .await?
        .is_some_and(|(_, open)| open)
    {
        append_notices(
            tx,
            ids,
            secret,
            msg.received_at,
            (&mut replies, &mut effects),
            settings,
        )
        .await?;
        replies = finish(tx, (ids.1, ids.0), replies, settings).await?;
    }
    let photo = page_photo(tx, ids.1, secret, msg.received_at, &replies).await?;
    let turn = WebTurn {
        conversation: ids.1,
        replies,
        photo,
    };
    Ok((turn, effects))
}

/// INT-041, TXT-032: commit only effects of the successful render under the same authorization lock.
async fn commit_render_effects(
    tx: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    effects: RenderEffects<'_>,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if let Some((job, digest)) = effects.card {
        summary_step::mark_page_rendered(tx, (session, conversation, job), &digest, at).await?;
    }
    for job in effects.notices {
        sqlx::query!(
            "UPDATE intake.page_notice SET shown_at = GREATEST(created_at, $2) \
             WHERE job = $1 AND kind = 'cards_out_web' AND shown_at IS NULL",
            job,
            at.to_sqlx() as _
        )
        .execute(&mut *tx)
        .await
        .map_err(dberr(IntakeError::Database))?;
    }
    Ok(())
}

/// Only tests call this. Shows the still-waiting card again on the page, exactly as it was, and
/// never starts a timer (INT-041).
/// # Errors
/// Unauthorized page or failed card read/render.
pub async fn reshow_page_card(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    contact: Uuid,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    lock_page_turn(&mut tx, ids, contact).await?;
    let replies = current_card_reply(&mut tx, ids, settings)
        .await?
        .into_iter()
        .collect();
    let replies = finish(&mut tx, (ids.1, ids.0), replies, settings).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(replies)
}

// JOB-006: the saved message marker prevents a retried turn from applying the job twice.
mod replies;
pub use replies::{PageRetry, page_retry};
pub(crate) use replies::{Replay, finish, replay};
use replies::{append_notices, current_card_reply, dispatch_steps, retry_page};
