//! TD-A11Y-05 (A11Y-030; D-4326): a package fault names the first faulty package's name or price
//! field, no package at all names `tier1_name`, and a range fault names the bad end, each with
//! today's words. Package names and amounts are made up.

use crate::api::{
    Format, PACKAGE_NAME_LIMIT, PackagePart, Period, Price, PriceFields, PriceProblem, RangeEnd,
    parse_price,
};

const PACKAGE_WORDS: &str = "Give each package a name and a price in dollars.";
const RANGE_WORDS: &str = "Enter a low and a high price in dollars.";

/// The packages form with `tiers` as typed.
fn packages(tiers: [(&str, &str); 3]) -> PriceFields {
    PriceFields {
        tiers: tiers.map(|(n, p)| (n.to_owned(), p.to_owned())),
        ..PriceFields::default()
    }
}

/// The field a refused `fields` names in `format`, with the problem's words.
fn named(format: Format, fields: &PriceFields) -> (&'static str, &'static str) {
    let problem = parse_price(format, fields).expect_err("the form is refused");
    (problem.field(), problem.message())
}

#[test]
fn td_a11y_05_a_package_fault_names_the_first_faulty_package_part() {
    let cases = [
        ([("", ""), ("", ""), ("", "")], "tier1_name"),
        ([("Basic", "100"), ("", ""), ("Full", "")], "tier3_price"),
        ([("Basic", "100"), ("", ""), ("Full", "ten")], "tier3_price"),
        ([("Basic", "100"), ("", "250"), ("Full", "")], "tier2_name"),
        ([("Basic", ""), ("", "250"), ("", "")], "tier1_price"),
        ([("", "90"), ("Better", ""), ("", "")], "tier1_name"),
        ([("Basic", "100"), ("Better", "x"), ("", "")], "tier2_price"),
    ];
    for (tiers, field) in cases {
        let got = named(Format::Tiers, &packages(tiers));
        assert_eq!(got, (field, PACKAGE_WORDS), "{field}");
    }
}

#[test]
fn td_a11y_05_a_range_fault_names_the_bad_end() {
    let range = |low: &str, high: &str| PriceFields {
        low: low.to_owned(),
        high: high.to_owned(),
        ..PriceFields::default()
    };
    let cases = [
        (("", "400"), "low"),
        (("abc", "abc"), "low"),
        (("200", ""), "high"),
        (("200", "4OO"), "high"),
    ];
    for ((low, high), field) in cases {
        let got = named(Format::Range, &range(low, high));
        assert_eq!(got, (field, RANGE_WORDS), "{low} to {high}");
    }
}

#[test]
fn td_a11y_05_every_package_and_range_variant_has_its_element() {
    let ends = [(RangeEnd::Low, "low"), (RangeEnd::High, "high")];
    for (end, field) in ends {
        assert_eq!(PriceProblem::Range(end).field(), field);
    }
    for package in 1..=3u8 {
        let name = PriceProblem::Tiers {
            package,
            part: PackagePart::Name,
        };
        let price = PriceProblem::Tiers {
            package,
            part: PackagePart::Price,
        };
        assert_eq!(name.field(), format!("tier{package}_name"));
        assert_eq!(price.field(), format!("tier{package}_price"));
    }
    let stray = PriceProblem::Tiers {
        package: 0,
        part: PackagePart::Name,
    };
    assert_eq!(stray.field(), "tier1_name");
}

/// L-2946: decimal commas and malformed grouping must not change the offer.
#[test]
fn malformed_amounts_name_the_original_field() {
    for text in [
        "49,99", "1,,234", ",999", "99,", "1234,567", "$$49", "1.2", "1.2,3",
    ] {
        let mut fields = PriceFields {
            amount: text.to_owned(),
            low: text.to_owned(),
            high: text.to_owned(),
            setup: text.to_owned(),
            per: "month".to_owned(),
            ..packages([("Basic", "100"), ("Full", text), ("", "")])
        };
        let original = fields.clone();
        for format in [Format::Firm, Format::DiagnosticVisit, Format::Monthly] {
            assert_eq!(named(format, &fields).0, "amount", "{text}");
        }
        assert_eq!(named(Format::Tiers, &fields).0, "tier2_price", "{text}");
        assert_eq!(named(Format::Range, &fields).0, "low", "{text}");
        assert_eq!(fields, original);
        fields.low = "100".to_owned();
        fields.amount = "100".to_owned();
        assert_eq!(named(Format::Range, &fields).0, "high", "{text}");
        assert_eq!(named(Format::Monthly, &fields).0, "setup", "{text}");
    }
}

/// L-2946: grouped and plain dollars keep exact cents across every format.
#[test]
fn grouped_quote_amounts_keep_exact_cents() {
    let fields = PriceFields {
        amount: " $1,234.56 ".to_owned(),
        per: "month".to_owned(),
        setup: "1,000".to_owned(),
        low: "1,234.56".to_owned(),
        high: "12,345,678.90".to_owned(),
        on_site: true,
        ..packages([("Basic", "$1,234.56"), ("Full", "2500"), ("", "")])
    };
    let range = Price::Range {
        low: 123_456,
        high: 1_234_567_890,
        on_site: true,
    };
    let monthly = Price::Monthly {
        cents: 123_456,
        period: Period::Month,
        setup: Some(100_000),
    };
    let tiers = Price::Tiers(vec![
        ("Basic".to_owned(), 123_456),
        ("Full".to_owned(), 250_000),
    ]);
    for (format, price) in [
        (Format::Firm, Price::Firm(123_456)),
        (Format::DiagnosticVisit, Price::VisitFee(123_456)),
        (Format::Range, range),
        (Format::Monthly, monthly),
        (Format::Tiers, tiers),
    ] {
        assert_eq!(parse_price(format, &fields), Ok((price, None)));
    }
}

/// PICK-053, A11Y-030, L-2988: a package name over the limit is refused by its own field before
/// anything reads it word by word; one at the limit, accents counted as one character each, passes.
#[test]
fn l2988_a_long_package_name_names_its_field() {
    let long = |n: usize| "\u{f1}".repeat(n);
    let over = [PACKAGE_NAME_LIMIT + 1, 10_000];
    for name in over.map(long) {
        for (tiers, field) in [
            ([(name.as_str(), "100"), ("", ""), ("", "")], "tier1_name"),
            (
                [("Basic", "100"), ("", ""), (name.as_str(), "")],
                "tier3_name",
            ),
        ] {
            let got = named(Format::Tiers, &packages(tiers));
            assert_eq!(
                got,
                (field, "Keep each package name to 100 characters or fewer.")
            );
        }
    }
    let full = long(PACKAGE_NAME_LIMIT);
    let fields = packages([(full.as_str(), "100"), ("", ""), ("", "")]);
    let price = Price::Tiers(vec![(full.clone(), 10_000)]);
    assert_eq!(parse_price(Format::Tiers, &fields), Ok((price, None)));
}
