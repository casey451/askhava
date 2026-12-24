//! The word lists and tests every reader of a homeowner's short answer shares.
//! Requirements: INT-006, INT-015, INT-025, INT-030, INT-037, INT-039.
//! Decisions: D-982, D-2638, D-2836, D-7406, D-7635.
//!
//! A short safety answer (the SAFE reply, the emergency-or-regular choice, the INT-037 beep
//! answer, a question-bank Yes or No) is read from folded words: lower case, accents folded,
//! apostrophes dropped. Every such reader takes its negation words, its not-sure phrases, its
//! hedges and its question test from here, so "not safe", "no I'm not", "I think so?" and "not
//! sure" read the same way everywhere: as not the safe or affirmative answer. How far back a
//! negation reaches is each reader's own rule (D-982, D-2836, D-7406). The SAFE reply shares only the
//! fold and the question test: `emergency/safe_reply.rs` lists the words it accepts, so any
//! negation, not-sure phrase or hedge already keeps the hold (D-7635).

use crate::rules::fold;

/// The folded words that negate a later answer word in every reader ("don't" folds to "dont").
/// "no" is not here: a bare "no" can also be the answer itself ("No, it isn't sparking"), so each
/// reader says where a "no" negates ([`negation`] counts it as one).
pub(crate) const NEGATIONS: &[&str] = &[
    "not", "isnt", "arent", "wasnt", "werent", "never", "dont", "doesnt", "didnt", "cant",
    "cannot", "wont", "aint", "hasnt", "havent", "nor", "without", "nobody", "none", "nunca",
    "tampoco", "sin", "ni", "nadie", "ningun", "ninguna", "ninguno",
];

/// Phrases that say she does not know, as whole folded words (INT-015, D-7406). "no se" is
/// separate: it also starts ordinary Spanish sentences ("no se puede cerrar").
const UNSURE: &[&str] = &[
    "not sure",
    "dont know",
    "dunno",
    "idk",
    "no idea",
    "unsure",
    "no clue",
    "no lo se",
    "no se si",
    "ni idea",
    "no estoy seguro",
    "no estoy segura",
    "no estamos seguros",
    "no estamos seguras",
    "quien sabe",
];

/// "No sé" counts as not sure only nearly alone (at most this many words), since "no se" also
/// starts ordinary Spanish sentences.
const NO_SE_MAX_WORDS: usize = 3;

/// Hedges: an answer said with one is not a sure answer ("I think we're safe", D-7406).
const HEDGES: &[&str] = &[
    "i think",
    "think so",
    "i guess",
    "i hope",
    "hopefully",
    "maybe",
    "probably",
    "kind of",
    "kinda",
    "sort of",
    "creo",
    "tal vez",
    "quizas",
    "quiza",
    "a lo mejor",
    "puede ser",
    "supongo",
];

/// First words that make a reply a question ("is it safe to go back in", D-982).
const QUESTION_STARTS: &[&str] = &[
    "is", "are", "am", "can", "should", "could", "when", "how", "what", "do", "does", "will",
    "puedo", "podemos", "cuando", "es",
];

/// Words that may sit between a negation and the answer word it negates ("not AN emergency",
/// "isnt REALLY normal", "no ESTA sonando", "no ES UNA emergencia", D-7406).
const LINKS: &[&str] = &[
    "a", "an", "the", "is", "really", "just", "that", "so", "very", "es", "esta", "una", "un",
    "el", "la", "muy", "tan",
];
/// How many [`LINKS`] words may sit between a negation and its answer word.
const LINK_REACH: usize = 2;

/// The word that stands between two clauses in [`fold_words`]: never a link, so a negation in
/// one clause never reaches the next ("No, it's going off").
pub(crate) const CLAUSE: &str = ",";
/// The marks that end a clause.
const CLAUSE_MARKS: &[char] = &[',', '.', ';', ':', '!', '?', '\u{a1}', '\u{bf}', '\n'];

/// The reply's folded words ([`fold`]), with [`CLAUSE`] between its clauses.
pub(crate) fn fold_words(raw: &str) -> Vec<String> {
    let mut words = Vec::new();
    for piece in raw.split(CLAUSE_MARKS).map(fold).filter(|p| !p.is_empty()) {
        if !words.is_empty() {
            words.push(CLAUSE.to_owned());
        }
        words.extend(piece.split(' ').map(str::to_owned));
    }
    words
}

/// The answer words of [`fold_words`] without its clause marks.
pub(crate) fn bare<'a>(words: &'a [&'a str]) -> Vec<&'a str> {
    words.iter().copied().filter(|w| *w != CLAUSE).collect()
}

/// Whether a folded word is a negation: one of [`NEGATIONS`] or a bare "no".
pub(crate) fn negation(word: &str) -> bool {
    word == "no" || NEGATIONS.contains(&word)
}

/// Whether the folded words hold `phrase` (folded, space-separated) as whole words, at any start.
pub(crate) fn starts_of<'a>(words: &'a [&str], phrase: &str) -> impl Iterator<Item = usize> + 'a {
    let parts: Vec<String> = phrase.split(' ').map(str::to_owned).collect();
    (0..words.len()).filter(move |&i| {
        words.len() - i >= parts.len() && parts.iter().zip(&words[i..]).all(|(p, w)| p == w)
    })
}

/// Whether the folded words hold any phrase of `list` as whole words.
pub(crate) fn holds(words: &[&str], list: &[&str]) -> bool {
    list.iter().any(|p| starts_of(words, p).next().is_some())
}

/// Whether the answer word at `at` is negated: a negation word right before it, or with at most
/// [`LINK_REACH`] [`LINKS`] words between ("not an emergency", "no esta sonando"); "no, it keeps
/// going off" is not, since "it keeps" is not all links.
pub(crate) fn negated_at(words: &[&str], at: usize) -> bool {
    negated_with(words, at, &[])
}

/// Keep the same link limit and clause boundary for reader-specific adverbs.
fn negated_with(words: &[&str], at: usize, adverbs: &[&str]) -> bool {
    let mut i = at;
    for _ in 0..=LINK_REACH {
        let Some(before) = i.checked_sub(1) else {
            return false;
        };
        if negation(words[before]) {
            return true;
        }
        if !LINKS.contains(&words[before]) && !adverbs.contains(&words[before]) {
            return false;
        }
        i = before;
    }
    false
}

/// INT-006, L-1666: treat "real emergency" and equivalent direct modifiers
/// as one answer. Apply the usual clause and link limits to its first word,
/// without widening negation for the alarm or other short-answer readers.
pub(crate) fn emergency_negated(words: &[&str], at: usize) -> bool {
    let start = match at.checked_sub(1) {
        Some(i) if matches!(words[i], "real" | "actual" | "genuine" | "verdadera") => i,
        _ => at,
    };
    negated_with(words, start, &["actually"])
}

/// INT-030, D-7632: whether the "today" or "urgent" word at `at` is negated ("not super urgent", "no
/// es tan urgente"), with the usual clause and link limits. "Not just urgent" says more than urgent.
pub(crate) fn urgent_negated(words: &[&str], at: usize) -> bool {
    let more = at > 0 && words[at - 1] == "just";
    !more
        && negated_with(
            words,
            at,
            &["super", "too", "all", "particularly", "terribly"],
        )
}

/// INT-012, D-7602: whether the trade word at `at` is refused ("not plumbing", "it's not actually a
/// plumbing thing", "no es de plomeria"), with the usual clause and link limits.
pub(crate) fn trade_negated(words: &[&str], at: usize) -> bool {
    negated_with(words, at, &["actually", "about", "de", "del", "realmente"])
}

/// Whether `phrase` appears in the folded words with no negation on it ([`negated_at`]); a
/// phrase that is itself negative ("wont stop", "no para") is never negated again.
pub(crate) fn plain(words: &[&str], phrase: &str) -> bool {
    let negative = phrase.split(' ').next().is_some_and(negation);
    starts_of(words, phrase).any(|i| negative || !negated_at(words, i))
}

/// The verbs that make a short "no se" "it can't be done", never "I don't know" (L-1749, D-7632).
const CAN_ES: &[&str] = &["puede", "pueden", "pudo", "podia"];

/// Whether the folded words say she does not know ([`UNSURE`], or "no se" nearly alone and not
/// before one of [`CAN_ES`]).
pub(crate) fn unsure(words: &[&str]) -> bool {
    let short = bare(words).len() <= NO_SE_MAX_WORDS;
    let alone = |at: usize| words.get(at + 2).is_none_or(|w| !CAN_ES.contains(w));
    holds(words, UNSURE) || (short && starts_of(words, "no se").any(alone))
}

/// Whether the folded words hedge ([`HEDGES`]).
pub(crate) fn hedged(words: &[&str]) -> bool {
    holds(words, HEDGES)
}

/// Whether the raw reply holds a question mark, "?" or "¿".
pub(crate) fn question_mark(raw: &str) -> bool {
    raw.contains(['?', '\u{bf}'])
}

/// Whether the raw reply asks a question: a [`question_mark`], or a question first word ("is it
/// safe to go back in", D-982).
pub(crate) fn asks(raw: &str, words: &[&str]) -> bool {
    let first = words.iter().find(|w| **w != CLAUSE);
    question_mark(raw) || first.is_some_and(|w| QUESTION_STARTS.contains(w))
}
