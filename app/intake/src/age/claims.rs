//! Reads the number after a lead and decides whether it claims an age, corrections included.
//!
//! Requirements: INT-038.

use super::leads::{menor_forms, under_forms};
use super::limits::{clause_phrase, closed_tail, excluded, strict, tail_end};
use super::units::{months_old, read_unit, skip_seps, unit_after};
use super::words::{ADULT, DASHES, HEDGES, NUMBERS};
use super::{AgeStop, Ctx, Kind, Need, Num, Text, Unit, tier};

/// One candidate at `j` after a lead: the number, its unit and the boundary after it. `None`
/// when no age is read there; the age is N minus 1 for the N-minus-1 forms.
pub(super) fn claim(t: &Text, j: usize, c: Ctx) -> Option<(u32, usize)> {
    let (n, c) = claim_number(t, j, c)?;
    let k = skip_ish(t, n.next);
    if comma_list(t, k) || comma_unit(t, k) || closed_tail(t, k) {
        return None;
    }
    let (unit, end) = unit_after(t, k);
    judge(t, &n, unit, end, c).or_else(|| {
        let (unit, end) = months_old(t, k)?;
        judge(t, &n, unit, end, c)
    })
}

/// A number at `j`: digits or a number word. `None` for a `#` or `$` number, a thousands comma,
/// a joined range or more than three digits. `N 1/2`, `N½` and `N and a half` read N.
pub(super) fn number(t: &Text, j: usize) -> Option<Num> {
    match t.kind(j)? {
        Kind::Word => {
            let (end, n) = t.longest(j, NUMBERS.iter().map(|n| n.0))?;
            Some(Num {
                val: NUMBERS[n].1,
                next: half(t, end),
                one: NUMBERS[n].0 == "one",
            })
        }
        Kind::Num => digits(t, j),
        Kind::Mark | Kind::Cut => None,
    }
}

/// Follows corrections from a claim's end iteratively (a long chain cannot overflow the stack);
/// each target adds its tier to the one choice, so the lowest valid tier wins (INT-038, D-6237).
pub(super) fn chain(t: &Text, mut end: usize, out: &mut Vec<AgeStop>) {
    while let Some(k) = correction(t, end) {
        match target(t, k, out) {
            Some(next) => end = next,
            None => return,
        }
    }
}

/// The start of a correction's target at `end`: an optional comma or period, `but` or `pero`,
/// then `actually`, `really` or `en realidad` (D-6090; the comma, D-6237; the period, D-6213).
fn correction(t: &Text, end: usize) -> Option<usize> {
    let b = end + usize::from(matches!(t.mark(end), Some("," | ".")));
    if !(t.is(b, "but") || t.is(b, "pero")) {
        return None;
    }
    ["actually", "really", "en realidad"]
        .iter()
        .find_map(|w| t.phrase(b + 1, w))
}

/// A digit run at `j` (D-6090): a joined comma or point then digits is a decimal (its whole part
/// counts) unless the comma has exactly three digits after it; a joined `-` or `/` is a range.
pub(super) fn digits(t: &Text, j: usize) -> Option<Num> {
    if j > 0 && t.joined(j) && matches!(t.mark(j - 1), Some("#" | "$")) {
        return None;
    }
    let text = t.0.get(j).filter(|l| l.kind == Kind::Num)?.text.as_str();
    let (text, mut k) = if t.mark(j + 1) == Some("⁄") && t.joined(j + 1) && text.len() > 1 {
        let whole = text.strip_suffix('1').filter(|_| num_is(t, j + 2, "2"));
        whole.map_or((text, j + 1), |w| (w, j + 3))
    } else {
        (text, j + 1)
    };
    if text.len() > 3 {
        return None;
    }
    let val = text.parse().ok()?;
    let next = t.0.get(k + 1).filter(|l| !l.sp && l.kind == Kind::Num);
    if let Some(after) = next.filter(|_| t.joined(k)).map(|l| l.text.len()) {
        match t.mark(k) {
            Some(",") if after != 3 => k += 2,
            Some(".") if after <= 2 => k += 2,
            Some(_) => return None,
            None => {}
        }
    }
    Some(Num {
        val,
        next: half(t, k),
        one: false,
    })
}

fn num_is(t: &Text, i: usize, digits: &str) -> bool {
    t.0.get(i)
        .is_some_and(|l| !l.sp && l.kind == Kind::Num && l.text == digits)
}

/// Skips `and a half` or a spaced `1/2` after a number.
fn half(t: &Text, k: usize) -> usize {
    if let Some(end) = t.phrase(k, "and a half") {
        return end;
    }
    let one =
        t.0.get(k)
            .is_some_and(|l| l.kind == Kind::Num && l.text == "1");
    if one && matches!(t.mark(k + 1), Some("/" | "⁄")) && t.joined(k + 1) && num_is(t, k + 2, "2")
    {
        k + 3
    } else {
        k
    }
}

/// Skips an `ish` after a number: `12ish`, `12 -ish`, `12 (ish)`.
fn skip_ish(t: &Text, k: usize) -> usize {
    let mut m = k;
    while matches!(t.mark(m), Some("(" | "-" | "~")) {
        m += 1;
    }
    if !t.is(m, "ish") {
        return k;
    }
    m += 1;
    while t.mark(m) == Some(")") {
        m += 1;
    }
    m
}

/// A run of three or more comma-joined numbers is no age (D-6090).
fn comma_list(t: &Text, k: usize) -> bool {
    let num = |i| t.kind(i) == Some(Kind::Num);
    t.mark(k) == Some(",") && num(k + 1) && t.mark(k + 2) == Some(",") && num(k + 3)
}

/// A comma, then another number (optionally after `maybe`, `or` or `to`) with a non-age unit.
fn comma_unit(t: &Text, k: usize) -> bool {
    if t.mark(k) != Some(",") {
        return false;
    }
    let j = k + usize::from(["maybe", "or", "to"].iter().any(|w| t.is(k + 1, w)));
    number(t, j + 1).is_some_and(|n| matches!(read_unit(t, skip_ish(t, n.next)).0, Unit::NonAge))
}

/// A range: a `-`, `–`, `—`, `/` or `~`, then a plain larger number with nothing
/// joined after it but a non-age unit ("I'm 10 – 15 min away"); an ordinal, a `#` number or a
/// smaller count is no range ("I'm 12 - 7th grade").
fn range(t: &Text, k: usize, val: u32) -> bool {
    let dash = t.mark(k).is_some_and(|m| DASHES.contains(&m));
    let Some(second) = t.0.get(k + 1).filter(|l| l.kind == Kind::Num) else {
        return false;
    };
    let larger = second.text.len() <= 3 && second.text.parse::<u32>().is_ok_and(|v| v > val);
    // L-1595, D-6847: for "12- 15" exclude only a bare interval here.
    // Let range_tail check that "minutes away" ends the entire message.
    if t.joined(k) {
        return dash && larger && tail_end(t, k + 2);
    }
    let plain = !t.joined(k + 2) || matches!(read_unit(t, k + 2).0, Unit::NonAge);
    dash && larger && plain
}

/// A correction's target at `k`, after an optional comma and up to two `I'm` hedges: an `under`
/// or `not` form, a generic minor, a `menor` form, `a` before a number with a full unit, or a
/// number with a full unit or the unitless boundary (N minus 1 after an N-minus-1 hedge). Adds
/// its tier and returns its end (INT-038, D-6237, D-6213).
fn target(t: &Text, k: usize, out: &mut Vec<AgeStop>) -> Option<usize> {
    let k = k + usize::from(t.mark(k) == Some(","));
    let (h, count, minus1) = t.hedges(k, HEDGES, 2);
    if !minus1 {
        let form = under_forms(t, h, false, out)
            .or_else(|| minor(t, h, out))
            .or_else(|| menor_forms(t, h, false, out));
        if form.is_some() {
            return form;
        }
    }
    let c = Ctx {
        minus1,
        hedged: count > 0,
        ..Ctx::default()
    };
    let full = Ctx {
        need: Need::Full,
        ..c
    };
    let a = t.is(h, "a").then(|| claim(t, h + 1, full)).flatten();
    let (age, end) = a.or_else(|| claim(t, h, c))?;
    out.extend(tier(age));
    Some(end)
}

/// An adult number word at `j` ([`ADULT`]), read only by [`claim`] so a correction after it is
/// followed (D-6237).
fn adult(t: &Text, j: usize) -> Option<Num> {
    let w = t.word(j)?;
    let val = ADULT.iter().find(|a| a.0 == w)?.1;
    Some(Num {
        val,
        next: j + 1,
        one: false,
    })
}

/// `a minor`, `underage` or `under age` at a strict boundary after `I'm`: adds Under18 and
/// returns the end of the form, where a correction may follow (INT-038, D-6237).
pub(super) fn minor(t: &Text, k: usize, out: &mut Vec<AgeStop>) -> Option<usize> {
    let end = ["a minor", "underage", "under age"]
        .iter()
        .find_map(|m| t.phrase(k, m).filter(|&e| strict(t, e, false)))?;
    out.push(AgeStop::Under18);
    Some(end)
}

/// Whether the number `n` with `unit` ending at `end` is an age under [`claim`]'s context: the
/// unit fits the lead, and the boundary after it holds. Returns the age and the end.
fn judge(t: &Text, n: &Num, unit: Unit, end: usize, c: Ctx) -> Option<(u32, usize)> {
    let age = match unit {
        Unit::NonAge => return None,
        Unit::Age(u) => Some(u),
        Unit::None => None,
    };
    let fits = match c.need {
        Need::Any => true,
        Need::Spanish => age.is_some_and(|u| u.spanish),
        Need::Full => age.is_some_and(|u| u.full),
    };
    let unitless = age.is_none();
    if !fits || (unitless && (n.val < 6 || (n.one && !c.hedged))) {
        return None;
    }
    let full = age.is_some_and(|u| u.full);
    let open = if c.cut {
        c.strong && full
    } else {
        full || c.strong
    };
    let ok = if open {
        !(c.excl && age.is_some_and(|u| u.bare) && excluded(t, end, c))
    } else {
        let b = if c.sep { skip_seps(t, end) } else { end };
        strict(t, b, c.turned) || clause_phrase(t, end, c)
    };
    ok.then(|| (n.val.saturating_sub(u32::from(c.minus1)), end))
}

/// L-1595, INT-038: check explicit intervals before `digits` rejects joined
/// ranges or a mixed separator leaves the first number looking like a bare age.
/// Only the upper bound can establish a stop or deletion, even with a hedge.
fn claim_number(t: &Text, j: usize, c: Ctx) -> Option<(Num, Ctx)> {
    if let Some(upper) = age_interval(t, j) {
        return (upper.val < 18).then_some((upper, Ctx { minus1: false, ..c }));
    }
    let n = number(t, j).or_else(|| adult(t, j))?;
    (!range(t, skip_ish(t, n.next), n.val)).then_some((n, c))
}

/// A pair of digit runs with a full age unit, regardless of spaces around
/// the separator or before the unit. Leave other counts to the ordinary rules.
fn age_interval(t: &Text, j: usize) -> Option<Num> {
    if !t.mark(j + 1).is_some_and(|m| DASHES.contains(&m))
        || (j > 0 && t.joined(j) && matches!(t.mark(j - 1), Some("#" | "$")))
    {
        return None;
    }
    let first =
        t.0.get(j)
            .filter(|l| l.kind == Kind::Num && l.text.len() <= 3)?;
    let mut last = digits(t, j + 2)?;
    let (unit, _) = read_unit(t, last.next);
    if !matches!(unit, Unit::Age(age) if age.full) {
        return None;
    }
    last.val = last.val.max(first.text.parse().ok()?);
    Some(last)
}
