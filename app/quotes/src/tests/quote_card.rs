//! Tests the lines of a quote card. Made-up businesses and quotes only.
//! Test design: TD-PICK-18, TD-PICK-29, TD-PICK-44.
//! Requirements: PICK-003, PICK-004, PICK-005, PICK-040, PICK-041, PICK-044.

use jiff::civil::date;
use laftly_core::api::brand;
use laftly_licensing::api::{CardLanguage, CardLine};

use crate::api::{
    DayPart, Format, POLICY_SUMMARY_SENTENCE, Parts, Permit, QuoteCard, QuoteFacts, Spanish,
    SummarySetting, SwitchRefused, TripFee, check_summary, switch_on,
};

const ORIGINAL: &str = "Replace the kitchen faucet, 285 parts and labor";

/// `text` with its brand tokens filled from the brand file, in Spanish when `spanish` (WORD-001,
/// D-1932).
fn fill(text: &str, spanish: bool) -> String {
    brand().fill(text, spanish).expect("the brand fills")
}

fn facts(trip_fee: TripFee) -> QuoteFacts {
    QuoteFacts {
        trip_fee,
        parts: Parts::Included,
        permit: Permit::NotNeeded,
        may_change: true,
        earliest_visit: (date(2026, 11, 3), DayPart::Morning),
        spanish: Spanish::Both,
    }
}

fn card(format: Format, trip_fee: TripFee, after_hours: bool) -> QuoteCard {
    QuoteCard {
        business_name: "Desert Sample Plumbing".to_owned(),
        license_lines: vec![CardLine {
            text: "ROC #000000 showed Active on the ROC website when we checked on November 1, 2026. Check it yourself.".to_owned(),
            link: Some("https://example.test/roc".to_owned()),
        }],
        after_hours,
        format,
        confirm_on_site: false,
        facts: facts(trip_fee),
        original: ORIGINAL.to_owned(),
        summary: None,
    }
}

fn texts(card: &QuoteCard, language: CardLanguage) -> Vec<String> {
    card.lines(language).into_iter().map(|l| l.text).collect()
}

/// TD-PICK-18: name, license line with its link, the check line, the six facts in their fixed
/// order, the format definition and the business's own words, in English and in Spanish.
#[test]
fn td_pick_18_facts_in_fixed_order_in_both_languages() {
    let c = card(Format::Firm, TripFee::Counts, false);
    let lines = c.lines(CardLanguage::English);
    assert_eq!(lines[1].link.as_deref(), Some("https://example.test/roc"));
    let en = texts(&c, CardLanguage::English);
    assert_eq!(en[0], "Desert Sample Plumbing");
    assert_eq!(
        en[2],
        fill("{brand} doesn't rank businesses; check it yourself.", false)
    );
    assert_eq!(
        en[3],
        fill("Independent business, not affiliated with {brand}.", false)
    );
    let want = [
        "Trip fee counts toward the repair: Yes",
        "Parts and materials: Included",
        "Permit: Not needed",
        "Price may change after seeing the job: Yes",
        "Earliest visit: November 3, morning",
        "Speaks Spanish: On the phone and in person",
        "Firm price: the business's stated price for the work described. Ask for any change in writing before work starts.",
    ];
    assert_eq!(en[4..11], want);
    assert_eq!(en[11], format!("The business's own words: {ORIGINAL}"));
    assert_eq!(en.len(), 12);
    let es = texts(&c, CardLanguage::Spanish);
    assert_eq!(
        es[4],
        "El cargo por venir se descuenta de la reparación: Sí"
    );
    assert_eq!(
        es[8],
        "Lo más pronto que puede venir: 3 de noviembre, en la mañana"
    );
    assert_eq!(es[11], format!("Palabras del negocio: {ORIGINAL}"));
}

/// TD-PICK-18: each format has its own definition; only a free on-site estimate gets that label; a "tonight" visit names its night; no card
/// shows a phone, an address, stars, counts or the "minutes this quote took" field.
#[test]
fn td_pick_18_definitions_free_estimate_and_nothing_extra() {
    let formats = [
        Format::Firm,
        Format::Range,
        Format::Monthly,
        Format::Tiers,
        Format::DiagnosticVisit,
    ];
    let defs: Vec<String> = formats
        .iter()
        .map(|f| texts(&card(*f, TripFee::Counts, false), CardLanguage::English)[10].clone())
        .collect();
    for (i, d) in defs.iter().enumerate() {
        assert!(d.contains(": "), "{d}");
        assert!(defs.iter().skip(i + 1).all(|o| o != d));
    }
    check_estimate_labels(&formats);
    let mut tonight = card(Format::Firm, TripFee::Counts, false);
    tonight.facts.earliest_visit.1 = DayPart::Tonight;
    let night = texts(&tonight, CardLanguage::English);
    assert_eq!(night[8], "Earliest visit: the night of November 3");
    for language in [CardLanguage::English, CardLanguage::Spanish] {
        let all = texts(&card(Format::Range, TripFee::None, true), language).join("\n");
        for banned in [
            "minutes", "minutos", "★", "stars", "rating", "best", "vetted", "Phone:",
        ] {
            assert!(!all.contains(banned), "{banned}");
        }
    }
}

/// Check the label in both languages, including the absence of a trip fee on firm prices.
fn check_estimate_labels(formats: &[Format]) {
    let free = texts(
        &card(Format::Firm, TripFee::None, false),
        CardLanguage::English,
    );
    assert_eq!(free[4], "Trip fee counts toward the repair: No trip fee");
    for (language, label) in [
        (CardLanguage::English, "Free estimate:"),
        (CardLanguage::Spanish, "Cotización gratis:"),
    ] {
        for &format in formats {
            let mut offer = card(format, TripFee::None, false);
            assert!(!texts(&offer, language).iter().any(|l| l.starts_with(label)));
            offer.confirm_on_site = true;
            assert_eq!(
                texts(&offer, language).iter().any(|l| l.starts_with(label)),
                format == Format::Range
            );
            offer.facts.trip_fee = TripFee::Counts;
            assert!(!texts(&offer, language).iter().any(|l| l.starts_with(label)));
        }
    }
    let visit = texts(
        &card(Format::DiagnosticVisit, TripFee::None, false),
        CardLanguage::English,
    );
    assert!(!visit.iter().any(|l| l.starts_with("Free estimate")));
}

/// TD-PICK-29: with the setting off no summary is made; once on, a summary that adds a price,
/// scope or warranty is rejected and one using only the business's words shows under them,
/// labeled in the card's language.
#[test]
fn td_pick_29_summary_off_by_default_and_never_adds_a_claim() {
    assert_eq!(SummarySetting::default(), SummarySetting::Off);
    let faithful = "Replace the faucet, 285 with parts and labor";
    assert_eq!(check_summary(SummarySetting::Off, ORIGINAL, faithful), None);
    for added in [
        "Replace the faucet for 250",
        "Replace the faucet and the sink",
        "Replace the faucet, 1-year warranty",
    ] {
        assert_eq!(
            check_summary(SummarySetting::On, ORIGINAL, added),
            None,
            "{added}"
        );
    }
    for (original, flipped) in [
        ("Permit not included, parts included", "Permit included"),
        ("Labor 285, parts 90", "Parts 285"),
        ("Labor 285, parts 90", "Labor 90"),
        ("No warranty, parts included", "Warranty included"),
        ("Warranty excluded, parts included", "Warranty included"),
    ] {
        let got = check_summary(SummarySetting::On, original, flipped);
        assert_eq!(got, None, "{original} / {flipped}");
    }
    let kept = check_summary(
        SummarySetting::On,
        "No warranty, parts included",
        "Parts included",
    );
    assert!(kept.is_some());
    let mut c = card(Format::Firm, TripFee::Counts, false);
    let off = texts(&c, CardLanguage::English).join("\n");
    assert!(!off.contains("Summary by"));
    c.summary = check_summary(SummarySetting::On, ORIGINAL, faithful);
    assert!(c.summary.is_some());
    let en = texts(&c, CardLanguage::English);
    assert_eq!(en[11], format!("The business's own words: {ORIGINAL}"));
    let summary = "Summary by {brand}'s software. The business's own words above control. ";
    assert_eq!(en[12], format!("{}{faithful}", fill(summary, false)));
    let es = texts(&c, CardLanguage::Spanish);
    assert!(es[12].starts_with(&fill(
        "Resumen hecho por el software de {brand}. Las palabras del negocio arriba son las que valen.",
        true
    )));
}

/// TD-PICK-29: the setting switches on only with Casey's recorded decision and a published policy
/// version holding the AI-018 summary sentence (a fake version is seeded, D-493).
#[test]
fn td_pick_29_switch_needs_decision_and_policy_sentence() {
    let today = date(2026, 12, 1);
    let policy = format!("Fake policy v9. {POLICY_SUMMARY_SENTENCE}");
    let live = (policy.as_str(), today);
    assert_eq!(switch_on(None, live, today), Err(SwitchRefused::NoDecision));
    assert_eq!(
        switch_on(Some("D-"), live, today),
        Err(SwitchRefused::NoDecision)
    );
    assert_eq!(
        switch_on(Some("yes"), live, today),
        Err(SwitchRefused::NoDecision)
    );
    let without = ("Fake policy v8.", today);
    let refused = Err(SwitchRefused::PolicyLacksSentence);
    assert_eq!(switch_on(Some("D-9001"), without, today), refused);
    let later = (policy.as_str(), date(2026, 12, 2));
    assert_eq!(switch_on(Some("D-9001"), later, today), refused);
    assert_eq!(
        switch_on(Some("D-9001"), live, today),
        Ok(SummarySetting::On)
    );
}

/// TD-PICK-44: only an after-hours business's card says "Gets emergency requests at night", it
/// adds one line and moves nothing else (the cards' order on the page is T052's).
#[test]
fn td_pick_44_after_hours_line_only_when_ticked() {
    let night = card(Format::Firm, TripFee::Counts, true);
    let day = card(Format::Firm, TripFee::Counts, false);
    let (n, d) = (
        texts(&night, CardLanguage::English),
        texts(&day, CardLanguage::English),
    );
    assert_eq!(n[4], "Gets emergency requests at night");
    assert!(!d.iter().any(|l| l.contains("emergency")));
    let mut without = n.clone();
    without.remove(4);
    assert_eq!(without, d);
    let es = texts(&night, CardLanguage::Spanish);
    assert_eq!(es[4], "Recibe solicitudes de emergencia de noche");
}

/// TD-PICK-29; PICK-003, PICK-004, L-3020, L-3021, L-3023: a summary may not add a word that
/// changes the offer ("or", "will"), hide marks that reorder what she reads, or drop a word that
/// limits it ("cannot", "excluding", "only").
#[test]
fn l3020_a_summary_never_changes_what_the_quote_says() {
    for (original, summary) in [
        (
            "Fix the faucet, replace the valve",
            "Fix the faucet or replace the valve",
        ),
        (
            "Cambiar la llave, cambiar el tubo",
            "Cambiar la llave o cambiar el tubo",
        ),
        ("We can start Monday", "We will start Monday"),
        ("We cannot start Monday", "We start Monday"),
        (
            "Parts included excluding the valve",
            "Parts included the valve",
        ),
        ("Nothing for the haul away", "For the haul away"),
        (
            "Labor covered only on weekdays",
            "Labor covered on weekdays",
        ),
        (
            "Repair unless the pipe is cracked",
            "Repair the pipe is cracked",
        ),
        ("Trabajo excluye las piezas", "Trabajo las piezas"),
        ("Labor 285, parts 90", "Labor \u{202e}285\u{202c}, parts 90"),
        ("Labor 285, parts 90", "Labor 285, par\u{200b}ts 90"),
    ] {
        let got = check_summary(SummarySetting::On, original, summary);
        assert_eq!(got, None, "{original} / {summary:?}");
    }
    let same = "We cannot start Monday";
    assert!(check_summary(SummarySetting::On, same, same).is_some());
}

/// TD-PICK-29; PICK-004, L-3022: a summary may not join, split or re-sign a number, add a symbol,
/// or move a clause break, and one made only of linking words says nothing.
#[test]
fn l3022_a_summary_keeps_numbers_symbols_and_clause_breaks() {
    for (original, summary) in [
        ("Labor 12 or 50", "Labor 12.50"),
        ("Labor $1,200", "Labor $1.200"),
        ("Labor $1,200", "Labor $1 200"),
        ("Labor 285", "Labor $285"),
        ("Deposit 10%, parts 90", "Deposit 10, parts 90"),
        ("Deposit 10%, parts 10", "Parts 10%"),
        ("Credit 50", "Credit -50"),
        ("Credit 50", "Credit - 50"),
        ("Labor 285 - 300", "Labor 285 300"),
        ("Faucet replaced", "Faucet replaced \u{2705}"),
        ("No parts included", "No, parts included"),
        ("No warranty, parts included", "No warranty parts included"),
        ("Labor 285", "the"),
    ] {
        let got = check_summary(SummarySetting::On, original, summary);
        assert_eq!(got, None, "{original} / {summary}");
    }
    for (original, summary) in [
        ("Labor $1,200, parts 10% extra.", "Labor $1,200"),
        ("Labor 285 - 300, haul away 40", "The labor: 285 - 300"),
        ("Faucet (parts included) 285", "Faucet, parts included, 285"),
        ("We don't haul. Labor 285", "We don't haul"),
    ] {
        let got = check_summary(SummarySetting::On, original, summary);
        let moved = summary.contains(": 285") || summary.contains("Faucet,");
        assert_eq!(got.is_some(), !moved, "{original} / {summary}");
    }
}
