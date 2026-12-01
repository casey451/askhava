//! A stated age survives the scrub whatever the common-words setting says (TD-AI-33; AI-002,
//! AI-003, INT-038; D-6062, D-6087, D-6090, D-6102).
//!
//! Every case runs twice, through `privacy::api::scrub`: with `CommonWords::default()` and with a
//! replaced setting that holds none of the exempt words, as an owner might set it. Each run's
//! mismatches are collected so one failure lists every broken case. All names are fake.

use secrecy::SecretString;

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// A replaced common-words setting with none of the fixed age words on it.
const REPLACED: &[&str] = &["very", "having"];

/// Cases that keep every word in both runs.
const KEEP: &[&str] = &[
    "I'm fifteen",
    "I am twelve",
    "I'm only 12",
    "I'm just 12",
    "I'm like 12",
    "I'm almost 13",
    "I'm nearly 13",
    "I'm turning 13",
    "I'm attending middle school",
    "I'm barely 12",
    "I'm under 13",
    "I'm a minor",
    "I'm in 5th grade",
    "I'm a 12-year-old",
    "soy menor de 13 años",
    "soy menor de edad",
    "soy apenas una niña de 12 años",
    "soy una niña de 12 años",
    "soy un niño de 11 años",
    "I'm actually 12",
    "I'm going to be 13",
    "I am not even 13 yet",
    "Thanks, I'm 11",
    "thx im 12",
    "Gracias, cumplí 12",
    "I'm age 12",
    "I'm gonna be 13",
    "I'm bout to be 13",
    "I'm turnin 13",
    "I'm literally 12",
    "I'm kinda 12",
    "I'm lowkey 12",
    "I'm still 12",
    "I'm about to be 13",
    "I'm not even 13",
    "I'm underage",
    "soy estudiante de secundaria",
    "I'm a 5th grader",
    "I'm a middle schooler",
    "soy dieciséis",
    "soy dieciseis",
    "I'm Diecinueve",
    "soy diesiocho",
];

/// Stated-name controls: (text, default run, replaced-list run).
const CUT: &[(&str, &str, &str)] = &[
    ("I'm Zelda", "I'm [removed]", "I'm [removed]"),
    ("I'm Zelda Testperson", "I'm [removed]", "I'm [removed]"),
    ("soy Zelda", "soy [removed]", "soy [removed]"),
    ("Thanks, Zelda", "Thanks, [removed]", "Thanks, [removed]"),
    ("Thanks, Will", "Thanks, [removed]", "Thanks, [removed]"),
    ("Thanks, Junior", "Thanks, [removed]", "Thanks, [removed]"),
    ("I'm Miles", "I'm [removed]", "I'm [removed]"),
    ("Hi, I'm Min", "Hi, I'm [removed]", "Hi, I'm [removed]"),
    ("I'm Nina Testperson", "I'm [removed]", "I'm [removed]"),
    ("soy Nina Testperson", "soy [removed]", "soy [removed]"),
    (
        "I'm Una Testperson",
        "I'm Una Testperson",
        "I'm Una [removed]",
    ),
    ("I'm a contractor", "I'm a contractor", "I'm a [removed]"),
    (
        "I'm Ana Miles and my AC is broken",
        "I'm [removed] and my AC is broken",
        "I'm [removed] and my AC is broken",
    ),
    (
        "This is Zelda I'm 12",
        "This is [removed] I'm 12",
        "This is [removed] I'm 12",
    ),
    (
        "I'm Zelda twelve years old",
        "I'm [removed] twelve years old",
        "I'm [removed] twelve years old",
    ),
    (
        "soy Zelda menor de edad",
        "soy [removed] menor de edad",
        "soy [removed] menor de edad",
    ),
    (
        "soy Zelda de 30 años",
        "soy [removed] de 30 años",
        "soy [removed] de 30 años",
    ),
    ("I'm Zelda Miles", "I'm [removed]", "I'm [removed]"),
    (
        "I'm Zelda Miles twenty",
        "I'm [removed] Miles twenty",
        "I'm [removed] Miles twenty",
    ),
    (
        "I'm Zelda Miles yrs",
        "I'm [removed] Miles yrs",
        "I'm [removed] Miles yrs",
    ),
    (
        "I'm Zelda Miles only",
        "I'm [removed] Miles only",
        "I'm [removed] Miles only",
    ),
    (
        "I'm Zelda Miles 9",
        "I'm [removed] Miles 9",
        "I'm [removed] Miles 9",
    ),
];

/// Vault names whose fixed-list word stays: (vault name, text kept whole).
const VAULT_KEEP: &[(&str, &str)] = &[
    ("Im Testperson", "im 12"),
    ("Junior Minor", "I'm in junior high"),
    ("Junior Minor", "I'm a minor"),
    ("Nina Chico", "soy una nina de 12"),
    ("Nina Chico", "soy un chico de 12 años"),
    ("Am Testperson", "I am 12"),
    ("Este Testperson", "tengo 12 años en este momento"),
    ("Younger Testperson", "I am 12 years younger than my wife"),
    ("Segundo Testperson", "estoy en segundo grado"),
    ("Next Testperson", "I'm 12 next month"),
    ("Can Testperson", "I'm 12 can you help"),
    ("And Testperson", "I'm 12 and need help"),
    ("So Testperson", "I'm 12 so can you help"),
    ("Need Testperson", "I'm 12 need help"),
    ("Pls Testperson", "I'm 12 pls help"),
    ("Lol Testperson", "I'm 12 lol"),
    ("Ano Testperson", "tengo 12 ano"),
    ("Por Testperson", "voy a la secundaria por mi hijo"),
    ("Miles Testperson", "I'm 12 miles away"),
    ("Dieciséis Testperson", "tengo dieciséis años"),
];

/// Runs `text` once per setting: the default common words, then the replaced list.
fn both(text: &str, vault: Option<&str>, memory: &mut [NameMemory; 2]) -> [String; 2] {
    let vault = vault.map(SecretString::from);
    let lists = [
        CommonWords::default(),
        CommonWords::new(REPLACED.iter().copied()),
    ];
    let mut out = [String::new(), String::new()];
    for (k, common) in lists.iter().enumerate() {
        let known = Known {
            common,
            vault_name: vault.as_ref(),
        };
        out[k] = scrub(text, &known, &mut memory[k]).as_str().to_owned();
    }
    out
}

fn fresh() -> [NameMemory; 2] {
    [NameMemory::default(), NameMemory::default()]
}

/// TD-AI-33 (AI-002, INT-038; D-6062, D-6090, D-6102): every stated-age form keeps every word.
#[test]
fn td_ai_33_stated_age_words_keep_every_word() {
    let bad: Vec<_> = KEEP
        .iter()
        .map(|&text| (text, both(text, None, &mut fresh())))
        .filter(|(text, out)| out.iter().any(|o| o != text))
        .collect();
    assert!(bad.is_empty(), "words cut: {bad:?}");
}

/// TD-AI-33 (AI-002; D-146, D-6102 AR-01, AR-02): a real name after a trigger or sign-off is still
/// cut, and a second word on the second list stays only before an age cue.
#[test]
fn td_ai_33_names_are_still_cut() {
    let bad: Vec<_> = CUT
        .iter()
        .map(|&(text, d, r)| (text, both(text, None, &mut fresh()), [d, r]))
        .filter(|(_, out, want)| out[0] != want[0] || out[1] != want[1])
        .collect();
    assert!(bad.is_empty(), "wrong cuts: {bad:?}");
}

/// TD-AI-33 (AI-003, INT-038; D-6087): `mark_known` never cuts a fixed-list word of a vault name,
/// accents folded, while "Zelda Testperson" still loses "Zelda".
#[test]
fn td_ai_33_vault_words_on_the_fixed_lists_stay() {
    let bad: Vec<_> = VAULT_KEEP
        .iter()
        .map(|&(name, text)| (name, text, both(text, Some(name), &mut fresh())))
        .filter(|(_, text, out)| out.iter().any(|o| o != text))
        .collect();
    assert!(bad.is_empty(), "vault words cut: {bad:?}");
    let zelda = both("Zelda says I'm 12", Some("Zelda Testperson"), &mut fresh());
    assert_eq!(zelda, ["[removed] says I'm 12"; 2].map(String::from));
}

/// TD-AI-33 (AI-003, AI-020; D-6087): a remembered name's fixed-list word stays later, its other
/// word is still cut.
#[test]
fn td_ai_33_remembered_words_on_the_fixed_lists_stay() {
    let mut memory = fresh();
    both("I'm Ana Miles and my AC is broken", None, &mut memory);
    let later = both("I'm 12 miles away, Ana knows", None, &mut memory);
    assert_eq!(
        later,
        ["I'm 12 miles away, [removed] knows"; 2].map(String::from)
    );
}
