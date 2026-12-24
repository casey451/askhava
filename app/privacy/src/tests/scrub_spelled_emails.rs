//! A spelled email address is cut from its first label, whatever joins its parts: "dot", "punto",
//! "(dot)" or a lone "." before an "at", "arroba" or `@` (AI-020, D-4765; Hermes L-0896, D-7651).
//!
//! No label of the address survives, in English and Spanish, and at least as many honest
//! home-repair lines with dots, ats and lone full stops keep every word. All addresses are fake.

use std::time::{Duration, Instant};

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// What must not survive.
const GONE: &[(&str, &[&str])] = &[
    ("pat dot example at example.com", &["pat", "example"]),
    ("pat dot example @ example dot com", &["pat", "example"]),
    ("pat . example at example dot com", &["pat", "example"]),
    ("pat . example at example.com", &["pat", "example"]),
    ("pat dot example @ example.com", &["pat", "example"]),
    ("pat dot example @example.com", &["pat", "example"]),
    ("pat . example @ example.com", &["pat", "example"]),
    ("pat dot example@example.com", &["pat", "example"]),
    (
        "email me: pat dot example at example.com",
        &["pat", "example"],
    ),
    ("pat (dot) example at example.com", &["pat", "example"]),
    (
        "pat (dot) example (at) example (dot) com",
        &["pat", "example"],
    ),
    (
        "pat [dot] example [at] example [dot] com",
        &["pat", "example"],
    ),
    ("pat at example dot shop", &["pat", "example"]),
    ("pat at example dot xyz", &["pat", "example"]),
    ("pat @ example . uk", &["pat", "example"]),
    ("pat at example.shop", &["pat", "example"]),
    ("pat punto example arroba example.com", &["pat", "example"]),
    (
        "pat punto example arroba example punto com",
        &["pat", "example"],
    ),
    ("pat punto example @ example.com", &["pat", "example"]),
    (
        "pat . example arroba example punto com",
        &["pat", "example"],
    ),
    (
        "correo: pat punto example arroba example.com",
        &["pat", "example"],
    ),
    ("pat punto example@example.com", &["pat", "example"]),
    ("pat arroba example punto online", &["pat", "example"]),
    (
        "pat (punto) example (arroba) example (punto) com",
        &["pat", "example"],
    ),
    ("pat arroba example.site", &["pat", "example"]),
    (
        "pat dot q dot example at example.com",
        &["pat", "q", "example"],
    ),
    ("pat arroba example punto es", &["pat", "example"]),
    ("pat arroba example.es", &["pat", "example"]),
    ("pat at example dot es", &["pat", "example"]),
    ("pat@example.es", &["pat", "example"]),
    ("pat underscore example at example.com", &["pat", "example"]),
    ("pat dash example at example.com", &["pat", "example"]),
    ("pat guion example arroba example.com", &["pat", "example"]),
    (
        "pat guion bajo example arroba example punto com",
        &["pat", "example"],
    ),
    ("pat underscore example @ example.com", &["pat", "example"]),
];

/// Honest lines that keep every word.
const STAYS: &[&str] = &[
    "the AC died . me and my husband",
    "the AC died . me and my husband at home",
    "we meet at the red dot store",
    "the red dot store sold it",
    "a red dot shop light",
    "look for the red dot on the panel",
    "the leak is at the blue dot",
    "2 outlets at 30 each",
    "the AC died . 2 units at 30 amps each",
    "paint a dot . us two will wait",
    "the drip is by the 2 . me too",
    "there is a dot at the end",
    "stop at the gate . info is on the door",
    "se rompió . me urge",
    "está a punto de caer",
    "el punto rojo gotea",
    "la fuga está en un punto del techo",
    "llegó a tal punto que me preocupa el agua",
    "el aire se murió . me urge a mí y a mi esposo",
    "tres lámparas a 30 cada una",
    "punto por punto se moja el techo",
    "hay un punto en el panel . me asusta",
    "el agua llegó a este punto , ya no sirve",
    "gotea en un punto . luego para",
    "desde ese punto online no hay ayuda",
    "un punto shop vac no sirve",
    "outlet . switch . light all dead",
    "the fan at home . the light at work",
    "pon un punto en la pared",
    "meet me at the house . thanks",
    "el punto es que gotea",
    "este punto es urgente",
    "se rompió.es urgente",
    "a dash light is out",
    "the vent by the car dash . it rattles",
    "un guion bajo en el medidor",
    "roof tar underscore the vent",
    "hay moho en un punto es feo",
    "the dash of the pump reads low",
];

/// Each `(text, output)` whose output still holds one of the pieces that must go.
fn leaks(cases: &[(&str, &[&str])]) -> Vec<(String, String)> {
    let held = |(text, pieces): &(&str, &[&str])| {
        let out = run(text);
        let low = out.to_lowercase();
        let left = pieces.iter().any(|p| low.contains(p));
        left.then(|| ((*text).to_owned(), out))
    };
    cases.iter().filter_map(held).collect()
}

/// Each `(line, output)` that did not come back word for word.
fn damaged(lines: &[&str]) -> Vec<(String, String)> {
    let changed = |line: &&str| (run(line) != **line).then(|| ((*line).to_owned(), run(line)));
    lines.iter().filter_map(changed).collect()
}

fn run(text: &str) -> String {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(text, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// AI-020 (L-0896): no label before or after the at survives.
#[test]
fn every_label_of_a_spelled_address_goes() {
    let left = leaks(GONE);
    assert!(left.is_empty(), "{} kept: {left:?}", left.len());
}

/// AI-020 (D-4765, D-7651): a dot or a lone full stop with no address keeps every word.
#[test]
fn honest_lines_with_dots_and_ats_keep_every_word() {
    assert!(STAYS.len() >= GONE.len());
    let cut = damaged(STAYS);
    assert!(cut.is_empty(), "{} cut: {cut:?}", cut.len());
}

/// AI-020, INT-038 (L-0896): only the address goes; the words around it stay.
#[test]
fn the_words_around_a_spelled_address_stay() {
    for (text, want) in [
        (
            "sink leaks. write pat dot example at example.com please",
            "sink leaks. write [removed] please",
        ),
        (
            "gotea el baño, pat punto example@example.com es mi correo",
            "gotea el baño, [removed] es mi correo",
        ),
        ("I'm 12. At example.com", "I'm 12. [removed]"),
        (
            "see photos at https://example.com/a",
            "see photos at [removed]",
        ),
    ] {
        assert_eq!(run(text), want);
    }
}

/// AI-020: a chain of joined labels, 10,000 characters long, scrubs in under a second in a debug build.
#[test]
fn long_chains_of_joined_labels_scrub_fast() {
    for piece in [
        "a dot com ",
        "a . com ",
        "a at ",
        "@ ",
        "a dot b@example.com ",
    ] {
        let text = piece.repeat(10_000 / piece.len());
        let start = Instant::now();
        run(&text);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(1), "{piece:?} took {took:?}");
    }
}
