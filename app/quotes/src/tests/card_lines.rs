//! TD-CARD-02, TD-CARD-03 and TD-CARD-07 card cases (CARD-010, CARD-012, CARD-019, FEE-045;
//! rust brain R6, R17): the gate removes every carrier-restricted phrase and logs only the list
//! entry, the Spanish line shows only to a business that speaks Spanish, and every card says how
//! many businesses got it, with the fee-free line for the catalog's fee-free job types. All
//! descriptions here are made up.

use std::cell::RefCell;
use std::io::Write;
use std::sync::Once;

use laftly_catalog::api::{RESTRICTED_WORDS, parse, restricted_match};
use proptest::prelude::*;

use crate::api::{CardLines, CardParts, DEFAULT_MIN_WORDS, Place, Timing, build_card, final_gate};

const CATALOG: &str = include_str!("../../../../docs/catalog/categories.yaml");
const FILLER: [&str; 8] = [
    "garage", "cabinet", "hinge", "broken", "loose", "door", "shelf", "since",
];

fn parts(category: &str, description: &str) -> CardParts {
    CardParts {
        category: category.to_owned(),
        town: "Lake Havasu City".to_owned(),
        place: Place::House,
        description: description.to_owned(),
        answers: vec![("Where".to_owned(), "Inside the house".to_owned())],
        timing: Some(Timing::NoRush),
        danger: None,
        photos: Vec::new(),
        concept: None,
    }
}

fn lines(sent_to: u32, prefers_spanish: bool, fee_free: bool) -> CardLines {
    CardLines {
        sent_to,
        prefers_spanish,
        fee_free,
    }
}

thread_local! {
    /// What this test thread logged while [`logged`] listens; `None` drops the lines.
    static CAPTURE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// The writer of the one process-wide subscriber: it keeps a line only on a listening thread.
struct Sink;

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        CAPTURE.with_borrow_mut(|c| c.as_mut().map(|v| v.extend_from_slice(buf)));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs `run` and returns what it logged on this thread. One global subscriber is installed
/// once, so the removal's log callsite is always enabled: a scoped subscriber raced other test
/// threads registering the same callsite and could miss the first event (D-1034).
fn logged(run: impl FnOnce()) -> String {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_writer(|| Sink)
            .with_ansi(false)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("one global subscriber");
    });
    CAPTURE.set(Some(Vec::new()));
    run();
    let bytes = CAPTURE.take().unwrap_or_default();
    String::from_utf8(bytes).expect("utf-8 log")
}

/// TD-CARD-02: a planted phrase from each CARD-010 category (sex, hate, alcohol, firearms,
/// tobacco, cannabis and other drugs) leaves the card, and the log names the list entry, never
/// the description around it (CARD-010, D-485).
#[test]
fn td_card_02_each_category_is_removed_and_logged_by_entry() {
    let planted = [
        ("Porn", "porn"),
        ("Neo-Nazi", "neo nazi"),
        ("BEER", "beer"),
        ("shotgun", "shotgun"),
        ("Cigarettes", "cigarettes"),
        ("marijuana", "marijuana"),
        ("cocaine", "cocaine"),
        ("cerveza", "cerveza"),
    ];
    for (plant, entry) in planted {
        let text = format!("The garage cabinet by the {plant} shelf has a broken hinge.");
        let mut card = None;
        let log = logged(|| card = Some(build_card(&parts("Handyman", &text), DEFAULT_MIN_WORDS)));
        let card = card.expect("card");
        assert_eq!(restricted_match(card.text()), None, "{plant} left the card");
        assert!(
            card.text()
                .contains("garage cabinet by the shelf has a broken hinge.")
        );
        assert_eq!(log.matches("restricted phrase removed").count(), 1, "{log}");
        assert!(log.contains(&format!("entry=\"{entry}\"")), "{log}");
        assert!(!log.contains("garage") && !log.contains("hinge"), "{log}");
    }
}

/// TD-CARD-02: every entry on the list is removed from a description, a card-field answer and a
/// line end alike (CARD-010).
#[test]
fn td_card_02_every_list_entry_is_removed() {
    for entry in RESTRICTED_WORDS {
        let text = format!("Fix the shelf near the {entry}. The door near the {entry} sticks");
        let gated = final_gate(&text);
        assert_eq!(restricted_match(&gated), None, "{entry}: {gated}");
        assert_eq!(
            gated, "Fix the shelf near the. The door near the sticks",
            "{entry}"
        );
    }
}

/// TD-CARD-02: a description with no listed phrase passes unchanged, everyday trade words too
/// (CARD-010, D-813).
#[test]
fn td_card_02_no_listed_phrase_passes_unchanged() {
    let texts = [
        "Pull the weed in the side yard and reseal the pipe joint, please.",
        "Fill the crack in the wall by the wine fridge in Essex style.",
        "Clean the gunk out of the nail gun and the heat gun.",
    ];
    for text in texts {
        let log = logged(|| assert_eq!(final_gate(text), text));
        assert!(log.is_empty(), "{log}");
    }
}

/// TD-CARD-02 with CARD-008: a domain holding a listed word is cut whole by the contact gate,
/// never split by the restricted removal into a shape that escapes it (PRIV-006).
#[test]
fn td_card_02_domain_with_a_listed_word_is_still_cut() {
    for domain in ["joes.beer.biz", "havasu.vape.shop"] {
        let gated = final_gate(&format!("Find us at {domain} today"));
        assert_eq!(gated, "Find.", "{domain}");
    }
}

/// TD-CARD-02: a hyphenated listed word leaves no fragment ("e-" from "e-cigarette").
#[test]
fn td_card_02_hyphen_fragment_is_dropped() {
    assert_eq!(
        final_gate("The e-cigarette shelf broke."),
        "The shelf broke."
    );
    assert_eq!(
        final_gate("Fix the shelf by the e-cigarette."),
        "Fix the shelf by the."
    );
}

proptest! {
    /// TD-CARD-02 property: whatever mix of words and list entries, no entry survives the gate,
    /// and gating again changes nothing (CARD-010, TD-CARD-11).
    #[test]
    fn td_card_02_no_entry_survives(
        words in prop::collection::vec(
            prop_oneof![
                prop::sample::select(FILLER.to_vec()),
                prop::sample::select(RESTRICTED_WORDS.to_vec()),
            ],
            1..20,
        ),
    ) {
        let gated = final_gate(&words.join(" "));
        prop_assert_eq!(restricted_match(&gated), None);
        prop_assert_eq!(final_gate(&gated), gated.clone());
    }
}

/// TD-CARD-03: "Homeowner prefers Spanish" shows only to a business that ticked "We speak
/// Spanish"; the stored text is the same for every business, and no card says own or rent or
/// "Landlord approval" (CARD-012, D-437).
#[test]
fn td_card_03_spanish_line_only_for_spanish_speakers() {
    let card = build_card(
        &parts("Plumbing", "The water heater leaks under the tank."),
        DEFAULT_MIN_WORDS,
    );
    let spanish = "Homeowner prefers Spanish";
    assert!(
        card.text_for(&lines(3, true, false), true)
            .contains(spanish)
    );
    assert!(
        !card
            .text_for(&lines(3, true, false), false)
            .contains(spanish)
    );
    assert!(
        !card
            .text_for(&lines(3, false, false), true)
            .contains(spanish)
    );
    assert!(!card.text().contains(spanish));
    for (prefers, speaks) in [(true, true), (true, false), (false, true), (false, false)] {
        let text = card
            .text_for(&lines(3, prefers, false), speaks)
            .to_lowercase();
        assert!(!text.contains("own or rent") && !text.contains("landlord approval"));
        assert!(text.starts_with(&card.text().to_lowercase()));
    }
}

/// TD-CARD-07: given N, the card says "Sent to <N> businesses." as its last line, with no cap
/// on N (CARD-019, CARD-003, D-188, D-1032).
#[test]
fn td_card_07_sent_to_line() {
    let card = build_card(
        &parts("Plumbing", "The water heater leaks under the tank."),
        DEFAULT_MIN_WORDS,
    );
    for (n, line) in [
        (3, "Sent to 3 businesses."),
        (4, "Sent to 4 businesses."),
        (1, "Sent to 1 business."),
        (5000, "Sent to 5000 businesses."),
    ] {
        let text = card.text_for(&lines(n, false, false), false);
        assert_eq!(text.lines().last(), Some(line));
        assert!(!text.contains("introduction fee"));
    }
}

/// TD-CARD-07: a buyer, pre-listing or refinance inspection or pest control's termite report for
/// a sale or loan (the catalog's `fee_free_job_types`) says "No introduction fee for this job.";
/// every other job type of each category with fee-free job types does not (FEE-045, D-403,
/// D-5216).
#[test]
fn td_card_07_fee_free_job_types_say_no_fee() {
    let catalog = parse(CATALOG).expect("catalog");
    let named = [
        "buyer inspection",
        "pre-listing inspection",
        "refinance inspection",
        "termite report for a sale or loan",
    ];
    let mut checked = Vec::new();
    for def in catalog
        .categories
        .iter()
        .filter(|c| !c.fee_free_job_types.is_empty())
    {
        let card = build_card(
            &parts(
                &def.name,
                "The house needs a report before the sale closes.",
            ),
            DEFAULT_MIN_WORDS,
        );
        for job_type in &def.job_types {
            let fee_free = def.fee_free_job_types.contains(job_type);
            assert_eq!(fee_free, named.contains(&job_type.as_str()), "{job_type}");
            let text = card.text_for(&lines(4, false, fee_free), false);
            let says = text.contains("\nNo introduction fee for this job.\nSent to 4 businesses.");
            assert_eq!(says, fee_free, "{job_type}");
        }
        checked.extend(def.fee_free_job_types.iter().map(String::as_str));
    }
    checked.sort_unstable();
    let mut expected = named.to_vec();
    expected.sort_unstable();
    assert_eq!(checked, expected);
}

/// TD-CARD-11; CARD-008, L-2957: a stop typed inside a phone number or a spelled email does not
/// split it into pieces each too short for the gate; an ordinary question still ends a sentence.
#[test]
fn l2957_a_stop_inside_a_contact_never_hides_it() {
    for text in [
        "The sink leaks at 928! 555! 0142",
        "The sink leaks at 928? 555? 0142",
        "The sink leaks, nine! two! eight! five!",
        "The sink leaks, nine. two. eight. five.",
        "The sink leaks, pat at! example dot! com",
    ] {
        let gated = final_gate(text);
        assert!(gated.starts_with("The sink leaks"), "{gated}");
        for left in ["0142", "555", "two", "eight", "example"] {
            assert!(!gated.contains(left), "{text:?} left {gated:?}");
        }
    }
    let plain = "Is the heater broken? It stopped at 5! The pilot is out.";
    assert_eq!(final_gate(plain), plain);
}

/// TD-CARD-11; CARD-005, CARD-008, L-2959: a quote mark or bracket before a name or a street does
/// not hide its capital letter.
#[test]
fn l2959_a_quoted_name_is_still_a_name() {
    for text in [
        "The sink leaks. Text \"Pat\" first",
        "The sink leaks. Call (Pat) first",
        "The sink leaks. Mrs. \u{201c}Lee\u{201d} is home",
        "The sink leaks. It is 1234 (Canary) corner",
    ] {
        let gated = final_gate(text);
        assert!(!gated.contains("Pat") && !gated.contains("Lee"), "{gated}");
        assert!(!gated.contains("Canary"), "{gated}");
    }
}

/// TD-CARD-11; CARD-008, L-2968: an address written word first (a P.O. box, a Spanish street) is
/// cut from its first word; a breaker box or a street with no number stays.
#[test]
fn l2968_a_word_first_address_is_cut() {
    for text in [
        "The sink leaks. PO Box 4521",
        "The sink leaks. P.O. Box 4521",
        "The sink leaks. P. O. Box #4521",
        "The sink leaks. Calle Luna 45",
        "The sink leaks. Calle de la Luna 45",
        "The sink leaks. avenida juarez 1200",
    ] {
        let gated = final_gate(text);
        assert_eq!(gated, "The sink leaks.", "{text:?}");
    }
    for plain in [
        "Breaker box 3 is humming.",
        "Hay un hoyo en la calle con 3 metros de largo.",
        "The fence faces the calle side.",
    ] {
        assert_eq!(final_gate(plain), plain);
    }
}

/// TD-CARD-02; CARD-010, L-2951: a listed word written with an invisible mark inside it or in
/// fullwidth letters reads as the word, so it leaves the card like the plain one; other text, an
/// accent or an invisible mark in it included, comes back as written.
#[test]
fn l2951_a_disguised_restricted_word_leaves_the_card() {
    for entry in RESTRICTED_WORDS {
        for hidden in laftly_core::api::text_disguises(entry) {
            let gated = final_gate(&format!("Fix the shelf near the {hidden} door today"));
            assert_eq!(gated, "Fix the shelf near the door today", "{hidden:?}");
        }
    }
    let text = "Fix the be\u{200b}er shelf";
    let log = logged(|| assert_eq!(final_gate(text), "Fix the shelf"));
    assert!(log.contains("entry=\"beer\""), "{log}");
    assert_eq!(
        final_gate("Fix the beer\u{200b}porn shelf"),
        "Fix the shelf"
    );
    for plain in [
        "Arregle el caño, la llave y el baño.",
        "The hea\u{200b}ter leaks by the \u{ff41} side.",
    ] {
        assert_eq!(final_gate(plain), plain);
    }
}

/// Each contact in `cut` goes with its sentence and each text in `whole` stays as written.
pub(super) fn cut_and_whole(cut: &[&str], whole: &[&str]) {
    for contact in cut {
        let gated = final_gate(&format!("The sink leaks. {contact}"));
        assert_eq!(gated, "The sink leaks.", "{contact:?}");
    }
    for plain in whole {
        assert_eq!(final_gate(plain), *plain);
    }
}

/// TD-CARD-11; CARD-008, D-2622, D-7641, L-2958: a comma or a number word inside a code does not end
/// it; a count and a size, a dollar price and two choices joined by "o" are no code.
#[test]
fn l2958_a_code_with_a_comma_or_a_number_word_is_cut() {
    cut_and_whole(
        &[
            "Gate code 4,412",
            "Gate code: 4,4,1,2",
            "gate code 4 four 1 2",
            "gate code four 4 1 2",
            "pin 4-four-12",
            "Gate code 4 4 oh 1",
            "Gate one for 120",
            "clave 4,412",
            "código 4 cuatro 1 2",
            "codigo cuatro 4 1 2",
            "código 4 o 1 2",
        ],
        &[
            "New gate, two 10 foot panels.",
            "Gate needs one 3/4 inch hinge.",
            "New gate $1,200 installed.",
            "Work is to code, 4,000 sq ft.",
            "Gate opener rated 1,200 lb.",
            "Error code 4, two times.",
            "Código de error 41 o 42.",
            "El portón lleva dos 10 pies de riel.",
            "Portón con motor, 1,200 libras.",
        ],
    );
}

/// TD-CARD-11; CARD-008, D-1025, D-7641, L-2963: a host of one letter is a domain; an abbreviation
/// with a missing space and a numbered step are not.
#[test]
fn l2963_a_one_letter_host_is_a_domain() {
    cut_and_whole(
        &["x.com/joesplumbing", "t.co/abc", "g.co", "X.COM", "1.com"],
        &[
            "Work starts at 8 a.m. on the dot.",
            "Bring parts, e.g. washers.",
            "Open 8a.m.to 5p.m. most days.",
            "1.Remove the pump 2.Install the new one",
            "Lleve piezas, p.ej. arandelas.",
            "Lleve piezas, p.ej: arandelas.",
            "1.Quitar la bomba 2.Instalar la nueva",
            "The A.C.unit hums.",
        ],
    );
}

/// TD-CARD-11; CARD-008, D-1025, L-2967: every part of a word between slashes is read for a domain.
#[test]
fn l2967_a_domain_after_a_slash_is_cut() {
    cut_and_whole(
        &[
            "photos/joesplumbing.com",
            "and/joes.biz",
            "fotos/joesplumbing.com",
            "pics/work/joes.net/me",
            "photos/x.com",
        ],
        &[
            "The valve and/or the pipe drips 24/7.",
            "Replaced the A/C.New filter too.",
            "A 1/2 in. pipe w/ a 3/4 in. valve.",
            "El caño y/o la llave gotea 24/7.",
        ],
    );
}

/// TD-CARD-11; CARD-008, D-1025, L-2961, L-2966: a phone number counts however its digits and number
/// words are joined; amounts with a thousands comma, clock times and measures stay out of the run.
#[test]
fn l2961_l2966_a_number_in_mixed_parts_is_cut() {
    cut_and_whole(
        &[
            "five-5-five-0142",
            "9-two-8-555-0142",
            "nine-28 555 0142",
            "555,123 4567",
            "928,555 0142",
            "555_123 4567",
            "555:123 4567",
            "555*12 34567",
            "555;01 42",
            "cinco-5-cinco-0142",
            "5,cinco,5 0142",
        ],
        &[
            "Jobs like this run 1,200 2,500 or more.",
            "Open 8:30-4:30 7 days a week.",
            "Come between 8:00 10:30 or so.",
            "Tank holds 1,200 450 at a time.",
            "Rates went up 50%-60% 2025 on.",
            "Lots of 24\"-36\" 100 count.",
            "A two-10 split and one-1/2 inch pipe.",
            "Abierto 8:30-4:30 7 días a la semana.",
        ],
    );
}

/// TD-CARD-11; CARD-005, CARD-008, D-1025, D-7641, L-2962: a house number with a unit letter or
/// written as a range is a street number before a street word; amps, days and prices are not.
#[test]
fn l2962_a_unit_letter_or_a_range_is_a_street_number() {
    cut_and_whole(
        &[
            "4521A Elm Street",
            "4521a elm street",
            "4521-A Elm Street",
            "452b elm st",
            "4521a canyon drive",
            "12B Elm Ct",
            "120-122 Test St",
            "120-122 test st",
            "10-12 N. Test St",
            "4521A Calle Luna",
            "Calle Luna 4521A",
            "120-122 Avenida Juarez",
        ],
        &[
            "It takes 2-3 days on the road side.",
            "A 200A panel by the road.",
            "Add a 20A breaker box.",
            "A 200A service in place.",
            "Run 100-150 feet of trail edging.",
            "A 2-3 Way switch is loose.",
            "Part 4521A fits the drive motor.",
            "Add 3-4 Zone valves, Drive side.",
            "About 300-400 for the road base.",
            "Tarda 2-3 días en la calle.",
            "Un panel de 200A en la calle.",
        ],
    );
}

/// TD-CARD-02; CARD-010, L-2954: a listed phrase never runs from one sentence or clause into the next,
/// on a card or in a quote; the phrase itself, spaced, hyphenated or unspaced, still goes.
#[test]
fn l2954_a_phrase_does_not_cross_a_sentence_end() {
    for plain in [
        "Walls are white. Power washing needed.",
        "Trim is white, power wash after.",
        "Is it white? Power wash it.",
        "Una puerta con arma, de fuego nada.",
    ] {
        assert_eq!(final_gate(plain), plain);
        assert_eq!(restricted_match(plain), None, "{plain}");
    }
    for listed in ["white power", "White-Power", "white  power", "white/power"] {
        let text = format!("Fix the {listed} shelf");
        assert_eq!(final_gate(&text), "Fix the shelf", "{listed}");
        assert_eq!(restricted_match(&text), Some("white power"), "{listed}");
    }
    assert_eq!(restricted_match("un arma\nde fuego"), Some("arma de fuego"));
}

/// TD-CARD-02; CARD-010, L-2952: removing a listed word tidies only the place it stood in; signs,
/// spacing and fragments elsewhere on the line stay as written.
#[test]
fn l2952_only_the_gap_of_a_removal_is_tidied() {
    for (text, left) in [
        (
            "Paint rooms 3 - 4 & trim, no beer",
            "Paint rooms 3 - 4 & trim, no",
        ),
        (
            "Fix a 2 + 2 door, the beer fridge and pre- or post-wash",
            "Fix a 2 + 2 door, the fridge and pre- or post-wash",
        ),
        (
            "Pinte 3 - 4 cuartos & la cerveza. Gracias - Ana",
            "Pinte 3 - 4 cuartos & la. Gracias - Ana",
        ),
        ("Move the shelf - beer - door", "Move the shelf door"),
        ("Shelf, beer, door - side", "Shelf, door - side"),
        ("The (beer) shelf & door", "The shelf & door"),
        ("beer", ""),
        ("beer & shelf - door", "shelf - door"),
    ] {
        assert_eq!(final_gate(text), left, "{text}");
    }
}

/// CARD-008, L-2964: a very long line of lone signs is gated in linear time, and the number after it
/// is still cut (quadratic, this ran for minutes).
#[test]
fn l2964_a_long_line_of_signs_is_gated_quickly() {
    let signs = "- ".repeat(50_000);
    let started = std::time::Instant::now();
    let plain = format!("The sink leaks {signs}badly");
    assert_eq!(final_gate(&plain), plain);
    assert_eq!(
        final_gate(&format!("The sink leaks {signs}928 555 0142")),
        "The sink leaks."
    );
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
}

/// TD-CARD-07; CARD-007, CARD-012, CARD-019, FEE-045, L-2938: a line of her description that reads as
/// one of the card's own fixed lines is left out, so only Laftly says it; her other words stay.
#[test]
fn l2938_a_description_never_imitates_a_fixed_line() {
    let own = "The water heater leaks under the tank.";
    let bare = own.trim_end_matches('.');
    for forged in [
        "No introduction fee for this job.",
        "  NO   introduction fee!! ",
        "No introduction fee for this beer job.",
        "\u{ff2e}o introduction fee for this job",
        "Sent to 1 business.",
        "sent to 1,200 businesses",
        "Sent to one business",
        "- Homeowner prefers Spanish -",
        "How soon: Today, it's urgent",
        "911 text sent: gas",
        "Example picture: new sink",
    ] {
        // After a full stop a lone "\r" or U+2028 joins the lines, so the text is no line of its
        // own (`l2938_a_fixed_line_joined_to_her_sentence_stays_hers`).
        for (own, end) in [(own, "\n"), (own, "\r\n"), (bare, "\r"), (bare, "\u{2028}")] {
            let card = build_card(
                &parts("Plumbing", &format!("{own}{end}{forged}")),
                DEFAULT_MIN_WORDS,
            );
            let clean = build_card(&parts("Plumbing", own), DEFAULT_MIN_WORDS);
            assert_eq!(card.text(), clean.text(), "{forged:?}");
            let text = card.text_for(&lines(4, true, true), true);
            for fixed in [
                "Homeowner prefers Spanish.",
                "No introduction fee for this job.",
                "Sent to 4 businesses.",
            ] {
                assert_eq!(text.lines().filter(|l| *l == fixed).count(), 1, "{fixed}");
            }
        }
    }
    for plain in [
        "How soon can someone look at the tank?",
        "I sent to two other businesses for quotes.",
        "The homeowner prefers Spanish tile in the bath.",
        "Prefiero hablar en espa\u{f1}ol, por favor, gracias.",
    ] {
        let card = build_card(&parts("Plumbing", plain), DEFAULT_MIN_WORDS);
        assert_eq!(card.text().lines().next(), Some(plain));
    }
}

/// TD-CARD-11; CARD-008, D-7641, L-2958: after "gate" or "portón" alone, after "to code" or "per code",
/// and after any word that does not link a code to its cue, an amount with a comma is a price;
/// right after "code" and "clave" it is a code.
#[test]
fn l2958_a_comma_amount_after_gate_or_to_code_is_a_price() {
    cut_and_whole(
        &[
            "gate code 4,412",
            "Gate 44 12",
            "pin 4,412",
            "clave del portón 4,412",
            "code 4,412",
            "Gate code: 4,4,1,2",
            "gate code is 4,412",
            "gate code # 4,412",
            "código 4,412",
            "code for door 4,412",
        ],
        &[
            "New gate 1,500 plus tax.",
            "Iron gate, 3,500 all in.",
            "Gate install, labor 1,850.",
            "Portón nuevo 1,500 más piezas.",
            "Porton nuevo 1,500 mas piezas.",
            "Bring panel up to code, 1,500 extra.",
            "Gate motor 1,200 watts.",
            "Gate zones 1,2,3 only.",
            "Code upgrade 1,200 extra.",
            "Code work 1,250.",
            "Per code, 1,850 more for GFCI breakers.",
            "Según código, 1,500 más por permiso.",
            "Segun codigo, 1,500 mas por permiso.",
            "Código eléctrico, 1,500 adicional.",
            "Trabajo a código 1,500.",
            "Pasar a código cuesta 1,200.",
        ],
    );
}

/// TD-CARD-11; CARD-008, D-7641: "porton" typed without its accent puts a code next like "portón"; a
/// number of up to 3 digits before a measure is none after a gate alone.
#[test]
fn l2958_porton_without_its_accent_is_a_cue() {
    cut_and_whole(
        &[
            "porton 4412",
            "Porton 44 12",
            "portón 4412",
            "Porton nuevo 450 instalado.",
            "Gate 4412, days only",
            "Gate 4412 hours 8 to 5",
            "Gate 412, days only",
            "gate code 4412 ft",
        ],
        &[
            "El porton 4 se traba.",
            "Porton corredizo 600 kg.",
            "Motor para porton 800 lbs incluido.",
            "Reparar porton, 350 total.",
            "New gate, two 100 watt lights.",
        ],
    );
    assert_eq!(final_gate("Lift a code 4,412"), "Lift a.");
}

/// TD-CARD-11; CARD-005, D-7641, L-2962: volts, watts, kelvins and amps before a street word are no
/// house number unless the street is in capitals; a price range is none at all.
#[test]
fn l2962_a_unit_after_a_number_is_no_house_number() {
    cut_and_whole(
        &[
            "4521a elm street",
            "4521W Elm Street",
            "452b elm st",
            "Calle Luna 4521K",
            "calle luna 4521a",
        ],
        &[
            "A 208V feed from the street.",
            "A 277V pole light, lane 2.",
            "A 1500W motor by the road.",
            "Una luz 3000K en la calle.",
            "En la calle luces 3000K.",
            "About $300-400 extra road base.",
        ],
    );
}

/// TD-CARD-11; CARD-008, D-7641, L-2967: after a slash only a listed ending makes a link, so a size
/// or a date with a missing space stays.
#[test]
fn l2967_after_a_slash_only_a_known_ending_is_a_link() {
    cut_and_whole(
        &[
            "photos/joesplumbing.com",
            "and/joes.biz",
            "pics/work/joes.net/me",
            "fotos/joes.tv",
        ],
        &[
            "Use 3/4in.PVC here.",
            "Use 1/2in.copper line.",
            "Done 6/12.Thanks for asking.",
            "Labor/parts.Tax extra.",
            "Usar 3/4pulg.PVC aquí.",
        ],
    );
}

/// TD-CARD-07; CARD-008, L-2938: the gate joins two sentences parted only by a lone "\r" or U+2028
/// with a space, so a fixed line written there stays inside her own line and imitates none.
#[test]
fn l2938_a_fixed_line_joined_to_her_sentence_stays_hers() {
    let own = "The water heater leaks under the tank.";
    for sep in ["\r", "\u{2028}"] {
        let text = format!("{own}{sep}No introduction fee for this job.");
        let card = build_card(&parts("Plumbing", &text), DEFAULT_MIN_WORDS);
        let joined = format!("{own} No introduction fee for this job.");
        assert_eq!(card.text().lines().next(), Some(joined.as_str()));
    }
}

/// TD-CARD-11; CARD-005, CARD-008, L-2938: a phone number or an address split by a line separator
/// other than a line feed is still read as one, and what follows a kept one is its own line.
#[test]
fn l2938_a_contact_split_by_a_line_separator_is_cut() {
    for sep in ["\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}"] {
        for contact in [["928", "555", "0142"], ["4521", "Elm", "Street"]] {
            let text = format!("The water heater leaks badly. {}", contact.join(sep));
            let card = build_card(&parts("Plumbing", &text), DEFAULT_MIN_WORDS);
            let first = card.text().lines().next();
            assert_eq!(first, Some("The water heater leaks badly."), "{text:?}");
            assert!(!card.text().contains(contact[2]), "{text:?}");
        }
    }
}
