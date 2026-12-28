//! Tests the limits on handymen, with every worked example in `docs/catalog/worked_examples.yaml`.
//!
//! One case shows that two jobs are never added together. Every business, address and price is
//! fake.
//! Test design: TD-LIC-08, TD-LIC-09, TD-LIC-10.
//! Requirements: AI-012, LIC-019, LIC-020, LIC-021, LIC-022, LIC-023, LIC-024, LIC-025, LIC-036.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::api::{
    CityListStanding, Eligibility, HANDYMAN_CARD_LINE, Holder, Job, JobRequest, LicenseKind,
    NeverHandyman, NoCardReason, QuotePrice, QuoteRefusal, QuoteSubmission, check_quote,
    eligibility_for_request, never_handyman,
};
use crate::handyman::parse_gas;

const CATEGORIES: &str = include_str!("../../../../docs/catalog/categories.yaml");
const EXAMPLES: &str = include_str!("../../../../docs/catalog/worked_examples.yaml");
const GAS: &str = include_str!("../../../../docs/catalog/gas_keywords.yaml");

#[derive(Deserialize)]
struct Examples {
    examples: Vec<Example>,
}

#[derive(Deserialize)]
struct Example {
    id: String,
    category: String,
    business: String,
    quote: BTreeMap<String, String>,
    expected: Expected,
}

#[derive(Deserialize)]
struct Expected {
    outcome: String,
}

/// "999.99" or "6" as hundredths.
fn hundredths(text: &str) -> u64 {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let part = format!("{part:0<2}");
    whole.parse::<u64>().expect("whole") * 100 + part[..2].parse::<u64>().expect("cents")
}

/// The worked example's quote as the portal form would hand it over; hourly with hours is a range
/// (FEE-043), hourly without hours (W36) and `trip_fee` are site-visit quotes; any other type panics.
fn price(quote: &BTreeMap<String, String>) -> QuotePrice {
    let cents = |key: &str| hundredths(&quote[key]);
    match quote["type"].as_str() {
        "fixed" => QuotePrice::Fixed(cents("amount")),
        "range" => QuotePrice::Range {
            low: cents("low"),
            high: cents("high"),
        },
        "hourly" if quote.contains_key("hours_high") => QuotePrice::Range {
            low: cents("rate") * cents("hours_low") / 100,
            high: cents("rate") * cents("hours_high") / 100,
        },
        "trip_fee" | "hourly" => QuotePrice::TripFee,
        other => panic!("worked example quote type {other:?} has no QuotePrice mapping"),
    }
}

fn submission(example: &Example, certified: bool) -> QuoteSubmission {
    let catalog = laftly_catalog::api::parse(CATEGORIES).expect("catalog parses");
    let def = catalog
        .categories
        .iter()
        .find(|c| c.id == example.category)
        .expect("category");
    QuoteSubmission {
        construction_type: def.construction_type,
        license: LicenseKind::parse(&def.license.kind).expect("kind"),
        handyman: example.business == "handyman_exemption",
        price: price(&example.quote),
        certified,
    }
}

/// TD-LIC-08 (LIC-019, LIC-020, LIC-025, D-035): W25 $999.99 accepted, W26 $1,000.00 refused, W27
/// a range judged by its top, W29 a $1,200 car detail allowed, W40 an hourly top refused; every
/// other worked example passes the limit.
#[test]
fn worked_examples_hold_the_handyman_limit() {
    let examples: Examples = serde_saphyr::from_str(EXAMPLES).expect("examples parse");
    for id in ["W25", "W26", "W27", "W29"] {
        assert!(examples.examples.iter().any(|e| e.id == id), "{id} missing");
    }
    for example in &examples.examples {
        let outcome = check_quote(&submission(example, true));
        if example.expected.outcome == "refused" {
            assert_eq!(
                outcome,
                Err(QuoteRefusal::OverHandymanLimit),
                "{}",
                example.id
            );
        } else {
            assert_eq!(outcome, Ok(()), "{}", example.id);
        }
    }
}

fn handyman_quote(price: QuotePrice, certified: bool) -> QuoteSubmission {
    QuoteSubmission {
        construction_type: true,
        license: LicenseKind::None,
        handyman: true,
        price,
        certified,
    }
}

/// TD-LIC-08 (LIC-019, LIC-025, LIC-036, D-186): one cent either side of the limit, the top of a
/// range, and a handyman quote without the certification box refused by the rule function.
#[test]
fn certification_box_and_limit_edges() {
    assert_eq!(
        check_quote(&handyman_quote(QuotePrice::Fixed(99_999), true)),
        Ok(())
    );
    assert_eq!(
        check_quote(&handyman_quote(QuotePrice::Fixed(100_000), true)),
        Err(QuoteRefusal::OverHandymanLimit)
    );
    let range = QuotePrice::Range {
        low: 70_000,
        high: 110_000,
    };
    assert_eq!(
        check_quote(&handyman_quote(range, true)),
        Err(QuoteRefusal::OverHandymanLimit)
    );
    for price in [QuotePrice::Fixed(5_000), QuotePrice::TripFee] {
        assert_eq!(
            check_quote(&handyman_quote(price, false)),
            Err(QuoteRefusal::NotCertified)
        );
    }
    assert_eq!(
        check_quote(&handyman_quote(QuotePrice::TripFee, true)),
        Ok(())
    );
}

/// TD-LIC-08 (LIC-024): the handyman card line, word for word.
#[test]
fn handyman_card_line_is_the_spec_line() {
    assert_eq!(
        HANDYMAN_CARD_LINE,
        "Not a licensed contractor. Only for jobs under $1,000 total with no permit."
    );
}

fn request<'a>(text: &'a str, candidates: &'a [String]) -> JobRequest<'a> {
    JobRequest { text, candidates }
}

/// TD-LIC-09 (AI-012, D-157): the catalog file holds at least AI-012's words, and the D-157 cases
/// hit the gas list; "gasket" is not "gas".
#[test]
fn gas_list_holds_ai_012_words_and_catches_d_157_cases() {
    let phrases = parse_gas(GAS).expect("gas list parses");
    let required = [
        "gas",
        "propane",
        "natural gas",
        "pilot",
        "pilot light",
        "won't light",
        "furnace",
        "gas line",
        "gas dryer",
        "gas stove",
        "gas range",
        "propano",
        "piloto",
    ];
    for word in required {
        let word: Vec<String> = word.split(' ').map(str::to_owned).collect();
        assert!(phrases.contains(&word), "{word:?} missing");
    }
    let none: [String; 0] = [];
    for text in [
        "pool heater won't light",
        "Pool heater won\u{2019}t light",
        "pilot keeps going out",
        "el piloto no prende",
    ] {
        assert_eq!(
            never_handyman(&request(text, &none)),
            Some(NeverHandyman::Gas),
            "{text}"
        );
    }
    assert_eq!(
        never_handyman(&request("replace the faucet gasket", &none)),
        None
    );
}

/// TD-LIC-09 (AI-012): a malformed or empty gas file is refused, so the rule fails closed.
#[test]
fn malformed_gas_file_is_refused() {
    assert!(parse_gas("decision: D-157\nen: []\nes: []\n").is_none());
    assert!(parse_gas("en: [gas]\nes: [gas]\nextra: 1\n").is_none());
    assert!(parse_gas("not yaml: [").is_none());
}

/// TD-LIC-09 (LIC-021, LIC-022): smoke alarms, fire sprinklers and permit-type candidates block
/// a handyman card whatever the AI read; a lawn sprinkler and a drywall patch do not.
#[test]
fn never_handyman_job_types_block_the_handyman_card() {
    let cases = [
        ("hardwired smoke alarm", Some(NeverHandyman::SmokeAlarm)),
        ("fire sprinklers", Some(NeverHandyman::Sprinkler)),
        ("water heater replacement", Some(NeverHandyman::PermitType)),
        ("panel upgrade", Some(NeverHandyman::PermitType)),
        ("new circuit", Some(NeverHandyman::PermitType)),
        ("re-roof", Some(NeverHandyman::PermitType)),
        ("sprinkler repair", None),
        ("drywall patch", None),
    ];
    for (candidate, expected) in cases {
        let candidates = vec!["drywall patch".to_owned(), candidate.to_owned()];
        assert_eq!(
            never_handyman(&request("fix it", &candidates)),
            expected,
            "{candidate}"
        );
    }
    let job = Job {
        category: "handyman".to_owned(),
        job_type: "drywall patch".to_owned(),
        license: LicenseKind::None,
        handyman_allowed: true,
        listed: true,
    };
    let holder = Holder {
        handyman: true,
        city_list: CityListStanding::Matched,
        ..Holder::default()
    };
    let clean = vec!["drywall patch".to_owned()];
    let gas = vec!["drywall patch".to_owned(), "gas line".to_owned()];
    assert_eq!(
        eligibility_for_request(&job, &holder, &request("hole in wall", &clean)),
        Eligibility::HandymanCard
    );
    assert_eq!(
        eligibility_for_request(&job, &holder, &request("hole in wall", &gas)),
        Eligibility::NoCard(NoCardReason::RefusedJobType)
    );
}

/// TD-LIC-09 (LIC-021, LIC-022, D-2637): smoke detectors, fire sprinklers, a wall removal and a
/// re-roof written only in the request text block a handyman whatever the candidates; a lawn sprinkler
/// does not.
#[test]
fn request_text_alone_blocks_smoke_sprinkler_and_permit_work() {
    let door = vec!["door repair".to_owned()];
    let drywall = vec!["drywall patch".to_owned()];
    let cases = [
        (
            "Install hardwired smoke detectors by the bedroom door",
            &door,
            Some(NeverHandyman::SmokeAlarm),
        ),
        (
            "fire sprinkler head leaking by the garage door",
            &door,
            Some(NeverHandyman::Sprinkler),
        ),
        (
            "remove the wall between kitchen and den, then drywall",
            &drywall,
            Some(NeverHandyman::PermitType),
        ),
        (
            "re-roof the garage, then fix the door",
            &door,
            Some(NeverHandyman::PermitType),
        ),
        ("lawn sprinkler head broke by the fence", &door, None),
    ];
    for (text, candidates, expected) in cases {
        assert_eq!(
            never_handyman(&request(text, candidates)),
            expected,
            "{text}"
        );
    }
}

/// TD-LIC-09 (LIC-022, D-2637, L-1996): the text alone can name the permit work.
#[test]
fn water_heater_replacement_blocks_even_with_only_a_repair_candidate() {
    let repair = ["door repair".to_owned()];
    for text in [
        "Water heater replacement and a door repair",
        "Replace my water heater",
        "Replace my broken water heater",
        "Installing a new electric water-heater",
        "The old hot water heater needs to be replaced",
        "I need a new tankless water heater",
        "Cambiar el calentador de agua",
        "Instalar un calentador de agua eléctrico",
        "Reemplazo del calentador de agua",
        "Necesito un calentador de agua nuevo",
        "El calentador de agua necesita reemplazo",
    ] {
        assert_eq!(
            never_handyman(&request(text, &repair)),
            Some(NeverHandyman::PermitType),
            "{text}"
        );
    }
    for text in [
        "Water heater repair",
        "Repair a water heater installed last year",
        "Inspect my water heater replaced two years ago",
        "Inspect and flush the water heater",
        "Inspect my new water heater",
        "New water heater inspection",
        "Replace the water heater heating element",
        "Replace my water heater thermostat",
        "I need water heater replacement parts",
        "Replace a door near the water heater",
        "Reparar el calentador de agua",
        "Cambiar la válvula del calentador de agua",
    ] {
        assert_eq!(never_handyman(&request(text, &repair)), None, "{text}");
    }
    assert_eq!(
        never_handyman(&request("replace my gas water heater", &repair)),
        Some(NeverHandyman::Gas)
    );
}

/// TD-LIC-09 (AI-012, LIC-021, LIC-022, D-2637, D-7416; L-1999): a hyphen or other dash between
/// two words reads as a space, so a hyphenated gas, smoke-alarm, sprinkler or re-roof wording
/// blocks a handyman as its spaced form does; a lawn sprinkler head still does not.
#[test]
fn hyphenated_wordings_block_as_their_spaced_forms() {
    let door = vec!["door repair".to_owned()];
    let cases = [
        (
            "install hardwired smoke-alarms",
            Some(NeverHandyman::SmokeAlarm),
        ),
        (
            "new smoke\u{2011}detector in the hall",
            Some(NeverHandyman::SmokeAlarm),
        ),
        ("my gas-fired heater is out", Some(NeverHandyman::Gas)),
        ("gas-powered dryer won't start", Some(NeverHandyman::Gas)),
        (
            "fire-sprinkler head leaking",
            Some(NeverHandyman::Sprinkler),
        ),
        ("re-roof the garage", Some(NeverHandyman::PermitType)),
        ("reroof the garage", Some(NeverHandyman::PermitType)),
        ("lawn sprinkler-head repair", None),
    ];
    for (text, expected) in cases {
        assert_eq!(never_handyman(&request(text, &door)), expected, "{text}");
    }
}

/// TD-LIC-09 (LIC-022, D-2637, D-7416; L-1996): a wall-removal verb before a wall, with only
/// article or wall-kind words between, and a new roof block a handyman in any of these wordings;
/// a hole in a wall or a picture taken off one does not.
#[test]
fn permit_work_blocks_in_inflected_wordings() {
    let drywall = vec!["drywall patch".to_owned()];
    let permit = [
        "knock down the wall between kitchen and den",
        "removing a wall",
        "take out a wall",
        "we want to tear down the load bearing wall",
        "the wall was removed last year, needs finishing",
        "quitar la pared de la cocina",
        "I need a new roof",
    ];
    for text in permit {
        assert_eq!(
            never_handyman(&request(text, &drywall)),
            Some(NeverHandyman::PermitType),
            "{text}"
        );
    }
    for text in [
        "patch a hole in the wall",
        "remove the picture from the wall",
        "take out the nail in the wall",
        "take down the wall shelf in the den",
        "removing a wall mounted tv",
        "roof vent screen fell off",
    ] {
        assert_eq!(never_handyman(&request(text, &drywall)), None, "{text}");
    }
}

/// The dashes a homeowner may type between two words: hyphen, non-breaking hyphen, en dash.
const DASHES: [char; 3] = ['-', '\u{2011}', '\u{2013}'];

/// TD-LIC-09 (AI-012, LIC-021, D-7416; L-1999): every gas list phrase of two or more words,
/// joined by each dash, still blocks a handyman (a class guard over the whole list).
#[test]
fn every_gas_phrase_blocks_when_hyphenated() {
    let door = vec!["door repair".to_owned()];
    let phrases = parse_gas(GAS).expect("gas list parses");
    for phrase in phrases.iter().filter(|p| p.len() > 1) {
        for dash in DASHES {
            let text = format!("please fix the {}", phrase.join(&dash.to_string()));
            assert_eq!(
                never_handyman(&request(&text, &door)),
                Some(NeverHandyman::Gas),
                "{text}"
            );
        }
    }
}

/// TD-LIC-10 (LIC-023, LIC-019, D-2407, D-2408): no split-job check. Two handyman jobs of one
/// business at one address on the same day, sharing a job type, $600 and $500, are each accepted
/// on their own price; the single-job edges stay TD-LIC-08's.
#[test]
fn each_handyman_job_is_judged_only_by_its_own_price() {
    for cents in [60_000, 50_000] {
        assert_eq!(
            check_quote(&handyman_quote(QuotePrice::Fixed(cents), true)),
            Ok(()),
            "{cents}"
        );
    }
    assert_eq!(
        check_quote(&handyman_quote(QuotePrice::Fixed(99_999), true)),
        Ok(())
    );
    assert_eq!(
        check_quote(&handyman_quote(QuotePrice::Fixed(100_000), true)),
        Err(QuoteRefusal::OverHandymanLimit)
    );
}

/// TD-LIC-09, D-7425, L-1999: fold the catalog, request and candidates alike
/// before testing whole words. An accent inside a word never splits it.
#[test]
fn equivalent_spellings_keep_handyman_exclusions_and_word_boundaries() {
    let phrases = parse_gas("decision: D-157\nen: []\nes: [PÍLOTO]\n").expect("keyword");
    assert_eq!(phrases, vec![vec!["piloto".to_owned()]]);
    for (text, expected) in [
        ("piloto", Some(NeverHandyman::Gas)),
        ("PÍLOTO", Some(NeverHandyman::Gas)),
        ("pi\u{301}loto", Some(NeverHandyman::Gas)),
        ("won’t light", Some(NeverHandyman::Gas)),
        (
            "ＳＭＯＫＥ‑ＤＥＴＥＣＴＯＲ",
            Some(NeverHandyman::SmokeAlarm),
        ),
        ("gas\u{301}ket", None),
        ("gásket", None),
        ("lawn sprinkler", None),
    ] {
        assert_eq!(never_handyman(&request(text, &[])), expected, "{text}");
        let candidate = [text.to_owned()];
        assert_eq!(never_handyman(&request("", &candidate)), expected, "{text}");
    }
    for adjective in ["eléctrico", "ele\u{301}ctrico", "electrico"] {
        let text = format!("El calentador de agua {adjective} necesita reemplazo");
        assert_eq!(
            never_handyman(&request(&text, &[])),
            Some(NeverHandyman::PermitType),
            "{text}"
        );
    }
}

/// D-7416, L-1999: keep both readings of an invisible word boundary.
#[test]
fn invisible_separators_preserve_joined_and_spaced_exclusions() {
    for mark in ['\u{ad}', '\u{200b}'] {
        for (text, reason) in [
            (format!("gas{mark}line"), NeverHandyman::Gas),
            (format!("ga{mark}s"), NeverHandyman::Gas),
            (format!("fire{mark}sprinkler"), NeverHandyman::Sprinkler),
            (format!("smoke{mark}alarm"), NeverHandyman::SmokeAlarm),
            (format!("panel{mark}upgrade"), NeverHandyman::PermitType),
        ] {
            assert_eq!(never_handyman(&request(&text, &[])), Some(reason));
            assert_eq!(never_handyman(&request("", &[text])), Some(reason));
        }
    }
}

/// LIC-022: installation history alone does not turn a repair into a new installation.
#[test]
fn distinguish_previous_installations_and_unrelated_units_from_new_work() {
    let repair = ["door repair".to_owned()];
    for text in [
        "Water heater installed last summer is leaking",
        "Water heater replaced yesterday needs inspection",
        "Water heater installed previously needs service",
        "Water heater replaced two years ago is leaking",
        "Fix a water heater installed by the previous owner",
        "Service the water heater replaced under warranty",
        "Flush a water heater installed by my plumber",
        "New water heater repair",
        "New water heater flush",
        "Replace the water filter",
        "Cambiar el calentador de piscina",
        "Reparar el calentador en casa",
        "Water heater",
    ] {
        assert_eq!(never_handyman(&request(text, &repair)), None, "{text}");
    }
    for text in [
        "Water heaters need replacing",
        "Need a water heater installed",
        "I want a new water heater",
        "Quiero un nuevo calentador de agua",
        "Necesito calentadores de agua nuevos",
        "Door repair and water heater installation",
    ] {
        assert_eq!(
            never_handyman(&request(text, &repair)),
            Some(NeverHandyman::PermitType),
            "{text}"
        );
    }
}

#[test]
fn fixed_rules_keep_priority_and_distinguish_exact_job_types() {
    let candidates = ["fence panel".to_owned(), "RE-ROOF".to_owned()];
    for _ in 0..2 {
        assert_eq!(
            never_handyman(&request("fence panel", &candidates[..1])),
            None
        );
        assert_eq!(
            never_handyman(&request("fence panel", &candidates)),
            Some(NeverHandyman::PermitType)
        );
        assert_eq!(
            never_handyman(&request("Removing a wall", &[])),
            Some(NeverHandyman::PermitType)
        );
        assert_eq!(
            never_handyman(&request("fire sprinklers and smoke-detectors", &candidates)),
            Some(NeverHandyman::SmokeAlarm)
        );
    }
}
