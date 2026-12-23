//! What an AI reading adds to the stored job types of one reply.
//! Requirements: INT-040, AI-005. Decisions: D-102, D-105, D-7596, D-7614.
//!
//! Pure cases, fake words only. The confidence floors are checked here; they and the stored rows are run end to end in
//! `tests/integration/tests/ai_wiring.rs`.

use crate::ai_turn::AiPick;
use crate::matching::keyword_reading;

/// The pair a pick of `trade` and `job_type` adds beside the keyword reading of `words`.
fn added(trade: &str, job_type: Option<&str>, words: &str) -> Option<(String, String)> {
    let pick = AiPick {
        trade: trade.to_owned(),
        job_type: job_type.map(str::to_owned),
        sure: true,
    };
    pick.pair(&keyword_reading(words))
}

/// D-7596: the job type is added when her words name none, or only another trade's.
#[test]
fn a_job_type_is_added_when_the_words_name_none_of_that_trade() {
    let drywall = Some(("handyman".to_owned(), "drywall patch".to_owned()));
    for words in ["please look at the wall", "the outlet is dead"] {
        let got = added("handyman", Some("drywall patch"), words);
        assert_eq!(got, drywall, "{words}");
    }
}

/// D-102, D-105: the job type her own words name for that trade stands alone, a licensed-only one
/// included, and a pick with no job type adds nothing.
#[test]
fn a_job_type_her_words_name_is_kept_as_it_is() {
    let panel = added("electrical", Some("panel upgrade"), "the outlet is dead");
    assert_eq!(panel, None);
    let words = "the gas pool heater will not light";
    assert!(!keyword_reading(words).licensed_only.is_empty());
    assert_eq!(added("pool_repair", Some("pump repair"), words), None);
    assert_eq!(added("handyman", None, "please look at the wall"), None);
}

/// The trade, job type and sureness of a pick at these trade and job type confidences.
fn picked(trade: f64, job: f64) -> Option<(Option<String>, bool)> {
    let read = |name: &str, confidence| (name.to_owned(), confidence);
    let pick = AiPick::graded(read("handyman", trade), read("drywall patch", job));
    pick.map(|p| (p.job_type, p.sure))
}

/// INT-040, D-7614: under 0.5 no pick; from 0.5 a trade to ask about, with no job type however sure
/// that was; from 0.8 a sure one, whose job type needs its own 0.8.
#[test]
fn the_two_floors_decide_what_a_reading_may_do() {
    let job = Some("drywall patch".to_owned());
    assert_eq!(picked(0.49, 0.9), None);
    assert_eq!(picked(0.5, 0.9), Some((None, false)));
    assert_eq!(picked(0.79, 0.9), Some((None, false)));
    assert_eq!(picked(0.8, 0.9), Some((job, true)));
    assert_eq!(picked(0.8, 0.79), Some((None, true)));
}
