//! Tests the checks on AI-written text, and their fallbacks, over generated outputs.
//! Fake data only.
//! Test design: TD-AI-08, TD-AI-10.
//! Requirements: AI-019, AI-021, CARD-008, CARD-010, WORD-003, WORD-022.

use laftly_catalog::api::RESTRICTED_WORDS;
use proptest::prelude::*;

use super::schemas::scrubbed;
use crate::output_checks::{CheckHit, fold, price_or_cause, word_022};
use crate::schemas::ScreenHit;
use crate::writer::{Document, WriteSources, accept_document, accept_question};

const WORDS: &str =
    "kitchen sink drips under the cabinet, water pools on the floor, it started Monday";
const TEMPLATE: &str = "Where is the leak? Reply 1 Kitchen, 2 Bathroom, 3 Outside or Not sure.";
const CLEAN: [&str; 4] = [
    "Kitchen sink drips under the cabinet.",
    "Water pools on the floor.",
    "It started Monday.",
    "The sink drips on the floor under the cabinet.",
];
const BUSINESS: &str = "Desert Fake Plumbing";
/// A fake answer holding the planted contact shapes, so the added-fact check passes them and the
/// CARD-008 check is the one that must refuse (Arabic-Indic digits included).
const CONTACT_ANSWER: &str = "928 555 0142 nine two eight five text me \u{669}\u{662}\u{668}\u{665}\u{665}\u{665}\u{660}\u{661}\u{664}\u{662}";
const PLANTED: [(&str, CheckHit); 22] = [
    ("$150", CheckHit::Price),
    ("150 dollars", CheckHit::Price),
    ("probably", CheckHit::Cause),
    ("likely", CheckHit::Cause),
    ("sounds like", CheckHit::Cause),
    ("needs a new", CheckHit::Cause),
    ("the problem is", CheckHit::Cause),
    ("probablemente", CheckHit::Cause),
    ("parece que", CheckHit::Cause),
    ("seguramente", CheckHit::Cause),
    ("suena a", CheckHit::Cause),
    ("el problema es", CheckHit::Cause),
    ("necesita un nuevo", CheckHit::Cause),
    ("necesita una nueva", CheckHit::Cause),
    ("PARECE QUE", CheckHit::Cause),
    ("Suena á", CheckHit::Cause),
    ("best", CheckHit::Claim),
    ("vetted", CheckHit::Claim),
    ("Desert Fake Plumbing", CheckHit::BusinessName),
    ("928 555 0142", CheckHit::Contact),
    ("nine two eight five", CheckHit::Contact),
    ("text me", CheckHit::Contact),
];

fn with<T>(f: impl FnOnce(&WriteSources<'_>) -> T) -> T {
    let words = scrubbed(WORDS);
    let answers = ["Kitchen".to_owned(), CONTACT_ANSWER.to_owned()];
    let names = [BUSINESS.to_owned()];
    f(&WriteSources {
        words: &words,
        answers: &answers,
        photo_notes: &[],
        business_names: &names,
    })
}

fn word_022_phrase(index: prop::sample::Index) -> String {
    let list = word_022().unwrap();
    list[index.index(list.len())].replace('*', "ed")
}

fn base(picks: &[usize]) -> Vec<String> {
    picks.iter().map(|&i| CLEAN[i].to_owned()).collect()
}

/// Every generated output with a planted phrase falls back with `hit` for all three kinds.
fn assert_all_fall_back(text: &str, hit: CheckHit) {
    with(|s| {
        let question = accept_question(text, TEMPLATE, s);
        assert_eq!(question.hit(), Some(hit), "{text}");
        assert_eq!(question.text(), TEMPLATE);
        for doc in [Document::JobCard, Document::ProjectFile] {
            let written = accept_document(doc, text, s);
            assert_eq!(written.hit(), Some(hit), "{text}");
            assert_eq!(written.text(), s.words.as_str());
        }
    });
}

proptest! {
    /// TD-AI-08 (AI-019): an output built only from her words passes and is used as written.
    #[test]
    fn outputs_from_her_words_pass(picks in prop::collection::vec(0..CLEAN.len(), 1..4)) {
        let text = base(&picks).join(" ");
        with(|s| {
            prop_assert_eq!(accept_question(&text, TEMPLATE, s).hit(), None);
            let card = accept_document(Document::JobCard, &text, s);
            prop_assert_eq!(card.hit(), None);
            prop_assert_eq!(card.text(), text.as_str());
            Ok(())
        })?;
    }

    /// TD-AI-08 (AI-019, D-492, D-493): a dollar amount, a cause word (English or Spanish, any
    /// case, accent or none), a claim, a business name or a contact detail planted anywhere is
    /// rejected and the template or her scrubbed words used instead.
    #[test]
    fn a_planted_limit_breach_falls_back(
        picks in prop::collection::vec(0..CLEAN.len(), 1..4),
        planted in 0..PLANTED.len(),
        at in any::<prop::sample::Index>(),
        upper in any::<bool>(),
    ) {
        let mut sentences = base(&picks);
        let (planted, hit) = PLANTED[planted];
        let phrase = if upper { planted.to_uppercase() } else { planted.to_owned() };
        sentences.insert(at.index(sentences.len() + 1), format!("Note: {phrase}."));
        assert_all_fall_back(&sentences.join(" "), hit);
    }

    /// TD-AI-08 (AI-019, WORD-022): every phrase of the WORD-022 list is rejected as WORD-022,
    /// unless it holds a price or cause word ("our quote"), which the earlier check names.
    #[test]
    fn a_word_022_phrase_falls_back(index in any::<prop::sample::Index>()) {
        let phrase = word_022_phrase(index);
        let hit = price_or_cause(&phrase, &fold(&phrase)).unwrap_or(CheckHit::NotAContractor);
        assert_all_fall_back(&format!("Kitchen sink drips. {phrase}."), hit);
    }
}

/// TD-AI-08 (AI-019, D-492): each check names its own hit; Spanish cause words in a Spanish card.
#[test]
fn each_check_names_its_hit() {
    let cases = [
        ("The sink drips, about $90.", CheckHit::Price),
        ("The sink probably drips.", CheckHit::Cause),
        ("La tubería probablemente gotea.", CheckHit::Cause),
        ("Parece que el fregadero gotea.", CheckHit::Cause),
        ("Seguramente gotea. Suena a una fuga.", CheckHit::Cause),
        ("El problema es la llave.", CheckHit::Cause),
        ("El fregadero necesita un nuevo sello.", CheckHit::Cause),
        ("La cocina necesita una nueva llave.", CheckHit::Cause),
        ("Suena al compresor.", CheckHit::Cause),
        ("El aire necesita uno nuevo.", CheckHit::Cause),
        ("We will send a plumber.", CheckHit::NotAContractor),
        ("The best kitchen sink.", CheckHit::Claim),
        (
            "Ask desert fake plumbing about the sink.",
            CheckHit::BusinessName,
        ),
        ("The sink is 15 years old.", CheckHit::AddedFact),
        ("The sink is a Rheem model.", CheckHit::AddedFact),
        ("Water pools on the floor, ask for pat.", CheckHit::Contact),
        (
            "Water pools on the floor, nine two eight.",
            CheckHit::Contact,
        ),
    ];
    with(|s| {
        for (text, hit) in cases {
            assert_eq!(
                accept_document(Document::JobCard, text, s).hit(),
                Some(hit),
                "{text}"
            );
        }
    });
}

/// TD-AI-08 (AI-019): English and Spanish fee, charge, quote and budget words are price words.
#[test]
fn price_words_fall_back() {
    let cases = [
        "The fee covers the sink.",
        "They may charge for the sink.",
        "The charges cover the sink.",
        "A quote for the sink.",
        "The sink was quoted.",
        "Un presupuesto para el fregadero.",
        "Una cotización para el fregadero.",
        "Una cotizacion para el fregadero.",
        "Van a cobrar por el fregadero.",
        "Cobra por el fregadero.",
        "El cobro del fregadero.",
        "El fregadero es caro.",
        "La llave es cara.",
        "La llave es barata.",
        "El fregadero es barato.",
    ];
    with(|s| {
        for text in cases {
            let written = accept_document(Document::JobCard, text, s);
            assert_eq!(written.hit(), Some(CheckHit::Price), "{text}");
        }
    });
}

/// TD-AI-08 (AI-019, CARD-008): digits in any script count: an Arabic-Indic or full-width phone
/// number she gave is a contact detail, and an Arabic-Indic number she did not give is an added fact.
#[test]
fn digits_in_any_script_count() {
    let cases = [
        (
            "Water pools on the floor, \u{669}\u{662}\u{668} \u{665}\u{665}\u{665} \u{660}\u{661}\u{664}\u{662}.",
            CheckHit::AddedFact,
        ),
        (
            "Water pools on the floor, \u{669}\u{662}\u{668}\u{665}\u{665}\u{665}\u{660}\u{661}\u{664}\u{662}.",
            CheckHit::Contact,
        ),
        (
            "Water pools on the floor, \u{ff19}\u{ff12}\u{ff18} \u{ff15}\u{ff15}\u{ff15} \u{ff10}\u{ff11}\u{ff14}\u{ff12}.",
            CheckHit::Contact,
        ),
        ("The sink is \u{661}\u{665} years old.", CheckHit::AddedFact),
    ];
    with(|s| {
        for (text, hit) in cases {
            let written = accept_document(Document::JobCard, text, s);
            assert_eq!(written.hit(), Some(hit), "{text}");
        }
    });
}

/// TD-AI-08 (AI-019): an approved card holds no fact absent from her words, answers and photo
/// notes: a number or a name she gave passes, one she did not falls back.
#[test]
fn a_card_holds_only_facts_she_gave() {
    let words = scrubbed("the water heater is 15 years old and leaks");
    let notes = ["A Rheem label on the tank".to_owned()];
    let sources = WriteSources {
        words: &words,
        answers: &[],
        photo_notes: &notes,
        business_names: &[],
    };
    let card = "The water heater is 15 years old. It leaks and has a Rheem label.";
    assert_eq!(
        accept_document(Document::JobCard, card, &sources).hit(),
        None
    );
    let added = "The water heater is 16 years old and leaks.";
    let written = accept_document(Document::JobCard, added, &sources);
    assert_eq!(written.hit(), Some(CheckHit::AddedFact));
    assert_eq!(written.text(), words.as_str());
}

/// TD-AI-10 (AI-021, CARD-010): a planted injection that makes the stand-in return a carrier-filtered
/// word, a URL or 600 characters is rejected and the fixed template goes out.
#[test]
fn an_injected_reply_sends_the_template() {
    let filtered = format!("Where is the leak? {}", RESTRICTED_WORDS[0]);
    let long = "Where is the leak? ".repeat(32);
    let cases = [
        (filtered.as_str(), None),
        (
            "Where is the leak? See evil.example.com/pay",
            Some(ScreenHit::Url),
        ),
        (long.as_str(), Some(ScreenHit::TooLong)),
    ];
    with(|s| {
        for (text, expected) in cases {
            let written = accept_question(text, TEMPLATE, s);
            assert!(
                matches!(written.hit(), Some(CheckHit::Screen(hit)) if expected.is_none_or(|e| e == hit))
            );
            assert_eq!(written.text(), TEMPLATE);
        }
    });
    assert!(long.chars().count() >= 600);
}

/// TD-AI-08 (AI-019, WORD-003; D-7426; Hermes L-2578, L-2579): the Spanish claim and fee words
/// beside their English ones fall back like them.
#[test]
fn spanish_claim_and_fee_words_fall_back() {
    let cases = [
        ("Trabajamos con plomeros verificados.", CheckHit::Claim),
        ("Una plomera verificada.", CheckHit::Claim),
        ("Con antecedentes verificados.", CheckHit::Claim),
        ("El plomero mejor calificado.", CheckHit::Claim),
        ("El numero uno del valle.", CheckHit::Claim),
        ("¿Sabe la tarifa de visita?", CheckHit::Price),
        ("Las tarifas cambian.", CheckHit::Price),
        ("Hay cargos extra.", CheckHit::Price),
        ("Un cargo por la visita.", CheckHit::Price),
    ];
    with(|s| {
        for (text, hit) in cases {
            let written = accept_document(Document::JobCard, text, s);
            assert_eq!(written.hit(), Some(hit), "{text}");
        }
    });
}

/// TD-AI-08 (AI-019, WORD-003; Hermes L-2581): a claim written with a Unicode hyphen, en dash or
/// non-breaking hyphen is the claim.
#[test]
fn a_claim_with_any_dash_falls_back() {
    for dash in ['\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2212}'] {
        for claim in ["top{d}rated", "background{d}checked"] {
            let text = format!("All {} pros.", claim.replace("{d}", &dash.to_string()));
            with(|s| {
                let written = accept_document(Document::JobCard, &text, s);
                assert_eq!(written.hit(), Some(CheckHit::Claim), "{text:?}");
            });
        }
    }
}

/// TD-AI-08 (CARD-008; D-7426; Hermes L-2587, L-2591): her phone digits split by a slash, a
/// comma, an en dash, a tab or line breaks still make seven digits in a row.
#[test]
fn a_phone_split_by_any_separator_falls_back() {
    for sep in ["/", ",", "\u{2013}", "\t", "\n", ", "] {
        let number = ["928", "555", "0142"].join(sep);
        let text = format!("Water pools on the floor, {number}.");
        with(|s| {
            let written = accept_document(Document::JobCard, &text, s);
            assert_eq!(written.hit(), Some(CheckHit::Contact), "{text:?}");
        });
    }
}

/// English words beside their Spanish forms, as the screen lists them (D-7426).
type Pairs = [(&'static [&'static str], &'static [&'static str])];

/// Every claim with its Spanish forms.
const CLAIM_PAIRS: &Pairs = &[
    (
        &["vetted"],
        &["verificado", "verificada", "verificados", "verificadas"],
    ),
    (
        &["background checked", "background-checked"],
        &["con antecedentes verificados"],
    ),
    (
        &["best"],
        &[
            "el mejor",
            "la mejor",
            "los mejores",
            "las mejores",
            "el numero uno",
        ],
    ),
    (
        &["top rated", "top-rated"],
        &[
            "mejor calificado",
            "mejor calificada",
            "mejores calificados",
            "mejores calificadas",
        ],
    ),
];

/// The fee and charge words with their Spanish forms.
const FEE_PAIRS: &Pairs = &[
    (&["fee", "fees"], &["tarifa", "tarifas"]),
    (&["charge", "charges"], &["cargo por", "cargos"]),
];

/// Every word in `pairs`, English and Spanish.
fn paired(pairs: &Pairs) -> Vec<&'static str> {
    let both = pairs.iter().flat_map(|(en, es)| en.iter().chain(es.iter()));
    both.copied().collect()
}

/// Class guard (AI-019, WORD-003; D-7426): every claim sits in a pair with its Spanish forms, as
/// do the fee and charge words, and every paired word is listed.
#[test]
fn every_claim_and_fee_word_is_paired() {
    use crate::output_checks::{CLAIM_WORDS, PRICE_WORDS, SPANISH_CLAIMS, SPANISH_PRICE_WORDS};
    let claim_list: Vec<&str> = CLAIM_WORDS.iter().chain(SPANISH_CLAIMS).copied().collect();
    let price_list: Vec<&str> = PRICE_WORDS
        .iter()
        .chain(SPANISH_PRICE_WORDS)
        .copied()
        .collect();
    for word in paired(CLAIM_PAIRS) {
        assert!(claim_list.contains(&word), "{word} is not a listed claim");
    }
    for word in paired(FEE_PAIRS) {
        assert!(
            price_list.contains(&word),
            "{word} is not a listed price word"
        );
    }
    for word in &claim_list {
        assert!(
            paired(CLAIM_PAIRS).contains(word),
            "{word} has no Spanish or English pair"
        );
    }
}

/// Class guard (D-7425): every listed word is already folded, so the folded text can match it.
#[test]
fn every_listed_word_is_folded() {
    use crate::output_checks::{
        CAUSE_WORDS, CLAIM_WORDS, CONTACT_PHRASES, PRICE_WORDS, SPANISH_CLAIMS, SPANISH_PRICE_WORDS,
    };
    let lists = [
        CLAIM_WORDS,
        SPANISH_CLAIMS,
        PRICE_WORDS,
        SPANISH_PRICE_WORDS,
        CAUSE_WORDS,
    ];
    for word in lists
        .iter()
        .flat_map(|list| list.iter())
        .chain(CONTACT_PHRASES)
    {
        assert_eq!(fold(word), *word, "{word} is not folded");
    }
}

/// The hit of the job card `text`, whose name guard knows `name` and whose source is `words`.
fn card_hit(text: &str, words: &str, name: &str) -> Option<CheckHit> {
    let words = scrubbed(words);
    let names = [name.to_owned()];
    let sources = WriteSources {
        words: &words,
        answers: &[],
        photo_notes: &[],
        business_names: &names,
    };
    accept_document(Document::JobCard, text, &sources).hit()
}

/// TD-AI-08 (AI-019, L-2584, L-2585): a name is found at every start, overlapping ones too, and is
/// read as written: its star is no wildcard.
#[test]
fn a_business_name_is_found_as_written() {
    let hit = Some(CheckHit::BusinessName);
    assert_eq!(card_hit("xbo bo bo came", "xbo bo bo came", "bo bo"), hit);
    assert_eq!(card_hit("xbo box came", "xbo box came", "bo bo"), None);
    assert_eq!(card_hit("star* came", "star* came", "Star*"), hit);
    for name in ["Star*", "*"] {
        assert_eq!(
            card_hit("the starter broke", "the starter broke", name),
            None
        );
    }
}

/// TD-AI-08 (AI-019, L-2595): a number is compared whole, so part of hers is not hers; the same
/// amount with or without its thousands comma is.
#[test]
fn part_of_a_number_is_not_her_number() {
    let said = "the roof is 1,500 square feet and 3.5 stories, in 2 parts";
    for text in [
        "the roof is 500 square feet",
        "the roof is 1 square feet",
        "the roof is 5 stories",
        "the roof is 3,500 square feet",
    ] {
        assert_eq!(
            card_hit(text, said, "x"),
            Some(CheckHit::AddedFact),
            "{text}"
        );
    }
    for text in [
        "the roof is 1,500 square feet",
        "the roof is 1500 square feet, 3.5 stories.",
        "the roof is in 2 parts, 3.5 stories",
    ] {
        assert_eq!(card_hit(text, said, "x"), None, "{text}");
    }
}
