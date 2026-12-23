//! The photo asks of a request (INT-044, PRIV-015, PRIV-025, CARD-013; D-432, D-491).
//!
//! After the trade questions the request gets one [`PHOTO_ASK_TEMPLATE`] text: "A photo or two
//! helps businesses quote. No photo is fine too.", the job type's photo asks (the set's `photos`,
//! at most [`MAX_PHOTO_ASKS`], in order), the upload link on her portal page and PRIV-015's line;
//! never while a 911 text waits for SAFE. Each photo is checked by `privacy::api::prepare_upload` or
//! `take_picture_text` (the on-server checks); [`after_photo`] gives the one re-ask for a file that
//! did not decode or is too small, the PRIV-025 reply for HEIC, else the preview text
//! ([`PHOTO_CHECK_TEMPLATE`]) showing it as it will appear on the card. Her YES confirms it shows no
//! person and no house number; REMOVE takes it off; no answer leaves it off with a note
//! ([`photo_answer`], [`left_off_note`]). A request with no photo goes on the same way.
//! [`photo_text`] also sends the design texts of `design.rs` (INT-045, INT-046).
//!
//! Her portal page's buttons (T674, D-4360, D-5082): [`press_photo`] takes "Send this photo" and
//! "Take it off" about the job's newest photo with no [`PHOTO_OK`] row. A confirmation is one
//! `intake.intake_answer` row (`photo_ok`, the photo's ID in its 32-digit form as the choice); a
//! photo with no such row never goes on the card (INT-044, CARD-013). A removal is
//! `privacy::api::delete_photo`, of her own job's photo only. Both, and an upload, are refused
//! once her card was shown ([`card_went_out`]): a shown card keeps its photo IDs.
//! [`press_photo`] checks and writes in one transaction under `models::lock_homeowner`, and
//! [`confirmed_photos`] names only photos stored on the job asked about (D-5084).

use jiff::Timestamp;
use laftly_catalog::api::photo_asks;
use laftly_core::api::{IdSecret, brand};
use laftly_jobs::api::job_number;
use laftly_messaging::api::Language;
use laftly_privacy::api::{PhotoTaken, delete_photo, issue_link, job_photos, photo_path};
use laftly_quotes::api::HomeownerAnswer;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::queue_body;
use crate::models::{self, IntakeError};
use crate::service::{Queued, TextIn, may_text_request, safe_hold};

mod confirmation;
mod page;
mod stage;
mod wording;

pub use confirmation::{
    PHOTO_OK, PhotoPress, card_went_out, confirmed_photos, lock_photo_upload, photo_job_is_hers,
    press_photo,
};
pub(crate) use page::page_photo_steps;
use stage::{
    DESCRIBE_ASKED, DESCRIBED, LOOK_ASKED, LOOK_DONE, PHOTO_ASKED, PHOTO_DONE, SKIP_WORDS, Stage,
    mark_stage, stage, stage_prefix,
};
pub(crate) use stage::{
    PHOTO_ANSWERED, PHOTO_REASKED, PHOTO_SHOWN, PhotoJob, photo_step_open, stage_complete,
};
pub(crate) use wording::page_photo_body;
pub use wording::{
    LEAVE_OUT_LINE, MAX_PHOTO_ASKS, NO_PHOTO_LINE, PHOTO_ASK_TEMPLATE, PHOTO_CHECK_TEMPLATE,
    PHOTO_HEIC_TEMPLATE, PHOTO_REASK_TEMPLATE, PhotoText, left_off_note, photo_body,
};

/// What to do after one photo was taken (INT-044).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoStep {
    /// Stored: show her the preview.
    Preview(Uuid),
    /// Ask once more.
    ReAsk,
    /// Send the HEIC reply.
    Heic,
    /// Leave it off; go on without it.
    LeftOff,
}

/// INT-044: a file that did not decode or is under the size setting gets one re-ask, and only
/// when none was sent for this photo ask before (`reasked`).
#[must_use]
pub fn after_photo(taken: PhotoTaken, reasked: bool) -> PhotoStep {
    match taken {
        PhotoTaken::Stored(id) => PhotoStep::Preview(id),
        PhotoTaken::ReAsk if !reasked => PhotoStep::ReAsk,
        PhotoTaken::Heic => PhotoStep::Heic,
        PhotoTaken::ReAsk | PhotoTaken::Refused | PhotoTaken::TooManyPixels => PhotoStep::LeftOff,
    }
}

/// INT-044, CARD-013: her reply to a preview: YES (or SÍ) confirms it shows no person and no house
/// number, REMOVE (or QUITAR) removes it; anything else is no confirmation.
#[must_use]
pub fn photo_answer(words: &str) -> HomeownerAnswer {
    let word = crate::rules::fold(words.trim().trim_end_matches(['.', '!']));
    match word.as_str() {
        "yes" | "si" => HomeownerAnswer::Confirmed,
        "remove" | "quitar" => HomeownerAnswer::Removed,
        _ => HomeownerAnswer::NotConfirmed,
    }
}

/// INT-044 to INT-046, PRIV-015, PRIV-025: queues one photo or design text to the request's
/// homeowner in its language; `None`, sending nothing, without its own SMS consent (CON-021,
/// TXT-034), while a 911 text waits for SAFE or once the request is closed.
///
/// # Errors
///
/// [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub async fn photo_text(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    text: PhotoText<'_>,
    spanish_on: bool,
) -> Result<Option<Queued>, IntakeError> {
    if !may_text_request(db, conversation).await? || safe_hold(db, conversation).await? {
        return Ok(None);
    }
    let Some(row) = models::conversation(db, conversation).await? else {
        return Ok(None);
    };
    if row.closed_at.is_some() {
        return Ok(None);
    }
    let language = crate::rules::language_from_code(&row.language);
    let (template, body) = photo_body(text, language, spanish_on);
    let subject = [conversation, msg.inbox_id];
    queue_body(db, secret, (msg.contact, template), &subject, &body)
        .await
        .map(Some)
}

/// The step marker of a picture text (T675, D-4360, D-5251): one row per homeowner text with
/// media, its choice the text's inbox ID in its 32-digit form, written by the inbound route. At
/// steps 9 and 10 such a text never moves the order on; the picture task's photo step does.
pub const PHOTO_PENDING: &str = "photo_pending";
/// Her upload page's path, from T674's route text (`portals::api::PHOTO_UPLOAD_ROUTE`; `intake`
/// may not depend on `portals`), with `{job}` the job number (INT-044).
pub const UPLOAD_PATH: &str = "/h/requests/{job}/photos";

/// The choices of `conversation`'s `question` rows.
async fn choices(
    db: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<Vec<String>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT choice AS "choice!" FROM intake.intake_answer
           WHERE conversation_id = $1 AND question_id = $2 AND choice IS NOT NULL
           ORDER BY answered_at, id"#,
        conversation,
        question
    )
    .fetch_all(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// The job's photos, oldest first, split into the one shown and waiting for her answer and those
/// never shown; a confirmed photo (a [`PHOTO_OK`] row, also from her upload page) is neither.
pub(crate) async fn photo_queue(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<(Option<Uuid>, Vec<Uuid>), IntakeError> {
    let mut photos = job_photos(db, job)
        .await
        .map_err(|_| IntakeError::Database)?;
    photos.reverse();
    let shown = choices(db, conversation, PHOTO_SHOWN).await?;
    let answered = choices(db, conversation, PHOTO_ANSWERED).await?;
    let ok = choices(db, conversation, PHOTO_OK).await?;
    let code = |id: &Uuid| id.simple().to_string();
    photos.retain(|id| !ok.contains(&code(id)));
    let waiting = photos
        .iter()
        .find(|id| shown.contains(&code(id)) && !answered.contains(&code(id)))
        .copied();
    photos.retain(|id| !shown.contains(&code(id)));
    Ok((waiting, photos))
}

/// INT-044, CARD-013, PRIV-014: shows `photo` as it will appear on the card through a
/// short-lived `/photos/<token>` link (`privacy::api::issue_link`) and marks it shown.
async fn show(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    (photo, spanish_on): (Uuid, bool),
) -> Result<Vec<Queued>, IntakeError> {
    let Some(queued) = preview_photo(db, secret, request, (photo, spanish_on)).await? else {
        return Ok(Vec::new());
    };
    let code = photo.simple().to_string();
    models::insert_plain(db, request.1, (PHOTO_SHOWN, &code), request.0.received_at).await?;
    Ok(vec![queued])
}

/// A preview can be repeated without resetting the photo's answer state.
async fn preview_photo(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    (photo, spanish_on): (Uuid, bool),
) -> Result<Option<Queued>, IntakeError> {
    let at = request.0.received_at;
    let key = IdSecret::new(1, secret.clone()).map_err(|_| IntakeError::Job)?;
    let token = issue_link(db, &key, photo, at)
        .await
        .map_err(|_| IntakeError::Database)?;
    let link = format!("https://{}{}", brand().domain(), photo_path(&token));
    let check = PhotoText::Check { link: &link };
    photo_text(db, secret, request, check, spanish_on).await
}

/// INT-044, PRIV-015: step 9's photo ask: the job type's asks (`catalog::api::photo_asks` of its
/// set, none in Spanish, TXT-039), her upload page link and PRIV-015's line; then the first
/// photo stored before step 9 is shown. Nothing, and no marker, while a 911 text waits for SAFE.
async fn ask_photos(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(queued) = send_photo_ask(db, secret, request, about).await? else {
        return Ok(Vec::new());
    };
    mark_stage(
        db,
        (request.1, about.job),
        PHOTO_ASKED,
        request.0.received_at,
    )
    .await?;
    let mut texts = vec![queued];
    if let (_, unshown) = photo_queue(db, request.1, about.job).await?
        && let Some(first) = unshown.first()
    {
        texts.extend(show(db, secret, request, (*first, about.spanish_on)).await?);
    }
    Ok(texts)
}

/// Render the same upload ask for a START/SAFE re-ask without another stage row.
async fn send_photo_ask(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
) -> Result<Option<Queued>, IntakeError> {
    let language = crate::service::request_language(db, request.1).await?;
    let spanish = about.spanish_on && language == Language::Es;
    let asks = if spanish {
        Vec::new()
    } else {
        photo_asks(about.trade)
    };
    let number = job_number(db, about.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    let path = UPLOAD_PATH.replace("{job}", &number.to_string());
    let link = format!("https://{}{path}", brand().domain());
    let ask = PhotoText::Ask {
        asks: &asks,
        link: &link,
    };
    photo_text(db, secret, request, ask, about.spanish_on).await
}

/// INT-045: one step-10 question (`text`) and its marker; nothing during a SAFE hold.
async fn ask_marked(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    (text, marker): (PhotoText<'_>, &str),
    about: PhotoJob<'_>,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(queued) = photo_text(db, secret, request, text, about.spanish_on).await? else {
        return Ok(Vec::new());
    };
    let at = request.0.received_at;
    mark_stage(db, (request.1, about.job), marker, at).await?;
    Ok(vec![queued])
}

/// INT-043 to INT-045, INT-027: asks what the stage needs next: the photo ask (step 9), the
/// look-pictures or describe-the-look question (step 10, design categories only; no concept
/// image, D-5251), else step 11 (`order::ask_last_question`, once per request).
async fn advance(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
) -> Result<Vec<Queued>, IntakeError> {
    let on = about.spanish_on;
    match stage(db, request.1, &about).await? {
        Stage::Ask => ask_photos(db, secret, request, about).await,
        Stage::AskLook => {
            ask_marked(db, secret, request, (PhotoText::LookAsk, LOOK_ASKED), about).await
        }
        Stage::AskDescribe => {
            let text = (PhotoText::DescribeLook, DESCRIBE_ASKED);
            ask_marked(db, secret, request, text, about).await
        }
        Stage::Done => {
            let mut texts: Vec<_> = crate::order::ask_last_question(db, secret, request, on)
                .await?
                .into_iter()
                .collect();
            if texts.is_empty() {
                texts.extend(
                    crate::order_dispatch::show_secondary_card(db, secret, request, about.job)
                        .await?,
                );
            }
            Ok(texts)
        }
        Stage::Photos | Stage::Look | Stage::Describe => Ok(Vec::new()),
    }
}

/// Ends the open photo stage (step 9's photos or step 10's look pictures) and asks what follows.
async fn end_photos(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    (about, now): (PhotoJob<'_>, Stage),
) -> Result<Vec<Queued>, IntakeError> {
    let marker = if now == Stage::Look {
        LOOK_DONE
    } else {
        PHOTO_DONE
    };
    mark_stage(db, (request.1, about.job), marker, request.0.received_at).await?;
    advance(db, secret, request, about).await
}

/// Whether her text `msg` is a picture text of `conversation` ([`PHOTO_PENDING`]).
async fn is_picture_text(
    db: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    let code = msg.inbox_id.simple().to_string();
    Ok(choices(db, conversation, PHOTO_PENDING)
        .await?
        .contains(&code))
}

/// INT-043 to INT-045, INT-027, CARD-013 (T675, D-4360): steps 9 and 10 once the trade questions
/// are done, called by the order walker; `hear` when her text answers the open question. A picture
/// text never moves them on (the picture task's [`picture_step`] does). Her reply to a shown photo
/// is YES (a [`PHOTO_OK`] row, as T674's "Send this photo"), REMOVE or QUITAR
/// (`privacy::api::delete_photo`), or anything else (left off, INT-044); the next photo not yet
/// shown is shown, else "no" or any other text ends the stage. Step 10's look described is kept
/// as her words (`order::keep_words`, PRIV-008) unless she replies SKIP or OMITIR.
///
/// # Errors
///
/// The step functions' errors or [`IntakeError::Database`].
pub(crate) async fn photo_steps(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    hear: bool,
) -> Result<Vec<Queued>, IntakeError> {
    let now = stage(db, request.1, &about).await?;
    let open = matches!(now, Stage::Photos | Stage::Look | Stage::Describe);
    if !hear && open && !stage_prefix(db, request.1, about.job).await?.is_empty() {
        return reask_secondary(db, secret, request, about, now).await;
    }
    if !hear || !open {
        return advance(db, secret, request, about).await;
    }
    if is_picture_text(db, request).await? {
        return Ok(Vec::new());
    }
    let (msg, conversation) = request;
    if now == Stage::Describe {
        let word = crate::rules::fold(msg.inbound.words.trim());
        if !SKIP_WORDS.contains(&word.as_str()) {
            let words = (msg.inbound.words, msg.received_at);
            crate::order::keep_words(db, (conversation, about.job), msg.inbox_id, words).await?;
        }
        mark_stage(db, (conversation, about.job), DESCRIBED, msg.received_at).await?;
        return advance(db, secret, request, about).await;
    }
    let (waiting, unshown) = photo_queue(db, conversation, about.job).await?;
    if let Some(photo) = waiting {
        answer_shown(db, (conversation, about.job), photo, msg).await?;
    }
    if let Some(next) = unshown.first() {
        return show(db, secret, request, (*next, about.spanish_on)).await;
    }
    end_photos(db, secret, request, (about, now)).await
}

/// START/SAFE on job two repeats its open photo question; it consumes no answer or marker.
async fn reask_secondary(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    now: Stage,
) -> Result<Vec<Queued>, IntakeError> {
    if matches!(now, Stage::Photos | Stage::Look) {
        let (waiting, unshown) = photo_queue(db, request.1, about.job).await?;
        if let Some(photo) = waiting {
            return Ok(
                preview_photo(db, secret, request, (photo, about.spanish_on))
                    .await?
                    .into_iter()
                    .collect(),
            );
        }
        if let Some(photo) = unshown.first() {
            return show(db, secret, request, (*photo, about.spanish_on)).await;
        }
    }
    let queued = match now {
        Stage::Photos => send_photo_ask(db, secret, request, about).await?,
        Stage::Look => {
            photo_text(db, secret, request, PhotoText::LookAsk, about.spanish_on).await?
        }
        Stage::Describe => {
            photo_text(
                db,
                secret,
                request,
                PhotoText::DescribeLook,
                about.spanish_on,
            )
            .await?
        }
        _ => None,
    };
    Ok(queued.into_iter().collect())
}

/// INT-044, CARD-013: her reply `msg` to shown `photo`: YES records [`PHOTO_OK`], REMOVE deletes
/// it (`privacy::api::delete_photo`, of this job only), anything else leaves it off the card.
pub(crate) async fn answer_shown(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    photo: Uuid,
    msg: &TextIn<'_>,
) -> Result<(), IntakeError> {
    let (code, at) = (photo.simple().to_string(), msg.received_at);
    models::insert_plain(db, conversation, (PHOTO_ANSWERED, &code), at).await?;
    match photo_answer(msg.inbound.words) {
        HomeownerAnswer::Confirmed => {
            models::insert_plain(db, conversation, (PHOTO_OK, &code), at).await
        }
        HomeownerAnswer::Removed => delete_photo(db, (job, photo), at)
            .await
            .map(|_| ())
            .map_err(|_| IntakeError::Database),
        HomeownerAnswer::NotConfirmed => Ok(()),
    }
}

/// INT-044, PRIV-025 (T675, D-4360): the picture task's photo step for `request`, with what
/// became of each of its media (`steps`, from [`after_photo`]). Only while step 9's photos or
/// step 10's look pictures are open; before step 9 a stored photo waits for it. With a photo
/// shown and waiting, nothing; else the first photo not yet shown is shown, else the one re-ask
/// (once per request), else the HEIC reply, else (left off, refused or failed) the stage ends and
/// the order moves on, so step 9 never waits on a task that has ended.
///
/// # Errors
///
/// The step functions' errors or [`IntakeError::Database`].
pub(crate) async fn picture_step(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    steps: &[PhotoStep],
) -> Result<Vec<Queued>, IntakeError> {
    let now = stage(db, request.1, &about).await?;
    if !matches!(now, Stage::Photos | Stage::Look) {
        return Ok(Vec::new());
    }
    let (waiting, unshown) = photo_queue(db, request.1, about.job).await?;
    if waiting.is_some() {
        return Ok(Vec::new());
    }
    if let Some(next) = unshown.first() {
        return show(db, secret, request, (*next, about.spanish_on)).await;
    }
    let on = about.spanish_on;
    if steps.contains(&PhotoStep::ReAsk) {
        let key = format!(
            "{}{PHOTO_REASKED}",
            stage_prefix(db, request.1, about.job).await?
        );
        if models::latest_answer_time(db, request.1, &key)
            .await?
            .is_none()
        {
            let marked = (PhotoText::ReAsk, PHOTO_REASKED);
            return ask_marked(db, secret, request, marked, about).await;
        }
    }
    if steps.contains(&PhotoStep::Heic) {
        return Ok(photo_text(db, secret, request, PhotoText::Heic, on)
            .await?
            .into_iter()
            .collect());
    }
    end_photos(db, secret, request, (about, now)).await
}

/// Whether request `conversation` already sent its one re-ask (INT-044).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn reasked(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    Ok(models::latest_answer_time(db, conversation, PHOTO_REASKED)
        .await?
        .is_some())
}

/// INT-044 (T675, D-4360, D-5251): marks homeowner `contact`'s text `inbox` a picture text of her
/// open request (one [`PHOTO_PENDING`] row, its choice the inbox ID's 32-digit form, at `at`), in
/// the inbound route's transaction, so the order never moves on at steps 9 and 10 for its body.
/// The route calls it before `receive_raw_reply` and again after it (for a request the text
/// opened); a second call writes nothing. Returns whether the text is marked.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn note_picture_text(
    db: &mut PgConnection,
    contact: Uuid,
    inbox: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let Some(conversation) = models::open_conversation(db, contact).await? else {
        return Ok(false);
    };
    let code = inbox.simple().to_string();
    if !choices(db, conversation, PHOTO_PENDING)
        .await?
        .contains(&code)
    {
        models::insert_plain(db, conversation, (PHOTO_PENDING, &code), at).await?;
    }
    Ok(true)
}

/// The request picture text `inbox` was marked in and the marker's time (the text's), if any.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn picture_request(
    db: &mut PgConnection,
    inbox: Uuid,
) -> Result<Option<(Uuid, Timestamp)>, IntakeError> {
    let row = sqlx::query!(
        "SELECT conversation_id, answered_at FROM intake.intake_answer \
         WHERE question_id = $1 AND choice = $2 ORDER BY answered_at, id LIMIT 1",
        PHOTO_PENDING,
        inbox.simple().to_string()
    )
    .fetch_optional(db)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(row.map(|r| (r.conversation_id, r.answered_at.to_jiff())))
}
