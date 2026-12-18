//! Tests for the one text normalization every screen reads through.
//! Decisions: D-7425.
//!
//! Every decimal digit, dash and invisible mark is covered, the steps are stable, and every hostile
//! spelling [`disguises`] makes folds back to the plain text, so a screen that reads through
//! [`fold_text`] refuses each one as it refuses the plain one.

use crate::api::{
    ascii_digit, fold_text, is_bidi_control, is_dash, is_invisible, is_top_label,
    text_disguises as disguises, unify_text, visible_text,
};

/// One digit seven from scripts the scrubber's own list never named (L-0886).
const SEVENS: &[char] = &[
    '\u{09ED}',
    '\u{0E57}',
    '\u{0F27}',
    '\u{1047}',
    '\u{17E7}',
    '\u{1E957}',
    '\u{1D7D5}',
    '\u{FF17}',
    '\u{0667}',
    '\u{06F7}',
    '\u{096D}',
    '\u{11DE7}',
    '\u{1E5F8}',
];

/// Every block of ten decimal digits maps zero to nine, and every digit seven tried reads `7`.
#[test]
fn every_decimal_digit_reads_as_its_ascii_digit() {
    for seven in SEVENS {
        assert_eq!(
            ascii_digit(*seven),
            Some('7'),
            "U+{:04X}",
            u32::from(*seven)
        );
        assert_eq!(unify_text(&seven.to_string()), "7");
    }
    let mut blocks = 0;
    for code in 0..=0x10FFFF_u32 {
        let Some(c) = char::from_u32(code) else {
            continue;
        };
        if ascii_digit(c) == Some('0') {
            blocks += 1;
            for d in 0..10 {
                let digit = char::from_u32(code + d).unwrap_or(c);
                assert!(digit.is_numeric(), "U+{:04X} is no digit", code + d);
                assert_eq!(ascii_digit(digit).and_then(|a| a.to_digit(10)), Some(d));
            }
        }
    }
    assert_eq!(blocks, 77, "one block per Nd script block, Unicode 17");
    assert_eq!(ascii_digit('a'), None);
    assert_eq!(
        ascii_digit('\u{00BD}'),
        None,
        "a fraction is no decimal digit"
    );
}

/// Every dash and the minus sign read `-` (L-0887, L-2581); an en dash between digits too.
#[test]
fn every_dash_reads_as_a_hyphen() {
    let dashes = "\u{2010}\u{2011}\u{2012}\u{2013}\u{2014}\u{2015}\u{2212}\u{FE58}\u{FE63}\u{FF0D}";
    for dash in dashes.chars() {
        assert!(is_dash(dash) || unify_text(&dash.to_string()) == "-");
        assert_eq!(unify_text(&format!("928{dash}555")), "928-555");
    }
    assert!(!is_dash('_'));
}

/// No invisible mark survives, before or after NFKC, and each step is stable (L-2601).
#[test]
fn no_invisible_mark_survives_and_each_step_is_stable() {
    for code in 0..=0x10FFFF_u32 {
        let Some(c) = char::from_u32(code) else {
            continue;
        };
        let one = c.to_string();
        let unified = unify_text(&one);
        assert!(!unified.chars().any(is_invisible), "U+{code:04X}");
        assert_eq!(unify_text(&unified), unified, "U+{code:04X}");
        let folded = fold_text(&one);
        assert_eq!(fold_text(&folded), folded, "U+{code:04X}");
    }
    for mark in [
        '\u{034F}',
        '\u{FE0F}',
        '\u{180B}',
        '\u{3164}',
        '\u{FFA0}',
        '\u{E0101}',
    ] {
        assert!(is_invisible(mark), "U+{:04X}", u32::from(mark));
        assert_eq!(visible_text(&format!("co{mark}caine")), "cocaine");
    }
    for control in ['\u{202E}', '\u{2066}', '\u{200F}'] {
        assert!(is_bidi_control(control) && is_invisible(control));
    }
    assert!(!is_bidi_control('a') && !is_invisible(' '));
}

/// Accents, case, apostrophes and full stops fold away; plain words stay as they are.
#[test]
fn fold_drops_accents_and_case_and_keeps_plain_words() {
    assert_eq!(fold_text("LLÁMAME"), "llamame");
    assert_eq!(fold_text("lla\u{301}mame"), "llamame");
    assert_eq!(fold_text("polici\u{301}a"), "policia");
    assert_eq!(fold_text("İstanbul"), "istanbul");
    assert_eq!(unify_text("it\u{2019}s bob\u{3002}com"), "it's bob.com");
    assert_eq!(fold_text("We fix mailboxes."), "we fix mailboxes.");
    assert_eq!(visible_text("café ½"), "café 1\u{2044}2");
}

/// Every disguise folds back to the plain text, and none is the plain text itself.
#[test]
fn every_disguise_folds_back_to_the_plain_text() {
    for plain in [
        "call 928-555-0142",
        "email bob@example.com",
        "it's background-checked",
        "llámame al 9285550142",
    ] {
        let all = disguises(plain);
        assert!(all.len() >= 8, "{plain}: {}", all.len());
        for d in all {
            assert_ne!(d, plain);
            assert_eq!(fold_text(&d), fold_text(plain), "{d:?}");
        }
    }
}

/// A domain may end in letters of any script or a punycode label; digits, one letter and a
/// bare `xn--` may not (L-0268, L-2599).
#[test]
fn a_top_label_is_letters_of_any_script_or_punycode() {
    for label in [
        "com",
        "COM",
        "\u{0440}\u{0444}",
        "\u{0645}\u{0648}\u{0642}\u{0639}",
        "xn--p1ai",
        "XN--P1AI",
    ] {
        assert!(is_top_label(label), "{label}");
    }
    for label in ["5", "m", "xn--", "c0m", "", "abcdefghijklmnopqrstuvwxy"] {
        assert!(!is_top_label(label), "{label}");
    }
}
