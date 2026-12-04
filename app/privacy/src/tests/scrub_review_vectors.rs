//! The CR-SCRUB review vectors (TD-AI-34; AI-002, INT-038; D-6166, D-6174, D-6176): the age
//! guard never lets a phone or address through, and keeps the own-age forms it used to lose.
//!
//! Every case runs through `privacy::api::scrub` twice, with `CommonWords::default()` and with a
//! replaced list, and its whole normalized output is compared exactly. `REGRESSIONS` each failed
//! on main 313cff1e in at least one run; `CONTROLS` pass on main and after. All names, streets,
//! codes and phones are fake (555-01xx).

use std::time::{Duration, Instant};

use proptest::prelude::*;

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// Regression vectors (S01 to S07, S09 to S18, S22, S23) and the exact output each must give.
const REGRESSIONS: &[(&str, &str)] = &[
    ("I'm 55 5 0142", "I'm [removed]"),
    ("I'm 55. 5 0142", "I'm [removed]"),
    ("I'm five five five zero one four two", "I'm [removed]"),
    ("I'm 12 5 0142", "I'm [removed]"),
    ("I'm 5, 5, 5, 5, 1, 4, 2.", "I'm [removed]"),
    ("I'm 12, 13, 14, 5", "I'm [removed]"),
    ("I'm 12 double 5 0142", "I'm [removed]"),
    ("I'm 12 dash 5 0142", "I'm [removed]"),
    ("I'm 20 Sample St", "I'm [removed]"),
    ("1234. Sample St", "[removed]"),
    ("Address: 1234. Sample", "Address: [removed]"),
    ("calle Sample\nNorte 1234", "calle [removed]"),
    ("avenida Sample\nNorte 1234", "avenida [removed]"),
    ("camino Sample\nNorte 1234", "camino [removed]"),
    ("1234 N.\nSample St", "[removed]"),
    (
        "Gate code: 12 34 years old",
        "Gate code: [removed] years old",
    ),
    ("I'm 12. At example.com", "I'm 12. [removed]"),
    ("Gate code 12\u{2013}34", "Gate code [removed]"),
    ("Gate code 12\u{2014}34", "Gate code [removed]"),
    ("Gate code 12\u{2212}34", "Gate code [removed]"),
    ("Gate code 12\u{2011}34", "Gate code [removed]"),
    ("Gate code 12\u{2010}34", "Gate code [removed]"),
    ("55\u{2013}5 0142", "[removed]"),
    ("55\u{2014}5 0142", "[removed]"),
    ("I'm five and five five zero one four two", "I'm [removed]"),
    (
        "tengo cinco y cinco cinco cero uno cuatro dos",
        "tengo [removed]",
    ),
    ("I'm 15 and 5 0142", "I'm [removed]"),
    ("I'm 15 then 5 0142", "I'm [removed]"),
    ("tengo 15 luego 5 0142", "tengo [removed]"),
];

/// Own-age forms (S10 to S17) that keep every word after each street prefix; `\n` is rendered as
/// a space. Each failed on main after at least one prefix.
const PREFIXED: &[(&str, &str)] = &[
    ("im 12yrs old", "im 12yrs old"),
    ("I am 12yo", "I am 12yo"),
    ("I'm 12y/o", "I'm 12y/o"),
    ("tengo 12años", "tengo 12años"),
    ("tengo solamente 12 años", "tengo solamente 12 años"),
    ("I have 12 years old", "I have 12 years old"),
    ("estoy por cumplir 13", "estoy por cumplir 13"),
    ("I'm Zelda, 12 years old", "I'm [removed] 12 years old"),
    ("I'm in\n7th grade", "I'm in 7th grade"),
];

/// Green controls: each passes on main 313cff1e and after (S08 kept by rule, D-6090, D-6102).
const CONTROLS: &[(&str, &str)] = &[
    ("I'm 12 555 0142", "I'm 12 [removed]"),
    ("I'm 12. 555-0142", "I'm 12. [removed]"),
    ("I am 12 Sample St", "I am 12 [removed]"),
    ("I'm 12, 13, 14, 15?", "I'm 12, 13, 14, 15?"),
    ("I'm 12 5 014", "I'm 12 5 014"),
    ("I'm 19 Sample St", "I'm 19 [removed]"),
    ("1234? Sample St", "1234? [removed]"),
    ("I'm 12.\n5 0142", "I'm 12. 5 0142"),
    ("I'm 12 and 13", "I'm 12 and 13"),
    ("tengo 12 y 13 años", "tengo 12 y 13 años"),
    ("I'm 12, 13, 14 and 15?", "I'm 12, 13, 14 and 15?"),
];

/// TD-INT-61 own-age forms, each with its exact output after a street prefix: a stated name in
/// the form is cut, its lead, number and unit (or school words) kept (D-6174).
const AGE_FORMS: &[(&str, &str)] = &[
    ("I'm fifteen", "I'm fifteen"),
    ("I'm only 12", "I'm only 12"),
    ("My age is 11", "My age is 11"),
    ("I just turned 12", "I just turned 12"),
    ("I'm 12, please help", "I'm 12, please help"),
    ("tengo doce años", "tengo doce años"),
    ("I'm 12 years old now", "I'm 12 years old now"),
    ("I'm 12.5", "I'm 12.5"),
    ("tengo 12,5 años", "tengo 12,5 años"),
    ("I'm a 12-year-old", "I'm a 12-year-old"),
    ("I'm 11-years-old", "I'm 11-years-old"),
    ("I'm under 13", "I'm under 13"),
    ("soy menor de 13 años", "soy menor de 13 años"),
    ("I'm a minor", "I'm a minor"),
    ("soy menor de edad", "soy menor de edad"),
    ("tengo casi 13 años", "tengo casi 13 años"),
    ("I'm almost eighteen", "I'm almost eighteen"),
    ("cumplí 12", "cumplí 12"),
    ("soy una niña de 12 años", "soy una niña de 12 años"),
    ("tengo 12 años de edad", "tengo 12 años de edad"),
    ("I'm turning 13", "I'm turning 13"),
    ("I'm actually 12", "I'm actually 12"),
    (
        "I'm going to be 13 next week",
        "I'm going to be 13 next week",
    ),
    ("im 11 btw", "im 11 btw"),
    ("I turned twelve last week", "I turned twelve last week"),
    ("tengo 12 ano", "tengo 12 ano"),
    ("I am not even 13 yet", "I am not even 13 yet"),
    ("I'm 12 y.o.", "I'm 12 y.o."),
    ("im 12yrs old", "im 12yrs old"),
    ("I am 12yo", "I am 12yo"),
    ("tengo 12años", "tengo 12años"),
    ("tengo solamente 12 años", "tengo solamente 12 años"),
    ("I have 12 years old", "I have 12 years old"),
    ("estoy por cumplir 13", "estoy por cumplir 13"),
    ("I'm Zelda, 12 years old", "I'm [removed] 12 years old"),
    (
        "I'm Zelda twelve years old",
        "I'm [removed] twelve years old",
    ),
    ("soy Zelda menor de edad", "soy [removed] menor de edad"),
    ("I'm Zelda under 16", "I'm [removed] under 16"),
    ("I'm in\n7th grade", "I'm in 7th grade"),
];

const PREFIXES: &[&str] = &["calle", "avenida", "camino"];

/// Runs `text` once per setting: the default common words, then a replaced list, each with the
/// time it took.
fn runs(text: &str) -> [(String, Duration); 2] {
    let lists = [CommonWords::default(), CommonWords::new(["very", "having"])];
    lists.map(|common| {
        let known = Known {
            common: &common,
            vault_name: None,
        };
        let start = Instant::now();
        let out = scrub(text, &known, &mut NameMemory::default());
        (out.as_str().to_owned(), start.elapsed())
    })
}

fn both(text: &str) -> [String; 2] {
    runs(text).map(|(out, _)| out)
}

/// Every `(input, want)` whose output differs from `want` in either run.
fn wrong<'a>(cases: impl Iterator<Item = (String, String)> + 'a) -> Vec<(String, [String; 2])> {
    cases
        .map(|(text, want)| (both(&text), text, want))
        .filter(|(out, _, want)| out.iter().any(|o| o != want))
        .map(|(out, text, _)| (text, out))
        .collect()
}

type Cases = &'static [(&'static str, &'static str)];

fn owned(cases: Cases) -> impl Iterator<Item = (String, String)> {
    cases.iter().map(|&(t, w)| (t.to_owned(), w.to_owned()))
}

/// Each form after each street prefix.
fn prefixed(forms: Cases) -> impl Iterator<Item = (String, String)> {
    PREFIXES.iter().flat_map(move |p| {
        forms
            .iter()
            .map(move |(t, w)| (format!("{p} {t}"), format!("{p} {w}")))
    })
}

/// TD-AI-34 (AI-002, INT-038; D-6166, D-6176): phones, addresses, codes and the email beside an
/// age are cut whole, and the own-age forms after a street prefix keep every word.
#[test]
fn td_ai_34_review_regressions_give_the_exact_output() {
    let bad = wrong(owned(REGRESSIONS).chain(prefixed(PREFIXED)));
    assert!(bad.is_empty(), "{} wrong: {bad:?}", bad.len());
}

/// TD-AI-34 (AI-002, INT-038; D-6090, D-6102, D-6174): the controls keep today's output.
#[test]
fn td_ai_34_review_controls_keep_their_output() {
    let bad = wrong(owned(CONTROLS));
    assert!(bad.is_empty(), "wrong: {bad:?}");
}

/// TD-AI-34 (INT-038; D-6174): every TD-INT-61 own-age form after `calle`, `avenida` or `camino`
/// keeps its lead, number and unit or school words, compared exactly.
#[test]
fn td_ai_34_own_age_forms_survive_a_street_prefix() {
    let bad = wrong(prefixed(AGE_FORMS));
    assert!(bad.is_empty(), "{} wrong: {bad:?}", bad.len());
}

/// Checks `text`'s output in each run and that each run took under 5 seconds (S27).
fn timed(text: &str, want: &str) {
    assert_eq!(text.chars().count(), 50_000);
    for (out, took) in runs(text) {
        assert!(out == want, "wrong output for {} chars", text.len());
        assert!(took < Duration::from_secs(5), "one run took {took:?}");
    }
}

/// AI-002 (S27, D-6166): 50,000 characters of neutral words then fake digit tokens scrub in
/// under 5 seconds a run, the digits cut whole.
#[test]
fn td_ai_34_a_long_message_of_words_then_digits_scrubs_fast() {
    let words = "leak ".repeat(5_000);
    let mut text = format!("{words}{}", "555 0101 ".repeat(2_777));
    text.push_str(&" ".repeat(50_000 - text.len()));
    timed(&text, &format!("{}[removed]", words));
}

/// INT-038, AI-002 (D-6176): "I'm 5 " repeated over 50,000 characters keeps every word and
/// scrubs in under 5 seconds a run; the yield check never scans past its own number run.
#[test]
fn td_ai_34_repeated_own_ages_scrub_fast() {
    let mut text = "I'm 5 ".repeat(8_333);
    text.push_str("  ");
    timed(&text, text.trim_end());
}

proptest! {
    /// TD-AI-34 (AI-002, INT-038; D-6166): a 7-digit fake phone after an own-age lead with a
    /// child age, with or without a sentence end or line break between, loses every digit while
    /// the lead and age stay.
    #[test]
    fn td_ai_34_a_phone_after_a_stated_age_is_cut_whole(
        age in 1u8..18,
        line in 0u8..100,
        boundary in 0usize..3,
        split in any::<bool>(),
        lead in 0usize..3,
    ) {
        let lead = ["I'm", "im", "I am"][lead];
        let phone = if split { format!("555 01{line:02}") } else { format!("555-01{line:02}") };
        let sep = [" ", ". ", "\n"][boundary];
        let dot = if boundary == 1 { "." } else { "" };
        let want = format!("{lead} {age}{dot} [removed]");
        for out in both(&format!("{lead} {age}{sep}{phone}")) {
            prop_assert_eq!(&out, &want);
        }
    }
}
