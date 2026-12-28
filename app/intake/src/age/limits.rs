//! What may follow an age: the boundaries, and the exclusions that drop durations and comparisons.
//!
//! A relaxation that stops fewer texts belongs in [`closed_tail`] or [`menor_tail`].
//! Requirements: INT-038.

use super::claims::number;
use super::units::skip_seps;
use super::words::{
    AFTER_AGE, AGE_UNITS, CLITICS, COMPARE, DASHES, DETERMINERS, DIRECT, HEDGES, MONTHS, NON_AGE,
    NOT_GERUNDS, NOW, PEOPLE, PRIMES, ROLES,
};
use super::{Ctx, Kind, Need, Quotation, Text};

/// An exact "now" phrase, or after an N-minus-1 or `I turned` lead `in` or `en` and a month,
/// at a clause end (the strict boundary) at `k` (INT-038).
pub(super) fn clause_phrase(t: &Text, k: usize, c: Ctx) -> bool {
    let month = (c.minus1 || c.turned)
        && (t.is(k, "in") || t.is(k, "en"))
        && t.word(k + 1).is_some_and(|w| MONTHS.contains(&w));
    NOW.iter()
        .find_map(|p| t.phrase(k, p))
        .or(month.then_some(k + 2))
        .is_some_and(|e| strict(t, e, false))
}

/// Remember each prime's state before consuming it. Looking at the next
/// lexeme distinguishes an opening quote and a contraction from a closing
/// quote. A second age candidate never has to read the same prefix again.
pub(super) fn index_quotes(t: &mut Text) {
    let mut states = [Quotation::Unseen; PRIMES.len()];
    for i in 0..t.0.len() {
        let Some(mark) = t.mark(i) else { continue };
        let Some(slot) = PRIMES.iter().position(|&prime| prime == mark) else {
            continue;
        };
        let prior = states[slot];
        if !t.joined(i) {
            if t.joined(i + 1) {
                states[slot] = Quotation::Open;
            }
        } else if prior == Quotation::Open {
            let contraction = mark == "'"
                && t.joined(i + 1)
                && t.word(i - 1).is_some()
                && t.word(i + 1).is_some();
            if !contraction {
                states[slot] = Quotation::Closed;
            }
        }
        t.0[i].quotation = prior;
    }
}

/// INT-038: keep a possible quoted age unless an earlier
/// quotation closed and the message ends in an explicit feet-and-inches form.
pub(super) fn quoted(t: &Text, k: usize) -> bool {
    match t.0.get(k).map(|lex| lex.quotation) {
        Some(Quotation::Open) => true,
        Some(Quotation::Closed) => !height_end(t, k),
        _ => false,
    }
}

/// Only a direct "I'm 6' 2" style height at the end, with or without
/// an inch mark. A distance or any following words keep the stop.
fn height_end(t: &Text, k: usize) -> bool {
    if t.mark(k) != Some("'") || k < 2 || t.joined(k - 1) {
        return false;
    }
    let lead = t.is(k - 2, "im")
        || (k >= 3 && t.is(k - 3, "i") && t.is(k - 2, "am"))
        || (k >= 4 && t.is(k - 4, "i") && t.mark(k - 3) == Some("'") && t.is(k - 2, "m"));
    let (Some(feet), Some(inches)) = (t.0.get(k - 1), t.0.get(k + 1)) else {
        return false;
    };
    let inch_mark = matches!(t.mark(k + 2), Some("\"" | "″")) && t.joined(k + 2);
    // Bare numbers below six already pass through `judge`.
    lead && matches!(feet.text.as_str(), "6" | "7")
        && inches.kind == Kind::Num
        && inches.text.len() <= 2
        && inches.text.parse::<u8>().is_ok_and(|n| n < 12)
        && tail_end(t, k + 2 + usize::from(inch_mark))
}

/// The strict boundary after a bare unit or no unit: the end, a mark or symbol (AR-21), a cut, an
/// `AFTER_AGE` word, the pair `at home`, an N-minus-1 hedge, a run of 7 or more digits; after `I
/// turned` also `on` and `N <time unit> ago`.
pub(super) fn strict(t: &Text, k: usize, turned: bool) -> bool {
    let Some(l) = t.0.get(k) else {
        return true;
    };
    match l.kind {
        Kind::Mark | Kind::Cut => true,
        Kind::Num => phone_run(t, k) || (turned && ago(t, k)),
        Kind::Word => {
            AFTER_AGE.contains(&l.text.as_str())
                || t.phrase(k, "at home").is_some()
                || t.longest(k, HEDGES.iter().filter(|h| h.1).map(|h| h.0))
                    .is_some()
                || (turned && l.text == "on")
        }
    }
}

/// Whether 7 or more digits follow at `k` (a phone number), across marks such as `-` and `.`.
fn phone_run(t: &Text, k: usize) -> bool {
    let mut digits = 0;
    let mut i = k;
    while let Some(l) =
        t.0.get(i)
            .filter(|l| l.kind != Kind::Word && l.kind != Kind::Cut)
    {
        if l.kind == Kind::Num {
            digits += l.text.len();
        }
        i += 1;
    }
    digits >= 7
}

/// `N <time unit> ago` at `k`.
fn ago(t: &Text, k: usize) -> bool {
    t.longest(k + 1, NON_AGE.iter().copied())
        .is_some_and(|(end, _)| t.is(end, "ago"))
}

/// The Spanish exclusions after a bare `años`: one `ya` skipped, a word of the
/// direct-follow list right after it, or a gerund, even after a comma.
pub(super) fn excluded(t: &Text, k: usize, c: Ctx) -> bool {
    // Only future cumplir (not tengo) allows the same terminal birthday month
    // after año(s) as after a number alone.
    if c.need == Need::Any
        && c.minus1
        && matches!(t.word(k.saturating_sub(1)), Some("ano" | "anos"))
        && t.is(k, "en")
        && clause_phrase(t, k, c)
    {
        return false;
    }
    let k = if t.is(k, "ya") { k + 1 } else { k };
    let direct = match t.word(k) {
        Some("en") => !en_allowed(t, k + 1),
        Some("asi") => !t.is(k + 1, "que"),
        Some(w) => DIRECT.contains(&w),
        None => false,
    };
    let mut g = k;
    while t.mark(g).is_some() {
        g += 1;
    }
    direct || (t.word(g).is_some_and(gerund) && !person_after_years(t, k, g))
}

/// After `en`: `este momento`, `casa`, or `la casa` or `mi casa` then `sola`, `solo` or `solita`.
fn en_allowed(t: &Text, k: usize) -> bool {
    let alone = || ["sola", "solo", "solita"].iter().any(|w| t.is(k + 2, w));
    t.phrase(k, "este momento").is_some()
        || t.is(k, "casa")
        || ((t.is(k, "la") || t.is(k, "mi")) && t.is(k + 1, "casa") && alone())
}

/// Whether the whole rest of the text after a number at `k` is one closed non-age tail, which
/// drops the candidate (INT-038): a non-age unit ([`unit_tail`]), a range with a non-age
/// unit and `away` ([`range_tail`]), or after a year unit a joined possessive role, a comparison
/// with a person or `de experiencia` ([`year_tail`]). Any other tail keeps main's reading.
pub(super) fn closed_tail(t: &Text, k: usize) -> bool {
    unit_tail(t, k) || range_tail(t, k) || year_tail(t, k)
}

/// The end of the text at `k`, after trailing `.`, `?` or `!` marks with nothing after them; any
/// text after a sentence mark keeps main's stop.
pub(super) fn tail_end(t: &Text, k: usize) -> bool {
    let stop = |m| matches!(t.mark(m), Some("." | "?" | "!"));
    let mut m = k;
    while stop(m) {
        m += 1;
    }
    m == t.0.len()
}

/// An optional comma or opening bracket and separators, a non-age unit (never `mi`), `away` (only
/// after a plain comma may the unit end the text alone, RULINGS.md section 5), the closing bracket
/// if one opened, then the end: "I'm 12, minutes away", "I'm 12, minutes", "I'm 10 (minutes
/// away)", "I am 12 🔑 minutes away" (INT-038).
fn unit_tail(t: &Text, k: usize) -> bool {
    let paren = t.mark(k) == Some("(");
    let comma = t.mark(k) == Some(",");
    let lead = k + usize::from(paren || comma);
    let s = skip_seps(t, lead);
    let Some((end, n)) = t.longest(s, NON_AGE.iter().copied()) else {
        return false;
    };
    let away = t.is(end, "away");
    let e = end + usize::from(away);
    let closed = !paren || t.mark(e) == Some(")");
    let bare_ok = away || (comma && s == lead);
    NON_AGE[n] != "mi" && bare_ok && closed && tail_end(t, e + usize::from(paren))
}

/// A dash, `~` or `/` (any spacing), a number, a non-age unit and `away` at the end, the second
/// number larger or smaller: "I'm 10– 15 min away", "I'm 15 - 10 minutes away" (INT-038).
fn range_tail(t: &Text, k: usize) -> bool {
    if !t.mark(k).is_some_and(|m| DASHES.contains(&m)) {
        return false;
    }
    let Some(n) = number(t, k + 1) else {
        return false;
    };
    t.longest(n.next, NON_AGE.iter().copied())
        .is_some_and(|(end, _)| t.is(end, "away") && tail_end(t, end + 1))
}

/// A year unit at `k`, then a joined possessive role ("I'm 15yo's dad"), after an English bare
/// unit only a comparison with a person ("I'm 12 years, older than my wife") or `de experiencia` ("tengo 12 años y tres meses
/// de experiencia"), then the end (INT-038).
fn year_tail(t: &Text, k: usize) -> bool {
    let Some((end, n)) = t.longest(k, AGE_UNITS.iter().map(|u| u.0)) else {
        return false;
    };
    let (name, unit) = AGE_UNITS[n];
    let bare = !unit.full;
    let comma = usize::from(t.mark(end) == Some(","));
    let compared = compare_tail(t, end + comma);
    possessive(t, end, name) || (bare && compared) || (unit.spanish && experiencia(t, end))
}

/// `'s` (or `’s`) joined after `year old` or `yo` only, then a role of [`ROLES`] and the end;
/// never `year's` or `yr's` (overruling RULINGS.md section 4).
fn possessive(t: &Text, end: usize, unit: &str) -> bool {
    let apostrophe = matches!(t.mark(end), Some("'" | "’")) && t.joined(end);
    let s = t.is(end + 1, "s") && t.joined(end + 1);
    let role = t.word(end + 2).is_some_and(|w| ROLES.contains(&w));
    matches!(unit, "year old" | "yo") && apostrophe && s && role && tail_end(t, end + 3)
}

/// A comparison of [`COMPARE`] at `k`, an optional determiner, a person of [`PEOPLE`], the end.
fn compare_tail(t: &Text, k: usize) -> bool {
    t.longest(k, COMPARE.iter().copied())
        .is_some_and(|(e, _)| person(t, e))
}

/// An optional determiner, then a person of [`PEOPLE`], then the end.
fn person(t: &Text, k: usize) -> bool {
    let k = k + usize::from(t.word(k).is_some_and(|w| DETERMINERS.contains(&w)));
    t.word(k).is_some_and(|w| PEOPLE.contains(&w)) && tail_end(t, k + 1)
}

/// After a Spanish year unit: optional `y|and` M `meses|months`, an optional comma and
/// separators, then `de experiencia` and the end (INT-038).
fn experiencia(t: &Text, end: usize) -> bool {
    let k = months_join(t, end).unwrap_or(end);
    let k = skip_seps(t, k + usize::from(t.mark(k) == Some(",")));
    t.phrase(k, "de experiencia")
        .is_some_and(|e| tail_end(t, e))
}

/// `y` or `and`, a number (digits or a word), then `meses`, `mes`, `months` or `month` at `k`.
fn months_join(t: &Text, k: usize) -> Option<usize> {
    if !(t.is(k, "y") || t.is(k, "and")) {
        return None;
    }
    let m = number(t, k + 1)?;
    ["meses", "mes", "months", "month"]
        .iter()
        .find_map(|u| t.phrase(m.next, u))
}

/// After `menor`: `que` and a person at the end ("soy un menor que mi hermano"), or `de` N with a
/// closed tail ("soy un menor de 12 años de experiencia"); either drops the whole form.
pub(super) fn menor_tail(t: &Text, k: usize) -> bool {
    let compared = t.is(k, "que") && person(t, k + 1);
    let of_n = t.is(k, "de") && number(t, k + 1).is_some_and(|n| closed_tail(t, n.next));
    compared || of_n
}

/// A Spanish gerund: `-ando`, `-iendo` or `-yendo` plus up to two clitics (AR-23), never `cuando`
/// and the other [`NOT_GERUNDS`].
pub(crate) fn gerund(w: &str) -> bool {
    let mut stem = w;
    for _ in 0..3 {
        if NOT_GERUNDS.contains(&stem) {
            return false;
        }
        if ["ando", "iendo", "yendo"].iter().any(|e| stem.ends_with(e)) {
            return true;
        }
        match CLITICS.iter().find(|c| stem.ends_with(*c)) {
            Some(c) => stem = &stem[..stem.len() - c.len()],
            None => return false,
        }
    }
    false
}

/// INT-038: a gerund-shaped word may instead name a person. Require a
/// new clause with a coordinated subject and plural verb ("Fernando y yo
/// necesitamos"), or an explicit relationship ("Fernando es mi hermano").
/// A comma alone never overrides a duration (AR-23).
fn person_after_years(t: &Text, end: usize, g: usize) -> bool {
    let verb = if t.is(g + 3, "no") { g + 4 } else { g + 3 };
    let coordinated = g > end
        && t.is(g + 1, "y")
        && t.is(g + 2, "yo")
        && t.word(verb).is_some_and(|w| w.ends_with("mos"));
    let relation = t.is(g + 1, "es")
        && t.is(g + 2, "mi")
        && t.word(g + 3).is_some_and(|w| PEOPLE.contains(&w));
    coordinated || relation
}

#[cfg(test)]
mod tests {
    use super::{PRIMES, Text, quoted};

    /// INT-038. A long run of measurements cannot open a quotation. A
    /// matching opener near the end must still apply to its own closing mark.
    #[test]
    fn each_prime_uses_the_state_before_that_mark() {
        for mark in PRIMES {
            let run = format!("6{mark} ").repeat(2_000);
            let t = Text::new(&format!("{run}{mark}12{mark}"));
            let last = t.0.len() - 1;
            assert!(quoted(&t, last));
            for i in (1..last - 2).step_by(2) {
                assert!(!quoted(&t, i));
            }
        }
    }
}
