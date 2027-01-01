//! Which replies end the SAFE hold of a 911 text (TD-INT-68; INT-005, INT-025, D-7635, L-3431).
//!
//! `data/safe_replies.json` is an independent reviewer's list of replies, each with the result the
//! ruling gives it (the `added_while_building` rows are the builder's): it is changed only when the
//! rule is, never to make the reader pass. The lists here are the near variants added while building. Pure cases, fake words only.

use laftly_privacy::api::{CommonWords, Known, NameMemory, scrub};
use serde::Deserialize;

use crate::emergency::{is_bare_yes, is_safe_reply};

const REPLIES: &str = include_str!("data/safe_replies.json");

#[derive(Deserialize)]
struct Row {
    text: String,
    expected: String,
    group: String,
    why: String,
}

fn rows() -> Vec<Row> {
    let rows: Vec<Row> = serde_json::from_str(REPLIES).expect("the table reads");
    assert!(rows.len() > 300, "the table is whole: {}", rows.len());
    rows
}

/// TD-INT-68 (INT-005, INT-025, D-7635): every reply of the reviewer's table reads as its row says.
#[test]
fn td_int_68_every_reply_of_the_table_reads_as_expected() {
    let read = |r: &Row| {
        if is_safe_reply(&r.text) {
            "safe"
        } else {
            "hold"
        }
    };
    let wrong: Vec<String> = rows()
        .iter()
        .filter(|r| read(r) != r.expected)
        .map(|r| {
            format!(
                "{:?} is not {} ({}: {})",
                r.text, r.expected, r.group, r.why
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{} rows: {wrong:#?}", wrong.len());
}

/// TD-INT-68 (INT-025, AI-002, D-7635): the reader gets the scrubbed words, so a safe reply still ends
/// the hold after the scrubber ("I'm safe" states no name), and no other reply does.
#[test]
fn td_int_68_the_scrubber_changes_no_result() {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let table = rows().into_iter().map(|r| (r.expected == "safe", r.text));
    let added = SAFE.iter().map(|w| (true, (*w).to_owned()));
    let wrong: Vec<String> = table
        .chain(added)
        .chain(HOLD.iter().map(|w| (false, (*w).to_owned())))
        .filter(|(safe, text)| {
            let words = scrub(text, &known, &mut NameMemory::default());
            is_safe_reply(words.as_str()) != *safe
        })
        .map(|(_, text)| text)
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Replies that leave someone in danger or in doubt, or that the reader cannot be sure of: typed
/// wrong, with no accents, joined, with a phone's full stop, or built only of harmless words.
const HOLD: &[&str] = &[
    // Someone else, typed wrong or with another mark.
    "I'm ok but my son isn`t",
    "im ok my son isnt",
    "I'm fine but he's not",
    "the kids are ok but I am not",
    "we're safe, my mom is still iaside",
    "my mom is still insde but I'm ok",
    "I'm safe. My husband is traped",
    "I'm safe exsept my son",
    "im safe myson is upstairs",
    "imsafe my son isnt",
    "I'm safe.  My son. Is upstairs",
    "safe but my dog is in there",
    "segura, rno encuentro a mi hijo",
    "mi hijo esta atrapnado, yo estoy seguro",
    "estamos seguros, farta mi hija",
    "estoy bien mi hijo no",
    "todos salvo mi hijo",
    "estamos bien salvo mi mama",
    "I don`t feel safe",
    "I donat feel safe",
    // Family named with harmless words only, and never said to be safe.
    "my kids. We're safe",
    "my kids and we're safe",
    "my son and I'm safe",
    "my husband and my son is safe",
    "I'm safe and my kids",
    "I'm safe, my kids are out now",
    "my kids are safe and my husband is here",
    "my kids are safe, my husband",
    "my mom is out, ok",
    "mi hijo y estoy bien",
    "mi hijo y yo estoy segura",
    "mis hijos afuera y yo segura",
    "my kids are ok",
    "my mom and dad are fine",
    "mi mama esta segura",
    "all my kids are safe",
    "yes my kids",
    "yes, my mom is out",
    "me and my kids",
    "me and my son is ok",
    // A yes or an ok that may only mean "got it", and one that says too little.
    "ok",
    "OK.",
    "okay",
    "yes",
    "Yep",
    "sí",
    "ok ok",
    "ok gracias",
    "sí, gracias por su ayuda",
    "está bien",
    "yes \u{1f44d}",
    "ok we are",
    "yes we are here",
    "yes we were",
    // Harmless words that say less than safe.
    "everyone",
    "everyone here",
    "everyone out",
    "all out",
    "we're here ok",
    "I'm here",
    "we're here now",
    "ok now",
    "yes here",
    "all ok",
    "we are",
    "thanks",
    "bien",
    "salimos",
    "nobody is hurt, thanks",
    "don't worry",
    "no se preocupe",
    // Some of them only.
    "everyone outside is ok",
    "everyone here is safe",
    "everybody here is safe",
    "everyone out here now is ok",
    "all here are safe",
    "we're all here, safe",
    "everyone is ok here",
    "we're all safe here",
    "estamos aqui todos bien",
    "all outside safe",
    "todos aqui estan bien",
    "todos afuera estan seguros",
    // A negation outside the fixed phrases.
    "don't worry, we're not safe",
    "nobody is hurt but nobody is safe",
    "we're safe, nobody is here",
    "no hay nadie seguro",
    "no we are safe",
    // Asked, past or cut off.
    "Is everyone safe",
    "are we safe now",
    "ok, is it all good",
    "yes are we",
    "everyone was safe",
    "we were ok",
    "we were out",
    "all were safe",
    "everyone. were safe",
    "we're safe and",
    "we're safe, my",
    "we're",
    // A mark that may say something.
    "safe \u{1f198}",
    "safe \u{1f525}",
    "safe \u{1f44e}",
    "safe :(",
    "safe/not",
    "0% safe",
    "safe-ish",
    "safe [removed]",
    // A slip of the finger in the safe word itself.
    "sfae",
    "saffe",
    "segruo",
    "wearesafe",
];

/// Plain safe replies (INT-025, D-128, D-419, D-7635), also with no apostrophe or accent, in
/// capitals, and with a doubled space that the phone turned into a full stop.
const SAFE: &[&str] = &[
    "SAFE.",
    "Safe!!",
    "\"SAFE\"",
    "safe...",
    "Seguros",
    "SEGURO.",
    "were all fine",
    "were safe. thanks",
    "WE ARE ALL OK",
    "We\u{2019}re all safe now",
    "everyones ok",
    "Everyone is safe. Thank you",
    "everyone safe",
    "ok all good",
    "ok, we're safe",
    "All good. Thanks for your help",
    "we're all good, thanks",
    "we're out. We're safe",
    "all out. all safe",
    "all out, were safe",
    "all out and safe",
    "out and safe",
    "we're outside. Everyone is ok",
    "we're safe. Nobody is hurt",
    "I'm ok, no one's hurt",
    "My kids and I are safe. Thank you",
    "my wife and my kids and I are out and safe",
    "me and my kids are safe",
    "me and my husband are ok, thx",
    "I'm safe and my kids are safe",
    "I'm ok, my son is ok, my husband is ok",
    "we're out",
    "Im outside. Thanks",
    "everybodys out",
    "we're out, ok",
    "we r ok",
    "we're good",
    "yep. All safe",
    "we're safe too",
    "we're safe here",
    "Yes we are. Thank you",
    "estamos afuera",
    "my kids and I are out",
    "nobody is hurt. We're ok",
    "dont worry we're fine",
    "no hay nadie herido, estamos bien",
    "no se preocupen. Todos bien",
    "si estamos bien, gracias por su ayuda",
    "safe \u{1f64f}\u{1f3fd}",
    "estamos bien, gracias",
    "Estamos a salvo. Ya salimos",
    "estamos bien ya salimos",
    "si estamos todos bien",
    "todos estan bien",
    "todos bien gracias",
    "mi mama y yo estamos bien",
    "ya estamos afuera y seguros",
    "Ya salimos",
];

/// TD-INT-68 (INT-005, INT-025, D-7635), L-3431: the near variants added to the reviewer's table.
#[test]
fn td_int_68_near_variants_read_as_unclear_or_safe() {
    let safe: Vec<&&str> = HOLD.iter().filter(|w| is_safe_reply(w)).collect();
    assert!(safe.is_empty(), "read as SAFE: {safe:#?}");
    let missed: Vec<&&str> = SAFE.iter().filter(|w| !is_safe_reply(w)).collect();
    assert!(missed.is_empty(), "not read as SAFE: {missed:#?}");
}

/// TD-INT-68 (INT-005, INT-025, D-7635): one word the reader does not know keeps the hold wherever it
/// stands in a safe reply.
#[test]
fn td_int_68_one_unknown_word_keeps_the_hold() {
    for reply in SAFE.iter().filter(|w| !w.contains('\u{1f3fd}')) {
        let words: Vec<&str> = reply.split(' ').collect();
        for at in 0..=words.len() {
            let mut with = words.clone();
            with.insert(at, "upstairs");
            let said = with.join(" ");
            assert!(!is_safe_reply(&said), "{said}");
        }
    }
}

/// TD-INT-68 (INT-025, D-7635): a yes or an ok with nothing but thanks is a bare one, which may get the
/// re-ask a second time; with any other word it is not.
#[test]
fn td_int_68_a_bare_yes_or_ok() {
    for words in [
        "ok",
        "OK!",
        "Yes",
        "sí",
        "si gracias",
        "ok thank you",
        "yep, thx",
    ] {
        assert!(is_bare_yes(words) && !is_safe_reply(words), "{words}");
    }
    for words in [
        "thanks",
        "",
        "\u{1f44d}",
        "ok but my son",
        "yes we are",
        "yes my kids",
    ] {
        assert!(!is_bare_yes(words), "{words}");
    }
}
