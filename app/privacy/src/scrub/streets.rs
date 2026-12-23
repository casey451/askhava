//! Cuts street numbers with their street names, and a house number with no street word.
//!
//! Requirements: AI-002, AI-020.

use super::ages::{house_edge, joins, stops};
use super::words::{
    ADDRESS_CUES, HOUSE_CUES, MEASURES, PLACE_VERBS, PLACE_WORDS, REPLY_WORDS, STREET_PREFIXES,
    STREET_SUFFIXES,
};
use super::{CommonWords, Token};

pub(super) fn is_wordish(key: &str, common: &CommonWords) -> bool {
    !key.is_empty()
        && !common.has(key)
        && key.chars().all(|c| c.is_alphabetic() || "-'".contains(c))
}

pub(super) fn is_house_number(key: &str) -> bool {
    let digits = key.chars().take_while(char::is_ascii_digit).count();
    (1..=6).contains(&digits) && key.len() <= digits + 1
}

/// A street suffix with up to three name words before it and a house number before those, and
/// "calle", "avenida" or "camino" with the words and number after it (AI-002). Neither scan
/// crosses a sentence end or takes a guarded age word ([`joins`]); the prefix's own sentence end
/// is crossed ("calle\nPalo Verde 1234") (INT-038, D-6090).
pub(super) fn mark_streets(
    tokens: &[Token],
    common: &CommonWords,
    guard: &[bool],
    cut: &mut [bool],
) {
    for (s, t) in tokens.iter().enumerate() {
        if STREET_SUFFIXES.contains(&t.key.as_str()) {
            let named = (s.saturating_sub(3)..s)
                .rev()
                .take_while(|&j| {
                    let key = &tokens[j].key;
                    (is_wordish(key, common) || ordinal(key)) && joins(tokens, guard, j, false)
                })
                .last();
            let Some(first) = named else { continue };
            cut[first..=s].fill(true);
            if first > 0
                && is_house_number(&tokens[first - 1].key)
                && house_edge(tokens, guard, first - 1)
            {
                cut[first - 1] = true;
            }
        }
        if STREET_PREFIXES.contains(&t.key.as_str()) {
            for j in prefix_span(tokens, guard, s) {
                let k = tokens[j].key.as_str();
                cut[j] |= is_wordish(k, common) || is_house_number(k);
            }
        }
    }
}

/// The words a "calle", "avenida" or "camino" at `s` reaches: up to four, never across a sentence
/// end or a guarded token, nor across a line break unless the words wrapped that way end in a
/// house number ("calle Test\nNorte 1234", AI-002, D-6090, D-6166).
fn prefix_span(tokens: &[Token], guard: &[bool], s: usize) -> std::ops::Range<usize> {
    let reach = s + 1..tokens.len().min(s + 5);
    let strict = reach
        .clone()
        .take_while(|&j| joins(tokens, guard, j - 1, j - 1 == s))
        .count();
    let wrapped: Vec<usize> = reach
        .take_while(|&j| !guard[j - 1] && !guard[j] && (j - 1 == s || !stops(tokens, j - 1)))
        .collect();
    let house = wrapped
        .iter()
        .rposition(|&j| is_house_number(&tokens[j].key))
        .map_or(0, |p| p + 1);
    s + 1..s + 1 + strict.max(house)
}

/// A house number of 3 to 6 digits followed by one or two capitalised names and no suffix
/// ("I'm at 2150 Mesquite"; in all-caps text, all-caps names, "2150 MESQUITE"), or, after a
/// house cue, by one or two uncommon words in any case that are not measures ("i live at 2150
/// mesquite", "vivo en 3301 palo verde") (AI-002, AI-020, PRIV-005; D-2622, D-3314, D-4327);
/// never across a sentence end or onto a guarded age word ("gate code 4821. I'm 12", D-6090).
pub(super) fn mark_bare_houses(
    tokens: &[Token],
    common: &CommonWords,
    guard: &[bool],
    cut: &mut [bool],
) {
    let loud = shouting(tokens);
    for (i, t) in tokens.iter().enumerate() {
        let digits = t.key.chars().take_while(char::is_ascii_digit).count();
        if digits < 3 || !is_house_number(&t.key) {
            continue;
        }
        let cued = house_cued(tokens, i);
        let address = i > 0 && ADDRESS_CUES.contains(&tokens[i - 1].key.as_str());
        let street_word = |j: &usize| {
            let token = &tokens[*j];
            let plain = cued && is_wordish(&token.key, common);
            let named = titled(token, common)
                || caps_name(token, common, loud[*j])
                || (plain && !MEASURES.contains(&token.key.as_str()));
            let edge = address && *j == i + 1 && house_edge(tokens, guard, i);
            named && (edge || joins(tokens, guard, *j - 1, false))
        };
        let names = (i + 1..tokens.len().min(i + 3))
            .take_while(street_word)
            .count();
        if names > 0 {
            cut[i..=i + names].fill(true);
        }
    }
}

/// Whether the token before the number at `i` is a house cue, "en" or "el" only after "vivo" or
/// "estoy" within the two tokens before it ("instalado en 2015" is no cue) (AI-002, D-4327).
fn house_cued(tokens: &[Token], i: usize) -> bool {
    let Some(before) = i.checked_sub(1).map(|b| tokens[b].key.as_str()) else {
        return false;
    };
    HOUSE_CUES.contains(&before)
        || (PLACE_WORDS.contains(&before)
            && tokens[i.saturating_sub(3)..i - 1]
                .iter()
                .any(|t| PLACE_VERBS.contains(&t.key.as_str())))
}

/// For each token, whether its sentence or the whole message is all-caps text: at least 8
/// letters, at least three quarters of them capitals (AI-002, D-4327).
fn shouting(tokens: &[Token]) -> Vec<bool> {
    let whole = loud(tokens);
    let mut out = Vec::with_capacity(tokens.len());
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        if t.text.ends_with(['.', '!', '?']) || i + 1 == tokens.len() {
            out.resize(i + 1, whole || loud(&tokens[start..=i]));
            start = i + 1;
        }
    }
    out
}

fn loud(tokens: &[Token]) -> bool {
    let letters = tokens
        .iter()
        .flat_map(|t| t.text.chars())
        .filter(|c| c.is_alphabetic());
    let (all, caps) = letters.fold((0, 0), |(a, c), ch| {
        (a + 1, c + usize::from(ch.is_uppercase()))
    });
    all >= 8 && caps * 4 >= all * 3
}

/// In all-caps text, an all-capitals word counts as a name exactly as [`titled`] counts one in
/// ordinary text: uncommon, letters (with `-` or `'`), not a measure, and never a texting reply or
/// command word ("2150 MESQUITE"; "CLOSE 1042 YES" stays) (AI-002, AI-020, D-4327).
fn caps_name(t: &Token, common: &CommonWords, loud: bool) -> bool {
    let key = t.key.as_str();
    loud && t.text.chars().any(char::is_uppercase)
        && !t.text.chars().any(char::is_lowercase)
        && is_wordish(key, common)
        && !MEASURES.contains(&key)
        && !REPLY_WORDS.contains(&key)
}

/// A capitalised, not all-capitals, uncommon word ("Mesquite", not "YES" or "The").
pub(super) fn titled(t: &Token, common: &CommonWords) -> bool {
    let mut chars = t
        .text
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .chars();
    chars.next().is_some_and(char::is_uppercase)
        && chars.any(char::is_lowercase)
        && is_wordish(&t.key, common)
}

fn ordinal(key: &str) -> bool {
    let digits = key.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && ["st", "nd", "rd", "th"].contains(&&key[digits..])
}
