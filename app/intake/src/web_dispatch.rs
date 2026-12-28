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

/// INT-041: build the full card, never the SMS fallback link.
async fn card_page_reply(
    tx: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    job: Uuid,
    card: &JobCard,
    settings: Settings,
) -> Result<PageReply, IntakeError> {
    let number = laftly_jobs::api::job_number(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let language = request_language(tx, id).await?;
    let unit = if language == Language::Es && settings.spanish_conversations_on {
        "minutos"
    } else {
        "minutes"
    };
    let wait = format!("{} {unit}", AUTO_SEND_AFTER.as_mins());
    let values = [("job", number.as_str()), ("time", wait.as_str())];
    let body = render(
        CARD_SHOWN_TEMPLATE,
        language,
        settings.spanish_conversations_on,
        &values,
    )
    .map_err(|_| IntakeError::Template)?
    .body
    .replacen(CARD_SLOT, card.text(), 1);
    page_reply(tx, (id, session), (CARD_SHOWN_TEMPLATE, body)).await
}

/// INT-041: only a current, shown and still unsent revision is eligible for replay.
async fn current_card_reply(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    settings: Settings,
) -> Result<Option<PageReply>, IntakeError> {
    if models::release_state(tx, ids.1).await?.waiting_safe {
        return Ok(None);
    }
    for card in unsent_cards(tx, ids.1)
        .await
        .map_err(|_| IntakeError::Quotes)?
    {
        let (_, state) = summary_step::state(tx, ids.1, card.job).await?;
        if summary_step::shown_digest(&state) == Some(card.digest.as_str()) && !card.facts.emergency
        {
            return Ok(Some(
                card_page_reply(tx, ids, card.job, &card.card, settings).await?,
            ));
        }
    }
    Ok(None)
}

/// INT-041: consume the stored outcome; the render transaction owns the subsequent show.
async fn prepare_page_reply(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Vec<PageReply>, IntakeError> {
    match show_card_step_for_page(tx, session, request).await? {
        PageCard::Built(job, card) => {
            let reply = card_page_reply(tx, (session, request.1), job, &card, settings).await?;
            effects.card = Some((job, summary_step::card_digest(card.text())));
            Ok(vec![reply])
        }
        PageCard::Replies(replies) => Ok(replies),
        PageCard::Skipped => Ok(Vec::new()),
    }
}

/// INT-041: EDIT keeps scrubbed new words; SEND/EDIT command words never become job text.
async fn page_card_answer(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    let (msg, id) = request;
    for card in unsent_cards(tx, id)
        .await
        .map_err(|_| IntakeError::Quotes)?
    {
        if card.facts.emergency {
            continue;
        }
        let (_, state) = summary_step::state(tx, id, card.job).await?;
        if state == "edit" {
            if summary_step::card_reply(msg.inbound.words).is_none()
                && !msg.inbound.opt_out
                && !msg.inbound.help
            {
                crate::order::keep_words(
                    tx,
                    (id, card.job),
                    msg.inbox_id,
                    (msg.inbound.words, msg.received_at),
                )
                .await?;
                return Ok(Some(
                    prepare_page_reply(tx, session, request, settings, effects).await?,
                ));
            }
            return Ok(Some(Vec::new()));
        }
        if summary_step::shown_digest(&state) == Some(card.digest.as_str()) {
            let replies =
                summary_step::answer_page_card(tx, (session, id, card.job), msg, settings).await?;
            return Ok(Some(replies));
        }
    }
    Ok(None)
}

/// TXT-032: pending notices are selected by request job ownership, never by carried history.
async fn append_notices(
    tx: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    secret: &SecretString,
    now: Timestamp,
    (replies, effects): (&mut Vec<PageReply>, &mut RenderEffects<'_>),
    settings: Settings,
) -> Result<(), IntakeError> {
    page_reply(tx, (id, session), (CARDS_OUT_WEB_TEMPLATE, String::new())).await?;
    for job in models::request_jobs(tx, id).await? {
        if let Some(body) = caller_notice::body(tx, (id, job), settings, now).await? {
            replies.push(page_reply(tx, (id, session), (WEB_CALL_NOTICE, body)).await?);
        }
        let row = sqlx::query!(
            "SELECT count, held_until, mail_on_file FROM intake.page_notice \
             WHERE job = $1 AND kind = 'cards_out_web' AND shown_at IS NULL FOR UPDATE",
            job
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(dberr(IntakeError::Database))?;
        let Some(row) = row else {
            continue;
        };
        let card = sent_card(tx, job)
            .await
            .map_err(|_| IntakeError::Quotes)?
            .ok_or(IntakeError::NoStoredCard)?;
        if card.request != id {
            return Err(IntakeError::UnknownRequest);
        }
        let count = u32::try_from(row.count).map_err(|_| IntakeError::Quotes)?;
        let snapshot = (count, row.held_until.map(|t| t.to_jiff()), row.mail_on_file);
        let body = page_notice_body(
            tx,
            (id, job),
            &card.facts.category,
            snapshot,
            (secret, now),
            settings,
        )
        .await?;
        replies.push(page_reply(tx, (id, session), (CARDS_OUT_WEB_TEMPLATE, body)).await?);
        effects.notices.push(job);
    }
    Ok(())
}

/// TXT-032: use stored count/channel and the existing SMS held/urgent/slow suffixes, not its
/// text-update promise. Both followups use registered templates.
async fn page_notice_body(
    tx: &mut PgConnection,
    (id, job): (Uuid, Uuid),
    category: &str,
    (count, held_until, email): (u32, Option<Timestamp>, bool),
    (secret, now): (&SecretString, Timestamp),
    settings: Settings,
) -> Result<String, IntakeError> {
    let language = request_language(tx, id).await?;
    let on = settings.spanish_conversations_on;
    let number = laftly_jobs::api::job_number(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let trade = crate::matching::trade_label(category);
    let n = count.to_string();
    let base = [
        ("job", number.as_str()),
        ("count", n.as_str()),
        ("trade", trade.as_str()),
    ];
    let reader = Reader {
        wanted: language,
        spanish_on: on,
    };
    let web = render_page_notice(tx, job, email, (secret, now), (language, on), &base).await?;
    let sms = render(CARDS_OUT_TEMPLATE, language, on, &base)
        .map_err(|_| IntakeError::Template)?
        .body;
    let out = CardsOut {
        job: &number,
        count,
        trade: &trade,
        held_until,
        today: crate::service::how_soon(tx, id).await?.as_deref() == Some("today"),
        slow_at_most: SLOW_AT_MOST,
    };
    let all = cards_out_text(reader, &out, &[]).map_err(|_| IntakeError::Template)?;
    let suffix = all.strip_prefix(&sms).ok_or(IntakeError::Template)?;
    Ok(format!("{web}{suffix}"))
}

/// TXT-032: render the email promise or an actual quote-page link.
async fn render_page_notice(
    tx: &mut PgConnection,
    job: Uuid,
    email: bool,
    (secret, now): (&SecretString, Timestamp),
    (language, on): (Language, bool),
    base: &[(&str, &str)],
) -> Result<String, IntakeError> {
    let rendered = if email {
        render("cards_out_web_page_email", language, on, base)
    } else {
        let link = crate::replies::quote_link(tx, secret, job, now).await?;
        let mut values = base.to_vec();
        values.push(("link", link.as_str()));
        render(CARDS_OUT_WEB_TEMPLATE, language, on, &values)
    };
    Ok(rendered.map_err(|_| IntakeError::Template)?.body)
}

/// Where a posted page message stands before its turn runs (AI-029, INT-043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageRetry {
    /// Not seen before: the turn runs, its AI step handed off.
    New,
    /// Its AI hand-off waits (committed, not yet applied): a retried `POST` between the two
    /// phases, which makes no call, applies nothing and re-runs no step.
    Waiting,
    /// Already applied: the retry re-renders the current question with no hand-off.
    Applied,
}

/// AI-029, INT-043, JOB-006: where page message `message` of request `conversation`
/// stands, read under the page lock the caller holds: its `ai_turn` marker's latest choice still
/// `waiting`, not `taken` ([`PageRetry::Waiting`]), else its applied marker ([`PageRetry::Applied`]), else new.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn page_retry(
    db: &mut PgConnection,
    conversation: Uuid,
    message: Uuid,
) -> Result<PageRetry, IntakeError> {
    let marker = format!("ai_turn.{}", message.simple());
    let waiting = models::latest_answer(db, conversation, &marker).await?;
    Ok(if waiting.as_deref() == Some("waiting") {
        PageRetry::Waiting
    } else if applied(db, conversation, message).await? {
        PageRetry::Applied
    } else {
        PageRetry::New
    })
}

/// INT-043: a durable marker per applied message, not a stored reply.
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
            .is_some_and(|r| is_safety_template(r.template))
    {
        let template = crate::safety_text::waiting_template(db, ids.0).await?;
        let language = crate::safety_text::page_warning_language(db, ids.0).await?;
        let body = render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        replies.insert(0, page_reply(db, ids, (template, body)).await?);
    }
    Ok(replies)
}

/// Render the current question, never apply the retry (`page_preview`).
async fn retry_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let again = page_preview(db, session, request, settings).await?;
    finish(db, (request.1, session), again, settings).await
}

/// INT-043, INT-038: a turn's screening, answer and page markers commit together.
async fn dispatch_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    mut prepared: Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if applied(db, id, msg.inbox_id).await? {
        if prepared.is_some()
            && let Some(card) = current_card_reply(db, (session, id), settings).await?
        {
            return finish(db, (id, session), vec![card], settings).await;
        }
        return retry_page(db, session, request, settings).await;
    }
    let opt_out = prepared
        .as_ref()
        .map_or(msg.inbound.words, |(raw, _)| raw.raw.expose_secret());
    if let Some(how) = laftly_messaging::api::detect_opt_out(opt_out) {
        let choice = Choice {
            ids: (session, id),
            msg,
            raw: None,
            number: None,
            settings,
        };
        choice.close(db).await?;
        let replies = choice.opt_out(db, how).await?;
        mark_applied(db, request).await?;
        return finish(db, (id, session), replies, settings).await;
    }
    if let Some((raw, effects)) = prepared.as_mut()
        && crate::conversation::name_address_open_for_request(db, id).await?
        && crate::handlers::list_ask(msg.inbound.words).is_none()
        && !commands::interrupts_address(db, request, raw.raw.expose_secret()).await?
    {
        return raw_address_turn(db, session, request, *raw, settings, effects).await;
    }
    let screen = screen_for_page(db, (session, id), (msg, Asked::Other), settings).await?;
    dispatch_screened(
        db,
        session,
        request,
        settings,
        secret,
        (screen.screened, screen.replies, prepared),
    )
    .await
}

/// INT-043, INT-038: finish the screened turn, including age-stop and replay markers.
async fn dispatch_screened(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    (screened, mut replies, prepared): (
        Screened,
        Vec<PageReply>,
        Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
    ),
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if let Some(stop) = age_stop(msg.inbound.words) {
        Choice {
            ids: (session, id),
            msg,
            raw: None,
            number: None,
            settings,
        }
        .close(db)
        .await?;
        replies = finish(db, (id, session), replies, settings).await?;
        crate::web_chat::bar_for_stop(db, session, stop).await?;
        if let Some((_, page)) = crate::conversation::stop_if_under_18_for_page(
            db,
            session,
            msg,
            id,
            settings.spanish_conversations_on,
        )
        .await?
        {
            replies.extend(page);
            return Ok(replies);
        }
    }
    if screened == Screened::Clear
        && !models::release_state(db, id).await?.waiting_safe
        && commands::answer(db, session, request, settings, secret, &mut replies).await?
    {
        mark_applied(db, request).await?;
        return finish(db, (id, session), replies, settings).await;
    }
    if !matches!(screened, Screened::Matched(_) | Screened::BeepAsked) {
        replies.extend(
            answer_page_steps(db, session, request, settings, secret, (screened, prepared)).await?,
        );
    }
    mark_applied(db, request).await?;
    finish(db, (id, session), replies, settings).await
}

async fn mark_applied(
    db: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
) -> Result<(), IntakeError> {
    if models::lock_conversation(db, id).await? {
        models::insert_answer(
            db,
            (id, msg.inbox_id),
            (&turn_marker(msg.inbox_id), "yes"),
            msg.received_at,
        )
        .await?;
    }
    Ok(())
}

/// INT-027, INT-002: raw address classification must precede the generic alarm screen.
async fn raw_address_turn(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    raw: RawReply<'_>,
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    let outcome =
        crate::replies::answer_name_address_for_page(db, (session, id), (msg, raw), settings)
            .await?;
    let mut replies = outcome.replies;
    if outcome.age.is_some() {
        return Ok(replies);
    }
    if matches!(outcome.taken, Some(crate::conversation::Taken::Stored(_))) {
        replies.extend(prepare_page_reply(db, session, request, settings, effects).await?);
        if effects.card.is_some() || models::release_state(db, id).await?.emergency {
            let choice = Choice {
                ids: (session, id),
                msg,
                raw: None,
                number: None,
                settings,
            };
            replies.extend(choice.ask(db).await?);
        }
    }
    mark_applied(db, request).await?;
    finish(db, (id, session), replies, settings).await
}

/// INT-050: step 11a settles a clear, non-HELP, non-opt-out reply while open; an answer is
/// followed by the current card revision through `current_card_reply` (no timer touched).
/// `None` hands the reply on to the card and question handlers unchanged.
async fn update_choice_answer(
    db: &mut PgConnection,
    session: Uuid,
    (msg, id): (&TextIn<'_>, Uuid),
    settings: Settings,
    prepared: &Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    if msg.inbound.help || msg.inbound.opt_out {
        return Ok(None);
    }
    let (raw, number) = prepared
        .as_ref()
        .map_or((None, None), |(raw, effects)| (Some(*raw), effects.number));
    let choice = Choice {
        ids: (session, id),
        msg,
        raw,
        number,
        settings,
    };
    let Some(mut replies) = choice.answer(db).await? else {
        return Ok(None);
    };
    replies.extend(current_card_reply(db, (session, id), settings).await?);
    Ok(Some(replies))
}

/// TXT-031: LIST precedes question parsing, including while waiting for SAFE.
async fn answer_page_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    (screened, prepared): (Screened, Option<(RawReply<'_>, &mut RenderEffects<'_>)>),
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if let Some(ask) = crate::handlers::list_ask(msg.inbound.words) {
        return list_page_answer(db, (session, id), (msg, ask), settings, secret).await;
    }
    if models::release_state(db, id).await?.waiting_safe {
        return Ok(Vec::new());
    }
    if screened == Screened::Clear
        && let Some(replies) =
            update_choice_answer(db, session, request, settings, &prepared).await?
    {
        return Ok(replies);
    }
    if let Some((_, effects)) = prepared {
        if screened == Screened::Safe {
            if let Some(card) = current_card_reply(db, (session, id), settings).await? {
                return Ok(vec![card]);
            }
        } else if let Some(replies) =
            page_card_answer(db, session, request, settings, effects).await?
        {
            return Ok(replies);
        }
    }
    page_steps(db, session, request, settings, screened == Screened::Safe).await
}

/// TXT-031: LIST with no matches re-shows the existing question.
async fn list_page_answer(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    (msg, ask): (&TextIn<'_>, crate::handlers::ListAsk),
    settings: Settings,
    secret: Option<&SecretString>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (reply, none) = crate::handlers::answer_list_for_page(
        db,
        ids,
        ask,
        settings.spanish_conversations_on,
        secret,
        msg.received_at,
    )
    .await?;
    let mut replies = vec![reply];
    if none {
        replies.extend(crate::handlers::list_question_again(db, ids, msg, settings).await?);
    }
    Ok(replies)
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
    let mut sp = tx.begin().await.map_err(dberr(IntakeError::Database))?;
    let words = match read_inbound_for(&mut sp, vault, contact, raw, &NO_WORDS).await {
        Ok(read) => read.text.as_str().to_owned(),
        Err(VaultError::Database | VaultError::Audit) => return Err(ChatError::Vault),
        Err(_) => String::new(),
    };
    if let Some(stop) = age_stop(&words) {
        sp.rollback().await.map_err(dberr(IntakeError::Database))?;
        return Ok(Replay::Age(stop));
    }
    let safety = matches!(check(&words, false), Check::Match(_));
    if safety || words.trim().is_empty() {
        sp.rollback().await.map_err(dberr(IntakeError::Database))?;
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
    sp.commit().await.map_err(dberr(IntakeError::Database))?;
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
    // Page-only words, English and Spanish. The chat page shows them.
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
