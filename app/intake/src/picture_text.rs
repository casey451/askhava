//! The `intake.picture_text` task: a homeowner's picture text taken off the texting provider
//! outside the webhook's transaction (INT-044, PRIV-014, PRIV-025, SEC-041; T675, D-4360,
//! D-5251, D-5337, D-5459).
//!
//! The inbound route commits her text and, in the same transaction, queues one task per
//! homeowner text with media ([`queue_picture_text`]): its payload holds the inbox row's ID, the
//! Twilio message SID and up to [`MAX_PICTURES`] media SIDs only (no URL, phone, words or image),
//! and marks the text a picture text of her request (`photos::note_picture_text`). The handler
//! ([`run_picture_text_at`]) is generic over a [`PictureSource`], which names only `privacy::api`
//! types; the server's implementation rebuilds each Twilio media URL from its configured account
//! SID and the `{message SID}/{media SID}` tail this file passes ([`media_tail`]), and calls
//! `privacy::api::prepare_picture_text`, `store_prepared_picture` and `delete_picture_text`
//! (SEC-041, provider deletion only after the final transaction commits). The tests use media and storage
//! stand-ins.
//!
//! A request with no job yet (her first text named no trade) holds the picture: nothing is kept or
//! deleted. Each poll queues one successor after [`HOLD_EVERY`], keyed by inbox and parent task
//! ID so replay preserves its deadline. Once the request closes, or [`HOLD_FOR`] after the picture
//! text, it keeps nothing and deletes the media at the provider ([`PictureSource::discard`]). With
//! a job, each media is taken once: a `photo_media` row per media SID records its outcome, so a
//! rerun fetches nothing twice. A store error or a failed fetch retries the task (nothing is
//! deleted at the provider on a store error); on the last attempt it counts as left off and the
//! media is deleted at the provider, nothing being kept. The exact request is revalidated under
//! the homeowner/request locks after each fetch and before attaching, then again before
//! `photos::picture_step` drives step 9 on every outcome.
//!
//! Every provider delete goes through [`PictureSource::discard`] (T783, D-5081, D-5550, D-5646):
//! when it answers false (after a `MediaState::DeletePending` answer, after the last failed store
//! or on the [`Hold`] discard path) one [`PICTURE_DELETE_KIND`] task is queued, deduped on the
//! media SID, whose handler ([`run_picture_delete`]) errors until the delete goes, so `core`'s
//! queue retries it with backoff and dead-letters it after its last attempt (T366's alert).
//! When discarding a whole text or its stale remainder, try every outstanding
//! attachment before reporting the first failed retry write (L-1823).
//!
//! No pooled connection is held across a provider fetch, delete or discard: each database step
//! takes a connection from the pool and gives it back first (D-2349, D-3041; L-1815).

use std::future::Future;
use std::sync::Arc;

use askhava_core::api::{Claimed, DEFAULT_MAX_ATTEMPTS, HandlerError, NewTask, enqueue};
use askhava_messaging::api::spanish_switch;
use askhava_privacy::api::{
    DEFAULT_MIN_SHORT_SIDE, MediaState, PhotoError, PhotoTaken, PictureText, PreparedPicture,
};
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{self, IntakeError};
use crate::order_dispatch::photo_job_of;
use crate::photos::{PhotoJob, PhotoStep, after_photo, picture_request, picture_step, reasked};
use crate::rules::Inbound;
use crate::service::{TextIn, may_text_request};

/// The task kind the inbound route queues and `server` registers (T675).
pub const PICTURE_TEXT_KIND: &str = "intake.picture_text";
/// The most media of one picture text taken (INT-044: at most 3 photos).
pub const MAX_PICTURES: usize = 3;
/// How often a held picture text looks for its request's job again.
pub const HOLD_EVERY: SignedDuration = SignedDuration::from_mins(15);
/// How long a picture text is held for a job, from the text (INT-019's no-reply close).
pub const HOLD_FOR: SignedDuration = SignedDuration::from_hours(72);
/// The prefix of the row recording one media's outcome: `photo_media.<media SID in lowercase>`,
/// its choice the outcome ([`code_of`]).
const PHOTO_MEDIA: &str = "photo_media.";
const BAD_PAYLOAD: &str = "bad intake picture text payload";
const FAILED: &str = "the intake picture text task failed";
const NOT_DELETED: &str = "the picture text media is not deleted at the provider yet";
/// The task kind of one media's delete-only retry at the provider (T783, D-5550).
pub const PICTURE_DELETE_KIND: &str = "intake.picture_delete";

/// A picture text's media, as the handler reaches it (D-5337). `url` is always the tail
/// `{message SID}/{media SID}` ([`media_tail`]); only the implementation builds the provider URL.
pub trait PictureSource {
    /// Legacy classification seam for existing test sources. Real carrier sources must override
    /// `fetch`, `store` and `delete`; `take` must not perform external I/O in the worker.
    fn take(
        &self,
        _db: &mut PgConnection,
        _job: Uuid,
        _url: &str,
        _at: (u32, Timestamp),
    ) -> impl Future<Output = Result<PictureText, PhotoError>> + Send {
        async { Err(PhotoError::NotAPhoto) }
    }
    /// Fetch and clean outside the lock. `None` selects the legacy classification seam.
    fn fetch(
        &self,
        _url: &str,
        _min_side: u32,
    ) -> impl Future<Output = Result<Option<PreparedPicture>, PhotoError>> + Send {
        async { Ok(None) }
    }
    /// Attach prepared bytes under the caller's final request lock.
    fn store(
        &self,
        _db: &mut PgConnection,
        _job: Uuid,
        _prepared: PreparedPicture,
        _at: Timestamp,
    ) -> impl Future<Output = Result<PhotoTaken, PhotoError>> + Send {
        async { Err(PhotoError::NotAPhoto) }
    }
    /// Provider cleanup after durable storage or image rejection.
    fn delete(&self, _job: Uuid, _url: &str) -> impl Future<Output = MediaState> + Send {
        async { MediaState::DeletePending }
    }
    /// Deletes the media at the provider, keeping nothing; whether the delete went.
    fn discard(&self, url: &str) -> impl Future<Output = bool> + Send;
}

/// What the handler needs: the media source and the `ID_SECRET` for outbox keys and photo links.
pub struct PictureKeys<P> {
    /// The picture texts' media.
    pub source: P,
    /// The `ID_SECRET` (SEC-018).
    pub secret: SecretString,
}

/// One task's payload, read back.
struct Picture {
    inbox: Uuid,
    message: String,
    media: Vec<String>,
}

/// The tail `{message SID}/{media SID}` passed to [`PictureSource`] (D-5459).
#[must_use]
pub fn media_tail(message: &str, media: &str) -> String {
    format!("{message}/{media}")
}

/// The payload of a picture text's task: the inbox row's ID and the Twilio SIDs only.
#[must_use]
pub fn picture_payload(inbox: Uuid, message: &str, media: &[&str]) -> Value {
    let media: Vec<&str> = media.iter().take(MAX_PICTURES).copied().collect();
    json!({ "inbox": inbox, "message": message, "media": media })
}

/// INT-044 (T675): queues the one `intake.picture_text` task of picture text `inbox` (deduped per
/// inbox row), due at `at`, in the caller's transaction; true when it was new.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn queue_picture_text(
    db: &mut PgConnection,
    inbox: Uuid,
    (message, media): (&str, &[&str]),
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let mut task = NewTask::new(
        PICTURE_TEXT_KIND,
        picture_payload(inbox, message, media),
        at,
    );
    task.dedupe_key = Some(format!("{PICTURE_TEXT_KIND}:{inbox}"));
    enqueue(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| IntakeError::Database)
}

/// The payload's fields; `None` for a bad payload or no media.
fn parse(payload: &Value) -> Option<Picture> {
    let inbox = payload["inbox"].as_str()?.parse::<Uuid>().ok()?;
    let message = payload["message"].as_str()?.to_owned();
    let media: Vec<String> = payload["media"]
        .as_array()?
        .iter()
        .filter_map(|m| m.as_str().map(str::to_owned))
        .take(MAX_PICTURES)
        .collect();
    (!media.is_empty()).then_some(Picture {
        inbox,
        message,
        media,
    })
}

/// What a picture text's request allows now.
enum Hold {
    /// No open request, or held past [`HOLD_FOR`]: keep nothing, delete at the provider.
    Discard,
    /// Her open request has no job yet: look again later.
    Wait,
    /// Take the media for the request and its job.
    Take(Uuid, Uuid),
}

/// INT-044, CON-021, TXT-034: the hold of this exact picture-text request, never borrowing
/// another request's SMS consent; it takes the request's active job (D-6605), so a second job's
/// pictures land on that job.
async fn hold(db: &mut PgConnection, inbox: Uuid, now: Timestamp) -> Result<Hold, IntakeError> {
    let Some((conversation, sent)) = picture_request(db, inbox).await? else {
        return Ok(Hold::Discard);
    };
    if !may_text_request(db, conversation).await? {
        return Ok(Hold::Discard);
    }
    let Some(row) = models::conversation(db, conversation).await? else {
        return Ok(Hold::Discard);
    };
    Ok(match row.job_id {
        _ if row.closed_at.is_some() => Hold::Discard,
        Some(first) => Hold::Take(conversation, photo_job_of(db, conversation, first).await?),
        None if now >= sent + HOLD_FOR => Hold::Discard,
        None => Hold::Wait,
    })
}

/// INT-044, PRIV-014, PRIV-025, SEC-041 (T675, D-4360): the `intake.picture_text` handler at
/// `now`, as the module comment says.
///
/// # Errors
///
/// A fixed [`HandlerError`] on a bad payload, a database error, a store error or a failed fetch
/// before the last attempt, so the task retries.
pub async fn run_picture_text_at<P: PictureSource + Send + Sync>(
    pool: PgPool,
    keys: Arc<PictureKeys<P>>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let picture = parse(&task.payload).ok_or(HandlerError(BAD_PAYLOAD))?;
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let held = hold(&mut db, picture.inbox, now).await;
    match held.map_err(|_| HandlerError(FAILED))? {
        Hold::Discard => {
            drop(db);
            discard_from(&pool, &keys.source, &picture, 0, now).await
        }
        Hold::Wait => {
            let due = now + HOLD_EVERY;
            let mut next = NewTask::new(PICTURE_TEXT_KIND, task.payload.clone(), due);
            next.dedupe_key = Some(format!("{PICTURE_TEXT_KIND}:{}:{}", picture.inbox, task.id));
            let queued = enqueue(&mut db, &next).await;
            queued.map(|_| ()).map_err(|_| HandlerError(FAILED))
        }
        Hold::Take(conversation, job) => {
            let last = task.attempts >= DEFAULT_MAX_ATTEMPTS;
            let ids = (conversation, job);
            let consent = models::consent_records(&mut db, conversation)
                .await
                .map_err(|_| HandlerError(FAILED))?;
            drop(db);
            let binding = Binding {
                picture: &picture,
                ids,
                consent,
            };
            let Some(steps) = take_all(&pool, &keys, &binding, (last, now)).await? else {
                return Ok(());
            };
            let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
            drive(&mut db, &keys.secret, &binding, &steps, now)
                .await
                .map_err(|_| HandlerError(FAILED))
        }
    }
}

/// The exact request and its consent/channel history, captured before the fetch.
struct Binding<'a> {
    picture: &'a Picture,
    ids: (Uuid, Uuid),
    consent: Vec<models::ConsentRecordRow>,
}

/// INT-044, CON-021: lock in the same homeowner/request order as the close path, then
/// re-read the original inbox binding, job and strict SMS consent. No carrier fetch here.
async fn lock_current(
    db: &mut PgConnection,
    binding: &Binding<'_>,
    now: Timestamp,
    legacy: bool,
) -> Result<bool, IntakeError> {
    let (conversation, job) = binding.ids;
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Ok(false);
    };
    models::lock_homeowner(db, homeowner).await?;
    if !models::lock_conversation(db, conversation).await? {
        return Ok(false);
    }
    let current = hold(db, binding.picture.inbox, now).await?;
    if !matches!(current, Hold::Take(c, j) if (c, j) == (conversation, job)) {
        return Ok(false);
    }
    let inbox = askhava_messaging::api::inbox_message(db, binding.picture.inbox)
        .await
        .map_err(|_| IntakeError::Database)?;
    if !inbox.map_or(legacy, |(sid, _)| sid == binding.picture.message)
        || models::consent_records(db, conversation).await? != binding.consent
        || models::is_paused(db, job).await?
    {
        return Ok(false);
    }
    let status = match askhava_jobs::api::lock_for_quote_change(db, job).await {
        Ok(status) => status,
        Err(askhava_jobs::api::JobsError::NotFound) => return Ok(false),
        Err(_) => return Err(IntakeError::Database),
    };
    if status.is_final() {
        return Ok(false);
    }
    let Some((contact, _)) = models::recipient(db, conversation).await? else {
        return Ok(false);
    };
    let records = askhava_messaging::api::optout_records(db, contact)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(records.last().is_none_or(|record| record.start))
}

/// Each media fetched before opening the final transaction; no step is driven on invalidation.
async fn take_all<P: PictureSource>(
    db: &PgPool,
    keys: &PictureKeys<P>,
    binding: &Binding<'_>,
    (last, now): (bool, Timestamp),
) -> Result<Option<Vec<PhotoStep>>, HandlerError> {
    let fail = |_| HandlerError(FAILED);
    let mut conn = db.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let again = reasked(&mut conn, binding.ids.0).await.map_err(fail)?;
    drop(conn);
    let mut steps = Vec::new();
    for (index, media) in binding.picture.media.iter().enumerate() {
        let question = format!("{PHOTO_MEDIA}{}", media.to_lowercase());
        let tail = media_tail(&binding.picture.message, media);
        let item = (index, question.as_str(), tail.as_str());
        let Some(taken) = take_one(db, &keys.source, binding, item, (last, now)).await? else {
            return Ok(None);
        };
        steps.push(after_photo(taken, again));
    }
    Ok(Some(steps))
}

/// INT-044, PRIV-014, CON-021: recheck under the final lock, store and record the outcome in
/// one transaction, then delete at the provider. A duplicate outcome never stores again.
async fn take_one<P: PictureSource>(
    db: &PgPool,
    source: &P,
    binding: &Binding<'_>,
    (index, question, tail): (usize, &str, &str),
    at: (bool, Timestamp),
) -> Result<Option<PhotoTaken>, HandlerError> {
    let mut conn = db.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let known = known_outcome(&mut conn, binding.ids.0, question).await?;
    drop(conn);
    let code = match known {
        Some(code) => code,
        None => match fetch_and_keep(db, source, binding, (index, question, tail), at).await? {
            Some(code) => code,
            None => return Ok(None),
        },
    };
    let taken = finish_outcome(db, source, binding.ids, (question, tail, &code), at.1);
    taken.await.map(Some)
}

/// INT-044, PRIV-014, CON-021: fetches with no lock held, then under the final lock rechecks
/// the exact request and stores and records the outcome; `None` (media discarded) when stale.
async fn fetch_and_keep<P: PictureSource>(
    db: &PgPool,
    source: &P,
    binding: &Binding<'_>,
    (index, question, tail): (usize, &str, &str),
    (last, now): (bool, Timestamp),
) -> Result<Option<String>, HandlerError> {
    let fail = |_| HandlerError(FAILED);
    let (conversation, job) = binding.ids;
    let prepared = source.fetch(tail, DEFAULT_MIN_SHORT_SIDE).await;
    let legacy = matches!(&prepared, Ok(None));
    let mut tx = db.begin().await.map_err(fail)?;
    if !lock_current(&mut tx, binding, now, legacy)
        .await
        .map_err(|_| HandlerError(FAILED))?
    {
        tx.rollback().await.map_err(fail)?;
        let clean = matches!(&prepared, Ok(Some(p)) if !p.needs_delete());
        discard_from(db, source, binding.picture, index + usize::from(clean), now).await?;
        return Ok(None);
    }
    let code = match known_outcome(&mut tx, conversation, question).await? {
        Some(code) => code,
        None => {
            let (taken, prefix) =
                attach(&mut tx, source, (job, tail), prepared, (last, now)).await?;
            let code = format!("{prefix}{}", code_of(taken));
            models::insert_plain(&mut tx, conversation, (question, &code), now)
                .await
                .map_err(|_| HandlerError(FAILED))?;
            code
        }
    };
    tx.commit().await.map_err(fail)?;
    Ok(Some(code))
}

/// The existing recorded result of a media, if any.
async fn known_outcome(
    db: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<Option<String>, HandlerError> {
    let done = outcomes(db, conversation)
        .await
        .map_err(|_| HandlerError(FAILED))?;
    Ok(done
        .into_iter()
        .find(|(q, _)| q == question)
        .map(|(_, c)| c))
}

/// INT-044, PRIV-014: retain the cleanup obligation in the committed outcome until the
/// provider confirms deletion or the existing delete-only retry is durably queued.
async fn finish_outcome<P: PictureSource>(
    db: &PgPool,
    source: &P,
    (conversation, job): (Uuid, Uuid),
    (question, tail, code): (&str, &str, &str),
    now: Timestamp,
) -> Result<PhotoTaken, HandlerError> {
    let outcome = if let Some(outcome) = code.strip_prefix("delete.") {
        if source.delete(job, tail).await != MediaState::Deleted {
            discard_or_queue(db, source, tail, now).await?;
        }
        outcome
    } else if let Some(outcome) = code.strip_prefix("discard.") {
        discard_or_queue(db, source, tail, now).await?;
        outcome
    } else {
        return Ok(taken_of(code));
    };
    sqlx::query!(
        "UPDATE intake.intake_answer SET choice = $1 \
         WHERE conversation_id = $2 AND question_id = $3 AND choice = $4",
        outcome,
        conversation,
        question,
        code,
    )
    .execute(db)
    .await
    .map_err(|_| HandlerError(FAILED))?;
    Ok(taken_of(outcome))
}

/// Retry fetch/store errors; on the final attempt discard without attachment.
async fn attach<P: PictureSource>(
    db: &mut PgConnection,
    source: &P,
    (job, tail): (Uuid, &str),
    prepared: Result<Option<PreparedPicture>, PhotoError>,
    (last, now): (bool, Timestamp),
) -> Result<(PhotoTaken, &'static str), HandlerError> {
    let fail = |_| HandlerError(FAILED);
    let ready = prepared
        .ok()
        .filter(|p| p.as_ref().is_none_or(|p| !p.retry_fetch()));
    if let Some(prepared) = ready {
        let mut tx = db.begin().await.map_err(fail)?;
        if let Ok(result) = keep(&mut tx, source, (job, tail), prepared, now).await {
            tx.commit().await.map_err(fail)?;
            return Ok(result);
        }
        tx.rollback().await.map_err(fail)?;
    }
    if last {
        Ok((PhotoTaken::Refused, "discard."))
    } else {
        Err(HandlerError(FAILED))
    }
}

/// INT-044, PRIV-014: stores a prepared picture (prefix `delete.`: provider copy still owed), or
/// classifies through the legacy [`PictureSource::take`] (prefix `discard.`); a legacy refusal
/// that left provider media errs so the task retries.
async fn keep<P: PictureSource>(
    db: &mut PgConnection,
    source: &P,
    (job, tail): (Uuid, &str),
    prepared: Option<PreparedPicture>,
    now: Timestamp,
) -> Result<(PhotoTaken, &'static str), PhotoError> {
    let Some(prepared) = prepared else {
        let at = (DEFAULT_MIN_SHORT_SIDE, now);
        let PictureText { taken, media } = source.take(db, job, tail, at).await?;
        let pending = media == MediaState::DeletePending;
        if pending && matches!(taken, PhotoTaken::Refused) {
            return Err(PhotoError::NotAPhoto);
        }
        return Ok((taken, if pending { "discard." } else { "" }));
    };
    let prefix = if prepared.needs_delete() {
        "delete."
    } else {
        ""
    };
    let taken = source.store(db, job, prepared, now).await?;
    Ok((taken, prefix))
}

/// PRIV-014: attempt every remaining provider delete even if an earlier
/// attachment could neither be deleted nor queued. Preserve the first error
/// for the parent task, including on its final attempt.
async fn discard_from<P: PictureSource>(
    db: &PgPool,
    source: &P,
    picture: &Picture,
    start: usize,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut result = Ok(());
    for media in &picture.media[start..] {
        let tail = media_tail(&picture.message, media);
        let deleted = discard_or_queue(db, source, &tail, now).await;
        result = result.and(deleted);
    }
    result
}

/// INT-044, PRIV-014 (T783, D-5550, D-5646): deletes media `tail` at the provider through
/// [`PictureSource::discard`]; when it answers false, queues its [`PICTURE_DELETE_KIND`] task, due
/// at `now` and deduped on the media SID.
async fn discard_or_queue<P: PictureSource>(
    db: &PgPool,
    source: &P,
    tail: &str,
    now: Timestamp,
) -> Result<(), HandlerError> {
    if source.discard(tail).await {
        return Ok(());
    }
    let media = tail.rsplit('/').next().unwrap_or(tail);
    let mut task = NewTask::new(PICTURE_DELETE_KIND, json!({ "media": tail }), now);
    task.dedupe_key = Some(format!("{PICTURE_DELETE_KIND}:{media}"));
    let mut conn = db.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let queued = enqueue(&mut conn, &task).await;
    queued.map(|_| ()).map_err(|_| HandlerError(FAILED))
}

/// INT-044, PRIV-014 (T783, D-5081, D-5550): the [`PICTURE_DELETE_KIND`] handler: deletes the
/// payload's media tail at the provider through [`PictureSource::discard`].
///
/// # Errors
///
/// A fixed [`HandlerError`] on a bad payload or whenever `discard` answers false, so `core`'s
/// queue retries it with backoff and dead-letters it after its last attempt.
pub async fn run_picture_delete<P: PictureSource + Send + Sync>(
    keys: Arc<PictureKeys<P>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    let tail = task.payload["media"]
        .as_str()
        .ok_or(HandlerError(BAD_PAYLOAD))?;
    if keys.source.discard(tail).await {
        Ok(())
    } else {
        Err(HandlerError(NOT_DELETED))
    }
}

/// The `photo_media.<SID>` rows of `conversation`, as (question, outcome).
async fn outcomes(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<(String, String)>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT question_id, choice AS "choice!" FROM intake.intake_answer
           WHERE conversation_id = $1 AND starts_with(question_id, $2) AND choice IS NOT NULL"#,
        conversation,
        PHOTO_MEDIA
    )
    .fetch_all(db)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| (r.question_id, r.choice))
        .collect())
}

/// A `photo_media` outcome code.
fn code_of(taken: PhotoTaken) -> String {
    match taken {
        PhotoTaken::Stored(id) => format!("stored.{}", id.simple()),
        PhotoTaken::ReAsk => "reask".to_owned(),
        PhotoTaken::Heic => "heic".to_owned(),
        PhotoTaken::Refused | PhotoTaken::TooManyPixels => "off".to_owned(),
    }
}

/// The outcome a `photo_media` code records.
fn taken_of(code: &str) -> PhotoTaken {
    match code {
        "reask" => PhotoTaken::ReAsk,
        "heic" => PhotoTaken::Heic,
        _ => code
            .strip_prefix("stored.")
            .and_then(|id| Uuid::parse_str(id).ok())
            .map_or(PhotoTaken::Refused, PhotoTaken::Stored),
    }
}

/// The trade of the request's `job` (its `job.<trade>.<property>` link row).
pub(crate) async fn job_trade(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
) -> Result<Option<String>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT split_part(question_id, '.', 2) AS "trade!" FROM intake.intake_answer
           WHERE conversation_id = $1 AND question_id LIKE 'job.%' AND choice = $2
           ORDER BY answered_at, id LIMIT 1"#,
        conversation,
        job.simple().to_string()
    )
    .fetch_optional(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// INT-044, CON-009, CON-021: under the homeowner then request lock, revalidate the exact
/// picture-text request and job, including its own SMS consent, before driving its photo step.
async fn drive(
    db: &mut PgConnection,
    secret: &SecretString,
    binding: &Binding<'_>,
    steps: &[PhotoStep],
    now: Timestamp,
) -> Result<(), IntakeError> {
    let (conversation, job) = binding.ids;
    let picture = binding.picture;
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if !lock_current(&mut tx, binding, now, false).await? {
        return Ok(());
    }
    let to = models::recipient(&mut tx, conversation).await?;
    let trade = job_trade(&mut tx, (conversation, job)).await?;
    let (Some((contact, _)), Some(trade)) = (to, trade) else {
        return Ok(());
    };
    let spanish = spanish_switch(&mut tx).await;
    let spanish_on = spanish.map_err(|_| IntakeError::Database)?.is_on();
    let msg = TextIn {
        inbox_id: picture.inbox,
        contact,
        inbound: Inbound {
            words: "",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: now,
    };
    let about = PhotoJob {
        trade: &trade,
        job,
        spanish_on,
    };
    picture_step(&mut tx, secret, (&msg, conversation), about, steps).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)
}
