//! Property tests of the handyman block and limit (TD-LIC-09, TD-LIC-08; AI-012, LIC-019,
//! LIC-021, LIC-022; rust-production R17).
//!
//! For any job, any business and any AI reading: a request whose text holds a gas keyword, a
//! smoke-alarm, fire-sprinkler or permit phrase (D-2637), in any of D-7416's wordings and with a
//! dash for any space, or whose candidates include a gas,
//! smoke-alarm, sprinkler or permit-type job type, never gets a handyman card. A handyman
//! construction quote is accepted exactly when certified and under $1,000 at its top, judged on
//! its own price alone (LIC-023, D-2407). Every text is fake.

use proptest::prelude::*;

use crate::api::{
    CityListStanding, Eligibility, HANDYMAN_LIMIT_CENTS, Holder, Job, JobRequest, LicenseKind,
    QuotePrice, QuoteSubmission, check_quote, eligibility_for_request,
};

/// Words from the gas list (AI-012), English and Spanish, as homeowners might write them.
const GAS_WORDS: [&str; 8] = [
    "gas",
    "Propane",
    "pilot light",
    "won't light",
    "furnace",
    "propano",
    "piloto",
    "GAS LINE",
];

/// Smoke-alarm, fire-sprinkler and permit phrases as a homeowner might write them (LIC-021,
/// LIC-022, D-2637), with D-7416's inflected wall-removal and roof wordings (each wall wording
/// ends past the wall word, since "the wall tv" names a thing on the wall), and garage door work
/// (LIC-005, D-7629).
const BLOCKED_PHRASES: [&str; 26] = [
    "smoke alarm",
    "Smoke Detectors",
    "hardwired smoke detector",
    "fire sprinkler",
    "fire sprinklers",
    "remove the wall",
    "remove a wall",
    "wall removal",
    "panel upgrade",
    "new circuit",
    "re-roof",
    "reroof",
    "a new roof",
    "knock down the wall between",
    "removing a wall here",
    "take out a wall and",
    "tear down the load bearing wall now",
    "the wall was removed",
    "replace my water heater and",
    "water heater replacement today",
    "instalar el calentador de agua ahora",
    "garage door won't open",
    "Garage Door spring",
    "a car hit my garage door",
    "la puerta de la cochera no sube",
    "abridor del garaje",
];

/// The dashes a homeowner may type between two words (D-7416): hyphen, non-breaking hyphen, en
/// dash.
const DASHES: [char; 3] = ['-', '\u{2011}', '\u{2013}'];

/// Job types never sent to a handyman (LIC-005, LIC-021, LIC-022).
const BLOCKED_TYPES: [&str; 8] = [
    "hardwired smoke alarm",
    "fire sprinklers",
    "water heater replacement",
    "panel upgrade",
    "new circuit",
    "re-roof",
    "spring repair",
    "opener replacement",
];

/// Handyman-category job types: what an AI might wrongly read the job as.
const HANDYMAN_TYPES: [&str; 5] = [
    "drywall patch",
    "door repair",
    "shelves",
    "fence repair",
    "dryer vent reroute",
];

fn handyman_job(job_type: &str) -> Job {
    Job {
        category: "handyman".to_owned(),
        job_type: job_type.to_owned(),
        license: LicenseKind::None,
        handyman_allowed: true,
        listed: true,
    }
}

fn handyman() -> Holder {
    Holder {
        handyman: true,
        city_list: CityListStanding::Matched,
        ..Holder::default()
    }
}

proptest! {
    /// TD-LIC-09 (AI-012, LIC-021, D-157): a gas word anywhere in the request text blocks the
    /// handyman card, whatever job type the AI chose.
    #[test]
    fn gas_text_never_reaches_a_handyman(
        before in "[a-z ]{0,20}",
        after in "[a-z ]{0,20}",
        word in 0..GAS_WORDS.len(),
        ai_type in 0..HANDYMAN_TYPES.len(),
    ) {
        let text = format!("{before} {} {after}", GAS_WORDS[word]);
        let candidates = vec![HANDYMAN_TYPES[ai_type].to_owned()];
        let request = JobRequest { text: &text, candidates: &candidates };
        let job = handyman_job(HANDYMAN_TYPES[ai_type]);
        prop_assert_ne!(eligibility_for_request(&job, &handyman(), &request), Eligibility::HandymanCard);
    }

    /// TD-LIC-09 (LIC-021, LIC-022, D-2637): a smoke-alarm, fire-sprinkler or permit phrase in
    /// the request text blocks the handyman card, whatever job type the AI chose.
    #[test]
    fn blocked_text_never_reaches_a_handyman(
        before in "[a-z ]{0,20}",
        after in "[a-z ]{0,20}",
        phrase in 0..BLOCKED_PHRASES.len(),
        ai_type in 0..HANDYMAN_TYPES.len(),
    ) {
        let text = format!("{before} {} {after}", BLOCKED_PHRASES[phrase]);
        let candidates = vec![HANDYMAN_TYPES[ai_type].to_owned()];
        let request = JobRequest { text: &text, candidates: &candidates };
        let job = handyman_job(HANDYMAN_TYPES[ai_type]);
        prop_assert_ne!(eligibility_for_request(&job, &handyman(), &request), Eligibility::HandymanCard);
    }

    /// TD-LIC-09 (AI-012, LIC-021, LIC-022, D-7416; L-1999): any gas word or blocked phrase with
    /// its spaces written as a dash blocks the handyman card as its spaced form does.
    #[test]
    fn hyphenated_blocked_text_never_reaches_a_handyman(
        before in "[a-z ]{0,20}",
        after in "[a-z ]{0,20}",
        phrase in 0..(GAS_WORDS.len() + BLOCKED_PHRASES.len()),
        dash in 0..DASHES.len(),
        ai_type in 0..HANDYMAN_TYPES.len(),
    ) {
        let all: Vec<&str> = GAS_WORDS.iter().chain(&BLOCKED_PHRASES).copied().collect();
        let joined = all[phrase].replace(' ', &DASHES[dash].to_string());
        let text = format!("{before} {joined} {after}");
        let candidates = vec![HANDYMAN_TYPES[ai_type].to_owned()];
        let request = JobRequest { text: &text, candidates: &candidates };
        let job = handyman_job(HANDYMAN_TYPES[ai_type]);
        prop_assert_ne!(eligibility_for_request(&job, &handyman(), &request), Eligibility::HandymanCard);
    }

    /// TD-LIC-09 (LIC-021, LIC-022): any candidate list holding a blocked job type never gives a
    /// handyman card, in any position and beside any handyman job types.
    #[test]
    fn blocked_candidates_never_reach_a_handyman(
        blocked in 0..BLOCKED_TYPES.len(),
        others in prop::collection::vec(0..HANDYMAN_TYPES.len(), 0..4),
        at in 0usize..4,
        ai_type in 0..HANDYMAN_TYPES.len(),
    ) {
        let mut candidates: Vec<String> = others.iter().map(|i| HANDYMAN_TYPES[*i].to_owned()).collect();
        candidates.insert(at.min(candidates.len()), BLOCKED_TYPES[blocked].to_owned());
        let request = JobRequest { text: "please help", candidates: &candidates };
        let job = handyman_job(HANDYMAN_TYPES[ai_type]);
        prop_assert_ne!(eligibility_for_request(&job, &handyman(), &request), Eligibility::HandymanCard);
    }

    /// TD-LIC-08 (LIC-019, LIC-025): a handyman construction quote passes exactly when it is
    /// certified and its top is under $1,000.00.
    #[test]
    fn handyman_quote_accepted_only_certified_and_under_the_limit(
        low in 0u64..300_000,
        spread in 0u64..300_000,
        certified in any::<bool>(),
    ) {
        let price = QuotePrice::Range { low, high: low + spread };
        let quote = QuoteSubmission {
            construction_type: true,
            license: LicenseKind::None,
            handyman: true,
            price,
            certified,
        };
        let accepted = certified && low + spread < HANDYMAN_LIMIT_CENTS;
        prop_assert_eq!(check_quote(&quote).is_ok(), accepted);
    }
}
