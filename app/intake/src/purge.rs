//! `intake`'s part of the retention purge: on `privacy`'s [`PURGE_KIND`] event it clears the job's
//! homeowner contact (contact stage, 180 days after close) and deletes the job's intake answers
//! (text stage, 3 years after close) (PRIV-007, PRIV-008, D-013, D-491).
//!
//! `intake` knows which homeowner a job belongs to (`intake.conversation.job_id`, and
//! `intake.request_job` for every job a request opened, D-5553), so it is the one
//! that calls `privacy::api::purge_contact`, which keeps the phone with its consent records
//! (D-079). The contact belongs to the homeowner, not the job, so it stays while another request
//! of hers is live (open, or closed less than 180 days ago; an open request with no job counts as
//! ended at its last answer) or while any of her jobs has an unreleased `privacy.retention_hold`;
//! the job or request that blocked it clears it at its own purge. A request that never got a job
//! (refused or abandoned) has no `jobs` purge task, so the daily sweep ([`sweep_requests`]) queues
//! [`REQUEST_PURGE_KIND`] 180 days after it ended (D-1799). Consent records and terms acceptances
//! are never deleted here (CON-022, PRIV-010, D-492).
//!
//! [`PURGE_KIND`]: laftly_privacy::api::PURGE_KIND
//!
//! Decide and clear are one transaction under the retention lock order (D-1839, second audit B03,
//! `docs/architecture.md` section 8): (1) the retention advisory key, exclusive
//! (`privacy::api::lock_retention_for_purge`; every hold placement and release takes it shared);
//! (2) the homeowner row (`models::lock_homeowner`, which every request-opening writer takes);
//! (3) the vault contact row (`purge_contact`'s `UPDATE`, a savepoint here). Eligibility is read
//! only after (1) and (2) are held, so a request or hold that committed first is seen and one that
//! comes later waits for the clear. No outside call is made inside the transaction.
//!
//! A hold still on its way counts as a hold (D-2152, D-2153): an unfinished (pending, running or
//! dead-lettered) contact-stage `jobs.purge_due` or `privacy.purge_recheck` task of another of her
//! jobs (the composition places `payments`' dispute holds on those tasks) or any unfinished
//! `businesses.complaint_hold` event (its key names the complaint, not the job), read through
//! `core::api::unfinished` before the locks are taken: a task's `done_at` is written only after
//! its handler's hold committed, so "finished" read first means its hold is visible to the locked
//! `any_held` read, and the `core.task` scans never run under the exclusive key. While one is
//! unfinished nothing is cleared and the purge queues itself again [`WAIT_AGAIN`] later under a
//! dedupe key naming the task that queued it, so it repeats until the task finishes and never
//! depends on another job's purge to come back. A dead-lettered purge-stage task raises its own
//! alert (`alert_if_last`); a dead-lettered complaint hold event does not yet (D-2152), so a
//! purge it keeps back repeats hourly, keeping the details, until it is cleared.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::COMPLAINT_HOLD_KIND;
use laftly_core::api::{
    Claimed, HandlerError, NewTask, TaskError, enqueue, enqueue_all, unfinished,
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
const CONTACT_DAYS: SignedDuration = SignedDuration::from_hours(180 * 24);
/// PRIV-007, D-2153: how long a contact purge kept back by an unfinished hold-producing task waits
/// before it runs again.
const WAIT_AGAIN: SignedDuration = SignedDuration::from_hours(1);

/// How many ended requests the daily sweep reads and queues at a time (D-7666).
const SWEEP_PAGE: i64 = 500;

/// What one run of the contact purge did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purged {
    /// Cleared, kept for a request or hold its own purge or re-check comes back for, or nothing
    /// left to clear: this task is finished.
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
/// `intake.request_job` rows (D-5553), so a later (INT-032) job counts as hers and its request as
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

/// PRIV-007, D-1839: true while a hold-producing task is unfinished: any complaint hold event, or
/// a contact-stage purge task (where `payments`' dispute holds are placed) of any of `jobs` but
/// `own` (the task that handed this purge on has placed its own).
async fn hold_on_its_way(
    db: &mut PgConnection,
    jobs: &[Uuid],
    own: Option<Uuid>,
) -> Result<bool, HandlerError> {
    let complaint = format!("{COMPLAINT_HOLD_KIND}:");
    if unfinished(db, COMPLAINT_HOLD_KIND, &complaint)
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

/// PRIV-007, D-1839: with (1) and (2) held, whether `owner`'s contact may go: no other request of
/// hers live at `now` less 180 days and no job of hers held.
async fn free_under_locks(
    db: &mut PgConnection,
    owner: Owner,
    job: Option<Uuid>,
    now: Timestamp,
) -> Result<bool, HandlerError> {
    let seen = standing(db, owner.homeowner, job, now - CONTACT_DAYS).await?;
    Ok(!seen.live && !any_held(db, &seen.jobs).await.map_err(|_| DB_FAILED)?)
}

/// PRIV-007, D-2153: before any lock, whether a hold-producing task for `target`'s homeowner is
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

/// PRIV-007, D-1839, D-2153: the contact purge of `target` at `now`. With a hold-producing task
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
        return Ok(Purged::Settled);
    }
    purge_contact(&mut tx, owner.contact)
        .await
        .map_err(|_| HandlerError("intake contact purge failed"))?;
    tx.commit().await.map_err(|_| DB_FAILED)?;
    Ok(Purged::Settled)
}

/// PRIV-007, D-2153: runs the contact purge of `target` for `task`; when it is
/// [`Purged::Waiting`], queues `kind` with the same payload [`WAIT_AGAIN`] from `now`, keyed by
/// the target and `task`'s row ID (so a second run of the same task queues nothing more, and each
/// queued run queues its own next one), so it runs again until the hold-producing task finished.
async fn purge_or_wait(
    db: &mut PgConnection,
    (kind, task): (&'static str, &Claimed),
    target: Target,
    now: Timestamp,
) -> Result<(), HandlerError> {
    if purge_owner_contact(db, target, now).await? == Purged::Settled {
        return Ok(());
    }
    let (Target::Job(id) | Target::Request(id)) = target;
    let at = now + WAIT_AGAIN;
    let mut again = NewTask::new(kind, task.payload.clone(), at);
    again.dedupe_key = Some(format!("{kind}:{id}:after:{}", task.id));
    enqueue(db, &again).await.map(|_| ()).map_err(|_| DB_FAILED)
}

/// PRIV-008, D-5553: deletes the intake answers `job` owns; returns how many went. For the first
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

/// PRIV-011, PRIV-031, FEE-013, D-1939, D-5553: the jobs opened by requests (open or closed) of
/// the homeowner whose vault contact is `contact`: each request's `conversation.job_id` and its
/// `intake.request_job` rows, so a delete in her portal clears only her own jobs' photos (T087)
/// and the Confirm page's same-customer check sees an INT-032 ALSO-reply job after its request
/// closed (D-3719).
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
    .map_err(|_| crate::models::IntakeError::Database)
}

/// The [`PURGE_KIND`](laftly_privacy::api::PURGE_KIND) handler at the wall clock: [`run_purge_at`].
///
/// # Errors
/// As [`run_purge_at`].
pub async fn run_purge(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    run_purge_at(pool, task, Timestamp::now()).await
}

/// PRIV-007, PRIV-008, D-2641: the [`PURGE_KIND`](laftly_privacy::api::PURGE_KIND) handler at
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

/// PRIV-007, D-1799: queues [`REQUEST_PURGE_KIND`] for every request with no job that has ended
/// (closed, or open with its last answer at or before `now` less 180 days), due 180 days after it
/// ended; the dedupe key is the request and its end, so a request that ends again is queued again.
/// Returns how many tasks were new. It reads and queues [`SWEEP_PAGE`] requests at a time, by ID, each
/// page stored before the next is read, so a run that stops part way keeps what it queued and the
/// next one queues the rest (D-7666).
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
/// its purge task.
async fn ended_after(
    db: &mut PgConnection,
    last: Uuid,
    now: Timestamp,
) -> Result<Vec<(Uuid, NewTask)>, TaskError> {
    let rows = sqlx::query!(
        r#"SELECT id, ended AS "ended!: jiff_sqlx::Timestamp" FROM (SELECT c.id, c.closed_at,
             COALESCE(c.closed_at, GREATEST(c.opened_at, (SELECT max(a.answered_at)
               FROM intake.intake_answer a WHERE a.conversation_id = c.id))) AS ended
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
    let tasks = rows.into_iter().map(|r| task(r.id, r.ended.to_jiff()));
    Ok(tasks.collect())
}

/// The composition's step on `jobs`' daily sweep: [`run_request_sweep_at`] at the wall clock.
///
/// # Errors
/// As [`run_request_sweep_at`].
pub async fn run_request_sweep(pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    run_request_sweep_at(pool, task, Timestamp::now()).await
}

/// PRIV-007, D-2641: [`sweep_requests`] at `now` (the worker's clock).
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

/// PRIV-007, D-2641: [`run_request_purge`] at `now` (the worker's clock).
///
/// # Errors
/// A fixed [`HandlerError`] for a bad payload or a database or vault failure.
pub async fn run_request_purge_at(
    pool: PgPool,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let conversation = task.payload["conversation"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(HandlerError("request purge payload is not a request"))?;
    let mut conn = pool.acquire().await.map_err(|_| DB_FAILED)?;
    let target = Target::Request(conversation);
    let kind = (REQUEST_PURGE_KIND, &task);
    purge_or_wait(&mut conn, kind, target, now).await
}
