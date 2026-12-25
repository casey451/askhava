//! TD-PICK-03 (PICK-007): a quote whose notes, wording or tier names hold phone digits, a link, an
//! email, spelled-out numbers or "text me" / "call me" wording goes back to the business, and the
//! line it reads names no value. Every number and address here is made up (555 numbers,
//! `example.com`).

use laftly_catalog::api::RESTRICTED_WORDS;
use laftly_licensing::api::{LicenseKind, QuoteRefusal};

use crate::api::{Bounce, Format, Price, QuoteForm, QuoteRules, parse_quote};
use crate::intake::{Count, phone_shaped};

const RULES: QuoteRules = QuoteRules {
    format: Format::Firm,
    construction_type: false,
    license: LicenseKind::None,
    handyman: false,
    certified: false,
};

fn with_notes(notes: &str) -> QuoteForm {
    QuoteForm {
        price: Price::Firm(25_000),
        notes: notes.to_owned(),
        original: String::new(),
        ai_read: false,
        earliest_visit: None,
    }
}

const CONTACT: [&str; 9] = [
    "Call 928-555-0142 for a faster answer.",
    "Reach us at 928 555 0142.",
    "Photos at www.example.com of past work.",
    "See https://example.com/work first.",
    "Email pat@example.com with questions.",
    "My cell is nine two eight five five five.",
    "Just text me and I can come sooner.",
    "Call me before you pick.",
    "Fastest is to message me directly.",
];

/// TD-PICK-03: each contact shape in the notes bounces.
#[test]
fn td_pick_03_contact_in_the_notes_bounces() {
    for notes in CONTACT {
        let got = parse_quote(with_notes(notes), &RULES);
        assert_eq!(got, Err(Bounce::Contact), "{notes}");
    }
}

/// TD-PICK-03: the same check covers the original wording and each tier name.
#[test]
fn td_pick_03_wording_and_tier_names_are_checked() {
    let mut text_quote = with_notes("");
    text_quote.original = "250 for the job, text me at 928-555-0142".to_owned();
    assert_eq!(parse_quote(text_quote, &RULES), Err(Bounce::Contact));
    let mut tiers = with_notes("");
    tiers.price = Price::Tiers(vec![("Basic 928-555-0142".to_owned(), 9_000)]);
    let tier_rules = QuoteRules {
        format: Format::Tiers,
        ..RULES
    };
    assert_eq!(parse_quote(tiers, &tier_rules), Err(Bounce::Contact));
}

/// TD-PICK-03: ordinary job notes pass unchanged, a carrier-restricted phrase is sent back on its
/// own line, and no bounce line repeats what the business wrote.
#[test]
fn td_pick_03_clean_notes_pass_and_lines_hold_no_value() {
    for notes in [
        "Price includes parts and labor. Two year warranty on the motor.",
        "Can start Tuesday morning; about 3 hours of work.",
        "",
    ] {
        assert!(parse_quote(with_notes(notes), &RULES).is_ok(), "{notes}");
    }
    let restricted = format!("We do not sell {}.", RESTRICTED_WORDS[0]);
    assert_eq!(
        parse_quote(with_notes(&restricted), &RULES),
        Err(Bounce::Restricted)
    );
}

/// TD-PICK-03: no line of any bounce, all seven, repeats a value, and a form's `Debug` shows
/// none of the business's text (rust brain R6).
#[test]
fn td_pick_03_no_bounce_line_or_debug_holds_a_value() {
    let every = [
        Bounce::Contact,
        Bounce::Restricted,
        Bounce::WrongFormat,
        Bounce::NeedsHours,
        Bounce::Amounts,
        Bounce::Handyman(QuoteRefusal::NotCertified),
        Bounce::Handyman(QuoteRefusal::OverHandymanLimit),
    ];
    for bounce in every {
        let line = bounce.message().to_lowercase();
        assert!(
            !line.contains("555") && !line.contains("example"),
            "{bounce:?}"
        );
    }
    let mut form = with_notes(CONTACT[0]);
    form.original = CONTACT[4].to_owned();
    form.price = Price::Tiers(vec![("Basic 928-555-0142".to_owned(), 9_000)]);
    let shown = format!("{form:?}");
    assert!(
        !shown.contains("555") && !shown.contains("example"),
        "{shown}"
    );
}

/// TD-PICK-03 (PICK-007; D-7425; Hermes L-0265, L-2672): a phone in other-script digits, number
/// words joined by commas, and a domain with an ideographic or fullwidth full stop bounce like
/// their plain forms; a short list of numbers still passes.
#[test]
fn td_pick_03_unicode_and_punctuation_spellings_bounce() {
    for notes in [
        "Ring \u{0669}\u{0662}\u{0668}\u{0665}\u{0665}\u{0665}\u{0660}\u{0661}\u{0664}\u{0662} anytime.",
        "Ring \u{09EF}\u{09E8}\u{09EE}\u{09EB}\u{09EB}\u{09EB}\u{09E6}\u{09E7}\u{09EA}\u{09E8} anytime.",
        "Ring nine,two,eight,five,five,five,zero,one,four,two anytime.",
        "Photos at acme\u{3002}example of past work.",
        "Photos at acme\u{FF0E}example of past work.",
        "Write bob\u{FF20}example\u{3002}com today.",
    ] {
        let got = parse_quote(with_notes(notes), &RULES);
        assert_eq!(got, Err(Bounce::Contact), "{notes}");
    }
    for notes in [
        "One, two or three rooms, your pick.",
        "Sizes 24/36 in stock.",
    ] {
        assert!(parse_quote(with_notes(notes), &RULES).is_ok(), "{notes}");
    }
}

/// Class guard (D-7425): every hostile spelling of a contact quote bounces too.
#[test]
fn td_pick_03_every_disguise_of_a_contact_bounces() {
    for plain in CONTACT {
        for notes in laftly_core::api::text_disguises(plain) {
            let got = parse_quote(with_notes(&notes), &RULES);
            assert_eq!(got, Err(Bounce::Contact), "{notes:?}");
        }
    }
}

/// PICK-052, L-3009, D-7425: an off-platform phrase is refused however its letters are disguised
/// (an invisible mark inside a word, fullwidth letters), and an ordinary accented note passes.
#[test]
fn l3009_a_disguised_off_platform_phrase_is_refused() {
    for phrase in crate::api::OFF_PLATFORM {
        for hidden in laftly_core::api::text_disguises(phrase) {
            let note = format!("We can start Monday, {hidden}");
            assert!(crate::api::check_note(&note).is_err(), "{note:?}");
        }
    }
    let plain = "Llevamos nuestro propio jabón y podemos empezar el lunes.";
    assert_eq!(crate::api::check_note(plain), Ok(()));
}

/// PICK-007, CARD-008, D-7653: Spanish teens and tens count as the two digits each spells, so a
/// phone number said in pairs bounces, on one line or several.
#[test]
fn td_pick_03_a_spanish_number_said_in_pairs_bounces() {
    for number in [
        "nueve dos ocho cinco cinco cinco cero uno cuatro dos",
        "noventa y dos ocho, cincuenta y cinco, cincuenta y cinco, cero uno cuatro dos",
        "noventa y dos ocho, cincuenta y cinco, cincuenta y cinco",
        "noventa y dos ochenta y cinco cincuenta y cinco catorce",
        "Noventa y dos. Ochenta y cinco. Cincuenta y cinco. Catorce",
        "noventa-y-dos ochenta-y-cinco cincuenta-y-cinco catorce",
        "quince,veinte,treinta,cuarenta",
        "veintid\u{f3}s diecis\u{e9}is once cuarenta",
        "928 cincuenta y cinco 01",
        "cincuenta y cinco 50142",
        "diez veinte treinta 4",
        "noventa y dos ochenta y cinco diez y seis 4",
        "veinte y dos tres cuatro",
        "treinta y uno dos tres",
        "555\ncincuenta y cinco\n01",
        "noventa y dos\nochenta y cinco\ncincuenta y cinco\n01 42",
        "928 cincuenta y cinco cinco o catorce dos",
        "928-55 cinco o catorce dos",
    ] {
        let notes = format!("Buen trabajo, {number}");
        let got = parse_quote(with_notes(&notes), &RULES);
        assert_eq!(got, Err(Bounce::Contact), "{notes}");
    }
}

/// PICK-007, D-7653: a run ends at the "o" of a range, "a", "entre", a "y" between two tens and a price or unit
/// word, so ranges, amounts, sizes and lists in words stay.
#[test]
fn td_pick_03_spanish_ranges_and_amounts_stay() {
    for notes in [
        "treinta o cuarenta",
        "entre veinte y treinta",
        "de quince a veinte d\u{ed}as",
        "ciento cincuenta d\u{f3}lares",
        "dos mil quinientos",
        "Tarda treinta o cuarenta, o cincuenta o sesenta minutos.",
        "Entre veinte y treinta y cuarenta y cincuenta pies.",
        "Quince o veinte, treinta o cuarenta y cinco.",
        "Quince d\u{ed}as, veinte horas, treinta pies, cuarenta metros.",
        "Cincuenta d\u{f3}lares, sesenta pesos, setenta a\u{f1}os, ochenta horas.",
        "Veinte% ahora, treinta% luego, cincuenta% al final.",
        "Veinte %, treinta %, cincuenta %, sesenta %.",
        "Veinte por ciento, treinta por ciento, cincuenta por ciento, doce por ciento.",
        "Mil doscientos cincuenta y cinco, sin impuesto.",
        "Treinta y cinco a\u{f1}os de experiencia.",
        "Puerta de diez y seis por veinte y dos pies.",
        "Quince, veinte y treinta pies.",
        "Hecho en quince. Veinte si llueve.",
        "Once l\u{e1}mparas, doce enchufes y quince cajas.",
        "Done at once, 2024 code met.",
        "treinta\ncuarenta\ncincuenta\nsesenta",
    ] {
        let got = parse_quote(with_notes(notes), &RULES);
        assert!(got.is_ok(), "{notes}: {got:?}");
    }
}

/// PICK-007, L-2989, D-7653: a long Spanish text of numbers is read in linear time.
#[test]
fn td_pick_03_a_long_spanish_list_is_read_quickly() {
    let notes = "treinta y cinco o ".repeat(1_000);
    let started = std::time::Instant::now();
    assert!(parse_quote(with_notes(&notes), &RULES).is_ok());
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}

/// BIZ-022, PICK-052, L-2678: the About us line refuses every contact phrase a quote's note does,
/// so the two lists cannot drift apart. The cash phrases are the note's own rule.
#[test]
fn l2678_about_us_refuses_every_contact_phrase_of_a_note() {
    use laftly_businesses::api::{AboutUsRefusal, screen_about_us};
    let paying = ["cash", "venmo", "zelle", "off the app"];
    let phrases = crate::api::OFF_PLATFORM.into_iter();
    for phrase in phrases.filter(|p| !paying.iter().any(|w| p.contains(w))) {
        let line = format!("Good work, {phrase} today");
        let got = screen_about_us(&line, false);
        assert_eq!(got, Err(AboutUsRefusal::Contact), "{line}");
    }
}

/// PICK-007, D-3022, L-2989, L-2991: each start of a long number list is read only as far as 11
/// digits, and the answers stay: the list passes, and a phone number at its end still bounces.
#[test]
fn l2989_a_long_number_list_passes_and_a_number_after_it_bounces() {
    let list = "123456\n".repeat(2_000);
    assert_eq!(parse_quote(with_notes(&list), &RULES).map(|_| ()), Ok(()));
    for end in ["555\n0142", "928\n555\n0142", "1\n928\n555\n0142"] {
        let ended = format!("{list}{end}");
        let got = parse_quote(with_notes(&ended), &RULES);
        assert_eq!(got, Err(Bounce::Contact), "{end:?}");
    }
}

/// PICK-007, D-3022, L-2989, L-2991: a number run is read in linear time (quadratic, this took
/// close to a minute).
#[test]
fn l2989_a_long_number_run_is_read_quickly() {
    let run = vec![Count::Digits(6); 60_000];
    let started = std::time::Instant::now();
    assert!(!phone_shaped(&run));
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    for (tail, shaped) in [(4, true), (1, true), (5, true), (2, false)] {
        assert_eq!(
            phone_shaped(&[Count::Digits(6), Count::Digits(tail)]),
            shaped
        );
    }
}
