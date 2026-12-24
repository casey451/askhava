//! A phone number spelled in words, or typed and spelled together, never leaves in an AI text.
//! Requirements: AI-019, CARD-008. Decisions: D-988, D-7653. Hermes: L-2582, L-2592.
//!
//! Each text is checked against itself as her words, so only the CARD-008 contact check can refuse
//! it. Fake numbers only.

use crate::output_checks::{Against, CheckHit, check_output};
use crate::schemas::TextKind;

fn check(text: &str) -> Result<String, CheckHit> {
    let sources = [text];
    let against = Against {
        sources: &sources,
        business_names: &[],
    };
    check_output(TextKind::JobCard, text, &against)
}

/// L-2582: tens, teens and the Spanish "y" spell a phone number as single digits do.
#[test]
fn l2582_a_number_in_tens_words_is_a_contact() {
    for number in [
        "fifty-five fifty-five twelve thirty-four",
        "fifty five, fifty five, oh one, forty two",
        "nine twenty-eight, five fifty-five",
        "cincuenta y cinco, doce, treinta y cuatro",
        "cincuenta y cinco, once, cuarenta y dos",
        "noventa y dos ochenta y cinco cincuenta y cinco",
        "veintid\u{f3}s, diecis\u{e9}is, quince",
        "nueve dos ocho",
        "diez y seis, veinte y dos, diez y ocho",
        "treinta y uno dos tres",
        "NOVENTA/VEINTE/OCHENTA",
    ] {
        let text = format!("Water pools on the floor, {number}.");
        assert_eq!(check(&text), Err(CheckHit::Contact), "{text}");
    }
}

/// L-2592: digits and number words count together, whichever way they alternate.
#[test]
fn l2592_a_number_part_typed_part_spelled_is_a_contact() {
    for number in [
        "5 five 5 five 1 two 3 four",
        "five 55 one 2 three",
        "five 5 five 5 5 01",
        "928 fifty-five 5 01",
        "5five5five011",
        "555 twelve 42",
        "555 o142",
        "5 o 5 o 1 4 2",
        "928 triple five 01",
        "555 cuarenta y dos 01",
        "555/doce/42",
        "9_two_8_five_55_0",
    ] {
        let text = format!("Water pools on the floor, {number}.");
        assert_eq!(check(&text), Err(CheckHit::Contact), "{text}");
    }
}

/// L-2582, L-2592: counts, sizes, ages, ratings and ranges written in words stay.
#[test]
fn honest_number_words_stay() {
    for text in [
        "It has leaked for two or three days.",
        "The deck is 2 by 4 by eight feet.",
        "Bedrooms one, two and three need outlets.",
        "Between sixty-five and seventy-five degrees inside.",
        "Two ten foot panels and one 12 foot panel.",
        "A twenty amp breaker trips, two times a day.",
        "It works once, then stops.",
        "It ran once in 2019.",
        "The house is twenty-five years old, built in 1998.",
        "Twelve windows, fifteen screens and one door.",
        "Una casa de treinta y cinco a\u{f1}os.",
        "Una entrada de diez y seis por veinte y dos pies.",
        "Entre veinte y treinta y cinco pies.",
        "Dos o tres d\u{ed}as sin agua.",
        "De 10 o 12 pies de alto.",
        "Son dos puertas y tres ventanas.",
        "Hay quince o diecis\u{e9}is l\u{e1}mparas.",
        "Una entrada de once pies.",
        "The o2 sensor reads 21.",
        "Needs double 2 by 6 studs.",
        "The panel is 200 amps, two of 20 slots are free.",
        "It is one two-car garage door, 16 by 7 feet.",
    ] {
        assert_eq!(check(text), Ok(text.to_owned()), "{text}");
    }
}

/// D-7653: a long run of number words and other words is read in linear time.
#[test]
fn a_long_text_is_read_quickly() {
    let text = "twenty and 5 o ".repeat(40_000);
    let started = std::time::Instant::now();
    assert!(!crate::output_checks::spelled_number(&text));
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
