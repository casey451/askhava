//! The business text screens read a line as a homeowner sees it.
//! Requirements: BIZ-022, LIC-019, OPS-005, PICK-007, PICK-041. Decisions: D-7425, D-7426.
//!
//! Hermes: L-2671, L-2672, L-2674, L-2687, L-2688, L-2732, L-2809. Other-script and fullwidth
//! digits, decomposed accents, punctuation-joined number words, invisible and bidi characters and
//! the Spanish license words are all read. Fake text only.

use laftly_core::api::{fold_text, text_disguises};

use crate::about_us::{
    AboutUsRefusal, CHANNELS, CLAIMS, CONTACT, LICENSED, NUMBER_WORDS, screen, screen_public_name,
};
use crate::complaints::{SAFETY_WORDS, has_safety_word};
use crate::links::{NameRefusal, screen_names};

/// L-2671: a phone in fullwidth, mathematical bold or Arabic-Indic digits is a phone number; six
/// ASCII digits are not.
#[test]
fn other_script_digits_are_a_phone_number() {
    for number in [
        "\u{FF19}\u{FF12}\u{FF18}\u{FF15}\u{FF15}\u{FF15}\u{FF10}\u{FF11}\u{FF14}\u{FF12}",
        "\u{1D7D7}\u{1D7D0}\u{1D7D6}\u{1D7D3}\u{1D7D3}\u{1D7D3}\u{1D7CE}\u{1D7CF}\u{1D7D2}\u{1D7D0}",
        "\u{0669}\u{0662}\u{0668}\u{0665}\u{0665}\u{0665}\u{0660}\u{0661}\u{0664}\u{0662}",
    ] {
        let line = format!("Text {number}");
        assert_eq!(screen(&line, false), Err(AboutUsRefusal::Contact), "{line}");
        assert_eq!(screen_public_name(&line), Err(AboutUsRefusal::Contact));
    }
    assert_eq!(screen("Open 9 to 5, since 199", false), Ok(()));
}

/// L-2674: contact wording with decomposed accents or a hyphen is contact wording; ordinary
/// words that hold the letters are not.
#[test]
fn decomposed_and_hyphenated_contact_wording_is_read() {
    for line in [
        "lla\u{301}mame al taller",
        "mi nu\u{301}mero esta en la puerta",
        "e-mail me for times",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
    for line in [
        "Pintamos casas",
        "We fix mailboxes",
        "Número uno en servicio",
    ] {
        assert_ne!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
}

/// L-2732: a safety word with a decomposed accent is a safety word; plain words are not.
#[test]
fn decomposed_safety_words_are_read() {
    for words in [
        "llamé a la polici\u{301}a",
        "me amenazo\u{301}",
        "llamé a la policía",
        "me amenazó",
        "THEY THREATENED ME",
    ] {
        assert!(has_safety_word(words), "{words}");
    }
    assert!(!has_safety_word("todo bien, gracias"));
}

/// L-2687, L-2809: an invisible character cannot hide a domain, and a bidi control, which
/// draws the line in another order than the screens read it, is refused.
#[test]
fn invisible_and_bidi_characters_cannot_hide_a_link() {
    assert_eq!(
        screen_public_name("acme.\u{200B}com"),
        Err(AboutUsRefusal::Contact)
    );
    assert_eq!(
        screen("\u{202E}moc.emca su llac", false),
        Err(AboutUsRefusal::Contact)
    );
    assert_eq!(
        screen_names("Acme\u{2066} Plumbing", None, None),
        Err(NameRefusal::Screened(AboutUsRefusal::Contact))
    );
    assert_eq!(screen_public_name("José's Plumbing"), Ok(()));
    assert_eq!(screen("Plomería José, desde 1998", false), Ok(()));
}

/// L-2672: number words joined by commas or slashes are a spelled phone number; a short list is
/// not.
#[test]
fn punctuation_joined_number_words_are_a_phone_number() {
    for line in [
        "Ring nine,two,eight,five,five,five,zero,one,four,two",
        "Ring nine/two/eight/five/five/five/zero/one/four/two",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
    assert_eq!(screen("one, two or three rooms", false), Ok(()));
}

/// L-2688: on a no-license card the Spanish and British license words and a license number are
/// refused; the same words pass on a licensed card.
#[test]
fn spanish_and_british_license_words_are_refused_without_a_license() {
    for line in [
        "Contratista con licencia",
        "Fully licenced",
        "Plomero licenciado",
        "License #45678 on file",
        "Licencia 12345",
    ] {
        assert_eq!(screen(line, true), Err(AboutUsRefusal::Licensed), "{line}");
    }
    assert_eq!(screen("Con licencia", false), Ok(()));
    assert_eq!(screen("We fix licensed work", false), Ok(()));
    assert_eq!(screen("Fix any license plate light", true), Ok(()));
}

/// Class guard (D-7425): every hostile spelling of a refused line is refused for the same reason.
#[test]
fn every_disguise_of_a_refused_line_is_refused() {
    let lines = [
        ("Call me at 928-555-0142", AboutUsRefusal::Contact),
        ("Visit example.com", AboutUsRefusal::Contact),
        ("Find us on Facebook", AboutUsRefusal::Channel),
        ("The top plumber in town", AboutUsRefusal::Claim),
    ];
    for (plain, why) in lines {
        assert_eq!(screen(plain, false), Err(why), "{plain}");
        for line in text_disguises(plain) {
            assert_eq!(screen(&line, false), Err(why), "{line:?}");
        }
    }
}

/// Class guard (D-7425): every whole-word list is kept folded, so no entry is one a folded line
/// can never match.
#[test]
fn every_word_list_entry_is_folded() {
    let lists: [&[&str]; 6] = [
        CONTACT,
        CHANNELS,
        CLAIMS,
        LICENSED,
        NUMBER_WORDS,
        &SAFETY_WORDS,
    ];
    for entry in lists.iter().flat_map(|list| list.iter()) {
        assert_eq!(fold_text(entry), *entry, "{entry}");
    }
}

/// L-2673: "o" between two Spanish numbers is "or" when the range ends there; in a longer run it is
/// still a spoken zero.
#[test]
fn a_spanish_range_is_not_a_phone_number() {
    for line in ["Limpiamos uno o dos pisos", "Casas de dos o tres cuartos"] {
        assert_eq!(screen(line, false), Ok(()), "{line}");
    }
    for line in [
        "nueve dos o cinco cinco cinco",
        "nueve dos ocho o uno cuatro dos",
        "nine two eight o one four two",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
}

/// L-2675: a direction to follow the business elsewhere is a channel, in the public name too.
#[test]
fn follow_us_is_a_direction_to_another_channel() {
    for line in ["Follow us on Instagram", "Síguenos en Instagram"] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Channel), "{line}");
        assert_eq!(screen_public_name(line), Err(AboutUsRefusal::Channel));
    }
    assert_eq!(screen("We follow the city code", false), Ok(()));
}

/// L-2680: a year that ends a sentence does not join the count that starts the next; dotted and
/// spaced phone numbers are still refused.
#[test]
fn a_year_and_a_count_are_not_a_phone_number() {
    assert_eq!(screen("Since 1998. 500 homes served", false), Ok(()));
    for line in [
        "Reach us: 928.555.0142",
        "Reach us: 928. 555. 0142",
        "Since 1998. 555 0142",
        "928 555 1998. 5",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
}

/// L-2681, L-2682: a material's name holding "top" is no ranking, a ranking beside it still is, and
/// a ranking in figures is refused like one in words.
#[test]
fn rankings_are_refused_and_top_coats_are_not() {
    for line in ["We apply a clear top coat", "Counter top repair"] {
        assert_eq!(screen(line, false), Ok(()), "{line}");
    }
    for line in [
        "The top plumber in town",
        "Top coat work by the top painter",
        "Number 1 plumber",
        "No. 1 in Havasu",
        "El número uno en plomería",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Claim), "{line}");
    }
    assert_eq!(screen("A crew of 12, 1 truck", false), Ok(()));
}

/// L-2684: a domain ending with no name before it is no link; a name with marks around it is.
#[test]
fn a_domain_needs_a_name() {
    assert_eq!(screen("Domestic work only (.us)", false), Ok(()));
    for line in ["Visit (acme.us)", "Visit acme(.us)"] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
}
