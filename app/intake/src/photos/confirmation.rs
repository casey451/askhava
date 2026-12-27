//! Which photos the homeowner confirmed, and the presses and checks of the upload page.
//!
//! Only a photo with a [`PHOTO_OK`] row may go on the card, and nothing changes once the card was
//! shown ([`card_went_out`]). Every write holds the homeowner's lock.
//! Requirements: CARD-013, INT-044, PRIV-009, SEC-019.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_privacy::api::{delete_photo, job_photos};
use laftly_quotes::api::HomeownerAnswer;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, IntakeError};

/// The question ID of her photo confirmation rows (INT-044, CARD-013); the choice is the photo's
/// ID in its 32-digit form.
pub const PHOTO_OK: &str = "photo_ok";

/// What her press on the upload page's preview did (INT-044).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoPress {
    /// "Send this photo": the confirmation row was recorded.
    Confirmed,
    /// "Take it off": the photo was deleted.
    Removed,
    /// The photo she answered no longer waits (a stale or second press), or the answer
    /// was neither: nothing changed.
    Nothing,
    /// Her card was shown already: nothing changed.
    CardOut,
}

/// The request that opened `job` (as its first job or through a `job.` link row, like
/// `models::request_jobs`), of the homeowner whose vault contact is `contact` when one is given.
async fn opener(
    db: &mut PgConnection,
    job: Uuid,
    contact: Option<Uuid>,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE ($3::uuid IS NULL OR h.contact_id = $3) AND (c.job_id = $1 OR EXISTS \
         (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id \
          AND a.question_id LIKE 'job.%' AND a.choice = $2)) ORDER BY c.opened_at, c.id LIMIT 1",
        job,
        job.simple().to_string(),
        contact
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// SEC-019: whether `job` was opened by a request of the homeowner whose vault
/// contact is `contact`, as its first job or a linked one; her upload page serves only these.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn photo_job_is_hers(
    db: &mut PgConnection,
    contact: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    Ok(opener(db, job, Some(contact)).await?.is_some())
}

/// The request that opened `job` and whether its card was shown (a `card.<job>` state row).
async fn request_of(db: &mut PgConnection, job: Uuid) -> Result<Option<(Uuid, bool)>, IntakeError> {
    let Some(conversation) = opener(db, job, None).await? else {
        return Ok(None);
    };
    let card = format!("card.{}", job.simple());
    let shown = models::latest_answer(db, conversation, &card).await?;
    Ok(Some((conversation, shown.is_some())))
}

/// INT-044, CARD-013: whether `job`'s card was shown to her, after which its photos no
/// longer change; `false` for a job no request opened.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn card_went_out(db: &mut PgConnection, job: Uuid) -> Result<bool, IntakeError> {
    Ok(request_of(db, job).await?.is_some_and(|(_, shown)| shown))
}

/// The photo IDs of `conversation`'s [`PHOTO_OK`] rows.
async fn confirmed(db: &mut PgConnection, conversation: Uuid) -> Result<Vec<Uuid>, IntakeError> {
    let codes = sqlx::query_scalar!(
        r#"SELECT choice AS "choice!" FROM intake.intake_answer
           WHERE conversation_id = $1 AND question_id = $2 AND choice IS NOT NULL"#,
        conversation,
        PHOTO_OK
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(codes
        .iter()
        .filter_map(|c| Uuid::parse_str(c).ok())
        .collect())
}

/// INT-044, CARD-013: the photos of `job` itself she confirmed show no
/// person and no house number, each once, newest first; only these may go on its card. A photo
/// with no row never does, and neither does a confirmed photo of another job of the same request.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn confirmed_photos(db: &mut PgConnection, job: Uuid) -> Result<Vec<Uuid>, IntakeError> {
    let Some((conversation, _)) = request_of(db, job).await? else {
        return Ok(Vec::new());
    };
    let done = confirmed(db, conversation).await?;
    let photos = job_photos(db, job).await;
    let photos = photos.map_err(|_| IntakeError::Database)?;
    Ok(photos.into_iter().filter(|id| done.contains(id)).collect())
}

/// INT-044, CARD-013, PRIV-009: her `answer` about `photo`, the
/// photo her preview showed, only before her card was shown and only while `photo` is still one
/// of `job`'s photos with no [`PHOTO_OK`] row; otherwise (a stale or repeated press, a removed
/// photo, another job's photo) nothing, and never another photo in its place. Confirmed records
/// one `photo_ok` row; Removed deletes the photo through `privacy::api::delete_photo`, which
/// never removes another job's photo. The card check,
/// the read of her confirmations and the write are one transaction under
/// `models::lock_homeowner`, so two presses at once record one row and none lands after the card
/// step marked her card shown.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn press_photo(
    db: &mut PgConnection,
    (job, photo): (Uuid, Uuid),
    answer: HomeownerAnswer,
    at: Timestamp,
) -> Result<PhotoPress, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let Some(conversation) = opener(&mut tx, job, None).await? else {
        return Ok(PhotoPress::Nothing);
    };
    let Some((homeowner, _)) = models::conversation_state(&mut tx, conversation).await? else {
        return Ok(PhotoPress::Nothing);
    };
    models::lock_homeowner(&mut tx, homeowner).await?;
    let pressed = pressed(&mut tx, (conversation, job, photo), answer, at).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(pressed)
}

/// [`press_photo`]'s check and write, inside its transaction and under its homeowner lock.
async fn pressed(
    db: &mut PgConnection,
    (conversation, job, photo): (Uuid, Uuid, Uuid),
    answer: HomeownerAnswer,
    at: Timestamp,
) -> Result<PhotoPress, IntakeError> {
    let card = format!("card.{}", job.simple());
    if models::latest_answer(db, conversation, &card)
        .await?
        .is_some()
    {
        return Ok(PhotoPress::CardOut);
    }
    let done = confirmed(db, conversation).await?;
    let photos = job_photos(db, job).await;
    let photos = photos.map_err(|_| IntakeError::Database)?;
    if !photos.contains(&photo) || done.contains(&photo) {
        return Ok(PhotoPress::Nothing);
    }
    match answer {
        HomeownerAnswer::Confirmed => {
            let code = photo.simple().to_string();
            models::insert_plain(db, conversation, (PHOTO_OK, &code), at).await?;
            Ok(PhotoPress::Confirmed)
        }
        HomeownerAnswer::Removed => match delete_photo(db, (job, photo), at).await {
            Ok(true) => Ok(PhotoPress::Removed),
            Ok(false) => Ok(PhotoPress::Nothing),
            Err(_) => Err(IntakeError::Database),
        },
        HomeownerAnswer::NotConfirmed => Ok(PhotoPress::Nothing),
    }
}

/// INT-044, CARD-013, SEC-019: recheck an upload after cleaning. Hold the same locks
/// as the card and closing paths through storage. Return `None` for an unowned or
/// missing job, `Some(false)` for a closed photo step and `Some(true)` to store.
///
/// # Errors
/// An intake database error when the checks cannot complete.
pub async fn lock_photo_upload(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    contact: Uuid,
    job: Uuid,
) -> Result<Option<bool>, IntakeError> {
    let Some(request) = opener(tx, job, Some(contact)).await? else {
        return Ok(None);
    };
    let open = models::lock_homeowner_request(tx, request).await?;
    if opener(tx, job, Some(contact)).await? != Some(request) {
        return Ok(None);
    }
    if !open || card_went_out(tx, job).await? {
        return Ok(Some(false));
    }
    match laftly_jobs::api::lock_for_quote_change(tx, job).await {
        Ok(status) => Ok(Some(!status.is_final())),
        Err(laftly_jobs::api::JobsError::NotFound) => Ok(None),
        Err(_) => Err(IntakeError::Database),
    }
}
