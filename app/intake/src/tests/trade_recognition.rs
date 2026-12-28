//! How well the keyword rules read a first message's trade, on golden and held-out text.
//! Requirements: AI-011, INT-040, OPS-040. Decisions: D-7594, D-7597.
//!
//! Pure cases, fake text only. The golden rows are `docs/catalog/intake_golden.yaml`; the held-out
//! openers (`data/openers_heldout.yaml`) are never edited or copied into a rule to pass.

use serde::Deserialize;

use crate::golden_run::golden_rows;
use crate::matching::{
    FitStep, PairKind, Reading, candidates, first_rule_table, job_types_of, keyword_reading,
    pair_kind, rule_table,
};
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
    enabled: bool,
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

/// What a set must reach: at least these right, at most these wrong.
struct Bounds {
    rows: usize,
    right_first: usize,
    wrong_first: usize,
    goon_right: usize,
    goon_wrong_trade: usize,
}

fn within(got: &Counts, bounds: &Bounds) {
    assert_eq!(got.rows, bounds.rows, "{got:?}");
    assert!(got.right_first >= bounds.right_first, "{got:?}");
    assert!(got.wrong_first <= bounds.wrong_first, "{got:?}");
    assert!(got.goon_right >= bounds.goon_right, "{got:?}");
    assert!(got.goon_wrong_trade <= bounds.goon_wrong_trade, "{got:?}");
}

const fn bounds(
    rows: usize,
    right_first: usize,
    wrong_first: usize,
    goon_right: usize,
    goon_wrong_trade: usize,
) -> Bounds {
    Bounds {
        rows,
        right_first,
        wrong_first,
        goon_right,
        goon_wrong_trade,
    }
}

/// AI-011, OPS-040: the golden rows, all and Spanish. In-sample: the rules were written beside
/// these rows.
#[test]
fn golden_first_messages_reach_their_floors() {
    within(&golden(None), &bounds(381, 339, 5, 297, 2));
    within(&golden(Some("es")), &bounds(115, 105, 0, 96, 0));
}

/// AI-011: every enabled trade reads at least 5 of its golden rows right.
#[test]
fn every_enabled_trade_reads_half_its_golden_rows() {
    let catalog: Catalog = serde_saphyr::from_str(CATEGORIES).expect("catalog parses");
    let rows = golden_rows().expect("golden set");
    for category in catalog.categories.iter().filter(|c| c.enabled) {
        let right = rows
            .iter()
            .filter(|r| r.trade == category.id)
            .filter(|r| keyword_reading(&r.text).trades.first() == Some(&category.id.as_str()))
            .count();
        assert!(right >= 5, "{}: {right}", category.id);
    }
}

/// AI-011: the held-out openers, all and the plain kinds.
#[test]
fn held_out_first_messages_reach_their_floors() {
    within(&openers(false), &bounds(565, 284, 84, 111, 44));
    within(&openers(true), &bounds(339, 199, 25, 78, 17));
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

/// INT-014, D-5876: a trade the first rules name keeps its "Which fits best?" list; any other
/// enabled trade lists every one of its catalog job types.
#[test]
fn job_type_lists_keep_the_first_rules_and_cover_the_new_trades() {
    let catalog: Catalog = serde_saphyr::from_str(CATEGORIES).expect("catalog parses");
    for category in catalog.categories.iter().filter(|c| c.enabled) {
        let trade = category.id.as_str();
        let listed = job_types_of(trade);
        if first_rule_table().any(|(t, _, _)| t == trade) {
            for job in listed {
                assert!(
                    first_rule_table().any(|(t, j, _)| t == trade && j == Some(job)),
                    "{trade}: {job}"
                );
            }
        } else {
            for job in &category.job_types {
                assert!(listed.contains(&job.as_str()), "{trade}: {job}");
            }
        }
    }
}

/// D-105, D-7597: every rule's pair is classified by the table as its rules are flagged.
#[test]
fn every_rule_pair_is_classified_by_the_table() {
    for (trade, job_type, boundary) in rule_table() {
        let Some(job) = job_type else { continue };
        let expected = if boundary {
            PairKind::Boundary((trade, job))
        } else {
            PairKind::Plain((trade, job))
        };
        assert_eq!(pair_kind(trade, job), expected, "{trade}: {job}");
    }
    assert_eq!(pair_kind("handyman", "leak repair"), PairKind::Unknown);
}

/// D-105, D-7597: for the first rules and both licensed-only jobs the table agrees with reading
/// the label back as text. "in-town move" never read back; it is a plain pair either way.
#[test]
fn the_table_agrees_with_the_old_read_back() {
    for (trade, job_type, _) in first_rule_table() {
        let Some(job) = job_type else { continue };
        let read = keyword_reading(job);
        let pair = (trade, job);
        match pair_kind(trade, job) {
            PairKind::Boundary(p) => assert!(read.boundary.contains(&p), "{pair:?}"),
            PairKind::Plain(p) => {
                assert!(!read.boundary.contains(&p), "{pair:?}");
                assert!(
                    read.job_types.contains(&p) || job == "in-town move",
                    "{pair:?}"
                );
            }
            other => panic!("{pair:?}: {other:?}"),
        }
    }
    for (trade, job) in [
        ("plumbing_repair", "water heater replacement"),
        ("pool_repair", "gas pool heater"),
    ] {
        assert_eq!(pair_kind(trade, job), PairKind::LicensedOnly((trade, job)));
        assert!(keyword_reading(job).licensed_only.contains(&(trade, job)));
    }
}

/// D-105, INT-014: "leak repair" chosen from candidates that hold roof repair's pair stays roof
/// repair, not the first rule's plumbing.
#[test]
fn a_chosen_shared_label_keeps_its_candidate_trade() {
    let reading = keyword_reading("my roof leaks and a shelf fell");
    let read = Reading {
        trade: "handyman",
        job_type: None,
    };
    let found = candidates("handyman", [read, read], &reading);
    let FitStep::Chosen(chosen) = found.fit_step("leak repair", 1) else {
        panic!("leak repair is one of the options: {found:?}");
    };
    assert_eq!(
        chosen.job_types,
        [("roof_repair".to_owned(), "leak repair".to_owned())]
    );
}

/// D-7597: several rules naming one job type list it once.
#[test]
fn a_job_type_is_listed_once() {
    let reading = keyword_reading("the roof leaks, there is a leak in my roof");
    assert_eq!(reading.job_types, [("roof_repair", "leak repair")]);
    for (trade, _, _) in rule_table() {
        let jobs = job_types_of(trade);
        for job in &jobs {
            assert_eq!(jobs.iter().filter(|j| *j == job).count(), 1, "{trade}");
        }
    }
}

/// D-7597: a near rule's word counts only within four words of a near word.
#[test]
fn a_near_word_counts_only_within_four_words() {
    let trades = |words| keyword_reading(words).trades;
    assert_eq!(trades("there is a leak in my roof"), ["roof_repair"]);
    assert_eq!(
        trades("water is leaking under the sink and the roof is leaking"),
        ["plumbing_repair", "roof_repair"]
    );
    assert_eq!(trades("pool one two three four pump"), Vec::<&str>::new());
    assert_eq!(trades("pool one two three pump"), ["pool_repair"]);
}

/// D-7597: with no job type named, the trade she asked for keeps a label another trade also lists.
#[test]
fn a_choice_from_a_trades_own_list_stays_with_that_trade() {
    for (words, trade, job) in [
        ("need a roofer", "roof_repair", "leak repair"),
        ("need boat detailing", "boat_detailing", "interior detail"),
    ] {
        let reading = keyword_reading(words);
        assert_eq!(reading.trades, [trade], "{words}");
        let read = Reading {
            trade,
            job_type: None,
        };
        let found = candidates(trade, [read, read], &reading);
        let options = found.which_fits.clone().expect("asked which fits");
        let at = options.iter().position(|o| o == job).expect("offered") + 1;
        let FitStep::Chosen(chosen) = found.fit_step(&at.to_string(), 1) else {
            panic!("{words}: option {at} is a choice");
        };
        assert_eq!(chosen.job_types, [(trade.to_owned(), job.to_owned())]);
    }
}

/// D-105, D-7597: two trades offering one label is no choice between them, so both stay.
#[test]
fn a_label_two_trades_offer_keeps_both() {
    let reading = keyword_reading("need a roofer and there is a leak under the sink");
    let read = Reading {
        trade: "roof_repair",
        job_type: None,
    };
    let found = candidates("roof_repair", [read, read], &reading);
    assert_eq!(found.fit_step("1", 1), FitStep::KeepAll(found.clone()));
}

/// D-105, D-7597: a shared word reaches the licensed trade, or no trade, never an unlicensed one.
#[test]
fn everyday_sentences_do_not_reach_the_wrong_trade() {
    let trades = |words| keyword_reading(words).trades;
    assert_eq!(
        trades("laundry sink clogged with lint").first(),
        Some(&"plumbing_repair")
    );
    for (words, wrong) in [
        (
            "take down the kitchen lights and wire new ones",
            "holiday_lights",
        ),
        ("need power run to the driveway gate", "pressure_washing"),
        ("low water pressure on the patio spigot", "pressure_washing"),
        ("i need a vent moved in the bedroom", "handyman"),
        ("broken tiles in my shower", "roof_repair"),
        ("we are moving to a new unit", "hvac_replacement"),
        ("tapiceria for my sofa", "boat_repair"),
    ] {
        assert!(!trades(words).contains(&wrong), "{words}");
    }
    assert_eq!(trades("broken tiles on my roof"), ["roof_repair"]);
}

/// AI-011, INT-040. Adjacent matches must all be consumed so the shorter
/// "heater" rule cannot claim a second, already named water heater.
#[test]
fn repeated_phrases_keep_their_first_position_and_own_the_overlap() {
    let repeated = "water heater ".repeat(256);
    let words = format!("{repeated}outlet");
    assert_eq!(
        keyword_reading(&words).trades,
        ["plumbing_repair", "electrical"]
    );
    let hits = crate::matching::rule_hits(&words);
    assert!(
        hits.iter()
            .any(|(at, rule)| *at == repeated.len() && rule.trade == "electrical")
    );
}

/// AI-011. Only the second pump has a pool within four words. The same
/// boundary applies when the pool is after the matched word.
#[test]
fn rejected_occurrences_do_not_hide_a_later_near_match() {
    let first = "pump one two three four ";
    let words = format!("{first}pump one two three pool");
    let hits = crate::matching::rule_hits(&words);
    assert!(
        hits.iter()
            .any(|(at, rule)| *at == first.len() && rule.trade == "pool_repair")
    );
    assert!(
        keyword_reading("pump one two three four pool")
            .trades
            .is_empty()
    );
}
