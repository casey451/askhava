//! The scrubber cuts every spelling of a contact detail like the plain one.
//! Requirements: AI-002, AI-020. Decisions: D-7425. Hermes: L-0886, L-0887, L-0889.
//!
//! A phone in any script's digits, split by any dash, or percent-encoded in other-script digits
//! is cut like the ASCII one. Fake numbers only (555-01xx).

use askhava_core::api::text_disguises;

use crate::api::{CommonWords, Known, NameMemory, phone_shaped, scrub};

fn scrubbed(text: &str) -> String {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(text, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// `text` written in the digits of the script whose zero is `zero`.
fn in_script(text: &str, zero: u32) -> String {
    text.chars()
        .map(|c| {
            c.to_digit(10)
                .and_then(|d| char::from_u32(zero + d))
                .unwrap_or(c)
        })
        .collect()
}

/// L-0886: a phone in Bengali, Thai, Tibetan, Myanmar or Adlam digits is cut, as the Devanagari
/// one already was; no digit of it is left.
#[test]
fn other_script_digits_are_cut() {
    for zero in [0x09E6, 0x0E50, 0x0F20, 0x1040, 0x1E950, 0x0966] {
        let text = format!("call me {}", in_script("9285550142", zero));
        let out = scrubbed(&text);
        assert_eq!(out, "call me [removed]", "{text:?}");
        assert!(phone_shaped(&text), "{text:?}");
    }
}

/// L-0887: the figure dash and the horizontal bar join a digit run like the en dash does, in the
/// scrubber as in `phone_shaped` (D-6388); the en dash forms are the controls.
#[test]
fn figure_dash_and_bar_join_digit_runs() {
    for dash in ['\u{2012}', '\u{2015}', '\u{2013}'] {
        for text in [
            format!("call me 928{dash}555 0142"),
            format!("call me 55{dash}5 0142"),
        ] {
            assert_eq!(scrubbed(&text), "call me [removed]", "{text:?}");
        }
        let code = format!("Gate code 12{dash}34");
        assert_eq!(scrubbed(&code), "Gate code [removed]", "{code:?}");
    }
}

/// L-0889: a token percent-encoding a fullwidth or Arabic-Indic digit is read after decoding as
/// the digit it spells; the plain number and D-5029's percent sign are the controls.
#[test]
fn percent_decoded_digits_are_normalized() {
    for text in [
        "call 555%EF%BC%91234",
        "call %D9%A5%D9%A5%D9%A5%D9%A5%D9%A5%D9%A5%D9%A5",
        "call 5551234",
    ] {
        assert_eq!(scrubbed(text), "call [removed]", "{text:?}");
    }
    assert_eq!(scrubbed("about 50% done"), "about 50% done");
}

/// Class guard (D-7425): every hostile spelling of a phone, an email and a code is cut whole.
#[test]
fn every_disguise_of_a_contact_is_cut() {
    for plain in [
        "call me 928-555-0142",
        "mail bob@example.com",
        "Gate code 12-34",
    ] {
        let lead = plain.rsplit_once(' ').map_or("", |(lead, _)| lead);
        for disguised in text_disguises(plain) {
            let text = format!(
                "{lead} {}",
                disguised.rsplit_once(' ').map_or("", |(_, t)| t)
            );
            let out = scrubbed(&text);
            assert_eq!(out, format!("{lead} [removed]"), "{text:?}");
        }
    }
}

/// Class guard (L-0887, D-6388): every dash `phone_shaped` joins on reads `-` once normalized, so
/// the scrubber and `phone_shaped` cannot disagree on a dash again.
#[test]
fn every_phone_joiner_dash_normalizes_to_a_hyphen() {
    for dash in "\u{2010}\u{2011}\u{2012}\u{2013}\u{2014}\u{2015}\u{2212}".chars() {
        assert_eq!(crate::scrub::normalize(&dash.to_string()), "-", "{dash:?}");
    }
}
