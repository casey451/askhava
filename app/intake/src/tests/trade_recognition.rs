//! How well the keyword rules read a first message's trade, on golden and held-out text.
//! Requirements: AI-011, INT-040, OPS-040. Decisions: DNUM1.
//!
//! Pure cases, fake text only. The golden rows are `docs/catalog/intake_golden.yaml`; the held-out
//! openers (`data/openers_heldout.yaml`) are never edited or copied into a rule to pass.

use serde::Deserialize;

use crate::golden_run::golden_rows;
use crate::matching::{keyword_reading, rule_table};
use crate::routing_confidence::{Decision, HIGH_CONFIDENCE, decide};

const OPENERS: &str = include_str!("data/openers_heldout.yaml");
const CATEGORIES: &str = include_str!("../../../../docs/catalog/categories.yaml");

/// The opener kinds whose first message says what is wanted; the others are written so the words
/// point away from the expected category.
const PLAIN_KINDS: [&str; 9] = [
    "elderly",
    "tenant",
    "spanish",
    "no_photo",
    "no_businesses",
    "outside_area",
    "panicked_non_emergency",
    "calm_real_emergency",
    "misleading_photo",
];

#[derive(Deserialize)]
struct Openers {
    rows: Vec<Opener>,
}

#[derive(Deserialize)]
struct Opener {
    kind: String,
    trade: String,
    job_type: Option<String>,
    text: String,
}

#[derive(Deserialize)]
struct Catalog {
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    #[serde(default)]
    job_types: Vec<String>,
    #[serde(default)]
    refused: Vec<Refused>,
}

#[derive(Deserialize)]
struct Refused {
    job: String,
}

/// One text with the trade and job type it should reach.
struct Case<'a> {
    text: &'a str,
    trade: &'a str,
    job_type: Option<&'a str>,
}

/// What the keyword rules did with a set of cases.
#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    rows: usize,
    right_first: usize,
    none: usize,
    wrong_first: usize,
    goon_right: usize,
    goon_wrong_trade: usize,
}

fn counts(
    rows: usize,
    right_first: usize,
    none: usize,
    wrong_first: usize,
    goon_right: usize,
    goon_wrong_trade: usize,
) -> Counts {
    Counts {
        rows,
        right_first,
        none,
        wrong_first,
        goon_right,
        goon_wrong_trade,
    }
}

fn score<'a>(cases: impl Iterator<Item = Case<'a>>) -> Counts {
    let mut out = Counts::default();
    for case in cases {
        let reading = keyword_reading(case.text);
        out.rows += 1;
        match reading.trades.first() {
            None => out.none += 1,
            Some(&first) if first == case.trade => out.right_first += 1,
            Some(_) => out.wrong_first += 1,
        }
        if let Decision::GoOn { trade, job_type } = decide(&reading, None, HIGH_CONFIDENCE) {
            if trade != case.trade {
                out.goon_wrong_trade += 1;
            } else if Some(job_type.as_str()) == case.job_type {
                out.goon_right += 1;
            }
        }
    }
    out
}

fn golden(lang: Option<&str>) -> Counts {
    let rows = golden_rows().expect("golden set");
    score(
        rows.iter()
            .filter(|r| lang.is_none_or(|l| r.lang == l))
            .map(|r| Case {
                text: &r.text,
                trade: &r.trade,
                job_type: Some(&r.job_type),
            }),
    )
}

fn openers(plain_only: bool) -> Counts {
    let file: Openers = serde_saphyr::from_str(OPENERS).expect("openers parse");
    score(
        file.rows
            .iter()
            .filter(|r| !plain_only || PLAIN_KINDS.contains(&r.kind.as_str()))
            .map(|r| Case {
                text: &r.text,
                trade: &r.trade,
                job_type: r.job_type.as_deref(),
            }),
    )
}

/// AI-011, OPS-040: the golden rows, all and Spanish.
#[test]
fn golden_first_messages_read_as_recorded() {
    assert_eq!(golden(None), counts(370, 39, 314, 17, 28, 15));
    assert_eq!(golden(Some("es")), counts(111, 7, 104, 0, 5, 0));
}

/// AI-011: the held-out openers, all and the plain kinds.
#[test]
fn held_out_first_messages_read_as_recorded() {
    assert_eq!(openers(false), counts(565, 69, 412, 84, 32, 69));
    assert_eq!(openers(true), counts(339, 39, 247, 53, 17, 48));
}

/// CARD-001: every rule names a job type of its trade, or one of its licensed-only jobs.
#[test]
fn every_rule_job_type_is_in_the_catalog() {
    let catalog: Catalog = serde_saphyr::from_str(CATEGORIES).expect("catalog parses");
    for (trade, job_type, _) in rule_table() {
        let category = catalog.categories.iter().find(|c| c.id == trade);
        let category = category.unwrap_or_else(|| panic!("unknown trade {trade}"));
        if let Some(job) = job_type {
            let listed = category.job_types.iter().any(|j| j == job)
                || category.refused.iter().any(|r| r.job == job);
            assert!(listed, "{trade} has no job type {job}");
        }
    }
}

/// D-105: a license-boundary job type's label reads back to its own pair.
#[test]
fn every_boundary_label_reads_back_to_its_own_pair() {
    for (trade, job_type, boundary) in rule_table() {
        if let (Some(job), true) = (job_type, boundary) {
            let read = keyword_reading(job);
            assert!(read.boundary.contains(&(trade, job)), "{trade}: {job}");
        }
    }
}
