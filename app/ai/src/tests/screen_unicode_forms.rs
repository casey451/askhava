//! The AI text screen reads an AI text as a reader sees it.
//! Requirements: AI-019, AI-021, CARD-010. Decisions: D-7425. Hermes: L-2599, L-2601.
//!
//! An invisible mark inside a listed word leaves the word whole, a link with an internationalized
//! or punycode ending is a link, and the class guard feeds the checks every hostile spelling of a
//! refused text. Fake text only.

use askhava_catalog::api::RESTRICTED_WORDS;
use askhava_core::api::text_disguises;

use super::schemas::scrubbed;
use crate::output_checks::{Against, check_output};
use crate::schemas::{ScreenHit, Screened, TextKind, screen_text};

/// L-2601: a listed word with a combining grapheme joiner or a variation selector inside is the
/// listed word; the plain word is the control, and an accent written as a combining mark passes.
#[test]
fn an_invisible_mark_inside_a_listed_word_is_read() {
    let entry = RESTRICTED_WORDS[0];
    let (head, tail) = entry.split_at(1);
    for mark in ['\u{034F}', '\u{FE0F}', '\u{180B}', '\u{E0101}'] {
        let text = format!("Where is the leak? {head}{mark}{tail}");
        assert_eq!(
            screen_text(TextKind::Question, &text),
            Screened::Fallback(ScreenHit::Restricted(entry)),
            "U+{:04X}",
            u32::from(mark)
        );
    }
    let plain = format!("Where is the leak? {entry}");
    assert_eq!(
        screen_text(TextKind::Question, &plain),
        Screened::Fallback(ScreenHit::Restricted(entry))
    );
    let accent = "Is the cafe\u{301} sink leaking?";
    assert!(matches!(
        screen_text(TextKind::Question, accent),
        Screened::Use(_)
    ));
}

/// L-2599: a link whose ending is punycode or a word in another script is a link; abbreviations
/// and decimals are not.
#[test]
fn an_internationalized_link_is_a_link() {
    for text in [
        "Visit example.xn--p1ai/path",
        "Visit пример.рф now",
        "Visit example.\u{0645}\u{0648}\u{0642}\u{0639}",
    ] {
        assert_eq!(
            screen_text(TextKind::Question, text),
            Screened::Fallback(ScreenHit::Url),
            "{text}"
        );
    }
    for text in [
        "Is 9 a.m. ok?",
        "Any part, e.g. the valve?",
        "Is it 3.5 feet?",
        "Sr. Lopez?",
    ] {
        assert!(
            matches!(screen_text(TextKind::Question, text), Screened::Use(_)),
            "{text}"
        );
    }
}

/// Class guard (D-7425): every hostile spelling of a refused text is refused too.
#[test]
fn every_disguise_of_a_refused_text_is_refused() {
    let words = scrubbed("the sink leaks, 928 555 0142, text me");
    let sources = [words.as_str()];
    let against = Against {
        sources: &sources,
        business_names: &[],
    };
    for plain in [
        "All top-rated pros.",
        "The sink leaks, 928-555-0142.",
        "The sink leaks, text me.",
        "The sink leaks, see example.com today.",
    ] {
        assert!(
            check_output(TextKind::JobCard, plain, &against).is_err(),
            "{plain}"
        );
        for text in text_disguises(plain) {
            let out = check_output(TextKind::JobCard, &text, &against);
            assert!(out.is_err(), "{text:?} passed as {out:?}");
        }
    }
}
