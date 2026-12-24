//! The monthly intake accuracy report on the owner portal (OPS-040; T434, D-395, D-492, D-493,
//! D-3155, D-3753, D-3890).
//!
//! [`intake_report_page`] renders `templates/intake_report.html` for one Arizona calendar month:
//! the cards that got no quote and the quotes that said the business needed more information
//! (confirm-on-site ticked or the diagnostic-visit format; a withdrawn quote counts in neither
//! list, D-3155), both from `quotes::api::intake_report_ids`, grouped by the job's category and
//! question set (the latest `jobs.job_facts` row through `jobs::api::report_facts`, the name
//! through `catalog::api::category_names`, the set's version recorded at intake), and
//! the latest stored golden-set run (T156, `intake::api::latest_golden_result`) against the target the
//! serving route passes in (`Settings::golden_target_percent`, default 90, D-493). IDs and counts
//! only; no name, contact or note is read. A GET: reads only, writes nothing. The month comes as a
//! `?month=YYYY-MM` query value on the fixed [`OWNER_INTAKE_REPORT_ROUTE`] (D-3890).

use std::collections::{BTreeMap, BTreeSet};

use askama::Template;
use jiff::Timestamp;
use jiff::civil::Date;
use laftly_catalog::api::category_names;
use laftly_core::api::arizona;
use laftly_intake::api::{GoldenResultRow, latest_golden_result};
use laftly_jobs::api::{ReportFacts, report_facts};
use laftly_quotes::api::intake_report_ids;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::owner_portal::OwnerToolError;

/// The report's path (OPS-040); `server` serves it (T305, D-2128), the month as a query value.
pub const OWNER_INTAKE_REPORT_ROUTE: &str = "/owner/intake-report";

/// One category and question set's line of the report (OPS-040).
#[derive(Debug, Default)]
struct Group {
    job_types: BTreeSet<String>,
    no_quote: usize,
    more_info: usize,
}

/// The latest golden-set run as the page words it (OPS-040, D-493).
struct Golden {
    share: i32,
    right: i32,
    total: i32,
    ran_on: Date,
    met: bool,
}

#[derive(Template)]
#[template(path = "intake_report.html")]
struct ReportView {
    month: String,
    month_value: String,
    route: &'static str,
    rows: Vec<(String, String, String, usize, usize)>,
    golden: Option<Golden>,
    target: u32,
}

fn db<E>(_: E) -> OwnerToolError {
    OwnerToolError::Database
}

/// `[start, end)` of the Arizona calendar month starting on `first` (JOB-007, OPS-040).
fn window(first: Date) -> Result<(Timestamp, Timestamp), OwnerToolError> {
    let start = |d: Date| d.to_zoned(arizona()).map(|z| z.timestamp());
    let next = first.checked_add(jiff::Span::new().months(1)).map_err(db)?;
    Ok((start(first).map_err(db)?, start(next).map_err(db)?))
}

/// The latest run `r` worded against `target` percent (OPS-040, D-493).
fn golden(r: &GoldenResultRow, target: u32) -> Golden {
    Golden {
        share: r.share_percent(),
        right: r.rows_right,
        total: r.rows_total,
        ran_on: r.ran_at.to_zoned(arizona()).date(),
        met: u32::try_from(r.share_percent()).is_ok_and(|s| s >= target),
    }
}

/// OPS-040: category code and version, both unknown when a job has no facts.
type Groups = BTreeMap<(Option<String>, Option<i64>), Group>;

/// Count each metric in the group selected at intake.
fn group(ids: (&[Uuid], &[Uuid]), facts: &BTreeMap<Uuid, ReportFacts>) -> Groups {
    let mut groups = Groups::new();
    for (jobs, more) in [(ids.0, false), (ids.1, true)] {
        for job in jobs {
            let f = facts.get(job);
            let key = (
                f.map(|f| f.category.clone()),
                f.and_then(|f| f.question_version),
            );
            let g = groups.entry(key).or_default();
            g.job_types
                .extend(f.into_iter().flat_map(|f| f.job_types.clone()));
            *(if more {
                &mut g.more_info
            } else {
                &mut g.no_quote
            }) += 1;
        }
    }
    groups
}

/// OPS-040: each group's category name and question set, as the table shows them.
async fn rows(
    conn: &mut PgConnection,
    groups: Groups,
) -> Result<Vec<(String, String, String, usize, usize)>, OwnerToolError> {
    let codes: BTreeSet<&String> = groups.keys().filter_map(|(c, _)| c.as_ref()).collect();
    let codes: Vec<String> = codes.into_iter().cloned().collect();
    let names = category_names(conn, &codes).await.map_err(db)?;
    let mut out = Vec::new();
    for ((code, version), g) in groups {
        let name = match code {
            Some(c) => names.get(&c).cloned().unwrap_or(c),
            None => "Not recorded".to_owned(),
        };
        let set = version.map_or_else(|| "Unknown".to_owned(), |v| format!("Version {v}"));
        let types = g.job_types.into_iter().collect::<Vec<_>>().join(", ");
        out.push((name, set, types, g.no_quote, g.more_info));
    }
    Ok(out)
}

/// OPS-040, D-3155, D-493: the report page of the month starting on `first`, as of `now`, the
/// golden-set share shown against `target_percent`.
///
/// # Errors
///
/// [`OwnerToolError::Database`] when a reader fails or the page does not render.
pub async fn intake_report_page(
    conn: &mut PgConnection,
    first: Date,
    target_percent: u32,
    now: Timestamp,
) -> Result<String, OwnerToolError> {
    let ids = intake_report_ids(conn, window(first)?, now)
        .await
        .map_err(db)?;
    let more: Vec<Uuid> = ids.more_info.iter().map(|q| q.job).collect();
    let all: Vec<Uuid> = ids.no_quote_jobs.iter().chain(&more).copied().collect();
    let facts = report_facts(conn, &all).await.map_err(db)?;
    let groups = group((&ids.no_quote_jobs, &more), &facts);
    let run = latest_golden_result(conn).await.map_err(db)?;
    ReportView {
        month: first.strftime("%B %Y").to_string(),
        month_value: first.strftime("%Y-%m").to_string(),
        route: OWNER_INTAKE_REPORT_ROUTE,
        rows: rows(conn, groups).await?,
        golden: run.map(|r| golden(&r, target_percent)),
        target: target_percent,
    }
    .render()
    .map_err(db)
}
