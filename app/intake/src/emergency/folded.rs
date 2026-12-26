//! A message folded for the 911-list matcher, and the word, stem and phrase tests over it.
//! Requirements: INT-002, INT-037, CALL-022.
//!
//! Moved out of `emergency.rs` as it was (D-7632); the word lists stay there.

use super::{NOT_SMOKE, NOT_SMOKE_WORDS};

/// A message folded for matching: lower case, accents folded, apostrophes dropped, every other
/// non-letter a space, padded with one space each side. For the 911 screen,
/// a second form also keeps clause boundaries for equipment exclusions.
pub(super) struct Folded(pub(super) String, pub(super) Option<String>);

impl Folded {
    pub(super) fn new(words: &str) -> Self {
        let mapped: String = words
            .to_lowercase()
            .chars()
            .filter(|c| !matches!(c, '\'' | '\u{2019}'))
            .map(|c| match c {
                'á' => 'a',
                'é' => 'e',
                'í' => 'i',
                'ó' => 'o',
                'ú' | 'ü' => 'u',
                'ñ' => 'n',
                c if c.is_alphanumeric() => c,
                _ => ' ',
            })
            .collect();
        let text = mapped.split_whitespace().collect::<Vec<_>>().join(" ");
        Self(format!(" {text} "), None)
    }

    pub(super) fn words(&self) -> impl Iterator<Item = &str> {
        self.0.split_whitespace()
    }

    /// A whole word from `list`.
    pub(super) fn any_word(&self, list: &[&str]) -> bool {
        self.words().any(|w| list.contains(&w))
    }

    /// A word beginning with a stem from `list`.
    pub(super) fn any_stem(&self, list: &[&str]) -> bool {
        self.words().any(|w| list.iter().any(|s| w.starts_with(s)))
    }

    /// A word beginning with a stem from `list`, not counting the smoke-stem words that name no
    /// smoke ("smoker", D-982).
    pub(super) fn smoke_or(&self, list: &[&str]) -> bool {
        self.words()
            .filter(|w| !NOT_SMOKE_WORDS.contains(w))
            .any(|w| list.iter().any(|s| w.starts_with(s)))
    }

    /// A run of whole words from `list` (a phrase may also be the start of the last word).
    pub(super) fn any_phrase(&self, list: &[&str]) -> bool {
        list.iter().any(|p| self.0.contains(&format!(" {p}")))
    }

    /// Require both word boundaries, including after the last word.
    pub(super) fn any_whole_phrase(&self, list: &[&str]) -> bool {
        list.iter().any(|p| self.0.contains(&format!(" {p} ")))
    }

    /// INT-002, CALL-022: exclude whole phrases only. "fire alarming" still reports fire.
    /// The folded text ends in a space, so the same boundary check works at the end and
    /// between adjacent devices ("fire alarm fire alarm").
    pub(super) fn without(&self, list: &[&str]) -> String {
        Self::remove(&self.0, list, &[])
    }

    /// An equipment name cannot span clauses. Keep ordinary folding for all
    /// other matches, including gas phrases, and allow hyphenated device names.
    pub(super) fn screen(words: &str) -> Self {
        let mut text = Self::new(words);
        let boundary = [
            '.', ',', ';', ':', '!', '?', '\n', '…', '—', '–', '。', '，', '！', '？',
        ];
        if words.contains(boundary) {
            let clauses = words.split(boundary).map(|part| Self::new(part).0);
            text.1 = Some(clauses.collect::<Vec<_>>().join("|"));
        }
        text
    }

    /// The message with a "|" between its clauses, for a [`Folded::screen`] text.
    pub(super) fn clauses(&self) -> &str {
        self.1.as_ref().unwrap_or(&self.0)
    }

    pub(super) fn without_equipment(&self, other: &[&str]) -> String {
        Self::remove(self.clauses(), NOT_SMOKE, other)
    }

    /// Check both lists against the original words. Removing one phrase first
    /// could join unrelated words into another exclusion and hide a real hazard.
    fn remove(text: &str, list: &[&str], other: &[&str]) -> String {
        let mut rest = text.trim_start();
        let mut kept = String::with_capacity(rest.len());
        while let Some((word, tail)) = rest.split_once(' ') {
            if let Some(after) = list
                .iter()
                .chain(other)
                .find_map(|p| rest.strip_prefix(*p)?.strip_prefix(' '))
            {
                rest = after;
            } else {
                kept.push_str(word);
                kept.push(' ');
                rest = tail;
            }
        }
        kept
    }
}
