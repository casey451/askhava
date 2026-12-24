//! Reads her answers in the emergency flow: how soon, emergency or regular, and the beep. SAFE is
//! `safe_reply`'s (D-7635).
//! Requirements: INT-006, INT-015, INT-030, INT-037.
//!
//! The tests for an unclear, questioned or negated answer are `reply_words`' (D-7406).

use super::{Folded, GOING_OFF};
use crate::reply_words;

/// An answer to "How soon do you need this?" (INT-030, D-208, D-292).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    /// 1) Today, it's urgent: the urgent flag, then the emergency-or-regular choice (INT-006).
    Today,
    /// 2) In the next few days.
    FewDays,
    /// INT-030, D-5400: timing is uncertain; handled like answer 2.
    NotSure,
    /// 3) No rush.
    NoRush,
    /// 4) By a certain day: the day is asked next; otherwise handled as answer 2.
    ByDay,
}

impl Urgency {
    /// The stored option code (`intake.intake_answer.choice`, CARD-007).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::FewDays => "few_days",
            Self::NotSure => "not_sure",
            Self::NoRush => "no_rush",
            Self::ByDay => "by_day",
        }
    }
}

/// Negated answers removed before "How soon?" is read, so "not urgent" is not "Today" (D-982);
/// the choice reads its negations with [`reply_words::emergency_negated`] instead (D-7406).
const NEGATED: &[&str] = &[
    "not urgent",
    "not that urgent",
    "not too urgent",
    "not really urgent",
    "isnt urgent",
    "not today",
    "not an emergency",
    "not emergency",
    "no emergency",
    "isnt an emergency",
    "no urgente",
    "no es urgente",
    "hoy no",
    "no hoy",
    "no es emergencia",
    "no es una emergencia",
    "nothing urgent",
    "nada urgente",
    "doesnt need to be today",
    "doesnt have to be today",
    "dont need it today",
    "no tiene que ser hoy",
    "no necesita ser hoy",
];
/// The words of answer 1, each also the start of a longer one ("urgently").
const TODAY_WORDS: &[&str] = &["today", "urgent", "hoy", "urgente"];
/// Complete weekday and month names, plus the abbreviations people type (INT-030, D-292, D-982).
/// Whole-word match only: "maybe" is not May (L-1663).
const DAY_NAMES: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "mon",
    "tue",
    "tues",
    "wed",
    "weds",
    "thu",
    "thur",
    "thurs",
    "fri",
    "sat",
    "sun",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
    "lunes",
    "martes",
    "miercoles",
    "jueves",
    "viernes",
    "sabado",
    "domingo",
    "febrero",
    "marzo",
    "mayo",
    "junio",
    "julio",
    "septiembre",
    "octubre",
    "noviembre",
];
/// Relative dates named after "by", "para" or "antes" (INT-030, D-982).
const RELATIVE_DAYS: &[&str] = &["tomorrow", "next", "end", "manana"];

/// The reply folded with its negated answers removed, and its first word (an option number counts
/// only as the first word, so "by 12/1" is not answer 1). An answer 1 word goes where a negation
/// stands on it in its own clause ("not very urgent", D-7632), and the [`NEGATED`] phrases go too.
fn answer_text(words: &str) -> (Folded, String) {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let negated = |i: usize| {
        TODAY_WORDS.iter().any(|w| all[i].starts_with(w)) && reply_words::urgent_negated(&all, i)
    };
    // A letter takes its place, so "not today, sure" never becomes "not sure".
    let said: Vec<&str> = (0..all.len())
        .map(|i| if negated(i) { "x" } else { all[i] })
        .collect();
    // The urgency options match stems, so their negations must too ("not urgently").
    let answer = NEGATED
        .iter()
        .fold(Folded::new(&said.join(" ")).0, |text, p| {
            text.replace(&format!(" {p}"), " ")
        });
    let text = Folded::new(&answer);
    let first = text.words().next().unwrap_or_default().to_owned();
    (text, first)
}

/// Whether a reply names a day to be done by: "by" then a number, day or month (D-292, D-982).
/// Named days match complete names or explicit abbreviations; relative dates are separate (L-1663).
fn names_a_day(text: &Folded) -> bool {
    let all: Vec<&str> = text.words().collect();
    all.windows(2).any(|pair| {
        matches!(pair[0], "by" | "para" | "antes")
            && (pair[1].starts_with(|c: char| c.is_ascii_digit())
                || DAY_NAMES.contains(&pair[1])
                || RELATIVE_DAYS.contains(&pair[1]))
    })
}

/// The "How soon?" answer in a reply: its number as the first word, a "by <day>", or the option's
/// own words, a negated option ("not urgent", "not today") never counting; `None` otherwise
/// (INT-030, D-982). Other word answers are T040's.
#[must_use]
pub fn urgency(words: &str) -> Option<Urgency> {
    let (text, first) = answer_text(words);
    let pick = |n: &str, words: &[&str]| first == n || text.any_phrase(words);
    if pick("4", &["certain day", "by a day", "un dia"]) || names_a_day(&text) {
        Some(Urgency::ByDay)
    } else if pick("1", TODAY_WORDS) {
        Some(Urgency::Today)
    } else if pick("2", &["next few days", "few days", "unos dias"]) {
        Some(Urgency::FewDays)
    } else if pick("3", &["no rush", "sin prisa"]) {
        Some(Urgency::NoRush)
    } else if text
        .words()
        .zip(text.words().skip(1))
        .any(|pair| matches!(pair, ("not", "sure") | ("no", "se")))
        || reply_words::unsure(&text.words().collect::<Vec<_>>())
    {
        Some(Urgency::NotSure)
    } else {
        None
    }
}

/// The emergency-or-regular choice (INT-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Cards go at once, at night to after-hours businesses (INT-029, D-054).
    Emergency,
    /// The job runs as a regular one.
    Regular,
}

impl Choice {
    /// The stored option code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Emergency => "emergency",
            Self::Regular => "regular",
        }
    }
}

/// The words of answer 2 to the INT-006 choice.
const REGULAR_WORDS: &[&str] = &["regular", "normal"];

/// The choice in a reply to the INT-006 text (INT-006, INT-015, D-982, D-7406): 1 or "emergency",
/// 2 or "regular" or "normal", a number counting only as the first word. A negated answer word
/// ("not an emergency", "this isn't normal", "no es normal") never counts, in either order
/// ("emergency, not regular" is an emergency). A not-sure reply, one that still names both, or a
/// questioned or hedged "regular" is `None`, so the choice is asked again (INT-015); a questioned
/// or hedged emergency stays an emergency, since a second miss is stored as regular (L-3402).
#[must_use]
pub fn choice(words: &str) -> Option<Choice> {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    match reply_words::bare(&all).first() {
        Some(&"1") => return Some(Choice::Emergency),
        Some(&"2") => return Some(Choice::Regular),
        _ if reply_words::unsure(&all) => return None,
        _ => {}
    }
    let regular = REGULAR_WORDS.iter().any(|w| reply_words::plain(&all, w));
    let emergency = all
        .iter()
        .enumerate()
        .any(|(i, word)| word.starts_with("emergenc") && !reply_words::emergency_negated(&all, i));
    match (regular, emergency) {
        (true, false) if reply_words::asks(words, &all) || reply_words::hedged(&all) => None,
        (true, false) => Some(Choice::Regular),
        (false, true) => Some(Choice::Emergency),
        _ => None,
    }
}

/// The answer-2 phrases of the INT-037 question beyond [`GOING_OFF`], the 911 list's own
/// going-off words, which all count too (D-7406).
const BEEP_TWO: &[&str] = &[
    "keeps going",
    "keep going",
    "keeps beeping",
    "keeps ringing",
    "keeps sounding",
    "doesnt stop",
    "wont quit",
    "nonstop",
    "non stop",
    "continuous",
    "constant",
    "over and over",
    "no para",
    "sin parar",
    "no deja",
];
/// The first words that are answer 2 by themselves.
const BEEP_TWO_FIRST: &[&str] = &["2", "two", "dos"];

#[cfg(test)]
/// Every answer-2 phrase list, so a test can check that each phrase reads as answer 2 (D-7406).
pub(crate) const BEEP_TWO_LISTS: &[&[&str]] = &[GOING_OFF, BEEP_TWO];

/// Whether a reply to the INT-037 question says an alarm that keeps going off (answer 2): 2, two
/// or dos as the first word, or any [`GOING_OFF`] or [`BEEP_TWO`] phrase with no negation on it
/// ("it won't stop", "keeps beeping", "sigue sonando"); any other answer is a chirp and the job
/// continues as regular (INT-037, D-361, D-7406). The word "alarm" alone is not answer 2, and a
/// negated phrase ("it's not going off") never is.
#[must_use]
pub fn beep_is_alarm(words: &str) -> bool {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let first = reply_words::bare(&all).first().copied().unwrap_or_default();
    BEEP_TWO_FIRST.contains(&first)
        || [GOING_OFF, BEEP_TWO]
            .iter()
            .flat_map(|list| list.iter())
            .any(|p| reply_words::plain(&all, p))
}
