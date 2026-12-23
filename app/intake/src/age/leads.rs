//! The leads of a stated age ("I'm", "my age", "tengo", "soy"), each handed to a claim.
//!
//! Requirements: INT-038.

use super::claims::{chain, claim, minor, number};
use super::limits::{closed_tail, menor_tail, strict};
use super::units::{read_unit, skip_seps};
use super::words::{CHILD_NOUNS, CUMPLIR, HEDGES, TENGO_HEDGES};
use super::{AgeStop, Ctx, Kind, Need, Text, Unit, tier, under_tier};

/// The leads that start with `I` (INT-038): `I'm` (any mark or space between, `im`, `iam`, `I
/// am`), `I'll be` (`ill be`, `I will be`), `I turned`, `I just turned` and `I have`.
pub(super) fn i_leads(t: &Text, i: usize, out: &mut Vec<AgeStop>) {
    let (form, j) = match t.word(i) {
        Some("im" | "iam") => ("m", i + 1),
        Some("ill") => ("ll", i + 1),
        Some("i") => {
            let mut k = i + 1;
            while t.mark(k).is_some() {
                k += 1;
            }
            (t.word(k).unwrap_or_default(), k + 1)
        }
        _ => return,
    };
    let weak = Ctx::default();
    match form {
        "m" | "am" => after_im(t, j, out),
        "ll" | "will" if t.is(j, "be") => {
            let c = Ctx {
                minus1: true,
                hedged: true,
                ..weak
            };
            found(t, claim(t, j + 1, c), out);
        }
        "turned" | "just" => {
            let j = if form == "just" && t.is(j, "turned") {
                j + 1
            } else {
                j
            };
            let c = Ctx {
                turned: true,
                ..weak
            };
            if form == "turned" || t.is(j - 1, "turned") {
                found(t, claim(t, j, c), out);
            }
        }
        "have" => {
            let c = Ctx {
                need: Need::Full,
                cut: true,
                ..weak
            };
            found(t, claim(t, j, c), out);
        }
        _ => {}
    }
}

/// What may follow `I'm`: a colon or emoji separator, a cut name, the `under` and minor forms
/// (`under` and `not` also after non-future hedges, D-6186), `age`, up to two hedges, `a` before
/// a full unit, then the number.
fn after_im(t: &Text, lead: usize, out: &mut Vec<AgeStop>) {
    let s = skip_seps(t, lead);
    let (j, cut) = skip_cut(t, s);
    if let Some(e) = under_forms(t, j, cut, out) {
        chain(t, e, out);
    }
    let (k, count, minus1) = t.hedges(j, HEDGES, 2);
    if count > 0
        && !minus1
        && let Some(e) = under_forms(t, k, cut, out)
    {
        chain(t, e, out);
    }
    if let Some(e) = minor(t, k, out) {
        chain(t, e, out);
    }
    let k = if count == 0 && t.is(k, "age") {
        k + 1
    } else {
        k
    };
    let c = Ctx {
        minus1,
        hedged: count > 0,
        cut,
        sep: s > lead,
        ..Ctx::default()
    };
    if t.is(k, "a") {
        found(
            t,
            claim(
                t,
                k + 1,
                Ctx {
                    need: Need::Full,
                    ..c
                },
            ),
            out,
        );
    }
    found(t, claim(t, k, c), out);
}

/// `under N`, `not N yet` and `not even N` (`yet` optional) after `I'm` (D-6087): adds N's tier
/// and returns the end of the form, where a correction may follow (INT-038, D-6237).
pub(super) fn under_forms(t: &Text, j: usize, cut: bool, out: &mut Vec<AgeStop>) -> Option<usize> {
    let (n, end) = if t.is(j, "under") {
        under_claim(t, j + 1, Some(false), cut)
    } else if let Some(after) = t.phrase(j, "not even") {
        under_claim(t, after, Some(false), cut)
    } else if t.is(j, "not") {
        under_claim(t, j + 1, Some(true), cut)
    } else {
        None
    }?;
    out.extend(under_tier(n));
    Some(end)
}

/// The N of an `under`, `not ... yet` or `menor de` form at `k`: a non-age unit or [`closed_tail`]
/// (D-6237) drops it; with no age unit (or after a cut) it needs the strict boundary. `yet`:
/// `Some(true)` needs it, `Some(false)` skips it, `None` reads none. Returns N and the form's end.
fn under_claim(t: &Text, k: usize, yet: Option<bool>, cut: bool) -> Option<(u32, usize)> {
    let n = number(t, k).filter(|n| !closed_tail(t, n.next))?;
    let (unit, mut end) = read_unit(t, n.next);
    match yet {
        Some(true) if !t.is(end, "yet") => return None,
        Some(_) if t.is(end, "yet") => end += 1,
        _ => {}
    }
    let open = match unit {
        Unit::NonAge => return None,
        Unit::Age(_) => !cut,
        Unit::None => false,
    };
    (open || strict(t, end, false)).then_some((n.val, end))
}

/// The Spanish leads: `tengo` (hedges before or after), the `cumplir` leads, `soy` and `mi edad`;
/// `my age` too.
pub(super) fn spanish_leads(t: &Text, i: usize, out: &mut Vec<AgeStop>) {
    if t.is(i, "tengo") {
        let before = i > 0
            && t.word(i - 1)
                .is_some_and(|w| TENGO_HEDGES.iter().any(|h| h.0 == w));
        let s = skip_seps(t, i + 1);
        let (k, count, minus1) = t.hedges(s, TENGO_HEDGES, 2);
        let c = Ctx {
            need: Need::Spanish,
            excl: true,
            minus1: minus1 || (before && t.is(i - 1, "casi")),
            hedged: count > 0 || before,
            sep: s > i + 1,
            ..Ctx::default()
        };
        found(t, claim(t, k, c), out);
    }
    if let Some((end, n)) = t.longest(i, CUMPLIR.iter().map(|c| c.0)) {
        let k = if t.is(end, "los") { end + 1 } else { end };
        let strong = CUMPLIR[n].1;
        let c = Ctx {
            strong,
            excl: true,
            minus1: !strong,
            ..Ctx::default()
        };
        found(t, claim(t, k, c), out);
    }
    if t.is(i, "soy") {
        after_soy(t, i + 1, out);
    }
    if let Some(end) = t.phrase(i, "my age").or_else(|| t.phrase(i, "mi edad")) {
        my_age(t, end, out);
    }
}

/// `my age` or `mi edad`, then `is` or `es`, punctuation or nothing, then hedges and N.
fn my_age(t: &Text, end: usize, out: &mut Vec<AgeStop>) {
    let mut k = if t.is(end, "is") || t.is(end, "es") {
        end + 1
    } else {
        end
    };
    while t.mark(k).is_some() {
        k += 1;
    }
    let (k, count, minus1) = t.hedges(k, HEDGES, 2);
    let c = Ctx {
        minus1,
        hedged: count > 0,
        ..Ctx::default()
    };
    found(t, claim(t, k, c), out);
}

/// After `soy`: minor forms, `de` N with a full unit or a child noun (`casi` means N minus one).
fn after_soy(t: &Text, j: usize, out: &mut Vec<AgeStop>) {
    let (j, cut) = skip_cut(t, j);
    if let Some(e) = menor_forms(t, j, cut, out) {
        chain(t, e, out);
    }
    if t.is(j, "de") {
        let c = Ctx {
            need: if cut { Need::Any } else { Need::Full },
            strong: cut,
            cut,
            ..Ctx::default()
        };
        found(t, claim(t, j + 1, c), out);
    }
    let (k, _, minus1) = t.hedges(j, TENGO_HEDGES, 1);
    let k = if t.is(k, "un") || t.is(k, "una") {
        k + 1
    } else {
        k
    };
    if t.word(k).is_some_and(|w| CHILD_NOUNS.contains(&w)) && t.is(k + 1, "de") {
        let c = Ctx {
            strong: true,
            minus1,
            ..Ctx::default()
        };
        found(t, claim(t, k + 2, c), out);
    }
}

/// `menor de edad`, `un|una menor` (optional `de edad`), a bare `menor` at a boundary: Under18;
/// `menor de N` (also `un|una`) is `under N`, end first; no `menor que`; [`menor_tail`] drops all
pub(super) fn menor_forms(t: &Text, j: usize, cut: bool, out: &mut Vec<AgeStop>) -> Option<usize> {
    let k = if t.is(j, "un") || t.is(j, "una") {
        j + 1
    } else {
        j
    };
    if !t.is(k, "menor") || menor_tail(t, k + 1) {
        return None;
    }
    let edad = t.phrase(k + 1, "de edad");
    let generic = (edad.is_some() || k > j || strict(t, k + 1, false)).then(|| {
        out.push(AgeStop::Under18);
        edad.unwrap_or(k + 1)
    });
    let of_n = t
        .is(k + 1, "de")
        .then(|| under_claim(t, k + 2, None, cut))
        .flatten();
    let Some((n, end)) = of_n else {
        return generic;
    };
    out.extend(under_tier(n));
    Some(end)
}

/// Skips one scrubber cut: the rest reads as if it were absent, with the strict boundary.
fn skip_cut(t: &Text, j: usize) -> (usize, bool) {
    if t.kind(j) == Some(Kind::Cut) {
        (j + 1, true)
    } else {
        (j, false)
    }
}

/// Adds a candidate's tier, then follows the corrections after it (INT-038, D-6090, D-6237).
fn found(t: &Text, claim: Option<(u32, usize)>, out: &mut Vec<AgeStop>) {
    if let Some((age, end)) = claim {
        out.extend(tier(age));
        chain(t, end, out);
    }
}
