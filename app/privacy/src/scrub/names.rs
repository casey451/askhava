//! Cuts names: the ones a text states or signs, the vault's, and those stated earlier.
//!
//! No word of [`NEVER_A_NAME`] is ever cut, so an opt-out after a name is still heard.
//! Requirements: AI-002, AI-003, AI-020, CON-010.

use std::collections::HashSet;

use secrecy::ExposeSecret;

use super::ages::age_lead;
use super::streets::{is_wordish, titled};
use super::words::{
    AGE_UNITS, AGE_WORDS, COMMA_SIGN_OFFS, GREETINGS, LOOSE_TRIGGERS, NEVER_A_NAME, NUMBER_WORDS,
    READ_WORDS, SIGN_OFFS, TRIGGERS,
};
use super::{CommonWords, Known, NameMemory, Token, fold, key_of, normalize, on};

/// Names after the AI-002 phrases (up to two words, the first not a common word, D-146), after
/// a sign-off at the message's end and before "here" at a sentence's start (AI-020, D-2622); a
/// [`NEVER_A_NAME`] word is never taken, but a first one does not stop the second ("This is Do
/// Nguyen" still cuts "Nguyen", D-3277). A first word on [`AGE_WORDS`] or [`AGE_LEADS`] is kept
/// and the next judged as usual; a second word stays per [`second_kept`] (INT-038, D-6062, D-6102).
/// Returns every word removed, lower-cased.
pub(super) fn mark_stated(tokens: &[Token], common: &CommonWords, cut: &mut [bool]) -> Vec<String> {
    let mut names = Vec::new();
    // Marks only accumulate, so the suffix at and beyond end stays hidden for every later cue.
    let mut end = cut.len();
    for i in 0..tokens.len() {
        let after = trigger_end(tokens, i)
            .or_else(|| sign_off(tokens, i, cut, &mut end))
            .or_else(|| here_start(tokens, i, common));
        let Some(n) = after.filter(|&n| n < tokens.len()) else {
            continue;
        };
        if !is_wordish(&tokens[n].key, common) {
            continue;
        }
        let nameish = |key: &str| is_wordish(key, common) && !never_a_name(key);
        let first = fold(&tokens[n].key);
        let first_cut = nameish(&tokens[n].key) && !on(AGE_WORDS, &first) && !age_lead(&first);
        if first_cut {
            cut[n] = true;
            names.push(tokens[n].key.clone());
        }
        let ends_clause = tokens[n].text.ends_with(|c: char| !c.is_alphanumeric());
        let second = |t: &Token| nameish(&t.key) && !second_kept(tokens, n + 1, first_cut);
        if !ends_clause && tokens.get(n + 1).is_some_and(second) {
            cut[n + 1] = true;
            names.push(tokens[n + 1].key.clone());
        }
    }
    names
}

/// The index after an AI-002 phrase starting at word `i` ("call me" too, D-2622); "it is" and
/// "its" only right after a greeting (D-3317).
fn trigger_end(tokens: &[Token], i: usize) -> Option<usize> {
    let phrase_end = |phrase: &[&str]| {
        let end = i + phrase.len();
        let hit = tokens
            .get(i..end)?
            .iter()
            .zip(phrase)
            .all(|(t, w)| t.key == *w);
        hit.then_some(end)
    };
    TRIGGERS.iter().find_map(|p| phrase_end(p)).or_else(|| {
        greeted(tokens, i)
            .then(|| LOOSE_TRIGGERS.iter().find_map(|p| phrase_end(p)))
            .flatten()
    })
}

/// Whether the word before word `i` is a greeting ("Hi," "hey") (D-3317).
fn greeted(tokens: &[Token], i: usize) -> bool {
    i > 0 && GREETINGS.contains(&tokens[i - 1].key.as_str())
}

/// The index after a sign-off ("Thanks, Steve", "thank you - Ana Test", "— Steve", "Best, Steve")
/// when one or two words end the message, contact tokens already cut after them aside ("Thanks,
/// Steve Smith 928-555-0134", D-2622). "best" is a sign-off only with a comma ("best price").
/// Returns at once without a cue, so a long message scrubs in linear time (S27, D-6166).
fn sign_off(tokens: &[Token], i: usize, cut: &[bool], end: &mut usize) -> Option<usize> {
    let key = tokens[i].key.as_str();
    let cue = SIGN_OFFS.contains(&key)
        || (COMMA_SIGN_OFFS.contains(&key) && tokens[i].text.ends_with(','))
        || (key == "you" && i > 0 && tokens[i - 1].key == "thank")
        || tokens[i].text.chars().all(|c| "-—–~".contains(c));
    if !cue {
        return None;
    }
    *end = cut[..*end]
        .iter()
        .rposition(|&gone| !gone)
        .map_or(0, |last| last + 1);
    let left = end.saturating_sub(i + 1);
    (1..=2).contains(&left).then_some(i + 1)
}

/// Word `i` when one or two words starting there, at the message's or a sentence's start or
/// after a greeting, come before "here" (AI-020, D-2622): one word only after a greeting ("Hi,
/// Steve here"), two only after a greeting or when both are capitalised ("Steve Smith here"), so
/// "Mold here too" and "Water here." keep their words (D-3317).
fn here_start(tokens: &[Token], i: usize, common: &CommonWords) -> Option<usize> {
    let greet = greeted(tokens, i);
    let starts = greet || i == 0 || tokens[i - 1].text.ends_with(['.', '!', '?', ',']);
    let here = |j: usize| tokens.get(j).is_some_and(|t| t.key == "here");
    let joined = !tokens[i].text.ends_with(|c: char| !c.is_alphanumeric());
    let named = |j: usize| tokens.get(j).is_some_and(|t| titled(t, common));
    let one = greet && here(i + 1);
    let two = joined && here(i + 2) && (greet || (named(i) && named(i + 1)));
    (starts && (one || two)).then_some(i)
}

/// Whether `key` (a scrubber key or a remembered name), folded like `messaging`'s detector (lower
/// case, accents off by NFD and dropping combining marks, apostrophes dropped, other marks
/// splitting it), is made only of [`NEVER_A_NAME`] words, so "stop", "Don't" and "stop-texting"
/// are never names while "Ya-Ting" and "Ortiz-de-la-Rosa" still are (CON-010, AI-020, D-2621,
/// D-3277).
pub(super) fn never_a_name(key: &str) -> bool {
    let folded = fold(key);
    let mut parts = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .peekable();
    parts.peek().is_some() && parts.all(|part| NEVER_A_NAME.contains(&part))
}

/// Whether the second word after a trigger, word `j`, stays (INT-038, D-6087, D-6102 AR-01): one
/// on [`AGE_WORDS`] always; one on [`READ_WORDS`] when the first word was kept, or else only
/// before a digit, a number word, an [`AGE_WORDS`] word or an age unit ("I'm Ana Miles and"
/// still loses "Miles", "This is Zelda I'm 12" keeps "I'm").
fn second_kept(tokens: &[Token], j: usize, first_cut: bool) -> bool {
    let word = fold(&tokens[j].key);
    if on(AGE_WORDS, &word) {
        return true;
    }
    let cue = |t: &Token| {
        let next = fold(&t.key);
        next.starts_with(|c: char| c.is_ascii_digit())
            || on(AGE_WORDS, &next)
            || AGE_UNITS.contains(&next.as_str())
            || NUMBER_WORDS.iter().any(|&(w, _)| w == next)
    };
    on(READ_WORDS, &word) && (!first_cut || tokens.get(j + 1).is_some_and(cue))
}

/// The one-letter words the INT-038 stop reads besides those on [`AGE_WORDS`] and [`READ_WORDS`]:
/// "m" of a split "I'm" (`intake` `age.rs`, `age_school.rs`) and the digit ordinal ending "o"
/// (TD-INT-61's grammar table, TD-INT-66). Never removed as a vault or remembered name (AI-003),
/// while any other one-letter name word is (CR-VAULT V08, D-6391).
const READ_LETTERS: &[&str] = &["m o"];

/// Every word of the vault name, common words too ("Joy Early"), and of each remembered name, as
/// its [`name_parts`], but never a [`NEVER_A_NAME`] word, so a name stored before D-2621 that is
/// one is ignored (AI-003, AI-020, CON-010), nor a [`read_word`], so a child's stated age reaches
/// the INT-038 stop (AI-003, D-6087; accepted residual: such a name word stays). Any other
/// one-letter word is removed ("Q's garage", CR-VAULT V08, D-6391). A word goes when any of its
/// own parts is a name part ("Ana/Bob", "the Ortiz family" for "Ortiz-Rosa", "Jose" for "José",
/// "Steve" after "Steve's", D-7419), unless the whole word is a read word ("pick-up").
pub(super) fn mark_known(
    tokens: &[Token],
    known: &Known<'_>,
    memory: &NameMemory,
    cut: &mut [bool],
) {
    let names = known_parts(known, memory);
    if names.is_empty() {
        return;
    }
    for (i, t) in tokens.iter().enumerate() {
        let bare = t.key.strip_suffix("'s").unwrap_or(&t.key);
        if !read_word(&fold(bare))
            && !pickup_tail(tokens, i)
            && name_parts(&t.key).iter().any(|p| names.contains(p))
        {
            cut[i] = true;
        }
    }
}

/// The [`name_parts`] of the vault name's words and of every remembered name, without a part of
/// a [`never_a_name`] or [`read_word`] word, nor a part that is itself one (AI-003, D-7419).
fn known_parts(known: &Known<'_>, memory: &NameMemory) -> HashSet<String> {
    let vault = known.vault_name.map(|n| normalize(n.expose_secret()));
    let vault_words = vault.iter().flat_map(|n| n.split_whitespace().map(key_of));
    let remembered = memory.names.iter().map(|n| n.expose_secret().to_owned());
    vault_words
        .chain(remembered)
        .filter(|name| !never_a_name(name) && !read_word(&fold(name)))
        .flat_map(|name| name_parts(&name))
        .filter(|part| !never_a_name(part) && !read_word(part))
        .collect()
}

/// The one canonical form a vault, remembered or typed name word is compared in (AI-003, AI-020,
/// D-7419): split at every mark that is not a letter, digit or apostrophe, each part without a
/// possessive `'s` and [`fold`]ed, so "José", "JOSE'S" and "Jose" all give "jose" and
/// "Ana/Ortiz-Rosa" gives "ana", "ortiz" and "rosa".
pub(crate) fn name_parts(key: &str) -> Vec<String> {
    key.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|part| fold(part.strip_suffix("'s").unwrap_or(part)))
        .filter(|part| !part.is_empty())
        .collect()
}

/// Whether the folded `word` is one the INT-038 stop reads: on [`READ_LETTERS`], [`AGE_WORDS`] or
/// [`READ_WORDS`] (AI-003, D-6087).
fn read_word(word: &str) -> bool {
    on(READ_LETTERS, word) || on(AGE_WORDS, word) || on(READ_WORDS, word)
}

/// AI-003, INT-038, L-1611: keep the second word of "pick up" just as we keep
/// "pick-up". Do not exempt a name "Up" elsewhere. "Off" is already NEVER_A_NAME.
fn pickup_tail(tokens: &[Token], i: usize) -> bool {
    i >= 2
        && !tokens[i - 2].brk
        && [
            "school",
            "elementary",
            "high",
            "hs",
            "grade",
            "kindergarten",
        ]
        .iter()
        .any(|word| tokens[i - 2].text.eq_ignore_ascii_case(word))
        && tokens[i].key == "up"
        && !tokens[i - 1].brk
        && tokens[i - 1].text.eq_ignore_ascii_case("pick")
}
