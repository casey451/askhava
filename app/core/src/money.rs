//! Reads a dollar amount that a person typed, for quote prices and job limits.
//!
//! It checks the thousands separators before it removes them, so a mistyped price can't quietly
//! become a different number of dollars.
//! Requirements: BIZ-049, PICK-053.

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
