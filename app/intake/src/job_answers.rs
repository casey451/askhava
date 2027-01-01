//! Reads a job's trade-question answers for the business's job page.
//!
//! It returns codes in the question set's order, and the server turns them into words. The
//! homeowner's name, address and on-site contact are asked elsewhere, so they can't come back from
//! here.
//! Requirements: CARD-023, INT-041, PICK-022, PRIV-001.

use std::collections::{BTreeMap, HashMap};

use laftly_catalog::api::{QuestionSet, question_bank};
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::bank_answers::bank_answers_of;
use crate::conversation::{ADDRESS_CONTACT, NAME_ADDRESS_ASKED};
use crate::models::IntakeError;

/// The step-11 contact questions (INT-041), never returned whatever a row holds (PRIV-001).
const CONTACT: [&str; 2] = [ADDRESS_CONTACT, NAME_ADDRESS_ASKED];

/// One intake answer of a job (CARD-023).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobAnswer {
    /// The question bank's question ID, e.g. `fixture` or `details`.
    pub question: String,
    /// The stored code: the option number, `not_sure` or `text` (her words are never stored).
    pub value: String,
}

/// CARD-023, PRIV-001, PICK-022: the latest answer to each trade question of `job`, in
/// question-bank order, from the request that opened it, open or closed; none for a job no
/// request opened. No contact question is ever returned.
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Catalog`].
pub async fn job_answers(db: &mut PgConnection, job: Uuid) -> Result<Vec<JobAnswer>, IntakeError> {
    let mut answers = job_answers_of(db, &[job]).await?;
    Ok(answers.remove(&job).unwrap_or_default())
}

/// CARD-023, PRIV-001, PRIV-031: [`job_answers`] of each of `jobs`, by job, read in the same
/// few statements for any number of them; a job no request opened is absent.
///
/// # Errors
///
/// As [`job_answers`].
pub async fn job_answers_of(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<HashMap<Uuid, Vec<JobAnswer>>, IntakeError> {
    let asked = requests_of(db, jobs).await?;
    if asked.is_empty() {
        return Ok(HashMap::new());
    }
    let stored = bank_answers_of(db, &asked).await?;
    let bank = question_bank().map_err(|_| IntakeError::Catalog)?;
    let answers = asked.into_iter().zip(stored).map(|((_, job), stored)| {
        let latest: BTreeMap<String, String> = stored
            .into_iter()
            .filter(|(id, _)| !CONTACT.contains(&id.as_str()))
            .collect();
        let set = best_set(bank.sets.values(), &latest);
        (job, set.map_or_else(Vec::new, |set| in_order(set, &latest)))
    });
    Ok(answers.collect())
}

/// The request that opened each of `jobs`, with the job: its `intake.request_job` row, else the
/// request whose first job it is.
async fn requests_of(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (r.job) r.job AS "job!", r.id AS "id!"
           FROM (SELECT job_id AS job, conversation_id AS id FROM intake.request_job
                 WHERE job_id = ANY($1)
                 UNION SELECT job_id, id FROM intake.conversation WHERE job_id = ANY($1)) r
           ORDER BY r.job, r.id"#,
        jobs
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(rows.into_iter().map(|r| (r.id, r.job)).collect())
}

/// The question set that holds the most of the answered question IDs (the job's set; the first
/// by category code on a tie), or `None` when nothing was answered.
fn best_set<'a>(
    sets: impl Iterator<Item = &'a QuestionSet>,
    latest: &BTreeMap<String, String>,
) -> Option<&'a QuestionSet> {
    let held = |set: &QuestionSet| {
        set.questions
            .iter()
            .filter(|q| latest.contains_key(&q.id))
            .count()
    };
    let mut best: Option<(&QuestionSet, usize)> = None;
    for set in sets {
        let count = held(set);
        if count > 0 && best.is_none_or(|(_, top)| count > top) {
            best = Some((set, count));
        }
    }
    best.map(|(set, _)| set)
}

/// The answers to `set`'s questions in the set's order.
fn in_order(set: &QuestionSet, latest: &BTreeMap<String, String>) -> Vec<JobAnswer> {
    set.questions
        .iter()
        .filter_map(|q| {
            latest.get(&q.id).map(|value| JobAnswer {
                question: q.id.clone(),
                value: value.clone(),
            })
        })
        .collect()
}

/// INT-041. The active preview for a job's quote link. An edit or approval
/// retires the shown state. Never return an older revision or another job.
///
/// # Errors
/// Reading the request or stored card failed.
pub async fn pending_card(db: &mut PgConnection, job: Uuid) -> Result<Option<String>, IntakeError> {
    use crate::{models, summary_step};
    let Some((request, _)) = models::request_of_job(db, job).await? else {
        return Ok(None);
    };
    let state = models::latest_answer(db, request, &summary_step::question(job)).await?;
    let Some(digest) = state.as_deref().and_then(summary_step::shown_digest) else {
        return Ok(None);
    };
    let row = laftly_quotes::api::stored_card(db, job, digest)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(row
        .filter(|r| r.request == request && !r.facts.emergency)
        .map(|r| r.card.text().to_owned()))
}

/// CARD-007, INT-039. Rebuild the same run as the question step, including
/// keyword skips. Only catalog choices and the fixed unsure answer are printable.
pub(crate) async fn card_fields(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    category: &str,
) -> Result<Vec<(String, String)>, IntakeError> {
    use crate::bank_answers::job_bank_answers;
    use crate::order::{bank_words, replay};
    use crate::question_bank::{BankRun, BankSettings};
    use laftly_ai::api::WriteSources;
    use laftly_messaging::api::Language;

    let bank = question_bank().map_err(|_| IntakeError::Catalog)?;
    let Some(set) = bank.sets.get(category) else {
        return Ok(Vec::new());
    };
    let stored = job_bank_answers(db, ids).await?;
    if stored.is_empty() {
        return Ok(Vec::new());
    }
    let spanish = crate::service::request_language(db, ids.0).await? == Language::Es;
    let mut run = BankRun::new(set, spanish, false, BankSettings::default());
    let (words, scrubbed) = bank_words(db, ids.1).await?;
    let sources = WriteSources {
        words: &scrubbed,
        answers: &[],
        photo_notes: &[],
        business_names: &[],
    };
    let _ = replay(&mut run, &stored, (&words, &sources));
    Ok(run.card_answers())
}
