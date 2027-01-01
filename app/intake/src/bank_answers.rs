//! The stored trade-question answers of a request's jobs, read for one job or for many at once.
//!
//! Requirements: CARD-023, INT-032, INT-039, PRIV-031.

use std::collections::HashMap;

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;

/// The prefix of a stored trade-question answer's question ID (`bank.<question ID>`).
pub(crate) const BANK: &str = "bank.";

/// The question-ID prefix of `job`'s trade-question answers in request `conversation`:
/// [`BANK`] for the request's first job (`conversation.job_id`, or none yet), `bank.<job, 32
/// hex>.` for any later job (an INT-032 ALSO or SPLIT reply), so two jobs that both answer a
/// question (`details`) keep their own answer.
pub(crate) async fn bank_prefix(
    db: &mut PgConnection,
    asked: (Uuid, Uuid),
) -> Result<String, IntakeError> {
    let prefix = bank_prefixes(db, &[asked]).await?.pop();
    Ok(prefix.unwrap_or_else(|| BANK.to_owned()))
}

/// [`bank_prefix`] of each `(conversation, job)` of `asked`, in that order.
async fn bank_prefixes(
    db: &mut PgConnection,
    asked: &[(Uuid, Uuid)],
) -> Result<Vec<String>, IntakeError> {
    let requests: Vec<Uuid> = asked.iter().map(|(request, _)| *request).collect();
    let rows = sqlx::query!(
        r#"SELECT id, job_id AS "job_id!" FROM intake.conversation
           WHERE id = ANY($1) AND job_id IS NOT NULL"#,
        &requests
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let firsts: HashMap<Uuid, Uuid> = rows.into_iter().map(|r| (r.id, r.job_id)).collect();
    let prefix = |(request, job): &(Uuid, Uuid)| match firsts.get(request) {
        Some(first) if first != job => format!("{BANK}{}.", job.simple()),
        _ => BANK.to_owned(),
    };
    Ok(asked.iter().map(prefix).collect())
}

/// CARD-023, INT-039: the stored trade-question answers of `job` in request
/// `conversation` as (question ID, choice), oldest first, the `bank.` or `bank.<job hex>.` prefix
/// stripped (the first job's read leaves out every `bank.<hex>.` row). `job_answers`
/// ([`bank_answers_of`]) and `order::bank_turn`'s replay read the same statement.
pub(crate) async fn job_bank_answers(
    db: &mut PgConnection,
    asked: (Uuid, Uuid),
) -> Result<Vec<(String, String)>, IntakeError> {
    Ok(bank_answers_of(db, &[asked])
        .await?
        .pop()
        .unwrap_or_default())
}

/// [`job_bank_answers`] of each `(conversation, job)` of `asked`, in that order, read once for
/// all of them.
pub(crate) async fn bank_answers_of(
    db: &mut PgConnection,
    asked: &[(Uuid, Uuid)],
) -> Result<Vec<Vec<(String, String)>>, IntakeError> {
    let prefixes = bank_prefixes(db, asked).await?;
    let requests: Vec<Uuid> = asked.iter().map(|(request, _)| *request).collect();
    let rows = sqlx::query!(
        r#"SELECT asked.n AS "n!", a.choice AS "choice!",
                  substr(a.question_id, length(asked.prefix) + 1) AS "id!"
           FROM unnest($1::uuid[], $2::text[]) WITH ORDINALITY AS asked (request, prefix, n)
           JOIN intake.intake_answer a ON a.conversation_id = asked.request
           WHERE starts_with(a.question_id, asked.prefix) AND a.choice IS NOT NULL
             AND strpos(substr(a.question_id, length(asked.prefix) + 1), '.') = 0
           ORDER BY a.answered_at, a.id"#,
        &requests,
        &prefixes
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let mut answers = vec![Vec::new(); asked.len()];
    for r in rows {
        let place = usize::try_from(r.n - 1).map_err(|_| IntakeError::Database)?;
        answers[place].push((r.id, r.choice));
    }
    Ok(answers)
}
