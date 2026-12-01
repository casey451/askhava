//! A stated age survives the street, house, code and digit-run scans, which never cross a sentence
//! end or take an own-age form, while real-shaped addresses and codes are still cut whole
//! (TD-AI-34; AI-002, INT-038; D-6090, D-6102).
//!
//! Every case runs through `privacy::api::scrub` twice: with `CommonWords::default()` and with a
//! replaced list. Each run's mismatches are collected so one failure lists every broken case. All
//! addresses, codes and phones are fake.

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// Cases that keep every word in both runs.
const KEEP_ALL: &[&str] = &[
    "Hay una fuga en la calle. Tengo 12 años",
    "Gate code? I'm 12, 13 next month",
    "Gate code I'm 12, 13 next month",
    "Hay una fuga en la calle tengo 12 años",
    "I'm 12, 13, 14, 15?",
    "Hay una fuga en la calle. Mi edad es 11 años",
    "Hay una fuga en la calle. Acabo de cumplir 12 años",
    "Hay una fuga en la calle, voy a la primaria",
    "Hay una fuga en la calle mi edad es 12 años",
    "Gate code? I turned 12 3 weeks ago",
    "Hay una fuga en la calle. Soy una niña de 11 años",
    "Hay una fuga en la calle. Soy menor de edad",
    "Gate code? I'm under 13",
    "Hay una fuga en la calle. Voy en sexto grado",
    "Hay una fuga en la calle. Ando en la secundaria",
    "gate code. 12 years old, home alone",
    "Gate code? I'm under 13 12",
];

/// (text, the words kept in both runs, the words cut in both runs).
const KEEP: &[(&str, &str, &str)] = &[
    ("I'm 12 years old. Test St", "I'm 12 years old.", "Test St"),
    ("I'm 12. Test St", "I'm 12.", "Test St"),
    (
        "gate code 4821. I'm 12",
        "gate code [removed] I'm 12",
        "4821",
    ),
    (
        "gate code 4821 I'm 12",
        "gate code [removed] I'm 12",
        "4821",
    ),
    (
        "Hay una fuga en la calle\nTengo 12 años",
        "Tengo 12 años",
        "",
    ),
    (
        "Hay una fuga en la calle. Estoy en 5º grado",
        "Estoy en 5o grado",
        "",
    ),
    ("im like 12 lol Test St", "im like 12", "Test St"),
    (
        "I'm only 12 and live on Test St",
        "I'm only 12 and",
        "Test St",
    ),
    (
        "I'm almost 13 years old, Test St",
        "I'm almost 13 years old,",
        "Test St",
    ),
    ("I'm in 6th grade, Test St", "I'm in 6th grade,", "Test St"),
    (
        "I'm 12. 928 555 0134 is my mom's phone",
        "I'm 12. [removed] is my",
        "928 555 0134",
    ),
    (
        "Gate code 4821 12 years old, home alone",
        "[removed] 12 years old",
        "4821",
    ),
    (
        "gate code 48 21 13 years old",
        "[removed] 13 years old",
        "48 21",
    ),
    ("im 12 9285550134", "im 12 [removed]", "9285550134"),
    ("I'm 12, 928-555-0134", "I'm 12, [removed]", "928-555-0134"),
    ("I'm 12 928 555 0134", "I'm 12 [removed]", "928 555 0134"),
    (
        "Hay una fuga en la calle no. Tengo 12 años",
        "Tengo 12 años",
        "",
    ),
    ("I'm only 12 Test St", "I'm only 12 [removed]", "Test St"),
    ("Leak fixed. Test St", "Leak fixed.", "Test St"),
    ("Leak fixed\nTest St", "Leak fixed", "Test St"),
    ("calle Palo Verde. Fuga grande", "Fuga grande", "Palo Verde"),
];

/// (text, the street-name words that must go): every digit and those words are cut in both runs.
const CUT_WHOLE: &[(&str, &str)] = &[
    ("123 N. Test St", "N Test St"),
    ("2150 W. Example Ave.", "W Example Ave"),
    ("I live at 2150 Mesquite", "Mesquite"),
    ("I'm at 2150 Mesquite", "Mesquite"),
    ("calle Palo Verde 1234", "Palo Verde"),
    ("Gate code is 4 4 1 2", ""),
    ("gate code 44 12", ""),
    ("my code: 4821", ""),
    ("Gate code? 4821", ""),
    ("Gate code:\n4821", ""),
    ("Gate code. 4821", ""),
    ("Gate code?\n4 4 1 2", ""),
    ("I live at\n2150 mesquite", "mesquite"),
    ("vivo en\n3301 palo verde", "palo verde"),
    ("calle\nPalo Verde 1234", "Palo Verde"),
    ("Calle Palo Verde No. 1234", "Palo Verde"),
    ("Calle Palo Verde Núm. 1234", "Palo Verde Núm"),
    ("Calle Palo Verde num 1234", "Palo Verde num"),
    ("estoy en el\n3301 palo verde", "palo verde"),
    ("Gate code is:\n4821", ""),
    ("My gate code is\n4 4 1 2", ""),
    ("Gate code? Yes. 4821", ""),
    ("The gate code? Sure! 4821", ""),
    ("Gate code 44\n12", ""),
    ("Gate code im guessing 4821", ""),
    ("gate code, I'm sure 4821", ""),
    ("Im 2150 Test Dr", "Test Dr"),
    ("I am 2150 Mesquite", "Mesquite"),
    ("2150 NE. Test St", "NE Test St"),
    ("4400 Mt. Test Dr", "Mt Test Dr"),
    ("1234 MLK Jr. Blvd", "MLK Jr Blvd"),
    ("1234 Ft. Mohave Dr", "Ft Mohave Dr"),
    ("Calle Sta. Rosa No. 12", "Sta Rosa"),
    ("gate code is 48\n21", ""),
    ("123\nTest St", "Test St"),
    ("calle Palo Verde\n1234", "Palo Verde"),
];

/// Runs `text` once per setting: the default common words, then a replaced list.
fn both(text: &str) -> [String; 2] {
    let lists = [CommonWords::default(), CommonWords::new(["very", "having"])];
    lists.map(|common| {
        let known = Known {
            common: &common,
            vault_name: None,
        };
        scrub(text, &known, &mut NameMemory::default())
            .as_str()
            .to_owned()
    })
}

/// Whether `out` holds `word` as a whole word, edge punctuation aside.
fn holds(out: &str, word: &str) -> bool {
    out.split_whitespace()
        .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == word)
}

/// TD-AI-34 (AI-002, INT-038; D-6090, D-6102): an own-age or own-school form after a sentence end,
/// a code cue or "calle" keeps every word.
#[test]
fn td_ai_34_stated_ages_keep_every_word() {
    let bad: Vec<_> = KEEP_ALL
        .iter()
        .map(|&text| (text, both(text)))
        .filter(|(text, out)| out.iter().any(|o| o != text))
        .collect();
    assert!(bad.is_empty(), "age words cut: {bad:?}");
}

/// TD-AI-34 (AI-002, INT-038; D-6090, D-6102): the age is kept and the street, code or phone
/// beside it is still cut; a guarded number never joins a phone run.
#[test]
fn td_ai_34_ages_stay_and_the_contact_beside_them_goes() {
    let bad: Vec<_> = KEEP
        .iter()
        .map(|&(text, kept, gone)| (text, both(text), kept, gone))
        .filter(|(_, out, kept, gone)| {
            let lost = |o: &String| gone.split_whitespace().any(|w| holds(o, w));
            out.iter().any(|o| !o.contains(kept) || lost(o))
        })
        .collect();
    assert!(bad.is_empty(), "wrong cuts: {bad:?}");
}

/// TD-AI-34 (AI-002; D-6090, D-6102): addresses and codes are cut whole across abbreviations,
/// a cue's own sentence end, a line break between digits or a house number and its street, and
/// after a lead with no age form.
#[test]
fn td_ai_34_addresses_and_codes_are_cut_whole() {
    let bad: Vec<_> = CUT_WHOLE
        .iter()
        .map(|&(text, names)| (text, both(text), names))
        .filter(|(_, out, names)| {
            out.iter().any(|o| {
                o.contains(|c: char| c.is_ascii_digit())
                    || !o.contains("[removed]")
                    || names.split_whitespace().any(|w| holds(o, w))
            })
        })
        .collect();
    assert!(bad.is_empty(), "kept contact words: {bad:?}");
}
