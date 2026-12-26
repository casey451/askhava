//! Drops the Spanish articles in street names, so an address doesn't read as Spanish.
//!
//! "El Dorado Ave" or "Del Sol Dr" in an English message says nothing about its language.

use crate::emergency::STREET_SUFFIXES;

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
