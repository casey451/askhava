//! One area-code table (TD-QH-06; CON-018, QH-002, D-2630): the Canadian set for the HELP roaming
//! line is read from the zones of `area_codes.json`, so it cannot drift from the quiet-hours
//! table. Fake numbers only: 555 exchanges under real area codes.

use jiff::Timestamp;

use crate::api::{
    AreaCodes, Channel, Decision, HelpSettings, Kind, Language, Outgoing, decide, help_text,
};
use crate::keywords::{CANADIAN_ZONES, canadian_codes};

const ROAMING: &str = "Canadian numbers may pay roaming charges";
const NEW_ONTARIO: [&str; 4] = ["382", "683", "753", "942"];
/// Known US codes (Arizona, New York, Pacific, Alaska, Hawaii, Puerto Rico) that never roam.
const US_CODES: [&str; 8] = ["928", "520", "602", "212", "310", "907", "808", "787"];
/// Every non-Canadian zone in `area_codes.json`; a new zone must be classified here or in
/// `CANADIAN_ZONES`.
const US_ZONES: [&str; 13] = [
    "America/Adak",
    "America/Anchorage",
    "America/Chicago",
    "America/Denver",
    "America/Los_Angeles",
    "America/New_York",
    "America/Phoenix",
    "America/Puerto_Rico",
    "America/St_Thomas",
    "Pacific/Guam",
    "Pacific/Honolulu",
    "Pacific/Pago_Pago",
    "Pacific/Saipan",
];
/// The exact Canadian set: the old 54-code list plus 257 (British Columbia).
const CANADIAN_EXPECTED: [&str; 55] = [
    "204", "226", "236", "249", "250", "257", "263", "289", "306", "343", "354", "365", "367",
    "368", "382", "403", "416", "418", "428", "431", "437", "438", "450", "468", "474", "506",
    "514", "519", "548", "579", "581", "584", "587", "604", "613", "639", "647", "672", "683",
    "705", "709", "742", "753", "778", "780", "782", "807", "819", "825", "867", "873", "879",
    "902", "905", "942",
];

fn roams(code: &str) -> bool {
    let settings = HelpSettings::new((2, 24), None, (None, "+15205550100")).expect("settings");
    let phone = format!("+1{code}5550123");
    help_text(&settings, Language::En, &phone)
        .expect("help text")
        .contains(ROAMING)
}

fn sends(phone: &str, when: &str) -> bool {
    let table = AreaCodes::embedded().expect("table");
    let msg = Outgoing {
        phone,
        kind: Kind::Other,
        channel: Channel::Text,
        emergency_job: false,
        after_hours_business: false,
        emergency_emails: false,
    };
    let now: Timestamp = when.parse().expect("timestamp");
    matches!(decide(&table, &msg, now), Ok(Decision::Send))
}

/// TD-QH-06: every Canadian code has a zone, and the four new Ontario codes are in the set.
#[test]
fn td_qh_06_every_canadian_code_has_a_zone() {
    let table = AreaCodes::embedded().expect("table");
    let mut codes = canadian_codes();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes, CANADIAN_EXPECTED);
    for code in &codes {
        let zones = table.zones_for(&format!("+1{code}5550123")).expect("zone");
        assert!(!zones.is_empty(), "{code}");
    }
    for code in NEW_ONTARIO {
        assert!(codes.contains(&code), "{code}");
    }
}

/// L-2049, QH-003: 418 spans Eastern and Atlantic time in Canada.
#[test]
fn quebec_418_includes_both_clocks() {
    let table = AreaCodes::embedded().expect("area codes");
    let zones = table.zones_for("+14185550123").expect("Quebec");
    assert_eq!(zones, ["America/Halifax", "America/Toronto"]);
    assert!(roams("418"));
}

/// TD-QH-06: 257 (British Columbia) and every Canadian code get the roaming line.
#[test]
fn td_qh_06_canadian_codes_get_the_roaming_line() {
    assert!(roams("257"));
    for code in canadian_codes() {
        assert!(roams(code), "{code}");
    }
}

/// TD-QH-06: no US code gets the roaming line.
#[test]
fn td_qh_06_no_us_code_gets_the_roaming_line() {
    for code in US_CODES {
        assert!(!roams(code), "{code}");
    }
    let table = AreaCodes::embedded().expect("table");
    for (code, _) in table.entries() {
        if !CANADIAN_EXPECTED.contains(&code) {
            assert!(!roams(code), "{code}");
        }
    }
}

/// TD-QH-06: every zone in the table is classified as Canadian or US, so a new or moved zone
/// fails here until someone decides which it is.
#[test]
fn td_qh_06_every_zone_is_classified() {
    let table = AreaCodes::embedded().expect("table");
    for (code, zone) in table.entries() {
        assert!(
            CANADIAN_ZONES.contains(&zone) != US_ZONES.contains(&zone),
            "{code}: zone {zone} is not classified exactly once"
        );
    }
}

/// TD-QH-06: the four new Ontario codes sit in America/Toronto alone.
#[test]
fn td_qh_06_new_ontario_codes_are_toronto() {
    let table = AreaCodes::embedded().expect("table");
    for code in NEW_ONTARIO {
        let zones = table.zones_for(&format!("+1{code}5550123")).expect("zone");
        assert_eq!(zones, ["America/Toronto"], "{code}");
    }
}

/// TD-QH-06: 382, 683, 753 and 942 are textable inside 8 a.m. to 8 p.m. in Arizona and Toronto.
/// 2026-07-15 11:00 Arizona is 14:00 in Toronto; 2026-07-15 18:00 Toronto is 15:00 in Arizona.
#[test]
fn td_qh_06_new_ontario_codes_are_textable_in_both_zones() {
    for code in NEW_ONTARIO {
        let phone = format!("+1{code}5550123");
        assert!(sends(&phone, "2026-07-15T11:00:00-07:00"), "{code}");
        assert!(sends(&phone, "2026-07-15T15:00:00-07:00"), "{code}");
        assert!(
            !sends(&phone, "2026-07-15T17:30:00-07:00"),
            "{code} Toronto 20:30"
        );
    }
}

/// L-2043, QH-003, TXT-033: both Idaho numbers supply both clocks to message formatters.
#[test]
fn idaho_overlay_has_both_time_zones() {
    let table = AreaCodes::embedded().expect("table");
    for phone in ["+12085550100", "+19865550100"] {
        let zones = table.zones_for(phone).expect("Idaho");
        assert_eq!(zones, ["America/Denver", "America/Los_Angeles"]);
    }
}

/// L-2042, QH-003: northern Indiana spans Central and Eastern. Phoenix
/// still determines the morning opening and Eastern the evening cutoff.
#[test]
fn indiana_574_has_both_clocks_and_keeps_the_send_window() {
    let table = AreaCodes::embedded().expect("table");
    let phone = "+15745550123";
    let zones = table.zones_for(phone).expect("Indiana");
    assert_eq!(zones, ["America/Chicago", "America/New_York"]);
    assert!(!sends(phone, "2026-07-15T07:59:59-07:00"));
    assert!(sends(phone, "2026-07-15T08:00:00-07:00"));
    assert!(sends(phone, "2026-07-15T19:59:59-04:00"));
    assert!(!sends(phone, "2026-07-15T20:00:00-04:00"));
}

/// L-2041, D-7633, QH-003: Phenix City, Alabama (334) is Central by law and keeps Eastern clocks,
/// so 334 is judged in both and closes at 8 p.m. Eastern.
#[test]
fn alabama_334_counts_the_eastern_clocks_kept_in_practice() {
    let table = AreaCodes::embedded().expect("table");
    let phone = "+13345550123";
    let zones = table.zones_for(phone).expect("Alabama");
    assert_eq!(zones, ["America/Chicago", "America/New_York"]);
    assert!(sends(phone, "2026-07-15T19:59:59-04:00"));
    assert!(!sends(phone, "2026-07-15T20:00:00-04:00"));
}

/// L-2044, L-2045, L-2047, L-2050, D-7633, QH-003: an overlay code serves the same places as the
/// code it overlays, so both have the same zones. The groups are NANPA's overlay complexes whose
/// area spans zones (the NPA report, <https://reports.nanpa.com/public/npa_report.csv>); 604 is
/// left out of British Columbia's because it is the Vancouver area alone.
#[test]
fn overlay_codes_have_every_zone_of_the_code_they_overlay() {
    let table = AreaCodes::embedded().expect("table");
    let both = ["America/Chicago", "America/New_York"].as_slice();
    let mountain = ["America/Denver", "America/Los_Angeles"].as_slice();
    let columbia = [
        "America/Dawson_Creek",
        "America/Edmonton",
        "America/Vancouver",
    ];
    let groups: [(&[&str], &[&str]); 9] = [
        (&["208", "986"], mountain),
        (&["541", "458"], mountain),
        (&["270", "364"], both),
        (&["812", "930"], both),
        (&["850", "448"], both),
        (&["250", "236", "257", "672", "778"], &columbia),
        (
            &["418", "367", "581"],
            &["America/Halifax", "America/Toronto"],
        ),
        (
            &["306", "639", "474"],
            &["America/Regina", "America/Winnipeg"],
        ),
        (&["709", "879"], &["America/Goose_Bay", "America/St_Johns"]),
    ];
    for (codes, expected) in groups {
        for code in codes {
            let mut zones = table
                .zones_for(&format!("+1{code}5550123"))
                .expect("zone")
                .to_vec();
            zones.sort_unstable();
            assert_eq!(zones, expected, "{code}");
        }
    }
    let vancouver = table.zones_for("+16045550123").expect("604");
    assert_eq!(vancouver, ["America/Vancouver"]);
}

/// L-2044, L-2050, D-7633, QH-001: 7:30 p.m. in Arizona is 8:30 p.m. in Ontario, Oregon (458) and
/// in Cranbrook, British Columbia; 4:30 p.m. is 8:30 p.m. on the Magdalen Islands (367, 581).
#[test]
fn overlay_codes_close_with_the_zone_that_was_missing() {
    for code in ["458", "250", "236", "257", "672", "778"] {
        let phone = format!("+1{code}5550123");
        assert!(sends(&phone, "2026-07-15T18:59:59-07:00"), "{code}");
        assert!(!sends(&phone, "2026-07-15T19:30:00-07:00"), "{code}");
    }
    for code in ["367", "581"] {
        let phone = format!("+1{code}5550123");
        assert!(sends(&phone, "2026-07-15T15:59:59-07:00"), "{code}");
        assert!(!sends(&phone, "2026-07-15T16:30:00-07:00"), "{code}");
    }
    assert!(sends("+16045550123", "2026-07-15T19:30:00-07:00"), "604");
}

/// L-2048, D-7633, QH-003: 423 (Marion County, Tennessee) and 606 (Clinton County, Kentucky) also
/// serve Central time; Eastern still closes first and Arizona still opens last.
#[test]
fn tennessee_423_and_kentucky_606_have_both_clocks() {
    let table = AreaCodes::embedded().expect("table");
    for phone in ["+14235550123", "+16065550123"] {
        let zones = table.zones_for(phone).expect("zone");
        assert_eq!(zones, ["America/Chicago", "America/New_York"]);
        assert!(sends(phone, "2026-07-15T08:00:00-07:00"));
        assert!(sends(phone, "2026-07-15T19:59:59-04:00"));
        assert!(!sends(phone, "2026-07-15T20:00:00-04:00"));
    }
}

/// D-7633, QH-001, QH-003: 219 also serves Pulaski County, Indiana, on Eastern time, so its texts
/// stop at 8 p.m. Eastern.
#[test]
fn indiana_219_closes_with_its_eastern_county() {
    let table = AreaCodes::embedded().expect("table");
    let phone = "+12195550123";
    let zones = table.zones_for(phone).expect("Indiana");
    assert_eq!(zones, ["America/Chicago", "America/New_York"]);
    assert!(sends(phone, "2026-07-15T19:59:59-04:00"));
    assert!(!sends(phone, "2026-07-15T20:00:00-04:00"));
}

/// D-7633, QH-001, QH-003: Creighton and Denare Beach, Saskatchewan, keep Manitoba's clocks in
/// practice, so all year 306, 639 and 474 stop at 8 p.m. there, 7 p.m. in Regina.
#[test]
fn saskatchewan_counts_the_manitoba_clocks_kept_in_practice() {
    for code in ["306", "639", "474"] {
        let phone = format!("+1{code}5550123");
        for day in ["2027-01-15", "2027-07-15"] {
            assert!(sends(&phone, &format!("{day}T19:59:59-05:00")), "{code}");
            assert!(!sends(&phone, &format!("{day}T20:00:00-05:00")), "{code}");
        }
    }
}
