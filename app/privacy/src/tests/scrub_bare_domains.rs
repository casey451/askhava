//! Bare domains in the shapes AI-020 names no limit for: endings the first short list lacked and a
//! host followed or preceded by a mark (Hermes L-0891, L-0893, D-7651).
//!
//! Each shape goes whole, in English and Spanish, and at least as many honest home-repair lines
//! with the same marks keep every word. All domains are fake.

use std::time::{Duration, Instant};

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// What must not survive.
const GONE: &[(&str, &[&str])] = &[
    ("my site is example.uk", &["example"]),
    ("see example.co.uk for photos", &["example"]),
    ("example.ai has my photos", &["example"]),
    ("photos on example.xyz", &["example"]),
    ("Example.xyz", &["example"]),
    ("my shop is example.shop", &["example"]),
    ("Example.shop", &["example"]),
    ("EXAMPLE.SHOP", &["example"]),
    ("example.store/pat", &["example"]),
    ("example.site", &["example"]),
    ("book at pat-example.online", &["example"]),
    ("example.tv", &["example"]),
    ("example.ca", &["example"]),
    ("example.gg/pat", &["example"]),
    ("example.eu", &["example"]),
    ("mi página es example.shop", &["example"]),
    ("las fotos están en example.xyz", &["example"]),
    ("mira example.site por favor", &["example"]),
    ("búscame en example.online", &["example"]),
    ("mi sitio es example.ca", &["example"]),
    ("example.com?ref=1", &["example"]),
    ("example.com:8080", &["example"]),
    ("example.com#contact", &["example"]),
    ("example.com:8080/pat?x=1", &["example"]),
    ("example.shop?ref=1", &["example"]),
    ("fotos en example.com?id=2", &["example"]),
    ("mi sitio: example.com#fotos", &["example"]),
    ("web:example.com", &["example"]),
    ("sitio=example.com", &["example"]),
    ("photos/example.com", &["example"]),
    ("example.com,thanks", &["example"]),
    ("(example.com),gracias", &["example"]),
    ("example.com's page", &["example"]),
    ("Example.com.", &["example"]),
    ("example.com!thanks", &["example"]),
    ("example.com-call me", &["example"]),
    ("example(dot)shop", &["example"]),
    ("Example(dot)store", &["example"]),
    ("web:example.shop", &["example"]),
    ("mira example.com!gracias", &["example"]),
];

/// Honest lines that keep every word.
const STAYS: &[&str] = &[
    "it leaks.in the kitchen",
    "yes?no",
    "come at 4:30",
    "between 8:00 and 5:30",
    "the tub is in the garage.Shop vac did not help",
    "the plug sparks.TV is dead",
    "it stopped.Online help was no use",
    "we live in Needles.CA is close",
    "water in the garage.Store room is wet",
    "fix the A/C.me and my husband are home",
    "heat/cool.us two are cold",
    "Labor/parts.Net 30",
    "3/4in.pipe under the sink",
    "1/2.5 inch drop",
    "6.5 gallons/min",
    "the 2.4ga wire",
    "call at 8 a.m.to 5 p.m.",
    "leak #2: hall bath",
    "who fixes A/C?my husband can't",
    "sink:slow, tub:slow",
    "size=40, gas=yes",
    "gotea.en la cocina",
    "se rompió.la tubería es vieja",
    "¿sí?no",
    "viene a las 4:30",
    "está en el garaje.Shop vac no sirve",
    "fuga:cocina, baño",
    "agua en el piso.es urgente",
    "tubo de 3/4.de cobre",
    "el aire/calefacción.info no tengo",
    "roto.link de cadena suelto",
    "one tap=hot, other tap=cold",
    "sizes: 24x36, 30x40",
    "need it by 5:00, latest 6:15",
    "hall/bath/kitchen",
    "the valve (old one) sticks",
    "is it #3 or #4?",
    "replace 2 outlets, 1 switch",
    "agua fría=bien, caliente=no",
    "cuarto/baño con moho",
    "¿cuánto cuesta?gracias",
    "the fridge,stove.us two",
    "Kitchen:sink.Me and my husband",
    "leak!call.me after five",
    "the pipe/valve.us-made part",
    "outlet;switch.info later",
    "la cocina,estufa.me urge",
    "broken shop.Shop vac too",
    "bath,garage.net loss",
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

/// AI-020, AI-002 (L-0891, L-0893): no part of a bare domain survives.
#[test]
fn a_bare_domain_goes_whatever_its_ending_and_the_marks_beside_it() {
    let left = leaks(GONE);
    assert!(left.is_empty(), "{} kept: {left:?}", left.len());
}

/// AI-020 (D-4765, D-7651): a full stop typed with no space, a time and a list keep every word.
#[test]
fn honest_lines_with_the_same_marks_keep_every_word() {
    assert!(STAYS.len() >= GONE.len());
    let cut = damaged(STAYS);
    assert!(cut.is_empty(), "{} cut: {cut:?}", cut.len());
}

/// AI-020: a chain of dots, slashes or marks, 10,000 characters long, scrubs in under a second in a debug build.
#[test]
fn long_chains_of_labels_scrub_fast() {
    for piece in ["a.", "a/", "a.shop ", "a:b.c ", "example.com?"] {
        let text = piece.repeat(10_000 / piece.len());
        let start = Instant::now();
        run(&text);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(1), "{piece:?} took {took:?}");
    }
}
