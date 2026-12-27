//! Reads a homeowner's answer to "did they show up?" and "is it done?".
//!
//! The words of a PROBLEM are stored before the job closes and the owner is alerted. If they can't
//! be stored, the whole delivery fails and Twilio sends it again.
//! A NO on day 3 is not judged here when the contact was by email: `picks` decides the no-show,
//! since this crate may not call `calls`.
//! Requirements: FEE-035, JOB-015, JOB-016, PRIV-006, TXT-020, TXT-029.

use std::cmp::Reverse;

use jiff::Timestamp;
use laftly_businesses::api::has_safety_word;
use laftly_core::api::database_failure;
use laftly_core::api::enqueue;
use laftly_jobs::api::rules::{CheckIn, Contact};
use laftly_jobs::api::{
    Answer, Inbound, JobRow, answer_check_in, check_in_times, current_all, record_check_in_answer,
};
use laftly_ops::api::Actor;
use laftly_picks::api::{Step, UNREACHABLE_STEP_KIND, accepted_pick, contact_choice, step_task};
use laftly_privacy::api::{CommonWords, Known, NameMemory, keep_problem_words, scrub};
use laftly_quotes::api::earliest_visit;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::{self, IntakeError};
use crate::service::TextIn;

/// One of the homeowner's Connected jobs whose check-in is due, with its pick and chosen contact.
///
/// Day 14 is due once 14 days have passed since the job became Connected. Before that, day 3 is due
/// once its time has passed, which counts from the connection and from the quote's earliest visit
/// (`jobs::api::check_in_times`). When two jobs are due, the newest connection is the one answered.
struct Due {
    job: Uuid,
    check: CheckIn,
    pick: Option<Uuid>,
    contact: Contact,
}

/// JOB-015, JOB-016, FEE-035: answers `msg` as a check-in reply when it reads as an answer
/// and one of her jobs is Connected with a check-in due; the job answered, or `None` (the text
/// goes to intake as before). Runs in the caller's transaction. An email-contact day-3 NO queues
/// the `day3_no` step and, only when newly queued, records the answer (`jobs.check_in_answer`
/// row, OPS-031) in the same transaction, so a repeated NO writes nothing.
///
/// # Errors
///
/// [`IntakeError::Database`] for any failed read or write (the words' store included), so the
/// delivery rolls back; [`IntakeError::Job`] when the job is gone.
pub(crate) async fn check_in_reply(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
) -> Result<Option<Uuid>, IntakeError> {
    let Some(answer) = laftly_jobs::api::parse_answer(msg.inbound.words) else {
        return Ok(None);
    };
    let Some(due) = due_check_in(db, msg.contact, msg.received_at).await? else {
        return Ok(None);
    };
    if let (Answer::No, CheckIn::Day3, Contact::Email, Some(pick)) =
        (answer, due.check, due.contact, due.pick)
    {
        if queue_day_three_no(db, pick, msg.received_at).await? {
            let actor = Actor::Homeowner(msg.contact);
            let how = (CheckIn::Day3, Answer::No);
            let recorded = record_check_in_answer(db, due.job, how, actor).await;
            recorded.map_err(job_err)?;
        }
        return Ok(Some(due.job));
    }
    let safety = has_safety_word(msg.inbound.words);
    let inbound = Inbound {
        inbox: msg.inbox_id,
        safety,
    };
    if answer == Answer::Problem {
        return answer_problem(db, msg, &due, inbound).await;
    }
    let how = (answer, due.check, due.contact);
    let actor = Actor::Homeowner(msg.contact);
    // A job that moved on meanwhile changes nothing and raises nothing; the reply was still a
    // check-in answer, so it does not go on to intake.
    let answered = answer_check_in(db, due.job, how, inbound, (msg.received_at, actor)).await;
    drop(answered.map_err(job_err)?);
    Ok(Some(due.job))
}

/// Scrubs a PROBLEM's words again and keeps them for the job and inbox row (PRIV-006, TXT-020).
///
/// The route already scrubbed them with the homeowner's own names, so this can only remove more.
/// It runs before the job closes and the owner's alert is raised, and an error fails the whole
/// delivery, so an alert never points at words that were lost.
/// A resend starts again with nothing kept.
async fn keep_words(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
    job: Uuid,
    safety: bool,
) -> Result<(), IntakeError> {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let words = scrub(msg.inbound.words, &known, &mut NameMemory::default());
    keep_problem_words(db, msg.inbox_id, job, &words, safety)
        .await
        .map(drop)
        .map_err(|_| IntakeError::Database)
}

/// FEE-035: `day3_no` step for `pick`, due `now`, deduped per pick and answer so a
/// repeated NO queues nothing more. True when the step was newly queued (OPS-031).
async fn queue_day_three_no(
    db: &mut PgConnection,
    pick: Uuid,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let mut task = step_task(pick, Step::DayThreeNo, now);
    task.dedupe_key = Some(format!(
        "{UNREACHABLE_STEP_KIND}.{pick}.{}",
        Step::DayThreeNo.code()
    ));
    enqueue(db, &task)
        .await
        .map(|queued| queued.is_some())
        .map_err(|_| IntakeError::Database)
}

/// JOB-015: of her jobs, the Connected one with a check-in due at `now` and the latest connection.
async fn due_check_in(
    db: &mut PgConnection,
    contact: Uuid,
    now: Timestamp,
) -> Result<Option<Due>, IntakeError> {
    let jobs = her_jobs(db, contact).await?;
    let mut connected = current_all(db, &jobs).await.map_err(job_err)?;
    connected.retain(|(_, row)| row.status.takes_check_ins());
    // Latest first; two of one instant stay by ID.
    connected.sort_by_key(|(_, row)| Reverse(row.status_at));
    for (job, row) in connected {
        if let Some(due) = check_in_of(db, job, &row, now).await? {
            return Ok(Some(due));
        }
    }
    Ok(None)
}

/// JOB-015: the check-in due at `now` on Connected job `job` (`row`), with its pick (the
/// `paid` or `free` one) and her contact choice (`Call` with no pick or no stored choice).
async fn check_in_of(
    db: &mut PgConnection,
    job: Uuid,
    row: &JobRow,
    now: Timestamp,
) -> Result<Option<Due>, IntakeError> {
    let picked = accepted_pick(db, job)
        .await
        .map_err(|_| IntakeError::Database)?;
    let mut visit = None;
    let mut contact = Contact::Call;
    if let Some(p) = &picked {
        visit = earliest_visit(db, (job, p.business))
            .await
            .map_err(|_| IntakeError::Database)?;
        let choice = contact_choice(db, p.pick)
            .await
            .map_err(|_| IntakeError::Database)?;
        if choice.email_chosen() {
            contact = Contact::Email;
        }
    }
    let (day3, day14) = check_in_times(row.status_at, visit);
    let check = if day14 <= now {
        CheckIn::Day14
    } else if day3.is_some_and(|d| d <= now) {
        CheckIn::Day3
    } else {
        return Ok(None);
    };
    Ok(Some(Due {
        job,
        check,
        pick: picked.map(|p| p.pick),
        contact,
    }))
}

/// Every job any of her requests opened, open or closed (her job links and first jobs, as
/// [`models::request_jobs`] reads one request's), by ID.
async fn her_jobs(db: &mut PgConnection, contact: Uuid) -> Result<Vec<Uuid>, IntakeError> {
    let links = sqlx::query_scalar!(
        "WITH hers AS (SELECT c.id, c.job_id FROM intake.conversation c \
           JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1) \
         SELECT a.choice FROM intake.intake_answer a JOIN hers ON hers.id = a.conversation_id \
         WHERE a.question_id LIKE 'job.%' \
         UNION SELECT replace(job_id::text, '-', '') FROM hers",
        contact
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(models::linked_jobs(links))
}

/// A `jobs` error as `intake`'s: a failed statement is [`IntakeError::Database`] (the delivery
/// rolls back and Twilio resends), anything else [`IntakeError::Job`].
fn job_err(e: laftly_jobs::api::JobsError) -> IntakeError {
    if matches!(e, laftly_jobs::api::JobsError::Database) {
        IntakeError::Database
    } else {
        IntakeError::Job
    }
}

/// JOB-016, PRIV-006: store first so a failed write still fails delivery.
/// Only an applied close may retain the words. A competing move wins without
/// sending this check-in reply on to intake or undoing the inbox receipt.
async fn answer_problem(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
    due: &Due,
    inbound: Inbound,
) -> Result<Option<Uuid>, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    keep_words(&mut tx, msg, due.job, inbound.safety).await?;
    let how = (Answer::Problem, due.check, due.contact);
    let who = (msg.received_at, Actor::Homeowner(msg.contact));
    let answered = answer_check_in(&mut tx, due.job, how, inbound, who)
        .await
        .map_err(job_err)?;
    if answered.applied().is_some() {
        tx.commit().await
    } else {
        tx.rollback().await
    }
    .map_err(database_failure(IntakeError::Database))?;
    Ok(Some(due.job))
}
