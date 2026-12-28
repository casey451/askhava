//! Clears a homeowner's contact details and intake answers when their keeping time is over.
//!
//! Contact details go 180 days after a job closes, answers after 3 years. The contact belongs to
//! the person, not the job, so another live request or a hold on any of their jobs keeps it.
//! Keep the lock order: retention lock, homeowner row, vault row. Eligibility is read only under
//! the first two, so a hold placed meanwhile is never missed. Consent records are never deleted
//! here.
//! Requirements: CON-022, PRIV-007, PRIV-008, PRIV-010.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::COMPLAINT_HOLD_KIND;
use laftly_core::api::database_failure;
use laftly_core::api::{
    Claimed, HandlerError, NewTask, TaskError, enqueue, enqueue_all, unfinished,
    unfinished_complaint_hold,
};
use laftly_jobs::api::PURGE_DUE_KIND;
use laftly_privacy::api::{
    PURGE_KIND, PurgeStage, RECHECK_KIND, any_held, lock_retention_for_purge, purge_contact,
    purge_target,
};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};

use crate::models::lock_homeowner;

/// The contact purge of a request that never got a job: payload `{"conversation"}` (PRIV-007).
pub const REQUEST_PURGE_KIND: &str = "intake.request_purge";
const DB_FAILED: HandlerError = HandlerError("intake purge database call failed");
// Same three-year maximum as jobs' text stage, including a leap day.
const TEXT_AGE: SignedDuration = SignedDuration::from_hours(1096 * 24);
const DAILY: SignedDuration = SignedDuration::from_hours(24);
const CONTACT_DAYS: SignedDuration = SignedDuration::from_hours(180 * 24);
/// PRIV-007: how long a contact purge kept back by an unfinished hold-producing task waits
/// before it runs again.
const WAIT_AGAIN: SignedDuration = SignedDuration::from_hours(1);

/// How many ended requests the daily sweep reads and queues at a time.
const SWEEP_PAGE: i64 = 500;

/// What one run of the contact purge did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purged {
    /// A hold or another request still needs this contact. Revisit it daily.
    Protected,
    /// Cleared or nothing left to clear.
    Settled,
    /// Kept while a hold-producing task is unfinished: this purge must run again.
    Waiting,
}

/// A homeowner and her vault contact.
#[derive(Debug, Clone, Copy)]
struct Owner {
    homeowner: Uuid,
    contact: Uuid,
}

/// What the contact purge starts from: a job's contact stage or a jobless request.
#[derive(Debug, Clone, Copy)]
enum Target {
    Job(Uuid),
    Request(Uuid),
}

async fn owner_of(db: &mut PgConnection, target: Target) -> Result<Option<Owner>, HandlerError> {
    let (job, request) = match target {
        Target::Job(job) => (Some(job), None),
        Target::Request(request) => (None, Some(request)),
    };
    let row = sqlx::query!(
        "SELECT h.id, h.contact_id FROM intake.conversation c \
         JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE (c.job_id = $1 OR (c.id = $2 AND c.job_id IS NULL) OR EXISTS (SELECT 1 \
         FROM intake.request_job r WHERE r.conversation_id = c.id AND r.job_id = $1)) LIMIT 1",
        job,
        request,
    )
    .fetch_optional(db)
    .await
    .map_err(|_| DB_FAILED)?;
    Ok(row.map(|r| Owner {
        homeowner: r.id,
        contact: r.contact_id,
    }))
}

/// Her requests as one statement reads them under the locks.
struct Standing {
    /// PRIV-007: a request other than `job`'s is live at the cutoff.
    live: bool,
    /// Every job of hers.
    jobs: Vec<Uuid>,
}

/// PRIV-007: in one statement, whether a request of `homeowner` other than `job`'s is live at
/// `cutoff` (now less 180 days: closed after it, open with a job, or open with no job and answered
/// after it), and all of her jobs. A request's jobs are its `conversation.job_id` and its
/// `intake.request_job` rows, so a later (INT-032) job counts as hers and its request as
/// its own.
async fn standing(
    db: &mut PgConnection,
    homeowner: Uuid,
    job: Option<Uuid>,
    cutoff: Timestamp,
) -> Result<Standing, HandlerError> {
    let row = sqlx::query!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.conversation o WHERE o.homeowner_id = $1
           AND ($2::uuid IS NULL OR (o.job_id IS DISTINCT FROM $2 AND NOT EXISTS (SELECT 1
             FROM intake.request_job r WHERE r.conversation_id = o.id AND r.job_id = $2)))
           AND (o.closed_at > $3 OR (o.closed_at IS NULL AND (o.job_id IS NOT NULL
             OR GREATEST(o.opened_at, (SELECT max(a.answered_at) FROM intake.intake_answer a
               WHERE a.conversation_id = o.id)) > $3)))) AS "live!",
           ARRAY(SELECT c.job_id FROM intake.conversation c
             WHERE c.homeowner_id = $1 AND c.job_id IS NOT NULL
             UNION SELECT r.job_id FROM intake.request_job r
             JOIN intake.conversation c ON c.id = r.conversation_id
             WHERE c.homeowner_id = $1) AS "jobs!""#,
        homeowner,
        job,
        cutoff.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(|_| DB_FAILED)?;
    Ok(Standing {
        live: row.live,
        jobs: row.jobs,
    })
}

/// PRIV-007: true while a hold-producing task is unfinished: a complaint event
/// for any of her jobs (including this one), an event we cannot assign safely, or
/// a contact-stage purge task (where `payments`' dispute holds are placed) of any of `jobs` but
/// `own` (the task that handed this purge on has placed its own).
///
/// A hold that is still on its way counts as a hold. Call this before the locks are taken: a task
/// is marked done only after its hold has committed, so one read as finished here has a hold that
/// the locked read then sees. While one is unfinished nothing is cleared, and the purge queues
/// itself again [`WAIT_AGAIN`] later. A failed purge task or complaint hold raises one alert after
/// its last attempt; until someone clears it, a purge it keeps back repeats and keeps the contact
/// details.
async fn hold_on_its_way(
    db: &mut PgConnection,
    jobs: &[Uuid],
    own: Option<Uuid>,
) -> Result<bool, HandlerError> {
    if unfinished_complaint_hold(db, COMPLAINT_HOLD_KIND, jobs)
        .await
        .map_err(|_| DB_FAILED)?
    {
        return Ok(true);
    }
    for job in jobs.iter().filter(|job| Some(**job) != own) {
        let due = format!("{PURGE_DUE_KIND}:{job}:{}", PurgeStage::Contact.code());
        let recheck = format!("{RECHECK_KIND}:{job}:");
        for (kind, prefix) in [(PURGE_DUE_KIND, due), (RECHECK_KIND, recheck)] {
            if unfinished(db, kind, &prefix).await.map_err(|_| DB_FAILED)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// PRIV-007. Refresh holds on the same connection as the final decision. These
/// source reads take no row locks and happen only after the retention lock.
async fn protected_jobs(
    db: &mut PgConnection,
    jobs: &[Uuid],
    now: Timestamp,
) -> Result<bool, HandlerError> {
    use laftly_privacy::api::{HoldSource, place_hold, release_hold};
    for &job in jobs {
        for (id, open) in laftly_businesses::api::retention_sources(db, job, now).await? {
            if open {
                place_hold(db, HoldSource::Complaint, id, job, now).await
            } else {
                release_hold(db, HoldSource::Complaint, id, job, now).await
            }
            .map_err(|_| DB_FAILED)?;
        }
    }
    any_held(db, jobs).await.map_err(|_| DB_FAILED)
}

/// PRIV-007: with (1) and (2) held, whether `owner`'s contact may go: no other request of
/// hers live at `now` less 180 days and no job of hers held.
async fn free_under_locks(
    db: &mut PgConnection,
    owner: Owner,
    job: Option<Uuid>,
    now: Timestamp,
) -> Result<bool, HandlerError> {
    let seen = standing(db, owner.homeowner, job, now - CONTACT_DAYS).await?;
    if seen.live || protected_jobs(db, &seen.jobs, now).await? {
        return Ok(false);
    }
    // A sibling in this same conversation may still be open, without a purge task.
    // Check each job's own deadline, including the legacy first-job link.
    let jobs = laftly_jobs::api::current_all(db, &seen.jobs)
        .await
        .map_err(|_| DB_FAILED)?;
    Ok(jobs
        .iter()
        .all(|(_, j)| j.status.is_final() && j.status_at <= now - CONTACT_DAYS))
}

/// PRIV-007: before any lock, whether a hold-producing task for `target`'s homeowner is
/// unfinished (her jobs as one unlocked statement reads them; a job added later is on a live
/// request, which the locked read sees).
async fn waiting_for_hold(
    db: &mut PgConnection,
    target: Target,
    now: Timestamp,
) -> Result<bool, HandlerError> {
    let Some(owner) = owner_of(db, target).await? else {
        return Ok(false);
    };
    let seen = standing(db, owner.homeowner, own_job(target), now - CONTACT_DAYS).await?;
    hold_on_its_way(db, &seen.jobs, own_job(target)).await
}

fn own_job(target: Target) -> Option<Uuid> {
    match target {
        Target::Job(job) => Some(job),
        Target::Request(_) => None,
    }
}

/// PRIV-007: the contact purge of `target` at `now`. With a hold-producing task
/// unfinished it changes nothing and returns [`Purged::Waiting`]; otherwise it decides and clears
/// in one transaction under the retention lock order. Safe to run twice and to run beside request
/// writers and hold events.
async fn purge_owner_contact(
    db: &mut PgConnection,
    target: Target,
    now: Timestamp,
) -> Result<Purged, HandlerError> {
    if waiting_for_hold(db, target, now).await? {
        return Ok(Purged::Waiting);
    }
    let mut tx = db.begin().await.map_err(|_| DB_FAILED)?;
    lock_retention_for_purge(&mut tx)
        .await
        .map_err(|_| DB_FAILED)?;
    let Some(owner) = owner_of(&mut tx, target).await? else {
        return Ok(Purged::Settled);
    };
    lock_homeowner(&mut tx, owner.homeowner)
        .await
        .map_err(|_| DB_FAILED)?;
    if !free_under_locks(&mut tx, owner, own_job(target), now).await? {
        tx.commit().await.map_err(|_| DB_FAILED)?;
        return Ok(Purged::Protected);
    }
    purge_contact(&mut tx, owner.contact)
        .await
        .map_err(|_| HandlerError("intake contact purge failed"))?;
    tx.commit().await.map_err(|_| DB_FAILED)?;
    Ok(Purged::Settled)
}

/// PRIV-007: runs the contact purge of `target` for `task`; when it is
/// [`Purged::Waiting`], queues `kind` with the same payload [`WAIT_AGAIN`] from `now`, keyed by
/// the target and `task`'s row ID (so a second run of the same task queues nothing more, and each
/// queued run queues its own next one). Protected contacts get a daily successor.
async fn purge_or_wait(
    db: &mut PgConnection,
    (kind, task): (&'static str, &Claimed),
    target: Target,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let wait = match purge_owner_contact(db, target, now).await? {
        Purged::Settled => return Ok(()),
        Purged::Protected => DAILY,
        Purged::Waiting => WAIT_AGAIN,
    };
    let (Target::Job(id) | Target::Request(id)) = target;
    let at = now + wait;
    let mut again = NewTask::new(kind, task.payload.clone(), at);
    again.dedupe_key = Some(format!("{kind}:{id}:after:{}", task.id));
    enqueue(db, &again).await.map(|_| ()).map_err(|_| DB_FAILED)
}

/// PRIV-008: deletes the intake answers `job` owns; returns how many went. For the first
/// job of a request (`conversation.job_id`) that is every answer of the request, its later jobs'
/// included; for a later job (`intake.request_job` only) its own `bank.<job, 32 hex>.` rows, so
/// the first job's answers stay until its own purge.
///
/// # Errors
/// [`DB_FAILED`] on a database failure.
pub async fn purge_answers(db: &mut PgConnection, job: Uuid) -> Result<u64, HandlerError> {
    let gone = sqlx::query!(
        "DELETE FROM intake.intake_answer a WHERE a.conversation_id IN \
         (SELECT id FROM intake.conversation WHERE job_id = $1) \
         OR (starts_with(a.question_id, $2) AND a.conversation_id IN \
         (SELECT conversation_id FROM intake.request_job WHERE job_id = $1))",
        job,
        format!("bank.{}.", job.simple()),
    )
    .execute(db)
    .await
    .map_err(|_| DB_FAILED)?;
    Ok(gone.rows_affected())
}

/// PRIV-011, PRIV-031, FEE-013: the jobs opened by requests (open or closed) of
/// the homeowner whose vault contact is `contact`: each request's `conversation.job_id` and its
/// `intake.request_job` rows, so a delete in her portal clears only her own jobs' photos
/// and the Confirm page's same-customer check sees an INT-032 ALSO-reply job after its request
/// closed.
///
/// # Errors
///
/// [`IntakeError::Database`](crate::models::IntakeError::Database).
pub async fn jobs_of_contact(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<Uuid>, crate::models::IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT j.job AS "job!" FROM intake.homeowner h
           JOIN intake.conversation c ON c.homeowner_id = h.id
           CROSS JOIN LATERAL (SELECT c.job_id AS job UNION SELECT r.job_id FROM intake.request_job r
             WHERE r.conversation_id = c.id) j
           WHERE h.contact_id = $1 AND j.job IS NOT NULL"#,
        contact,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(crate::models::IntakeError::Database))
}

/// The [`PURGE_KIND`](laftly_privacy::api::PURGE_KIND) handler at the wall clock: [`run_purge_at`].
///
/// # Errors
/// As [`run_purge_at`].
pub async fn run_purge(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    run_purge_at(pool, task, Timestamp::now()).await
}

/// PRIV-007, PRIV-008: the [`PURGE_KIND`](laftly_privacy::api::PURGE_KIND) handler at
/// `now` (the worker's clock); safe to run twice.
///
/// # Errors
/// A fixed [`HandlerError`] for a bad payload or a database or vault failure.
pub async fn run_purge_at(pool: PgPool, task: Claimed, now: Timestamp) -> Result<(), HandlerError> {
    let (job, stage) = purge_target(&task)?;
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    match stage {
        PurgeStage::Photos => Ok(()),
        PurgeStage::Text => purge_answers(&mut conn, job).await.map(|_| ()),
        PurgeStage::Contact => {
            purge_or_wait(&mut conn, (PURGE_KIND, &task), Target::Job(job), now).await
        }
    }
}

/// PRIV-007: queues [`REQUEST_PURGE_KIND`] for every request with no job that has ended
/// (closed, or open with its last answer at or before `now` less 180 days), due 180 days after it
/// ended; the dedupe key is the request and its end, so a request that ends again is queued again.
/// Returns how many tasks were new. It reads and queues [`SWEEP_PAGE`] requests at a time, by ID, each
/// page stored before the next is read, so a run that stops part way keeps what it queued and the
/// next one queues the rest.
///
/// # Errors
/// [`TaskError::Db`].
pub async fn sweep_requests(db: &mut PgConnection, now: Timestamp) -> Result<u64, TaskError> {
    let (mut queued, mut last) = (0, Uuid::nil());
    loop {
        let tasks = ended_after(db, last, now).await?;
        let Some((id, _)) = tasks.last() else {
            return Ok(queued);
        };
        last = *id;
        let tasks: Vec<NewTask> = tasks.into_iter().map(|(_, task)| task).collect();
        queued += enqueue_all(db, &tasks).await?;
    }
}

/// The next [`SWEEP_PAGE`] requests [`sweep_requests`] queues after request `last`, by ID, each with
/// its contact task and, when due, a separate text task.
async fn ended_after(
    db: &mut PgConnection,
    last: Uuid,
    now: Timestamp,
) -> Result<Vec<(Uuid, NewTask)>, TaskError> {
    let rows = sqlx::query!(
        r#"SELECT id, COALESCE(closed_at, ended) AS "ended!: jiff_sqlx::Timestamp",
             ended AS "text_end!: jiff_sqlx::Timestamp" FROM (SELECT c.id, c.closed_at,
             GREATEST(c.closed_at, c.opened_at, (SELECT max(a.answered_at)
               FROM intake.intake_answer a WHERE a.conversation_id = c.id)) AS ended
           FROM intake.conversation c WHERE c.job_id IS NULL AND c.id > $2) r
           WHERE closed_at IS NOT NULL OR ended <= $1 ORDER BY id LIMIT $3"#,
        (now - CONTACT_DAYS).to_sqlx() as _,
        last,
        SWEEP_PAGE,
    )
    .fetch_all(db)
    .await
    .map_err(|_| TaskError::Db)?;
    let task = |id: Uuid, ended: Timestamp| {
        let payload = json!({ "conversation": id });
        let mut task = NewTask::new(REQUEST_PURGE_KIND, payload, ended + CONTACT_DAYS);
        let key = format!("{REQUEST_PURGE_KIND}:{id}:{}", ended.as_second());
        task.dedupe_key = Some(key);
        (id, task)
    };
    let mut tasks = Vec::new();
    for row in rows {
        let ended = row.ended.to_jiff();
        tasks.push(task(row.id, ended));
        // Include old requests whose contact task completed years ago.
        let text_end = row.text_end.to_jiff();
        if text_end <= now - TEXT_AGE {
            let id = row.id;
            let payload = json!({"conversation": id, "stage": "text"});
            let mut text = NewTask::new(REQUEST_PURGE_KIND, payload, now);
            text.dedupe_key = Some(format!(
                "{REQUEST_PURGE_KIND}:{id}:text:{}",
                text_end.as_second()
            ));
            tasks.push((id, text));
        }
    }
    Ok(tasks)
}

/// The composition's step on `jobs`' daily sweep: [`run_request_sweep_at`] at the wall clock.
///
/// # Errors
/// As [`run_request_sweep_at`].
pub async fn run_request_sweep(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    run_request_sweep_at(pool, task, Timestamp::now()).await
}

/// PRIV-007: [`sweep_requests`] at `now` (the worker's clock).
///
/// # Errors
/// A fixed [`HandlerError`] when the database call fails.
pub async fn run_request_sweep_at(
    pool: PgPool,
    _task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    sweep_requests(&mut conn, now)
        .await
        .map(|_| ())
        .map_err(|_| DB_FAILED)
}

/// The [`REQUEST_PURGE_KIND`] handler (PRIV-007): clears the contact of a request that still has
/// no job once no other request of the homeowner is live and none of her jobs is held; safe to run
/// twice.
///
/// # Errors
/// As [`run_request_purge_at`].
pub async fn run_request_purge(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    run_request_purge_at(pool, task, Timestamp::now()).await
}

/// PRIV-007: [`run_request_purge`] at `now` (the worker's clock).
///
/// # Errors
/// A fixed [`HandlerError`] for a bad payload or a database or vault failure.
pub async fn run_request_purge_at(
    pool: PgPool,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    if task.payload["stage"].as_str() == Some("explicit") {
        return recheck_delete(&pool, task, now).await;
    }
    let conversation = task.payload["conversation"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(HandlerError("request purge payload is not a request"))?;
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    let target = Target::Request(conversation);
    if task.payload["stage"].as_str() == Some("text") {
        return purge_request_text(&mut conn, conversation, now).await;
    }
    let kind = (REQUEST_PURGE_KIND, &task);
    purge_or_wait(&mut conn, kind, target, now).await
}

/// PRIV-008. A short opener is filed under its request ID until a job is opened.
/// Recheck both job links and activity under the writer lock before removing text.
/// Never delete a later job's answers or the request's consent evidence.
async fn purge_request_text(
    db: &mut PgConnection,
    request: Uuid,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut tx = db.begin().await.map_err(|_| DB_FAILED)?;
    let Some(owner) = owner_of(&mut tx, Target::Request(request)).await? else {
        return Ok(());
    };
    lock_homeowner(&mut tx, owner.homeowner)
        .await
        .map_err(|_| DB_FAILED)?;
    let due = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.conversation c
           WHERE c.id = $1 AND c.job_id IS NULL
             AND NOT EXISTS (SELECT 1 FROM intake.request_job r WHERE r.conversation_id = c.id)
             AND GREATEST(c.closed_at, c.opened_at, (SELECT max(a.answered_at)
               FROM intake.intake_answer a WHERE a.conversation_id = c.id)) <= $2) AS "due!""#,
        request,
        (now - TEXT_AGE).to_sqlx() as _,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| DB_FAILED)?;
    if !due {
        return Ok(());
    }
    laftly_quotes::api::purge_job_text(&mut tx, request)
        .await
        .map_err(|_| DB_FAILED)?;
    sqlx::query!(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1",
        request
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| DB_FAILED)?;
    tx.commit().await.map_err(|_| DB_FAILED)
}

/// IDs only. A hold can outlive a later request, so never repeat a broad delete.
#[derive(serde::Serialize, serde::Deserialize)]
struct DeleteRows {
    homeowner: Uuid,
    jobs: Vec<Uuid>,
    answers: Vec<Uuid>,
    properties: Vec<Uuid>,
}

/// PRIV-011, PRIV-031. Inside the authenticated delete transaction, with the
/// retention key and homeowner row locked, remove the homeowner's answers and
/// properties. A request's jobs protect its answers together. Property rows
/// belong to the homeowner as a whole, so any held job protects them.
/// Consent, opt-outs, emergency records and ID-only evidence stay untouched.
///
/// # Errors
/// A fixed handler error if any read, deletion or durable recheck fails.
pub async fn delete_intake_rows(
    db: &mut PgConnection,
    homeowner: Uuid,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let requests = sqlx::query!(
        r#"SELECT ARRAY(SELECT a.id FROM intake.intake_answer a WHERE a.conversation_id = c.id) AS "answers!",
           ARRAY(SELECT c.job_id WHERE c.job_id IS NOT NULL UNION
                 SELECT r.job_id FROM intake.request_job r WHERE r.conversation_id = c.id) AS "jobs!"
           FROM intake.conversation c WHERE c.homeowner_id = $1"#,
        homeowner
    ).fetch_all(&mut *db).await.map_err(|_| DB_FAILED)?;
    let mut jobs = Vec::new();
    for request in requests {
        jobs.extend_from_slice(&request.jobs);
        if !request.answers.is_empty() {
            let rows = DeleteRows {
                homeowner,
                jobs: request.jobs,
                answers: request.answers,
                properties: Vec::new(),
            };
            delete_or_defer(db, &rows, now, None).await?;
        }
    }
    let properties = sqlx::query_scalar!(
        "SELECT id FROM intake.property WHERE homeowner_id = $1",
        homeowner
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| DB_FAILED)?;
    if !properties.is_empty() {
        let rows = DeleteRows {
            homeowner,
            jobs,
            properties,
            answers: Vec::new(),
        };
        delete_or_defer(db, &rows, now, None).await?;
    }
    Ok(())
}

/// Preserve only the snapshot's row IDs across waits. Initial requests are
/// confirmed once. A repeated worker attempt has the same successor key.
async fn delete_or_defer(
    db: &mut PgConnection,
    rows: &DeleteRows,
    now: Timestamp,
    prior: Option<i64>,
) -> Result<(), HandlerError> {
    if protected_jobs(db, &rows.jobs, now).await? {
        let payload = json!({"stage": "explicit", "rows": rows});
        let mut task = NewTask::new(REQUEST_PURGE_KIND, payload, now + DAILY);
        task.dedupe_key = prior.map(|id| format!("{REQUEST_PURGE_KIND}:explicit:after:{id}"));
        enqueue(db, &task).await.map_err(|_| DB_FAILED)?;
        return Ok(());
    }
    sqlx::query!(
        "DELETE FROM intake.intake_answer a WHERE a.id = ANY($1) AND EXISTS
         (SELECT 1 FROM intake.conversation c WHERE c.id = a.conversation_id AND c.homeowner_id = $2)",
        &rows.answers, rows.homeowner
    ).execute(&mut *db).await.map_err(|_| DB_FAILED)?;
    sqlx::query!(
        "DELETE FROM intake.property WHERE id = ANY($1) AND homeowner_id = $2",
        &rows.properties,
        rows.homeowner
    )
    .execute(db)
    .await
    .map_err(|_| DB_FAILED)?;
    Ok(())
}

/// Run the held part of an authorized deletion in retention order.
async fn recheck_delete(pool: &PgPool, task: Claimed, now: Timestamp) -> Result<(), HandlerError> {
    let rows: DeleteRows =
        serde_json::from_value(task.payload["rows"].clone()).map_err(|_| DB_FAILED)?;
    let mut tx = pool.begin().await.map_err(|_| DB_FAILED)?;
    lock_retention_for_purge(&mut tx)
        .await
        .map_err(|_| DB_FAILED)?;
    lock_homeowner(&mut tx, rows.homeowner)
        .await
        .map_err(|_| DB_FAILED)?;
    delete_or_defer(&mut tx, &rows, now, Some(task.id)).await?;
    tx.commit().await.map_err(|_| DB_FAILED)
}
