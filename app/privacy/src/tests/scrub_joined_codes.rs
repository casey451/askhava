//! A gate or door code joined to its cue by a mark, or a cue joined to the word before it, is cut
//! as the spaced form is (AI-002, D-2622; Hermes L-0895, D-7651).
//!
//! Each shape loses its digits, in English and Spanish, and at least as many honest home-repair
//! lines with the same words and marks keep every word. All codes are fake.

use std::time::{Duration, Instant};

use crate::api::{CommonWords, Known, NameMemory, scrub};

/// What must not survive.
const GONE: &[(&str, &[&str])] = &[
    ("code:4412", &["4412"]),
    ("PIN=4412", &["4412"]),
    ("code#4412", &["4412"]),
    ("gate-code 4412", &["4412"]),
    ("Gate-code: 4412", &["4412"]),
    ("gate-code:4412", &["4412"]),
    ("pin-4412", &["4412"]),
    ("code/4412", &["4412"]),
    ("code.4412", &["4412"]),
    ("my code:4412 opens it", &["4412"]),
    ("code:4412,thanks", &["4412"]),
    ("code:4412,gate on the left", &["4412"]),
    ("code=#4412", &["4412"]),
    ("code(4412)", &["4412"]),
    ("pin4412", &["4412"]),
    ("gatecode 4412", &["4412"]),
    ("gatecode:4412", &["4412"]),
    ("doorcode 4412", &["4412"]),
    ("codigo:4412", &["4412"]),
    ("código:4412", &["4412"]),
    ("código=4412", &["4412"]),
    ("clave:4412", &["4412"]),
    ("clave-4412", &["4412"]),
    ("portón-4412", &["4412"]),
    ("clave-portón 4412", &["4412"]),
    ("clave-del-portón 4412", &["4412"]),
    ("la clave:4412 abre", &["4412"]),
    ("código:4412,gracias", &["4412"]),
    ("code:44 12", &["44", "12"]),
    ("PIN=44-12", &["44", "12"]),
    ("code:4 4 1 2", &["4 1 2"]),
    ("código:44 12", &["44", "12"]),
    ("code:four four one two", &["four", "two"]),
    ("clave:cuatro cuatro uno dos", &["cuatro", "dos"]),
    ("gate-code is 4 4 1 2", &["4 4", "1 2"]),
    ("zip-code 86403", &["86403"]),
    ("Gate code is:4412", &["4412"]),
    ("my code:is 4412", &["4412"]),
    ("code:is:4412", &["4412"]),
    ("porton 4412", &["4412"]),
    ("el porton es 4412", &["4412"]),
    ("porton:4412", &["4412"]),
    ("clave-porton 4412", &["4412"]),
    ("front-gate 4412", &["4412"]),
    ("front-gate:4412", &["4412"]),
    ("gate-pin 4412", &["4412"]),
    ("gate-pin is 4412", &["4412"]),
    ("códigos:4412", &["4412"]),
    ("codigos:4412", &["4412"]),
    ("codes:4412", &["4412"]),
    ("code:4412A", &["4412"]),
    ("el código es:4412", &["4412"]),
    ("code:4,4,1,2", &["4,4", "1,2"]),
    ("code:44,12", &["44", "12"]),
    ("gate:44 12", &["44", "12"]),
];

/// Honest lines that keep every word.
const STAYS: &[&str] = &[
    "error code:41",
    "error code:41 on the display",
    "error-code 101 on the furnace",
    "fault-code 412 on the heater",
    "code:E4 blinks",
    "gate:$150 to fix",
    "open the gate:4:30 works",
    "gate:8:30 tomorrow",
    "the dryer has a 4-pin 240 volt plug",
    "a 3-pin 120 volt outlet",
    "up-to-code 200 amp panel",
    "non-code 100 amp box",
    "drive-gate 120 inches wide",
    "drive-gate 1200 lb opener",
    "gate4400 opener model",
    "E-code:101 on the dishwasher",
    "gate-120 volt opener",
    "gate=48x60",
    "gate/fence needs paint",
    "pin-hole leak at 120 psi",
    "pin-hole 2 feet up",
    "code-compliant 200 amp panel",
    "gate-valve 150 psi",
    "hinge-pin 12 is loose",
    "gate-opener 3 years old",
    "2 gate-pins and 14 screws",
    "barcode 4412 on the tank",
    "gate's 120 volt motor",
    "código:41",
    "código:E4 en la pantalla",
    "portón:$150 por arreglar",
    "portón:4:30 de la tarde",
    "portón-corredizo 600 kg",
    "portón-120 voltios",
    "clave:41 nada más",
    "código-error 41",
    "portón/cerca 2 metros",
    "enchufe de 4-pin 240 voltios",
    "mide portón=48x60",
    "two pins:one bent",
    "pin:bent, needs a new one",
    "gate:sticks, code:none",
    "fence/gate for $1500",
    "fence/gate repair under $1500",
    "front-gate $1500 budget",
    "cerca/portón por $1500",
    "fence/gate installed in 2015",
    "door/gate model 4400",
    "bi-pin 120 V bulb",
    "multi-pin 240 V plug",
    "hinge-pin 5/16 broken",
    "clevis-pin 3/16 x 1",
    "hinge-pin-5/16 broke",
    "gate:1,500 plus tax",
    "porton de 600 kg",
    "porton instalado en 2015",
    "porton por $1500",
    "Reparar porton, 350 total.",
    "New fence/gate, 1500 total.",
    "pre-code wiring from 1965",
    "building codes 2018 apply",
    "error codes:41",
    "las claves de la casa",
    "up-to-code:200A panel",
    "the code is:bad",
    "my code:is wrong",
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

/// AI-002 (L-0895): no digit of a code joined to its cue survives.
#[test]
fn a_code_joined_to_its_cue_goes() {
    let left = leaks(GONE);
    assert!(left.is_empty(), "{} kept: {left:?}", left.len());
}

/// AI-002 (D-2622, D-7651): prices, times, sizes, plugs, rules and machine codes keep every word.
#[test]
fn honest_lines_with_a_joined_cue_keep_every_word() {
    assert!(STAYS.len() >= GONE.len());
    let cut = damaged(STAYS);
    assert!(cut.is_empty(), "{} cut: {cut:?}", cut.len());
}

/// AI-020: a chain of cues and digits, 10,000 characters long, scrubs in under a second in a debug build.
#[test]
fn long_chains_of_cues_scrub_fast() {
    for piece in ["code-", "code:4 ", "code:4-", "gate-code 4 ", "pin,4;"] {
        let text = piece.repeat(10_000 / piece.len());
        let start = Instant::now();
        run(&text);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(1), "{piece:?} took {took:?}");
    }
}
