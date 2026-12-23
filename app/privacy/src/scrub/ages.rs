//! Marks a stated age or school year, so the number, street and code passes leave it.
//!
//! [`age_guard`] is built once, before any pass; the digit-run, spelled-email, street, house and
//! code passes read it.
//! Requirements: AI-002, INT-038.

use super::names::never_a_name;
use super::numbers::{digit_form, spoken_gap};
use super::streets::is_house_number;
use super::words::{
    ABBREVIATIONS, AGE_LEADS, AGE_NUMBER_LINES, AGE_UNITS, AGE_WORDS, CONNECTORS, FORM_WORDS,
    MULTIPLIERS, ORDINAL_ENDINGS, READ_WORDS, SCHOOL_WORDS, TAIL_WORDS,
};
use super::{Token, fold, on};

/// Whether a sentence ends after token `j` by `.`, `?` or `!` (D-6090, D-6102): never a period
/// after a [`short`] word.
pub(super) fn stops(tokens: &[Token], j: usize) -> bool {
    let t = &tokens[j];
    let trail = &t.text[t
        .text
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .len()..];
    trail.contains(['?', '!']) || (trail.contains('.') && !short(tokens, j))
}

/// Whether token `j` is a one-letter word, an [`ABBREVIATIONS`] word, or "No."/"Núm."/"num"
/// before digits, after which a period ends no sentence (D-6090, D-6102).
fn short(tokens: &[Token], j: usize) -> bool {
    let word = fold(&tokens[j].key);
    let digits_next = tokens
        .get(j + 1)
        .is_some_and(|n| n.key.starts_with(|c: char| c.is_ascii_digit()));
    (word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
        || on(ABBREVIATIONS, &word)
        || (["no", "num"].contains(&word.as_str()) && digits_next)
}

/// Whether a street or house scan may step from token `j` to `j + 1` (AI-002, INT-038, D-6090):
/// never onto or off a guarded token; across a sentence end only right after the scan's own cue
/// (`cued`); across a line break also when either side is a house number ("123\nTest St") or
/// after a [`short`] word ("1234 N.\nTest St", D-6166).
pub(super) fn joins(tokens: &[Token], guard: &[bool], j: usize, cued: bool) -> bool {
    let number = |k: usize| is_house_number(&tokens[k].key);
    let wrap = !tokens[j].brk || number(j) || number(j + 1) || short(tokens, j);
    let open = !stops(tokens, j) && wrap;
    !guard[j] && !guard[j + 1] && (cued || open)
}

/// Whether a house number at `j` may join the street word after it across a period (not a `?`
/// or `!`) or a line break: "1234. Test St", "Address: 1234. Test" (AI-002, D-6166).
pub(super) fn house_edge(tokens: &[Token], guard: &[bool], j: usize) -> bool {
    !guard[j] && !guard[j + 1] && !tokens[j].text.contains(['?', '!'])
}

/// The tokens of each own-age or own-school form (INT-038, AI-002, D-6090, D-6102, D-6166): an
/// [`AGE_LEADS`] word, the words after it ([`form_anchor`]), then a [`child_age`] number, an
/// age number word, a digit ordinal or a [`SCHOOL_WORDS`] word, and its [`TAIL_WORDS`]; or a
/// leadless child age with a full age unit right after it ("12 years old"). The street, house,
/// code, digit-run and spelled-email passes never take a guarded token, so the age reaches T898.
/// A number whose digits only reach a phone with the digits after it yields ([`yields`]).
pub(super) fn age_guard(tokens: &[Token]) -> Vec<bool> {
    let mut guard = vec![false; tokens.len()];
    let ahead = runs_ahead(tokens);
    let word = |k: usize| tokens.get(k).map(|t| fold(&t.key)).unwrap_or_default();
    let open = |k: usize| !stops(tokens, k) && !tokens[k].brk;
    for i in 0..tokens.len() {
        let unit = AGE_UNITS.contains(&word(i + 1).as_str()) && word(i + 1) != "yo";
        let Some((found, hole)) = (if age_lead(&word(i)) {
            form_anchor(tokens, i)
        } else {
            (age_number(&word(i)) && unit && open(i)).then_some((i, None))
        }) else {
            continue;
        };
        let mut end = found + 1;
        let tail = |k: usize| on(TAIL_WORDS, &word(k)) || on(SCHOOL_WORDS, &word(k));
        while end < tokens.len().min(found + 4) && open(end - 1) && tail(end) {
            end += 1;
        }
        if yields(tokens, &ahead, found) {
            end = found;
        }
        let hole = hole.unwrap_or(end);
        guard[i..hole.min(end)].fill(true);
        guard[(hole + 1).min(end)..end].fill(true);
    }
    guard
}

/// For each token, the digits of the number run starting there up to its first sentence end or
/// line break (as [`digit_run`] counts them), and whether that run is a comma list of child ages
/// ("13, 14, 15"); a [`CONNECTORS`] word before digits carries the count on, as
/// [`connected`] joins runs ("I'm 15 and 5 0142"); one backward pass, so the guard stays linear
/// (D-6166, D-6178).
fn runs_ahead(tokens: &[Token]) -> Vec<(usize, bool)> {
    let mut ahead = vec![(0, true); tokens.len() + 1];
    let ends = |k: usize| stops(tokens, k) || tokens[k].brk;
    for k in (0..tokens.len()).rev() {
        let next = if ends(k) { (0, true) } else { ahead[k + 1] };
        let key = tokens[k].key.as_str();
        let repeat = MULTIPLIERS.iter().find(|(w, _)| *w == key);
        ahead[k] = match (repeat, digit_form(key)) {
            (Some(&(_, n)), _) => {
                let first = tokens.get(k + 1).and_then(|t| digit_form(&t.key));
                let more = if ends(k) {
                    0
                } else {
                    first.map_or(0, |d| d.len())
                };
                (next.0 + more * (n - 1), false)
            }
            (None, Some(d)) => {
                let item = listed(&d) && (next.0 == 0 || tokens[k].text.ends_with(','));
                (next.0 + d.len(), next.1 && item)
            }
            (None, None) if spoken_gap(key) => (next.0, false),
            (None, None) if CONNECTORS.contains(&key) && next.0 > 0 => next,
            (None, None) => (0, true),
        };
    }
    ahead
}

/// Whether the digits `d` are a child age from 1 to 19 without a leading zero (D-6174).
fn listed(d: &str) -> bool {
    !d.starts_with('0') && d.parse::<u32>().is_ok_and(|v| (1..=19).contains(&v))
}

/// Whether the age number at `found` yields to the number run after it (AI-002, D-6166, D-6176):
/// the run's digits up to a sentence end are under seven on their own but reach seven with the
/// number's own, unless the run is a comma list of child ages ("I'm 12, 13, 14, 15?") whose digits
/// with the number's are not exactly seven, the one total a whole phone fits ("I'm 5, 5, 5, 5, 1,
/// 4, 2" yields).
fn yields(tokens: &[Token], ahead: &[(usize, bool)], found: usize) -> bool {
    let own = digit_form(&tokens[found].key).map_or(0, |d| d.len());
    let ends = stops(tokens, found) || tokens[found].brk;
    let (after, list) = if ends { (0, true) } else { ahead[found + 1] };
    let listed = list && tokens[found].text.ends_with(',') && own + after != 7;
    own > 0 && after < 7 && own + after >= 7 && !listed
}

/// The anchor a form starting at `lead` reads, within six words, and the stated-name slot it
/// skips, if any ("I'm Zelda, 12 years old"): [`FORM_WORDS`] and hedges between, "have" only
/// after "I", "por" only after "estoy"; a sentence end stops it, and after a line break only a
/// school anchor counts ("I'm in\n7th grade") (INT-038, D-6090, D-6166).
fn form_anchor(tokens: &[Token], lead: usize) -> Option<(usize, Option<usize>)> {
    let (mut hole, mut wrapped) = (None, false);
    for j in lead + 1..tokens.len().min(lead + 7) {
        let word = fold(&tokens[j].key);
        let prev = fold(&tokens[j - 1].key);
        let digits = word.chars().take_while(char::is_ascii_digit).count();
        let ordinal = (1..=2).contains(&digits) && ORDINAL_ENDINGS.contains(&&word[digits..]);
        if stops(tokens, j - 1) {
            return None;
        }
        wrapped |= tokens[j - 1].brk;
        if (age_number(&word) && !wrapped) || ordinal || on(SCHOOL_WORDS, &word) {
            return Some((j, hole));
        }
        let narrow = (word == "have" && prev == "i") || (word == "por" && prev == "estoy");
        if hole.is_none() && name_slot(tokens, j, &prev) {
            hole = Some(j);
        } else if !on(FORM_WORDS, &word) && !on(AGE_WORDS, &word) && !narrow {
            return None;
        }
    }
    None
}

/// Whether word `j`, right after "I'm", "am" or "soy", is a stated name before an age number,
/// hedge or school word ("I'm Zelda, 12", "soy Zelda menor"): the name is cut as usual, the form
/// around it kept (INT-038, AI-002, D-6166).
fn name_slot(tokens: &[Token], j: usize, prev: &str) -> bool {
    let word = fold(&tokens[j].key);
    let next = tokens.get(j + 1).map(|t| fold(&t.key)).unwrap_or_default();
    let named = word.chars().all(char::is_alphabetic)
        && !word.is_empty()
        && !never_a_name(&word)
        && ![READ_WORDS, FORM_WORDS, AGE_WORDS]
            .iter()
            .any(|l| on(l, &word));
    ["im", "am", "iam", "soy"].contains(&prev)
        && named
        && (age_number(&next) || on(AGE_WORDS, &next) || on(SCHOOL_WORDS, &next))
}

/// A child age in digits ([`child_age`]) or an age number word (D-6090, D-6166).
fn age_number(word: &str) -> bool {
    child_age(word) || on(&AGE_WORDS[..AGE_NUMBER_LINES], word)
}

/// A one- or two-digit number from 1 to 19, alone, with a decimal part ("12.5", "12,5") or
/// joined to a year unit ("12yrs", "12yo", "12años", "12y/o", "12-year-old"), the ages the
/// INT-038 stop reads (D-6166).
fn child_age(word: &str) -> bool {
    let digits = word.chars().take_while(char::is_ascii_digit).count();
    let (whole, rest) = word.split_at(digits);
    let decimal = rest
        .strip_prefix(['.', ','])
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
    let unit = rest.strip_prefix('-').unwrap_or(rest);
    let joined = AGE_UNITS.contains(&unit) || ["y/o", "year-old", "years-old"].contains(&unit);
    (1..=2).contains(&digits)
        && whole.parse::<u32>().is_ok_and(|v| (1..=19).contains(&v))
        && (rest.is_empty() || decimal || joined)
}

/// Whether the folded `word` starts a T898 or T912 lead (INT-038, D-6102).
pub(super) fn age_lead(word: &str) -> bool {
    AGE_LEADS.contains(&word)
}
