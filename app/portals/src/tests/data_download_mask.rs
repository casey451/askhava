//! TD-PRIV-23 (PRIV-031; T315, T448, D-2205, D-3265, D-3592): the "Download my data" masking
//! catches a bare domain and a phone number split across lines or any named separator, and keeps
//! decimals, money and abbreviations.
//! The existing download cases are `data_download::tests` (TD-PRIV-15), unchanged. Fake data only.

use sqlx::types::Uuid;

use crate::data_download::{HeldItem, Section, download_file, mask_contact_details};
use crate::homeowner_portal::OnFile;

/// TD-PRIV-23: a bare domain and a `www.` address are masked, with a path or wrapping punctuation.
#[test]
fn td_priv_23_a_bare_domain_is_masked() {
    assert_eq!(
        mask_contact_details("Call acmeplumbing.example"),
        "Call [removed]"
    );
    assert_eq!(mask_contact_details("see www.example.com"), "see [removed]");
    for words in [
        "Visit Acme-Plumbing.Example/quotes today",
        "(acmeplumbing.example)",
        "Our site is shop.acme.example.",
    ] {
        let masked = mask_contact_details(words);
        assert!(masked.contains("[removed]"), "{words}");
        assert!(!masked.to_ascii_lowercase().contains("example"), "{words}");
    }
}

/// TD-PRIV-23: a web address wrapped in brackets or quotes, after a label, with a possessive, a
/// port or a query is masked whole.
#[test]
fn td_priv_23_a_wrapped_or_suffixed_address_is_masked() {
    for words in [
        "(https://acmeplumbing.example)",
        "\"https://acmeplumbing.example\"",
        "Site:acmeplumbing.example",
        "acmeplumbing.example's",
        "acmeplumbing.example\u{2019}s",
        "acmeplumbing.example:8080",
        "acmeplumbing.example?ref=1",
        "https://acmeplumbing.example/quotes#top",
    ] {
        assert_eq!(mask_contact_details(words), "[removed]", "{words}");
    }
    assert_eq!(
        mask_contact_details("See (https://acmeplumbing.example) by 5 p.m."),
        "See [removed] by 5 p.m."
    );
}

/// TD-PRIV-23: a phone number broken by line breaks (with or without the separators already
/// allowed) is masked, and the line breaks around it stay.
#[test]
fn td_priv_23_a_number_split_across_lines_is_masked() {
    assert_eq!(mask_contact_details("928\n555\n0142"), "[removed]");
    assert_eq!(
        mask_contact_details("Call\n928-\n555-\r\n0142\nthanks"),
        "Call\n[removed]\nthanks"
    );
    assert_eq!(
        mask_contact_details("Sizes\n24\n36\n48"),
        "Sizes\n24\n36\n48"
    );
}

/// TD-PRIV-23: decimals, money and abbreviations are never read as a domain or a number.
#[test]
fn td_priv_23_decimals_money_and_titles_are_kept() {
    for words in [
        "3.5 hours",
        "$1,250.00",
        "Dr. Lee",
        "about 3.5 hours, $1,250.00 total, ask Dr. Lee",
        "e.g. a new valve, done by 5 p.m.",
        "version 2.0 of the plan",
    ] {
        assert_eq!(mask_contact_details(words), words);
    }
}

/// TD-PRIV-23: in the file, a quote's bare domain and a message's split number are masked, and
/// the requests section is left as written.
#[test]
fn td_priv_23_the_file_masks_both_in_quotes_and_messages() {
    let her = OnFile::new(Uuid::from_u128(7), "+19285550100");
    let at = jiff::Timestamp::from_second(1_800_000_000).expect("time");
    let item = |section, words: &str| HeldItem {
        contact: Uuid::from_u128(7),
        section,
        at,
        words: words.to_owned(),
    };
    let items = [
        item(
            Section::Quotes,
            "Acme: $1,250.00, 3.5 hours. Call acmeplumbing.example",
        ),
        item(Section::Messages, "Text 928\n555\n0142"),
        item(Section::Requests, "Leaky faucet, about 3.5 hours"),
    ];
    let file = download_file(&her, &items);
    assert!(file.contains("Acme: $1,250.00, 3.5 hours. Call [removed]"));
    assert!(file.contains("Text [removed]"));
    assert!(file.contains("Leaky faucet, about 3.5 hours"));
    assert!(!file.contains("acmeplumbing") && !file.contains("0142"));
}

/// PRIV-031, D-3592: a fake 555 number split by a slash, an underscore, a tab, a non-breaking
/// space, an en dash or an em dash is masked; six digits with the same separators are not.
#[test]
fn a_number_split_by_any_named_separator_is_masked() {
    for sep in ["/", "_", "\t", "\u{a0}", "\u{2013}", "\u{2014}"] {
        let number = ["928", "555", "0100"].join(sep);
        assert_eq!(
            mask_contact_details(&format!("Call {number} now")),
            "Call [removed] now",
            "{sep:?}"
        );
        let short = ["92", "55", "01"].join(sep);
        let kept = format!("Size {short} only");
        assert_eq!(mask_contact_details(&kept), kept, "{sep:?}");
    }
}

/// PRIV-031, D-3592: a minus sign, a figure dash and fullwidth digits also join a run.
#[test]
fn a_minus_sign_or_fullwidth_digits_are_masked() {
    assert_eq!(
        mask_contact_details("928\u{2212}555\u{2212}0100"),
        "[removed]"
    );
    assert_eq!(
        mask_contact_details("928\u{2012}555\u{2012}0100"),
        "[removed]"
    );
    assert_eq!(
        mask_contact_details("\u{ff19}\u{ff12}\u{ff18} 555 0100"),
        "[removed]"
    );
}

/// PRIV-031, D-3592: a comma, colon or dollar sign still ends a run, so money and durations stay.
#[test]
fn money_and_durations_are_never_joined() {
    for words in ["$12,500.00, 3.5 hours", "Acme: $1,250.00, 3.5 hours"] {
        assert_eq!(mask_contact_details(words), words);
    }
}

/// PRIV-031 (D-7425; Hermes L-0265, L-0266, L-0268): an email with a fullwidth or small at sign,
/// a domain with an ideographic full stop, a phone in Arabic-Indic or Bengali digits, an
/// internationalized domain and a punycode one are masked; her other words stay as written.
#[test]
fn unicode_spellings_of_a_contact_are_masked() {
    for words in [
        "a bob\u{FF20}acme.example",
        "a bob\u{FE6B}acme.example",
        "a acme\u{3002}example",
        "a \u{0665}\u{0665}\u{0665}\u{0661}\u{0662}\u{0663}\u{0664}",
        "a \u{09EF}\u{09E8}\u{09EE} \u{09EB}\u{09EB}\u{09EB} \u{09E6}\u{09E7}\u{09EA}\u{09E8}",
        "a münchen-dach.de",
        "a site.xn--p1ai",
        "a пример.рф",
    ] {
        assert_eq!(mask_contact_details(words), "a [removed]", "{words}");
    }
    let kept = "Ｃａｌｌ about the café, 3.5 hours";
    assert_eq!(mask_contact_details(kept), kept);
}

/// Class guard (D-7425): every hostile spelling of a contact detail is masked.
#[test]
fn every_disguise_of_a_contact_is_masked() {
    for plain in ["928-555-0142", "bob@acme.example", "www.acme.example"] {
        for words in laftly_core::api::text_disguises(plain) {
            let masked = mask_contact_details(&format!("see {words}"));
            assert_eq!(masked, "see [removed]", "{words:?}");
        }
    }
}

/// PRIV-031, D-3592, L-0262: no free-text exception for currency-like numbers.
#[test]
fn structured_range_survives_without_releasing_contact_digits() {
    let contact = Uuid::from_u128(7);
    let her = OnFile::new(contact, "+19285550100");
    let at = jiff::Timestamp::UNIX_EPOCH;
    let raw = "$1500 - 2000, call 928-555-0142";
    let quote = HeldItem {
        contact,
        at,
        section: Section::Quotes,
        words: HeldItem::quote_words(raw.to_owned(), Some((150_000, 200_050))),
    };
    let message = HeldItem {
        contact,
        at,
        section: Section::Messages,
        words: "Call $555-0142, 2026-12-09".to_owned(),
    };
    let file = download_file(&her, &[quote, message]);
    assert!(file.contains("Price range: $1,500.00 to $2,000.50."));
    assert!(!file.contains("0142") && !file.contains("2026-12-09"));
    assert_eq!(mask_contact_details("$1500-2000"), "$[removed]");
}

/// PRIV-031, L-3215: sentences a full-width stop joins with no space (Chinese, Japanese) are her
/// own words, kept as written; a domain among them, or one ending in a Chinese top label, is
/// still masked.
#[test]
fn l3215_sentences_joined_by_an_ideographic_stop_are_kept() {
    for words in [
        "水漏れしています。すぐ来てください。",
        "厨房漏水。请尽快来。谢谢",
        "漏水\u{FF61}すぐ来て",
        "(水が出ません。助けてください。)",
    ] {
        assert_eq!(mask_contact_details(words), words);
    }
    for words in [
        "見て。acme.example。ありがとう",
        "見て。acme\u{3002}example。ありがとう",
        "見て。みなさん.com",
        "水管。中国",
        "acme.公司",
        "пример\u{3002}рф",
    ] {
        assert_eq!(mask_contact_details(words), "[removed]", "{words}");
    }
}

/// L-3216 (PRIV-031, D-7425): a fake number in circled or superscript digits is masked, a circled
/// ten counting as its two digits; a unit, a footnote mark and a fraction stay.
#[test]
fn l3216_circled_and_superscript_numbers_are_masked() {
    for number in [
        "\u{2464}\u{2464}\u{2464}\u{24ea}\u{2460}\u{2463}\u{2461}",
        "\u{2075}\u{2075}\u{2075}-\u{2070}\u{b9}\u{2074}\u{b2}",
        "555 \u{2469}\u{2463}2",
    ] {
        let said = format!("Call {number} now");
        assert_eq!(
            mask_contact_details(&said),
            "Call [removed] now",
            "{number}"
        );
    }
    for kept in [
        "About 30 m\u{b2} of tile",
        "Done\u{b9} in 2\u{bd} hours",
        "\u{2460} Shut the valve",
    ] {
        assert_eq!(mask_contact_details(kept), kept);
    }
}

/// L-0264 (PRIV-031, D-3266): a fake domain joined to a word by any mark a host name can't hold is
/// masked with it; prices, decimals and abbreviations joined the same way stay.
#[test]
fn l0264_a_domain_joined_by_any_mark_is_masked() {
    for mark in [
        ",", ";", "!", "&", "|", "=", "*", "~", "_", "-", "...", "\u{2014}", "\u{2026}", "\u{ab}",
        "\u{2022}",
    ] {
        for said in [
            format!("details{mark}acme-roofing.example"),
            format!("acme-roofing.example{mark}details"),
        ] {
            assert_eq!(mask_contact_details(&said), "[removed]", "{said}");
        }
    }
    for kept in [
        "$1,250.00;$3.50",
        "labor=3.5,parts=2",
        "e.g.,a leak",
        "5 p.m.;6 p.m.",
        "supply&return",
        "Wait...then a 3.5-inch pipe",
        "5 p.m.-6 p.m.",
    ] {
        assert_eq!(mask_contact_details(kept), kept);
    }
}

/// TD-PRIV-15, L-0308: every section that can hold a business's or free words is masked, the
/// job, answer and feedback ones too; her own request and consent words are left as they are.
#[test]
fn each_section_with_free_words_is_masked() {
    let words = "Sample: 928-555-0145, office@plumbing.example, https://plumbing.example";
    let contact = Uuid::from_u128(7);
    let items = Section::ALL.map(|section| HeldItem {
        contact,
        section,
        at: jiff::Timestamp::UNIX_EPOCH,
        words: words.to_owned(),
    });
    let file = download_file(&OnFile::new(contact, "+19285550100"), &items);
    let file: serde_json::Value = serde_json::from_str(&file).expect("json");
    for key in ["quotes", "messages", "jobs", "answers", "feedback"] {
        let shown = file[key][0]["words"].as_str().expect(key);
        assert!(shown.contains("Sample: [removed]"), "{key}: {shown}");
        for gone in ["555", "@", "http"] {
            assert!(!shown.contains(gone), "{key}: {shown}");
        }
    }
    for key in ["requests", "consent"] {
        assert_eq!(file[key][0]["words"], words, "{key}");
    }
}
