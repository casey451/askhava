//! Reads the unit after a number: years, months, or a unit that is no age.
//!
//! Requirements: INT-038.

use super::claims::{digits, number};
use super::limits::quoted;
use super::words::{AGE_UNITS, ES_FULL, MAX_SEPS, NON_AGE, PRIMES};
use super::{AgeUnit, Text, Unit};

/// The unit at `k` and the position after it; a year unit takes `and M months` or `y M meses`.
pub(super) fn read_unit(t: &Text, k: usize) -> (Unit, usize) {
    if t.longest(k, NON_AGE.iter().copied()).is_some() {
        return (Unit::NonAge, k);
    }
    let prime = t.mark(k).is_some_and(|m| PRIMES.contains(&m)) && t.joined(k);
    if prime && !quoted(t, k) {
        return (Unit::NonAge, k);
    }
    let Some((end, n)) = t.longest(k, AGE_UNITS.iter().map(|u| u.0)) else {
        return (Unit::None, k);
    };
    let more = ["and", "y"].iter().find(|w| t.is(end, w)).and_then(|_| {
        let m = digits(t, end + 1)?;
        ["months", "month", "meses", "mes"]
            .iter()
            .find_map(|u| t.phrase(m.next, u))
    });
    (Unit::Age(AGE_UNITS[n].1), more.unwrap_or(end))
}

/// A second reading of the unit at `k` (or across separators), tried only when [`read_unit`]'s
/// fails, so it can only add a stop: a year unit, `and|y` M (digits or a word) `months|meses`,
/// then `old` (a full unit in the year unit's language) or `de edad` (a full Spanish one), ending
/// after the tail (INT-038, D-6237, D-6275).
pub(super) fn months_old(t: &Text, k: usize) -> Option<(Unit, usize)> {
    let s = skip_seps(t, k);
    let (end, n) = [s, k]
        .iter()
        .find_map(|&i| t.longest(i, AGE_UNITS.iter().map(|u| u.0)))?;
    if !(t.is(end, "and") || t.is(end, "y")) {
        return None;
    }
    let m = number(t, end + 1)?;
    let m = ["months", "month", "meses", "mes"]
        .iter()
        .find_map(|u| t.phrase(m.next, u))?;
    if t.is(m, "old") {
        let unit = AgeUnit::new(true, AGE_UNITS[n].1.spanish, false);
        return Some((Unit::Age(unit), m + 1));
    }
    t.phrase(m, "de edad").map(|e| (Unit::Age(ES_FULL), e))
}

/// The unit at `k`; across a bounded colon or emoji separator only an age unit is read, so a
/// separator never bridges to a non-age unit (D-6186).
pub(super) fn unit_after(t: &Text, k: usize) -> (Unit, usize) {
    let s = skip_seps(t, k);
    match read_unit(t, s) {
        (Unit::Age(u), end) if s > k => (Unit::Age(u), end),
        _ => read_unit(t, k),
    }
}

/// Skips up to [`MAX_SEPS`] separators at `k`: a colon or an emoji piece (D-6186).
pub(super) fn skip_seps(t: &Text, k: usize) -> usize {
    let mut m = k;
    while m < k + MAX_SEPS && t.mark(m).is_some_and(|s| s == ":" || s.chars().all(emoji)) {
        m += 1;
    }
    m
}

/// An emoji piece: a pictograph, a dingbat, a variation selector or a joiner.
fn emoji(c: char) -> bool {
    matches!(u32::from(c), 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F | 0x200D)
}
