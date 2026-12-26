//! The homeowner's answers about the job, shown so the business knows what it is confirming.
//!
//! Never break: typed text and contact questions are never shown.
//! Requirements: CARD-023, PICK-022, PRIV-001.

use crate::session::PortalsError;

/// The questions of the job's category with the homeowner's answers, in the question bank's own
/// wording. Typed text and contact questions are never shown (CARD-023, PICK-022, PRIV-001).
///
/// # Errors
/// Returns an error when the job, bank or intake answers cannot be read.
pub async fn bank_answer_pairs(
    db: &mut sqlx::PgConnection,
    job: sqlx::types::Uuid,
) -> Result<Vec<(String, String)>, PortalsError> {
    let Some(facts) = laftly_jobs::api::job_facts(db, job)
        .await
        .map_err(|_| PortalsError::Database)?
    else {
        return Ok(Vec::new());
    };
    let bank = laftly_catalog::api::question_bank().map_err(|_| PortalsError::Database)?;
    let Some(set) = bank.sets.get(&facts.category) else {
        return Ok(Vec::new());
    };
    let answers = laftly_intake::api::job_answers(db, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(set
        .questions
        .iter()
        .filter_map(|q| {
            let stored = answers.iter().find(|a| a.question == q.id)?;
            let wording = match stored.value.as_str() {
                "not_sure" => "Not sure",
                "text" if q.options_en.is_none() => "Typed an answer. The words aren't kept.",
                code => {
                    let index = code.parse::<usize>().ok()?.checked_sub(1)?;
                    q.options_en.as_ref()?.get(index)?.as_str()
                }
            };
            Some((
                laftly_quotes::api::final_gate(&q.en),
                laftly_quotes::api::final_gate(wording),
            ))
        })
        .collect())
}
