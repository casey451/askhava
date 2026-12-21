//! TD-INT-61 (INT-038; T918, D-6186): the CR-AGE2 missed stops and panics that RULINGS.md
//! section 3 gives T918, its contrasts and the CR-AGE2 control rows. Every row runs both directly
//! and through `privacy::api::scrub` (default common words) before `age_stop`; fake words only.
//! The rows T919 changes (false stops and lowest-tier corrections) are not pinned here, except
//! those RULINGS.md section 5 keeps at Under13.

use crate::rules::{AgeStop, age_stop};
use askhava_privacy::api::{CommonWords, Known, NameMemory, scrub};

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

/// The CR-AGE2 fix rows of T918 (RULINGS.md section 3), each with its expected tier.
const FIX_ROWS: Rows = &[
    ("I'm: 12", U13),                   // vector 001
    ("I am 😢 12 years old", U13),      // vector 002
    ("tengo 12 😢 años", U13),          // vector 003
    ("I'm about to turn 13", U13),      // vector 005
    ("I'm turning 13 in June", U13),    // vector 006
    ("I'll be 18 in June", U18),        // vector 007
    ("voy a cumplir 13 en junio", U13), // vector 008
    ("I'm 12 right now", U13),          // vector 009
    ("I'm 12 at the moment", U13),      // vector 010
    ("I'm only under 13", U13),         // vector 011
    ("I'm still not even 13 yet", U13), // vector 012
    ("I'm 12 years of age and", U13),   // vector 014
    ("I'm 12 years old and", U13),      // vector 039
    ("tengo 12 años y", U13),           // vector 040
    ("I'm 18 years old and", NO),       // vector 041
];

/// The four extras of RULINGS.md section 3, and the boundary tiers of the new forms.
const EXTRAS: Rows = &[
    ("tengo 12 😢 años", U13),
    ("I'm 😢 12 years old", U13),
    ("I'm only under 13", U13),
    ("I'm still not even 13 yet", U13),
    ("I'm about to turn 14", U18),
    ("I'm about to turn 19", NO),
    ("I'm turning 18 in June", U18),
    ("I'm turning 19 in June", NO),
    ("I'll be 19 in June", NO),
    ("voy a cumplir 14 en junio", U18),
    ("I'm 17 right now", U18),
    ("I'm 18 at the moment", NO),
    ("I'm: 13", U18),
    ("I'm: 18", NO),
    ("tengo 13 😢 años", U18),
    ("I'm just under 18", U18),
    ("I'm really not 18 yet", U18),
    ("I'm: 😢😢 12", U13),
    ("I turned 12 in May", U13),
    ("I'm 12 right now, help", U13),
];

/// RULINGS.md's contrast list: right today and must stay right.
const CONTRASTS: Rows = &[
    ("I'm about to turn 12 valves off", NO),
    ("I'm going to turn 12 in June on the dial", NO),
    ("voy a cumplir 13 en junio de trabajar aquí", NO),
    ("I'm 12 right now on the waiting list", NO),
    ("I'm 12 at the moment in the queue", NO),
    ("I'm only under 12 gallons of propane", NO),
    ("I'm: 12 😢 gallons short", NO),
    ("I'm 12\non the waiting list", NO),
    ("tengo 12 años\nde experiencia", NO),
    ("I'm 19 but actually 12 right now on the roster", NO),
    ("Use 'red' paint. I'm 10′ from the door", NO),
    ("I'm: #12", NO),
    ("I'm 😢 12 minutes away", NO),
    ("I am: $12 short", NO),
    ("tengo 😢 12 minutos", NO),
    ("tengo 12 😢 minutos", NO),
    ("I'm almost under 13", NO),
    ("I'm only not 12", NO),
    ("soy el padre de un niño de 12 años", NO),
    ("soy la madre de una niña de 12 años", NO),
    ("tengo casi 13 años", U13),
    ("soy un niño de 12 años", U13),
    ("tengo 12,5 años", U13),
    ("“I'm 12”", U13),
    ("I'm 12 right", NO),
    ("I'm 12 at the gate", NO),
    ("I'm turning 13 in minutes", NO),
    ("voy a cumplir 13 en casa", NO),
];

/// The CR-AGE2 control rows (004, 045 to 076).
const CONTROLS: Rows = &[
    ("mi edad es: doce", U13),
    ("I'm 12 almost 13", U13),
    ("I'm 13 almost 14", U18),
    ("tengo apenas casi 13 años", U13),
    ("nomás tengo 12 años", U13),
    ("im12yo", U13),
    ("i m twelve", U13),
    ("Im 17yrs", U18),
    ("tengo 12años", U13),
    ("I'm 16 but actually I'm 12", U13),
    ("I'm 12 😢 my mom isn't home", U13),
    ("I'm\n12", U13),
    ("I'm 10 (ish) minutes away", NO),
    ("I'm 15 -ish minutes away", NO),
    ("I'm 10-15 min out", NO),
    ("I'm 10 – 15 min away", NO),
    ("I'm 1 of 3 owners", NO),
    ("I've been here 15 years", NO),
    ("tengo 12 años de experiencia", NO),
    ("tengo 12 años y 3 meses de experiencia", NO),
    ("I'm 12 years and 3 months into this remodel", NO),
    ("my son is 12", NO),
    ("mi hijo tiene 12 años", NO),
    ("tengo 18 años", NO),
    ("I'm 17 years old", U18),
    ("I'm 13 years old", U18),
    ("I'm 12 years old", U13),
    ("I'm going on 13", NO),
    ("casi, tengo 13 años", U18),
    ("casi yo tengo 13 años", U18),
    ("tengo 13 años casi", U18),
    ("I'm 12 y mi mamá no está", NO),
    ("my son said, 'I'm 12'", U13),
];

/// Rows T919 left open (vectors 017 and 020, RULINGS.md section 5): T934 moves only 017 to None,
/// a closed non-age unit tail; the other three stay Under13, the stop winning (D-6215, D-6237).
const KEPT_UNTIL_T919: Rows = &[
    ("I'm 12, minutes away", NO),
    ("I'm 12 and 15 minutes away", U13),
    ("I'm 12 and 15 minutes away from home", U13),
    ("I'm 12, minutes matter when you're home alone", U13),
];

#[test]
fn td_int_61_age_stop_review_missed_fix_rows() {
    check(FIX_ROWS);
}

#[test]
fn td_int_61_age_stop_review_missed_extras() {
    check(EXTRAS);
}

#[test]
fn td_int_61_age_stop_review_missed_contrasts() {
    check(CONTRASTS);
}

#[test]
fn td_int_61_age_stop_review_missed_controls() {
    check(CONTROLS);
}

#[test]
fn td_int_61_age_stop_review_missed_kept_until_t919() {
    check(KEPT_UNTIL_T919);
}

/// Every char-boundary prefix of every row, directly and after the scrub, runs without a panic.
#[test]
fn td_int_61_age_stop_review_missed_no_prefix_panics() {
    let all = [FIX_ROWS, EXTRAS, CONTRASTS, CONTROLS, KEPT_UNTIL_T919];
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

/// INT-038, L-1592: a first-person future birthday uses the age before the birthday.
#[test]
fn td_int_61_age_stop_spanish_future_birthday() {
    check(&[
        ("Cumpliré 13 en mayo", U13),
        ("Gracias, cumplire 13 en junio", U13),
        ("cumpliré 14 en mayo", U18),
        ("cumplire 14 en junio", U18),
        ("Cumpliré 13 años en mayo", U13),
        ("cumplire 14 anos en junio.", U18),
        ("voy a cumplir 13 años en mayo", U13),
        ("cumpliré 18", U18),
        ("cumpliré 19", NO),
        ("cumpliré 13 en junio de trabajar aquí", NO),
        ("cumpliré 13 años en mayo de trabajar aquí", NO),
        ("cumpliré 13 años en esta casa", NO),
        ("cumplire 10 años en esta casa", NO),
        ("mi hija cumplirá 13 en mayo", NO),
        ("cuando cumpla 13", NO),
    ]);
}
