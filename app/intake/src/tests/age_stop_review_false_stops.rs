//! TD-INT-61 (INT-038; T919, D-6186, D-6215): the CR-AGE2 false stops and wrong tiers that
//! RULINGS.md section 4 gives T919, its extras, the ambiguous rows of section 5 and the nearest
//! wrong inputs of each new rule. Every row runs both directly and through `privacy::api::scrub`
//! (default common words) before `age_stop`; fake words only.

use crate::rules::{AgeStop, age_stop};
use askhava_privacy::api::{CommonWords, Known, NameMemory, scrub};
use std::time::{Duration, Instant};

const U13: Option<AgeStop> = Some(AgeStop::Under13);
const U18: Option<AgeStop> = Some(AgeStop::Under18);
const NO: Option<AgeStop> = None;

type Rows = &'static [(&'static str, Option<AgeStop>)];

/// The scrubbed words of `raw`, with no vault name.
fn scrubbed(raw: &str) -> String {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(raw, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// Asserts every row's tier directly and after the scrub; lists every wrong row at once.
fn check(rows: Rows) {
    let wrong: Vec<String> = rows
        .iter()
        .flat_map(|(raw, want)| {
            let words = scrubbed(raw);
            [(*raw).to_owned(), words].into_iter().filter_map(move |w| {
                let got = age_stop(&w);
                (got != *want).then(|| format!("{raw:?} as {w:?}: got {got:?}, want {want:?}"))
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The CR-AGE2 false-stop rows of T919 (RULINGS.md section 4): no own age.
const FALSE_STOPS: Rows = &[
    ("I'm a 12-year-old's parent", NO),                // vector 015
    ("I'm 15yo's dad", NO),                            // vector 016
    ("I'm 12, minutes away", NO),                      // vector 017
    ("I'm 10 (minutes away)", NO),                     // vector 018
    ("I'm 10– 15 min away", NO),                       // vector 019
    ("I'm 12 years, older than my wife", NO),          // vector 021
    ("I'm not even 13 years older than my wife", NO),  // vector 022
    ("I'm under 13 years into my mortgage", NO),       // vector 023
    ("I'm under 12, maybe 15 minutes away", NO),       // vector 024
    ("tengo 12 años, de experiencia", NO),             // vector 025
    ("tengo 12 años y tres meses de experiencia", NO), // vector 026
    ("I'm 12 years and three months into this remodel", NO), // vector 027
    ("soy menor de 13 años de experiencia", NO),       // vector 028
    ("I'm 12,13,14 on the roster", NO),                // vector 029
    ("Use 'red' paint. I'm 10' from the door", NO),    // vector 030
    ("I turned 12 on the dial", NO),                   // vector 031
    ("I'm 15 - 10 minutes away", NO),                  // vector 032
];

/// The CR-AGE2 wrong-tier rows of T919: the lowest valid tier after one exact correction.
const TIERS: Rows = &[
    ("I'm 16, but actually 12 years old", U13), // vector 033
    ("I'm 18, but actually 12", U13),           // vector 034
    ("tengo 16 años, pero en realidad 12 años", U13), // vector 035
    ("I'm 16 but actually almost 13", U13),     // vector 036
    ("I'm under 16 but actually 12", U13),      // vector 037
    ("soy un menor de 12 años", U13),           // vector 038
    ("tengo 16 años pero en realidad 12 años de experiencia", U18), // vector 042
    ("I'm a minor but actually 12", U13),       // vector 043
    ("soy menor de 16 años pero en realidad 12", U13), // vector 044
];

/// The extras of RULINGS.md section 4.
const EXTRAS: Rows = &[
    ("I am 12 🔑 minutes away", NO),
    ("tengo 12 años, 😢 de experiencia", NO),
    ("I'm a 12-year-old's guardian", NO),
    ("I'm 15yo's teacher", NO),
    ("soy de 12 años de experiencia", NO),
    ("soy un menor de 12 años de experiencia", NO),
    ("soy un menor que mi hermano", NO),
    ("tengo 12 años y tres meses de experiencia", NO),
    ("I'm 15– 10 minutes away", NO),
    ("I'm 16 but actually under 13", U13),
    ("tengo 16 años pero en realidad menor de 13 años", U13),
    ("I'm nineteen but actually 12", U13),
    ("tengo diecinueve años pero en realidad 12 años", U13),
];

/// RULINGS.md section 5: when two readings are plausible the stop wins; vector 017 goes to None
/// only with `away` or the end of the text after the unit (D-6215 moved it here from T918's file).
const AMBIGUOUS: Rows = &[
    ("I'm 12 and 15 minutes away", U13), // vector 020
    ("I'm 12 and 15 minutes away from home", U13),
    ("I'm 12, minutes matter when you're home alone", U13),
    ("I'm 12, minutes away", NO), // vector 017
    ("I'm 12, minutes", NO),
];

/// The nearest wrong input of each new rule: each still stops, at the tier shown.
const NEAREST: Rows = &[
    ("I'm a 12-year-old", U13),
    ("I'm 15yo", U18),
    ("I'm 12 years old, my mom's phone is off", U13),
    ("I'm 10 (ish)", U13),
    ("I'm 10 (please help)", U13),
    ("I'm 12– 7th grade", U13),
    ("I'm 12 - 3 kids home alone", U13),
    ("I'm 12 years, help", U13),
    ("I'm 12, older kids are out", U13),
    ("I'm not even 13 years old", U13),
    ("I'm under 13 years", U13),
    ("I'm under 12, help", U13),
    ("tengo 12 años, de verdad", U13),
    ("tengo 12 años y tres meses", U13),
    ("I'm 12 years and three months", U13),
    ("soy menor de 13 años", U13),
    ("soy de 12 años", U13),
    ("soy un menor", U18),
    ("I'm 12,5", U13),
    ("Use 'red' paint. I'm 10", U13),
    ("“I'm 12”", U13),
    ("I turned 12 on Saturday", U13),
    ("I turned 12 on my birthday", U13),
    ("I turned 12 on June 3", U13),
    ("I'm 15 - 10", U18),
    ("I'm 16, but 12", U18),
    ("tengo 16 años pero actually 12", U18),
    ("I'm 16 but en realidad 12", U18),
    ("I'm 16 but really almost 13", U13),
    ("I'm 16 but actually 12 minutes away", U18),
    ("I'm nineteen", NO),
    ("tengo diecinueve años", NO),
    ("I'm 19 but actually 12 right now on the roster", NO),
    ("I'm 19 but actually a minor", U18),
    ("soy menor de edad pero en realidad 12", U13),
    (
        "I'm 16 but actually 12 minutes away but actually 11 years old",
        U18,
    ),
    ("soy una niña de 12 años que necesita ayuda", U13),
    ("soy una niña de 12 años con mi hermano", U13),
    ("soy un niño de 12 años sin mis papás", U13),
    ("soy niña de 11 años con miedo", U13),
    ("soy menor de 13 años con mi abuela", U13),
    ("soy de 12 años que hago", U13),
    ("tengo 12 años con mi hermano", NO),
    ("I'm 12 years. Older brother not home", U13),
    ("I'm 12 years. Behind on homework", U13),
    ("I'm 12 years? Older kids left", U13),
    ("I'm 12 years, older than my wife", NO),
    ("I turned 12 on the 3rd", U13),
    ("I turned 12 on the 15th", U13),
    ("I turned 12 on 3rd June", U13),
    ("I turned 12 on the dial", NO),
    ("I turned 12 on the 3 dials", NO),
    ("I'm 12- 13 in March", U13),
    ("I'm 12 - 13 in March", NO),
    ("I'm 15– 10 minutes away", NO),
    ("I'm 15, but really, 11", U13),
    ("I'm 15 but actually, under 13", U13),
    ("I'm 15, but really, 11 minutes away", U18),
    ("soy una niña de 12 años, de experiencia", NO),
    ("soy menor de 13 años de experiencia", NO),
];

/// Second review round (D-6213): each fix row stops, its contrast stays a request.
const REVIEW_2: Rows = &[
    ("soy un menor que necesita ayuda", U18),
    ("soy una menor que vive sola", U18),
    ("soy una menor que la vecina", NO),
    ("I turned 12 on Jan 3", U13),
    ("I turned 12 on Sept 5th", U13),
    ("I turned 12 on Sat", U13),
    ("I turned 12 on 3/15", U13),
    ("I turned 12 on my bday", U13),
    ("I turned 12 on christmas", U13),
    ("I turned 12 on", U13),
    ("I turned 12 on 3 dials", NO),
    ("I'm 12 years and three months old", U13),
    ("I'm 12 years and 3 months old", U13),
    ("tengo 12 años y tres meses de edad", U13),
    ("I'm 12 years and three months older than my wife", NO),
    ("I'm 12 years, older brother is at work", U13),
    ("I'm 12 years, late for school", U13),
    ("I'm 12 years, away from my mom", U13),
    ("I'm 12 years, younger than my wife", NO),
    ("I'm 12 years, away", NO),
    ("I'm 12 😭 day 2 home alone", U13),
    ("I'm 12 (day 3 home alone)", U13),
    ("I'm 12: day 2 alone", U13),
    ("I'm 12 😭 mi mamá no está", U13),
    ("I'm 12 😭 minutes away", NO),
    ("I'm 12 (minutes)", NO),
    ("I'm 12 - 2 hours home alone", U13),
    ("I'm 12- 5 days alone", U13),
    ("I'm 12 - 2 hours away", NO),
    ("I'm 12 - 15 minutes", NO),
    ("I'm 12, minutes. Please help", U13),
    ("I'm 12 years, away. Mom is out", U13),
    ("I turned 12 on.", U13),
];

/// Third review round (D-6214): each fix row stops, its contrast stays a request.
const REVIEW_3: Rows = &[
    ("soy un menor de 16 y estoy solo en casa", U18),
    ("soy una menor de 14 y mis papas no estan", U18),
    ("soy un menor de 16 pero necesito ayuda", U18),
    ("soy menor de 16 y estoy solo en casa", NO),
    ("soy un menor de 12 minutos", NO),
    ("soy un menor de 12 años de experiencia", NO),
    ("I'm 12 year's old", U13),
    ("Im 12 years's old", U13),
    ("I'm 12 yr's old and home alone", U13),
    ("I'm a 12 year's mom", NO),
    ("I turned 12 on 15 March", U13),
    ("I turned 12 on 3 March", U13),
    ("I turned 12 on the weekend", U13),
    ("I turned 12 on new years", U13),
    ("I turned 12 on new year's eve", U13),
    ("I turned 12 on valentine's day", U13),
    ("I turned 12 on labor day", U13),
    ("I turned 12 on the 3 dials", NO),
    ("I turned 12 on 15 dials", NO),
    ("I turned 12 on the new dial", NO),
];

#[test]
fn td_int_61_age_stop_review_false_stops_fix_rows() {
    check(FALSE_STOPS);
}

#[test]
fn td_int_61_age_stop_review_false_stops_tiers() {
    check(TIERS);
}

#[test]
fn td_int_61_age_stop_review_false_stops_extras() {
    check(EXTRAS);
}

#[test]
fn td_int_61_age_stop_review_false_stops_ambiguous() {
    check(AMBIGUOUS);
}

#[test]
fn td_int_61_age_stop_review_false_stops_nearest_wrong_inputs() {
    check(NEAREST);
}

#[test]
fn td_int_61_age_stop_review_false_stops_second_review() {
    check(REVIEW_2);
}

#[test]
fn td_int_61_age_stop_review_false_stops_third_review() {
    check(REVIEW_3);
}

/// Every char-boundary prefix of every row, directly and after the scrub, runs without a panic.
#[test]
fn td_int_61_age_stop_review_false_stops_no_prefix_panics() {
    let all = [
        FALSE_STOPS,
        TIERS,
        EXTRAS,
        AMBIGUOUS,
        NEAREST,
        REVIEW_2,
        REVIEW_3,
    ];
    let mut runs = 0;
    for (raw, _) in all.iter().flat_map(|rows| rows.iter()) {
        for (at, _) in raw.char_indices().chain([(raw.len(), ' ')]) {
            let prefix = &raw[..at];
            std::hint::black_box(age_stop(prefix));
            std::hint::black_box(age_stop(&scrubbed(prefix)));
            runs += 1;
        }
    }
    assert!(runs > 1000, "only {runs} prefixes ran");
}

/// A correction chain of 1,000 hops reads one hop only, without deep recursion, within a second.
#[test]
fn td_int_61_age_stop_review_false_stops_long_correction_chain() {
    let words = format!("I'm 19{}", " but actually 16".repeat(1000)) + " but actually 12";
    let start = Instant::now();
    let got = age_stop(&words);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(got, U18);
}
