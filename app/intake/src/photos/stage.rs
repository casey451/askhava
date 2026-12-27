//! Where steps 9 and 10 of a request stand, read from its marker rows.
//!
//! Each step writes one marker ([`mark_stage`]) and [`stage`] reads them. The first job keeps the
//! plain marker names; later jobs carry their ID in the name ([`stage_prefix`]).
//! Requirements: INT-044, INT-045.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, IntakeError};

/// Step 9's marker: the photo ask was sent (INT-044).
pub(crate) const PHOTO_ASKED: &str = "photo_ask";
/// Step 9 is over: "no", any other text, or the photo step of a picture task that ended.
pub(crate) const PHOTO_DONE: &str = "photo_done";
/// Step 10's look-pictures question was sent (INT-045).
pub(super) const LOOK_ASKED: &str = "look_ask";
/// Step 10's look pictures are over.
pub(super) const LOOK_DONE: &str = "look_done";
/// Step 10's describe-the-look question was sent (INT-045, before the AI may read photos).
pub(super) const DESCRIBE_ASKED: &str = "look_describe";
/// Step 10's describe-the-look question was answered or skipped.
pub(super) const DESCRIBED: &str = "look_described";
/// A photo was shown for her YES or REMOVE; the choice is the photo's 32-digit ID.
pub(crate) const PHOTO_SHOWN: &str = "photo_shown";
/// Her answer to a shown photo came (YES, REMOVE or anything else); the choice is the photo's ID.
pub(crate) const PHOTO_ANSWERED: &str = "photo_answered";
/// The one re-ask was sent (INT-044).
pub(crate) const PHOTO_REASKED: &str = "photo_reask";
/// The choice of a step-9 or step-10 marker row (a choice is lowercase letters and digits).
const MARKED: &str = "yes";
/// Every step-9 and step-10 marker [`stage`] reads.
const STAGE_MARKERS: [&str; 6] = [
    PHOTO_ASKED,
    PHOTO_DONE,
    LOOK_ASKED,
    LOOK_DONE,
    DESCRIBE_ASKED,
    DESCRIBED,
];
/// The words that skip the describe-the-look question (INT-045).
pub(super) const SKIP_WORDS: [&str; 2] = ["skip", "omitir"];

/// The request job a photo step works on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PhotoJob<'a> {
    /// The job's trade code, which is also its question set's ID.
    pub trade: &'a str,
    /// The job.
    pub job: Uuid,
    /// "Spanish conversations" (TXT-039).
    pub spanish_on: bool,
}

/// Where steps 9 and 10 stand, read from the markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Ask,
    Photos,
    AskLook,
    Look,
    AskDescribe,
    Describe,
    Done,
}

/// Keep the original marker keys for the first job, including single-job requests.
/// Subsequent jobs use a UUID-qualified key even when the trades are identical.
pub(super) async fn stage_prefix(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<String, IntakeError> {
    let first = sqlx::query_scalar!(
        "SELECT job_id FROM intake.conversation WHERE id = $1",
        conversation
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(if first == Some(job) {
        String::new()
    } else {
        format!("photo.{}.", job.simple())
    })
}

/// Write a step marker for the job whose photo stage actually advanced.
pub(super) async fn mark_stage(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    marker: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let key = format!("{}{marker}", stage_prefix(db, conversation, job).await?);
    models::insert_plain(db, conversation, (&key, MARKED), at).await
}

/// INT-044, INT-045: the stage of this job; step 10 only in a design category.
pub(super) async fn stage(
    db: &mut PgConnection,
    conversation: Uuid,
    about: &PhotoJob<'_>,
) -> Result<Stage, IntakeError> {
    let prefix = stage_prefix(db, conversation, about.job).await?;
    let markers: Vec<String> = STAGE_MARKERS
        .iter()
        .map(|m| format!("{prefix}{m}"))
        .collect();
    let have = sqlx::query_scalar!(
        r#"SELECT ARRAY(SELECT DISTINCT question_id FROM intake.intake_answer
             WHERE conversation_id = $1 AND question_id = ANY($2)) AS "have!: Vec<String>""#,
        conversation,
        &markers
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let has = |m: &str| have.iter().any(|h| h == &format!("{prefix}{m}"));
    let design = crate::design::is_design_category(about.trade);
    Ok(match () {
        () if !has(PHOTO_ASKED) => Stage::Ask,
        () if !has(PHOTO_DONE) => Stage::Photos,
        () if !design => Stage::Done,
        () if !has(LOOK_ASKED) => Stage::AskLook,
        () if !has(LOOK_DONE) => Stage::Look,
        () if !has(DESCRIBE_ASKED) => Stage::AskDescribe,
        () if !has(DESCRIBED) => Stage::Describe,
        () => Stage::Done,
    })
}

/// INT-044: whether `job`'s photo step is open (asked and not done), read from that job's
/// own markers; the first job's are the legacy unprefixed keys.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn photo_step_open(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    let prefix = stage_prefix(db, conversation, job).await?;
    let asked = format!("{prefix}{PHOTO_ASKED}");
    if models::latest_answer(db, conversation, &asked)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    let done = format!("{prefix}{PHOTO_DONE}");
    Ok(models::latest_answer(db, conversation, &done)
        .await?
        .is_none())
}

/// Whether this job completed its photo and design stages.
pub(crate) async fn stage_complete(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
    trade: &str,
) -> Result<bool, IntakeError> {
    let about = PhotoJob {
        trade,
        job,
        spanish_on: false,
    };
    Ok(stage(db, conversation, &about).await? == Stage::Done)
}
