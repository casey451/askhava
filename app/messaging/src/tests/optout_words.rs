//! The opt-out detector and word lists (TD-CON-04, TD-CON-20 word-list case; CON-008, CON-010,
//! CON-011, CON-013, CON-030, D-493).
//!
//! Every sole opt-out word in any case and spacing opts out; the listed revocation phrases do, in
//! English and Spanish and with any punctuation; a word used in another sense does not. The app's
//! own opt-out and re-subscribe lists equal the provider's Advanced Opt-Out settings in
//! `stand_ins/provider_optout.json` (T167's), which has no YES; and the confirmation template is
//! the bare CON-009 text in both languages.

use askhava_core::api::brand;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use sqlx::types::Uuid;

use crate::api::{
    APP_OPT_OUT_WORDS, CONFIRMATION_TEMPLATE, Classified, Detected, HELP_TEMPLATE, Language,
    Listing, OPT_OUT_PHRASES, PROVIDER_OPT_OUT_WORDS, ProviderKeyword, RESUBSCRIBE_WORDS,
    SPANISH_OPT_OUT_WORDS, classify, detect_opt_out, may_send_to, render,
};

const PROVIDER: &str = include_str!("../../../../stand_ins/provider_optout.json");
const CON_009_EN: &str = "{brand_short}: You're unsubscribed. You won't get more texts or automated calls from {brand} at this number. To use {brand} again, text START.";
const CON_009_ES: &str = "{brand_short}: Se canceló su suscripción. No recibirá más textos ni llamadas automáticas de {brand} en este número. Para volver a usar {brand}, envíe START.";

/// The CON-009 text in English or Spanish, its brand words filled from the brand file
/// (WORD-001, WORD-008, D-1932).
fn con_009(template: &str, spanish: bool) -> String {
    brand().fill(template, spanish).expect("the brand fills")
}

fn list(value: &Value) -> Vec<String> {
    let words = value.as_array().expect("a list of words");
    words
        .iter()
        .map(|w| w.as_str().expect("a word").to_lowercase())
        .collect()
}

/// TD-CON-04, CON-008: each sole word, in any case, with surrounding spaces, opts out.
#[test]
fn td_con_04_each_sole_word_in_any_case_opts_out() {
    let words = [
        "stop",
        "stopall",
        "quit",
        "end",
        "revoke",
        "opt out",
        "optout",
        "cancel",
        "unsubscribe",
        "parar",
        "alto",
        "cancelar",
        "baja",
    ];
    for word in words {
        for form in [
            word.to_owned(),
            word.to_uppercase(),
            format!("  {}  ", capitalize(word)),
            format!("{word}."),
        ] {
            assert!(
                matches!(detect_opt_out(&form), Some(Detected::Word(_))),
                "{form:?} opts out"
            );
        }
    }
    assert_eq!(detect_opt_out("Opt-Out"), Some(Detected::Word("opt out")));
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// CON-008, CON-035, D-4764: a sole word said with other spacing opts out ("STOP ALL" is
/// stopall), English and Spanish alike; a word with more around it still does not.
#[test]
fn a_sole_word_in_any_spacing_opts_out() {
    for (text, word) in [
        ("STOP ALL", "stopall"),
        ("stop all", "stopall"),
        ("Stop  all", "stopall"),
        ("opt out", "opt out"),
        ("opt  out", "opt out"),
        ("OPT-OUT", "opt out"),
        ("optout", "optout"),
        ("PARAR", "parar"),
        ("Baja.", "baja"),
        ("can celar", "cancelar"),
        ("s t o p", "stop"),
    ] {
        assert_eq!(detect_opt_out(text), Some(Detected::Word(word)), "{text:?}");
    }
    for text in [
        "stop please",
        "please stop",
        "can stop by at 3",
        " ",
        "stop 2",
    ] {
        assert_eq!(detect_opt_out(text), None, "{text:?}");
    }
}

/// Everyday English and Spanish words short enough to be half of a listed opt-out word.
const EVERYDAY_WORDS: [&str; 30] = [
    "a",
    "al",
    "all",
    "an",
    "as",
    "be",
    "can",
    "cancel",
    "en",
    "end",
    "it",
    "la",
    "no",
    "of",
    "on",
    "opt",
    "or",
    "out",
    "par",
    "para",
    "so",
    "stop",
    "sub",
    "subscribe",
    "to",
    "top",
    "un",
    "up",
    "us",
    "ya",
];

/// CON-008, CON-011, D-4764: every way to say a listed word as two words opts out, and no
/// ordinary two-word phrase is among them: the only pairs of everyday words are the opt-out words
/// themselves said as two ("stop all", "opt out", "un subscribe") and "al to", a Spanish word and
/// an English one that make no phrase in either language.
#[test]
fn no_ordinary_word_pair_collapses_into_a_listed_word() {
    let mut everyday = Vec::new();
    for word in PROVIDER_OPT_OUT_WORDS.iter().chain(&APP_OPT_OUT_WORDS) {
        let word = word.replace(' ', "");
        for at in 1..word.len() {
            let (head, tail) = word.split_at(at);
            let pair = format!("{head} {tail}");
            assert!(
                matches!(detect_opt_out(&pair), Some(Detected::Word(_))),
                "{pair:?} opts out"
            );
            if EVERYDAY_WORDS.contains(&head) && EVERYDAY_WORDS.contains(&tail) {
                everyday.push(pair);
            }
        }
    }
    everyday.sort();
    everyday.dedup();
    assert_eq!(everyday, ["al to", "opt out", "stop all", "un subscribe"]);
}

/// A phrase as a phone that sends decomposed accents types it: each accented letter becomes its
/// base letter followed by a combining mark.
fn decomposed(phrase: &str) -> String {
    phrase
        .chars()
        .map(|c| match c {
            'á' => "a\u{0301}".to_owned(),
            'é' => "e\u{0301}".to_owned(),
            'í' => "i\u{0301}".to_owned(),
            'ó' => "o\u{0301}".to_owned(),
            'ú' => "u\u{0301}".to_owned(),
            'ñ' => "n\u{0303}".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

/// CON-010, CON-035, D-4764: each Spanish phrase typed with decomposed accents is detected, in any
/// case, and so is a sole word typed with a combining mark.
#[test]
fn decomposed_accents_fold_as_precomposed_ones_do() {
    let typed = "qui\u{0301}tenme de la lista";
    assert_eq!(decomposed("quítenme de la lista"), typed);
    for (id, phrase) in OPT_OUT_PHRASES
        .iter()
        .filter(|(id, _)| id.starts_with("es."))
    {
        for form in [decomposed(phrase), decomposed(phrase).to_uppercase()] {
            let text = format!("Por favor, {form}.");
            assert_eq!(detect_opt_out(&text), Some(Detected::Phrase(id)), "{id}");
        }
    }
    assert_eq!(
        detect_opt_out("Cancela\u{0301}r"),
        Some(Detected::Word("cancelar"))
    );
    assert_eq!(detect_opt_out("can stop by at 3\u{0301}"), None);
}

/// TD-CON-04, CON-010: "please stop texting me" and its Spanish form opt out, as does every
/// listed phrase in any case and with any punctuation; Spanish phrases are marked Spanish.
#[test]
fn td_con_04_revocation_phrases_opt_out() {
    let english = detect_opt_out("Please STOP texting me!!");
    assert_eq!(english, Some(Detected::Phrase("en.stop_texting")));
    let spanish = detect_opt_out("Por favor, dejen de escribirme.");
    assert_eq!(spanish, Some(Detected::Phrase("es.dejen_de_escribirme")));
    assert!(spanish.is_some_and(Detected::spanish));
    assert_eq!(
        detect_opt_out("QUITENME de la lista"),
        Some(Detected::Phrase("es.quitenme_de_la_lista"))
    );
    assert_eq!(
        detect_opt_out("dont text me anymore"),
        Some(Detected::Phrase("en.dont_text_me"))
    );
    for (id, phrase) in OPT_OUT_PHRASES {
        let shouted = format!("ok, {}!", phrase.to_uppercase());
        assert_eq!(detect_opt_out(&shouted), Some(Detected::Phrase(id)), "{id}");
    }
}

/// TD-CON-04, CON-008, CON-010, CON-035, D-5384, D-5793: a hidden formatting character inside a
/// word, between words, or both in one message, hides no opt-out; one beside a word in another
/// sense makes none.
#[test]
fn td_con_04_hidden_characters_never_hide_an_opt_out() {
    let texting = Some(Detected::Phrase("en.stop_texting"));
    for text in [
        "stop tex\u{200B}ting me",
        "stop\u{200B}texting me",
        "please stop tex\u{00AD}ting me",
        "stop\u{200B}tex\u{200B}ting me",
        "stop tex\u{202E}ting me",
        "stop tex\u{2066}ting me",
        "stop \u{200B} texting me",
        "stop\u{200C}texting me",
        "stop\u{200B}\u{200B}texting me",
    ] {
        assert_eq!(detect_opt_out(text), texting, "{text:?}");
    }
    for text in ["\u{FEFF}STOP", "st\u{200D}op"] {
        assert_eq!(
            detect_opt_out(text),
            Some(Detected::Word("stop")),
            "{text:?}"
        );
    }
    let spanish = Some(Detected::Phrase("es.no_me_escriban"));
    for text in [
        "por favor no me escri\u{200B}ban",
        "no\u{200B}me escri\u{200B}ban",
    ] {
        assert_eq!(detect_opt_out(text), spanish, "{text:?}");
    }
    for text in ["can stop\u{200B} by at 3", "can\u{200B}stop by at 3"] {
        assert_eq!(detect_opt_out(text), None, "{text:?}");
    }
}

/// TD-CON-04, CON-011: a word in another sense, or a normal request, is not an opt-out.
#[test]
fn td_con_04_a_word_in_another_sense_is_not_an_opt_out() {
    for text in [
        "can stop by at 3",
        "stop sign is down",
        "please cancel my request",
        "the leak won't stop",
        "yes",
        "",
    ] {
        assert_eq!(detect_opt_out(text), None, "{text:?}");
        assert_eq!(classify(text, ProviderKeyword::None), Classified::Other);
    }
}

/// TD-CON-20, CON-030, D-493: the app's opt-out and re-subscribe lists equal the provider's file,
/// which has exactly the twelve CON-030 words and START and UNSTOP only, no YES.
#[test]
fn td_con_20_word_lists_equal_the_provider_settings() {
    let file: Value = serde_json::from_str(PROVIDER).expect("provider settings");
    assert_eq!(list(&file["opt_out"]["keywords"]), PROVIDER_OPT_OUT_WORDS);
    assert_eq!(
        list(&file["opt_out"]["spanish_keywords"]),
        SPANISH_OPT_OUT_WORDS
    );
    assert_eq!(list(&file["opt_in"]["keywords"]), RESUBSCRIBE_WORDS);
    assert!(!list(&file["opt_in"]["keywords"]).contains(&"yes".to_owned()));
    assert_eq!(file["opt_out"]["reply"]["en"], con_009(CON_009_EN, false));
    assert_eq!(file["opt_out"]["reply"]["es"], con_009(CON_009_ES, true));
    for word in APP_OPT_OUT_WORDS {
        assert!(
            !PROVIDER_OPT_OUT_WORDS.contains(&word),
            "the app answers {word}"
        );
    }
}

/// TD-CON-20, CON-009: the app's confirmation is the bare CON-009 text in both languages.
#[test]
fn td_con_20_the_confirmation_is_the_bare_con_009_text() {
    let en = render(CONFIRMATION_TEMPLATE, Language::En, false, &[]).expect("en");
    assert_eq!(en.body, con_009(CON_009_EN, false));
    let es = render(CONFIRMATION_TEMPLATE, Language::Es, false, &[]).expect("es");
    assert_eq!(
        es.body,
        con_009(CON_009_ES, true),
        "the Spanish one stays on"
    );
}

/// TD-CON-20, CON-015, CON-030: only the provider's START or UNSTOP match (`OptOutType=START`)
/// re-subscribes, so the app lifts a listing exactly when the provider lifts its block; a START
/// the provider did not match ("Start.", or no `OptOutType`) and "yes" do not (D-870).
#[test]
fn td_con_20_only_start_or_unstop_resubscribes() {
    for text in ["START", " unstop "] {
        assert_eq!(
            classify(text, ProviderKeyword::from_opt_out_type(Some("START"))),
            Classified::Resubscribe
        );
    }
    for text in ["Start.", "START", "unstop"] {
        assert_eq!(classify(text, ProviderKeyword::None), Classified::Other);
    }
    assert_eq!(classify("yes", ProviderKeyword::None), Classified::Other);
    assert_eq!(
        classify("YES", ProviderKeyword::Start),
        Classified::Resubscribe
    );
    let stop = classify("STOP", ProviderKeyword::from_opt_out_type(Some("STOP")));
    assert_eq!(
        stop,
        Classified::OptOut {
            detected: Some(Detected::Word("stop")),
            by_provider: true
        }
    );
    assert_eq!(
        ProviderKeyword::from_opt_out_type(Some("HELP")),
        ProviderKeyword::None
    );
}

/// TD-CON-05, CON-009, CON-013: a listed number gets only the confirmation of its current listing,
/// within 5 minutes, and never the HELP reply (D-5280).
#[test]
fn td_con_05_a_listed_number_gets_only_the_confirmation() {
    let since = Timestamp::from_second(1_793_000_000).expect("time");
    let at = |secs| since + SignedDuration::from_secs(secs);
    let event = Uuid::from_u128(0xe1);
    let listed = Some(Listing { since, event });
    let this = [event];
    assert!(may_send_to(None, "first_quote", &[], since));
    assert!(!may_send_to(listed, "first_quote", &this, at(1)));
    assert!(!may_send_to(listed, "consent", &this, at(1)));
    assert!(may_send_to(listed, CONFIRMATION_TEMPLATE, &this, at(300)));
    assert!(!may_send_to(listed, CONFIRMATION_TEMPLATE, &this, at(301)));
    assert!(!may_send_to(listed, CONFIRMATION_TEMPLATE, &this, at(-1)));
    let earlier = [Uuid::from_u128(0xe0)];
    assert!(
        !may_send_to(listed, CONFIRMATION_TEMPLATE, &earlier, at(1)),
        "an earlier listing's confirmation never goes"
    );
    assert!(
        !may_send_to(listed, HELP_TEMPLATE, &[], at(1)),
        "D-5280: no HELP reply goes to a listed number"
    );
    assert!(!may_send_to(listed, HELP_TEMPLATE, &this, at(86_400)));
    assert!(may_send_to(None, HELP_TEMPLATE, &[], since));
}

/// L-2282, CON-010, CON-011: phone keyboards use several apostrophes in
/// contractions. Keep the listed phrase's word boundaries and pattern ID.
#[test]
fn typographic_apostrophes_preserve_revocation_phrases() {
    for mark in ['\'', '\u{2018}', '\u{2019}', '\u{02BC}', '\u{FF07}'] {
        let text = format!("Please DON{mark}T TEXT ME!");
        assert_eq!(
            detect_opt_out(&text),
            Some(Detected::Phrase("en.dont_text_me"))
        );
        for other in [
            format!("I don{mark}t need a quote"),
            format!("don{mark}t text meters"),
            format!("undon{mark}t text me"),
        ] {
            assert_eq!(detect_opt_out(&other), None, "{other:?}");
        }
    }
    assert_eq!(
        detect_opt_out("stop\u{FF07}texting"),
        Some(Detected::Phrase("en.stop_texting"))
    );
}

/// L-2280, CON-010, CON-030: scheduling alone is ordinary, even then the
/// carrier can report an opt-out. Mixed and ambiguous requests still opt out.
#[test]
fn td_con_04_take_me_off_a_timed_slot() {
    for text in [
        "Can you take me off the 3pm slot?",
        "Please take me off the 11 AM slot.",
        "Take me off the 12pm slot please",
        "Could you please take me off the 8 am slot?",
    ] {
        assert_eq!(classify(text, ProviderKeyword::None), Classified::Other);
        assert_eq!(
            classify(text, ProviderKeyword::OptOut),
            Classified::OptOut {
                detected: None,
                by_provider: true,
            }
        );
    }
    for text in [
        "take me off",
        "Take me off the text list",
        "take me off the slot",
        "take me off the 13pm slot",
        "Take me off. The 3pm slot",
        "Take me off\nthe 3pm slot",
        "take me off the 3pm slot and take me off",
        "STOP. Can you take me off the 3pm slot?",
        "Take me off the 3pm slot, unsubscribe me",
    ] {
        assert_eq!(
            detect_opt_out(text),
            Some(Detected::Phrase("en.take_me_off")),
            "{text}"
        );
    }
}
