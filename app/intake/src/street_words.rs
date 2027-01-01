//! Tells words of a street name from words that say something.
//!
//! "El Dorado Ave" or "Del Sol Dr" in an English message says nothing about its language, so the
//! Spanish articles of a street are dropped. "210 smoke tree" says nothing about smoke, so a real
//! street name with a smoke word is known from a list, `data/smoke_street_names.txt`. Every other
//! smoke word must reach the 911 check: a missed 911 text costs more than a needless one.
//! Requirements: INT-002, INT-027.

use crate::emergency::{Check, STREET_SUFFIXES, check, hazard_word};
use crate::rules::fold;

/// The real street names of our markets that hold a smoke or flame word, one a line.
const SMOKE_STREETS: &str = include_str!("../data/smoke_street_names.txt");

/// Spanish words that English street names use as well ("El Dorado Ave", "Del Sol Dr").
const STREET_ARTICLES: &[&str] = &["el", "los", "las", "del"];
/// How many words around an article are read for a street address.
const ADDRESS_REACH: usize = 3;

/// The words of a folded message without the articles of its street addresses, which are no sign
/// of Spanish: one at most [`ADDRESS_REACH`] words after a house number, or before
/// an English street suffix.
pub(crate) fn without_street_articles(folded: &str) -> Vec<&str> {
    let words: Vec<&str> = folded.split(' ').collect();
    let house = |w: &&str| (3..=5).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_digit());
    let suffix = |w: &&str| STREET_SUFFIXES.contains(w);
    let street = |at: usize| {
        let before = &words[at.saturating_sub(ADDRESS_REACH)..at];
        let after = &words[at + 1..words.len().min(at + 1 + ADDRESS_REACH)];
        STREET_ARTICLES.contains(&words[at])
            && (before.iter().any(house) || after.iter().any(suffix))
    };
    let kept = (0..words.len()).filter(|&at| !street(at));
    kept.map(|at| words[at]).collect()
}

/// Whether `words`, those after a house number, are a listed street name with a smoke word, and
/// nothing after the name could report a hazard ("smoke tree", never "smoke tree is burning") (INT-002).
pub(crate) fn names_smoke_street(words: &str) -> bool {
    let folded = fold(words);
    let listed = SMOKE_STREETS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    listed
        .filter_map(|name| folded.strip_prefix(name))
        .filter(|rest| rest.is_empty() || rest.starts_with(' '))
        .any(|rest| check(rest, false) == Check::Clear && !rest.split(' ').any(hazard_word))
}
