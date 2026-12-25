//! The owner flag inputs from `jobs` (OPS-031; D-3880, D-3881, D-4037, D-4053, T523).
//!
//! [`record_check_in_answer`] writes one `ops` audit row per applied check-in answer (action
//! [`CHECK_IN_ANSWER`], subject the job, field code `<day3|day14>_<answer>`, a code name only,
//! PRIV-028) in the caller's transaction. [`connected_by_window`] reads, for given job IDs and a
//! month, the jobs that became Connected in it and those of them whose connection drew a day-3 NO
//! or OTHER: a row counts for a connection only when written at or after that move into Connected
//! and before the job's next one, in any month (D-4053). Counts and IDs only; the 30% and the two
//! months are T524's settings.

use std::collections::{HashMap, HashSet};

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, Change, audit, audit_subjects};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::followups::Answer;
use crate::models::JobsError;
use crate::rules::CheckIn;

/// The audit action of one recorded check-in answer (OPS-031).
pub const CHECK_IN_ANSWER: &str = "jobs.check_in_answer";
/// The field codes OPS-031 counts.
const NO_OR_OTHER: [&str; 2] = ["day3_no", "day3_other"];

/// One month's connected jobs and those that answered day-3 NO or OTHER (OPS-031).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectedAnswers {
    /// The jobs that moved into Connected in the month, each once, in ID order.
    pub connected: Vec<Uuid>,
    /// Of those, the jobs with a `day3_no` or `day3_other` row for such a connection.
    pub no_or_other: Vec<Uuid>,
}

/// The field code of `answer` to check-in `check` (OPS-031).
fn field_code(check: CheckIn, answer: Answer) -> &'static str {
    const CODES: [[&str; 6]; 2] = [
        [
            "day3_done",
            "day3_no",
            "day3_problem",
            "day3_later",
            "day3_ongoing",
            "day3_other",
        ],
        [
            "day14_done",
            "day14_no",
            "day14_problem",
            "day14_later",
            "day14_ongoing",
            "day14_other",
        ],
    ];
    let column = match answer {
        Answer::Done => 0,
        Answer::No => 1,
        Answer::Problem => 2,
        Answer::Later => 3,
        Answer::Ongoing => 4,
        Answer::Other => 5,
    };
    CODES[usize::from(check == CheckIn::Day14)][column]
}

/// OPS-031, D-4053: one [`CHECK_IN_ANSWER`] row for `answer` to `check` on job `job`, in the
/// caller's transaction, so it commits or rolls back with the answer it records.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn record_check_in_answer(
    db: &mut PgConnection,
    job: Uuid,
    (check, answer): (CheckIn, Answer),
    actor: Actor,
) -> Result<(), JobsError> {
    let entry = AuditEntry {
        actor,
        action: CHECK_IN_ANSWER,
        subject_kind: "jobs.job",
        subject_id: job,
        change: Change::Field(field_code(check, answer)),
    };
    audit(db, &entry)
        .await
        .map(drop)
        .map_err(|_| JobsError::Database)
}

/// One move into Connected: its job, its time and whether it drew a NO or OTHER.
struct Connection {
    job: Uuid,
    at: Timestamp,
    answered: bool,
}

/// OPS-031, D-4053, D-7660: for each of `groups`' jobs and each of `windows` (`from` counted, `to`
/// not), in their order, the jobs that moved into Connected in it, and of those the ones whose
/// connection drew a `day3_no` or `day3_other` row (read through `ops::api::audit_subjects`) before
/// the job's next move into Connected. All from one read of the moves and one of the answer rows.
///
/// # Errors
///
/// [`JobsError::Database`].
pub async fn connected_by_window(
    db: &mut PgConnection,
    groups: &[&[Uuid]],
    windows: &[(Timestamp, Timestamp)],
) -> Result<Vec<Vec<ConnectedAnswers>>, JobsError> {
    let from = windows.iter().map(|w| w.0).min();
    let to = windows.iter().map(|w| w.1).max();
    let Some(span) = from.zip(to) else {
        return Ok(vec![Vec::new(); groups.len()]);
    };
    let moves = connections(db, &groups.concat(), span).await?;
    Ok(groups
        .iter()
        .map(|jobs| {
            let jobs: HashSet<Uuid> = jobs.iter().copied().collect();
            let own: Vec<&Connection> = moves.iter().filter(|m| jobs.contains(&m.job)).collect();
            windows.iter().map(|w| answers_in(&own, *w)).collect()
        })
        .collect())
}

/// The moves into Connected of `jobs` in `[from, to)`, by job, then time.
async fn connections(
    db: &mut PgConnection,
    jobs: &[Uuid],
    (from, to): (Timestamp, Timestamp),
) -> Result<Vec<Connection>, JobsError> {
    let spans = sqlx::query!(
        r#"SELECT job_id AS "job!", at AS "at!: jiff_sqlx::Timestamp",
                  next AS "next?: jiff_sqlx::Timestamp"
           FROM (SELECT job_id, at, lead(at) OVER (PARTITION BY job_id ORDER BY at, id) AS next
                 FROM jobs.status_history WHERE to_status = 'connected' AND job_id = ANY($1)) c
           WHERE at >= $2 AND at < $3 ORDER BY job_id, at"#,
        jobs,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| JobsError::Database)?;
    let rows = audit_subjects(db, CHECK_IN_ANSWER, from, Timestamp::MAX)
        .await
        .map_err(|_| JobsError::Database)?;
    let mut said: HashMap<Uuid, Vec<Timestamp>> = HashMap::new();
    for r in rows {
        if r.field.as_deref().is_some_and(|f| NO_OR_OTHER.contains(&f)) {
            said.entry(r.subject_id).or_default().push(r.at);
        }
    }
    let moves = spans.into_iter().map(|s| {
        let (at, next) = (s.at.to_jiff(), s.next.map(|n| n.to_jiff()));
        let counts = |t: &Timestamp| *t >= at && next.is_none_or(|n| *t < n);
        Connection {
            job: s.job,
            at,
            answered: said.get(&s.job).is_some_and(|rows| rows.iter().any(counts)),
        }
    });
    Ok(moves.collect())
}

/// The connected jobs of `moves` (by job, then time) in `[from, to)`, each once.
fn answers_in(moves: &[&Connection], (from, to): (Timestamp, Timestamp)) -> ConnectedAnswers {
    let mut out = ConnectedAnswers::default();
    for m in moves.iter().filter(|m| m.at >= from && m.at < to) {
        if out.connected.last() != Some(&m.job) {
            out.connected.push(m.job);
        }
        if m.answered && out.no_or_other.last() != Some(&m.job) {
            out.no_or_other.push(m.job);
        }
    }
    out
}
