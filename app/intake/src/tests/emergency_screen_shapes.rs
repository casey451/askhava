//! TD-INT-40, TD-INT-42 (INT-002, INT-027, D-165, D-3438, D-3705, D-7400): an address shape never
//! hides a 911-list match. A homeowner's hazard words written with a number, a name before the
//! number or a street suffix after them ("Ana 2 gas leak", "2 lines down hwy 95") are screened,
//! while real addresses, street names made of smoke or flame words included, still are not.
//! Names and streets here are fake test fixtures.

use crate::emergency::{Check, Hazard, check};
use crate::replies::reads_as_address;

/// Hazards sent while the name-and-address question is open, a name and a number first
/// (L-1847): each is screened and opens the 911 text.
const SHORT_HAZARDS: &[(&str, Hazard)] = &[
    ("Ana 2 gas leak", Hazard::Gas),
    ("Mom 3 house on fire", Hazard::SmokeFire),
    ("Joe 4 smoke everywhere", Hazard::SmokeFire),
    ("garage 2 fires", Hazard::SmokeFire),
    ("Sam 2 lines down", Hazard::PowerLine),
    ("Joe 400 smoke everywhere", Hazard::SmokeFire),
    ("Joe 400 smoke", Hazard::SmokeFire),
    ("Ana 400 smoke kitchen dr", Hazard::SmokeFire),
    ("Ana 2150 smoky kitchen", Hazard::SmokeFire),
    ("Ana 1200 flame upstairs", Hazard::SmokeFire),
    ("Joe 400 smoke tree burning", Hazard::SmokeFire),
    ("Joe 400 smoketree smoke everywhere", Hazard::SmokeFire),
];

/// A count before a hazard, then a street suffix (L-1656): the address strip keeps the hazard.
const COUNTED_HAZARDS: &[(&str, Hazard)] = &[
    ("2 lines down hwy 95", Hazard::PowerLine),
    ("3 lines down road", Hazard::PowerLine),
    ("2 outlets sparking main st", Hazard::Electrical),
    ("3 houses burning oak rd", Hazard::SmokeFire),
    ("2 fires elm st", Hazard::SmokeFire),
    ("2 smokin main st", Hazard::SmokeFire),
    ("stove smokin' road 5", Hazard::SmokeFire),
    ("2 smokn outlets elm st", Hazard::Electrical),
    ("the dryer smokeing 12 smokeing oak rd", Hazard::SmokeFire),
    ("3 flamez oak rd", Hazard::SmokeFire),
    ("400 smoke kitchen dr", Hazard::SmokeFire),
    ("212 garage smoke road", Hazard::SmokeFire),
    ("340 smoke cocina ave", Hazard::SmokeFire),
    ("400 smoke everywhere elm st", Hazard::SmokeFire),
];

/// Real answers to the question, street names made of smoke or flame words included (D-165,
/// D-3438, D-6818): each still skips the screen.
const ADDRESS_ANSWERS: &[&str] = &[
    "Testa 12 Sample Ave",
    "Testa 210 smoke tree",
    "Testa 210 Smoketree",
    "Testa, 210 Smoke Tree, Apt 4",
    "Testa 12 Smoke Sample Ln Apt 4",
    "Testa 100 flame tree dr",
    "Testa 12 burnt store rd",
    "Testa 9 smoky hill rd",
    "Testa 100 Smoketree Test Ave",
    "Testa 2150 Sample",
];

/// Messages whose only 911-list words are a street's name after its house number (D-165,
/// D-3438): no hazard.
const ADDRESS_MESSAGES: &[&str] = &[
    "100 smoketree test ave",
    "my outlet stopped working, i'm at 100 flame tree dr",
    "outlet dead at 12 burnt store rd",
    "cord frayed 9 smoky hill rd",
    "faucet drips at 12 smoke sample ln",
    "faucet drips at 12 smokehouse test ln",
    "faucet drips at 12 smokerise test dr",
    "faucet drips at 12 flamenco test dr",
];

/// The class guard's hazards, each a 911-list match by itself, with the entry it names.
const HAZARD_PHRASES: &[(&str, Hazard)] = &[
    ("gas leak", Hazard::Gas),
    ("smell gas", Hazard::Gas),
    ("gas smell", Hazard::Gas),
    ("propane hissing", Hazard::Gas),
    ("rotten egg smell", Hazard::Gas),
    ("huele a gas", Hazard::Gas),
    ("fuga de gas", Hazard::Gas),
    ("lines down", Hazard::PowerLine),
    ("line down", Hazard::PowerLine),
    ("wires down", Hazard::PowerLine),
    ("wire sparking", Hazard::PowerLine),
    ("power line down", Hazard::PowerLine),
    ("cable caido", Hazard::PowerLine),
    ("outlet sparking", Hazard::Electrical),
    ("outlets smoking", Hazard::Electrical),
    ("panel burning", Hazard::Electrical),
    ("breaker sparking", Hazard::Electrical),
    ("cord smoking", Hazard::Electrical),
    ("co alarm going off", Hazard::CoAlarm),
    ("alarms going off", Hazard::CoAlarm),
    ("house on fire", Hazard::SmokeFire),
    ("kitchen fire", Hazard::SmokeFire),
    ("fires", Hazard::SmokeFire),
    ("flames", Hazard::SmokeFire),
    ("smoking", Hazard::SmokeFire),
    ("smokin", Hazard::SmokeFire),
    ("smoke everywhere", Hazard::SmokeFire),
    ("houses burning", Hazard::SmokeFire),
    ("something burning", Hazard::SmokeFire),
    ("burning smell", Hazard::SmokeFire),
    ("en llamas", Hazard::SmokeFire),
];

/// Numbers a hazard is written with: counts, and house numbers of 1 to 4 digits.
const NUMBERS: &[&str] = &["1", "2", "3", "12", "95", "400", "2150"];

/// Street suffixes written after a hazard.
const SUFFIXES: &[&str] = &["st", "rd", "hwy", "dr", "ave", "ln", "road"];

/// Every street shape the class guard writes `hazard` in with `number`: the number and the
/// hazard alone, before a suffix, before a suffix and a highway number, before a street name and
/// a suffix, after "at", and each of those after a first name.
fn shapes(number: &str, hazard: &str) -> Vec<String> {
    let mut bare = vec![format!("{number} {hazard}")];
    for suffix in SUFFIXES {
        bare.push(format!("{number} {hazard} {suffix}"));
        bare.push(format!("{number} {hazard} {suffix} 95"));
        bare.push(format!("{number} {hazard} main {suffix}"));
        bare.push(format!("at {number} {hazard} {suffix}"));
    }
    let named: Vec<String> = bare.iter().map(|t| format!("Ana {t}")).collect();
    bare.into_iter().chain(named).collect()
}

/// TD-INT-42 (D-7400, L-1847): a name, a number of any length and a hazard is not her answer; it is
/// screened as any reply and opens the 911 text.
#[test]
fn td_int_42_a_short_hazard_after_a_name_and_number_is_screened() {
    for (text, hazard) in SHORT_HAZARDS {
        assert!(!reads_as_address(text), "{text} skipped the screen");
        assert_eq!(check(text, false), Check::Match(*hazard), "{text}");
    }
}

/// TD-INT-40 (D-7400, L-1656): a count before a hazard and a street suffix keeps the hazard.
#[test]
fn td_int_40_a_count_before_a_hazard_and_a_suffix_keeps_it() {
    for (text, hazard) in COUNTED_HAZARDS {
        assert_eq!(check(text, false), Check::Match(*hazard), "{text}");
    }
}

/// TD-INT-40, TD-INT-42 (D-165, D-3438, D-6818, D-7400): real addresses still skip the screen
/// and still name no hazard.
#[test]
fn td_int_42_real_addresses_still_skip_the_screen() {
    for answer in ADDRESS_ANSWERS {
        assert!(reads_as_address(answer), "{answer} is her answer");
    }
    for message in ADDRESS_MESSAGES {
        assert_eq!(check(message, false), Check::Clear, "{message}");
    }
}

/// Whether `text` hides `hazard`: it no longer matches that entry, or it reads as her answer.
fn hidden(text: &str, hazard: Hazard) -> bool {
    check(text, false) != Check::Match(hazard) || reads_as_address(text)
}

/// Class guard (TD-INT-40, TD-INT-42, D-7400): every hazard phrase, in every number and street
/// shape, still matches its own entry and is never read as her name-and-address answer.
#[test]
fn td_int_40_42_no_address_shape_hides_a_hazard() {
    for (phrase, hazard) in HAZARD_PHRASES {
        assert_eq!(
            check(phrase, false),
            Check::Match(*hazard),
            "{phrase} alone"
        );
    }
    let missed: Vec<String> = HAZARD_PHRASES
        .iter()
        .flat_map(|(phrase, hazard)| {
            NUMBERS
                .iter()
                .flat_map(move |number| shapes(number, phrase))
                .filter(move |text| hidden(text, *hazard))
        })
        .collect();
    assert!(
        missed.is_empty(),
        "hazards hidden by an address shape: {missed:#?}"
    );
}
