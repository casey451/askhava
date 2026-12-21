//! Each listed job's category and job types for the monthly intake accuracy report (OPS-040;
//! T434, D-3753, D-3890).
//!
//! [`report_facts`] reads, in one statement however many jobs are listed, the latest
//! `jobs.job_facts` row by `seq` of each job: its catalog category code and all of its candidate
//! job type codes, with the version selected at intake for that category.
//! A job with no row is left out, as [`crate::job_facts::job_facts`]' `None`.
//! Codes only, no personal data.

use std::collections::BTreeMap;

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::job_facts::FactsError;

/// One job's latest facts as the report groups them (OPS-040).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportFacts {
    /// The catalog category code.
    pub category: String,
    /// Every candidate job type code of the latest row.
    pub job_types: Vec<String>,
    /// First question set selected for this category, unknown on older jobs.
    pub question_version: Option<i64>,
}

/// OPS-040: keep the job's first question set in the intake transaction. Replaying
/// the questions after a deployment must never relabel a previous selection.
///
/// # Errors
///
/// [`FactsError::Database`] if the selection cannot be stored.
pub async fn record_question_set(
    tx: &mut PgConnection,
    job: Uuid,
    category: &str,
    version: u32,
) -> Result<(), FactsError> {
    sqlx::query!(
        "INSERT INTO jobs.job_question_set (job_id, category, version) VALUES ($1, $2, $3)
         ON CONFLICT (job_id) DO NOTHING",
        job,
        category,
        i64::from(version),
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(|_| FactsError::Database)
}

/// OPS-040, D-3890: the [`ReportFacts`] of each job in `jobs` that has a facts row, by job ID.
///
/// # Errors
///
/// [`FactsError::Database`].
pub async fn report_facts(
    conn: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<BTreeMap<Uuid, ReportFacts>, FactsError> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (f.job_id) f.job_id, f.category, f.job_types,
                  q.version AS "question_version?"
           FROM jobs.job_facts f LEFT JOIN jobs.job_question_set q
             ON q.job_id = f.job_id AND q.category = f.category
           WHERE f.job_id = ANY($1) ORDER BY f.job_id, f.seq DESC"#,
        jobs
    )
    .fetch_all(conn)
    .await
    .map_err(|_| FactsError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let facts = ReportFacts {
                category: r.category,
                job_types: r.job_types,
                question_version: r.question_version,
            };
            (r.job_id, facts)
        })
        .collect())
}
