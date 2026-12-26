//! Writes an amount of money as text, and reads one that a person typed.
//!
//! [`dollars`] is the one writer, so an amount looks the same on every page and in every text.
//! [`parse_dollar_cents`] is the reader, for quote prices and job limits. It checks the thousands separators before it removes them, so a mistyped price can't quietly
//! become a different number of dollars.
//! Requirements: BIZ-049, PICK-053.

/// When [`dollars`] writes the cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cents {
    /// Always, as on a receipt: "$75.00".
    Always,
    /// Only when there are any: "$75", but "$75.50".
    IfAny,
}

/// `cents` as dollars, with a comma at every thousand: "$1,250.00" or "$1,250".
#[must_use]
pub fn dollars(cents: u64, show: Cents) -> String {
    let whole = (cents / 100).to_string();
    let mut text = "$".to_owned();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    match (cents % 100, show) {
        (0, Cents::IfAny) => text,
        (part, _) => format!("{text}.{part:02}"),
    }
}

/// Accept one to eight ASCII digits, optionally grouped in thousands, with an
/// optional leading dollar sign and an optional two-digit cents fraction.
/// Returns cents, including zero. Callers apply their own amount limits.
#[must_use]
pub fn parse_dollar_cents(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    let amount = trimmed.strip_prefix('$').unwrap_or(trimmed);
    let (whole, part) = amount.split_once('.').unwrap_or((amount, "00"));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if part.len() != 2 || !digits(part) {
        return None;
    }
    let mut groups = whole.split(',').peekable();
    let first = groups.next()?;
    let mut width = first.len();
    if width > 8 || (width > 3 && groups.peek().is_some()) || !digits(first) {
        return None;
    }
    let mut dollars = first.parse::<u64>().ok()?;
    for group in groups {
        width += 3;
        if width > 8 || group.len() != 3 || !digits(group) {
            return None;
        }
        dollars = dollars * 1000 + group.parse::<u64>().ok()?;
    }
    Some(dollars * 100 + part.parse::<u64>().ok()?)
}

#[test]
fn dollars_group_thousands_and_keep_every_cent() {
    for (cents, always, if_any) in [
        (0, "$0.00", "$0"),
        (5, "$0.05", "$0.05"),
        (2_500, "$25.00", "$25"),
        (4_050, "$40.50", "$40.50"),
        (99_999, "$999.99", "$999.99"),
        (100_000, "$1,000.00", "$1,000"),
        (125_000, "$1,250.00", "$1,250"),
        (123_456_789, "$1,234,567.89", "$1,234,567.89"),
    ] {
        assert_eq!(dollars(cents, Cents::Always), always);
        assert_eq!(dollars(cents, Cents::IfAny), if_any);
    }
}

#[test]
fn dollar_input_preserves_width_and_cent_precision() {
    assert_eq!(parse_dollar_cents(" $99,999,999.99 "), Some(9_999_999_999));
    assert_eq!(parse_dollar_cents("0.00"), Some(0));
    assert_eq!(parse_dollar_cents("12345678"), Some(1_234_567_800));
    for bad in [
        "000,000,001",
        "000000001",
        "1,23,456",
        "1234,567",
        ",123",
        "1,,000",
        "1,",
        "$$1",
        "1.0,0",
        "1.0",
        "1.000",
        ".10",
        "1.",
        "1.2.3",
        "$ 5",
        "+1",
        "1.+1",
    ] {
        assert_eq!(parse_dollar_cents(bad), None, "{bad}");
    }
}
