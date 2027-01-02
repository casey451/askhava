//! Matches a message against the 911 list, before anything else reads it.
//!
//! The list: a gas smell, a carbon monoxide alarm, smoke or fire, a sparking or burning outlet or
//! cord, a downed power line, and a person or pet hurt or trapped. Floods, heat and sickness are
//! not on it. An alarm that only beeps gets a question instead.
//! The AI never stands in for this match. Street names are taken out first, so "Smoketree Ave" is
//! not smoke.
//! Requirements: CALL-019, CALL-022, INT-002, INT-003, INT-004, INT-025, INT-026, INT-030, INT-037.

mod answers;
mod folded;
mod person_hurt;
mod safe_reply;
mod safety_call;
mod word_lists;

#[cfg(test)]
pub(crate) use answers::BEEP_TWO_LISTS;
pub use answers::{Choice, Urgency, beep_is_alarm, choice, urgency};
use folded::Folded;
#[cfg(test)]
pub(crate) use person_hurt::words::ALL as PERSON_WORD_LISTS;
pub(crate) use safe_reply::is_bare_yes;
pub use safe_reply::is_safe_reply;
pub use safety_call::{SAFETY_CALL_KIND, SafetyCallAsk, enqueue_safety_call, safety_call_trigger};
#[cfg(test)]
pub(crate) use word_lists::WORD_LISTS;
use word_lists::*;
pub(crate) use word_lists::{NOT_POWER_LINE, STREET_SUFFIXES};

use crate::rules::{HURT_TEMPLATE, SAFETY_TEMPLATE};

/// One entry of the 911 list (INT-002); [`Hazard::code`] is stored in `intake.emergency_event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hazard {
    /// A gas or propane smell, leak or hiss.
    Gas,
    /// A CO (or any) alarm or detector going off.
    CoAlarm,
    /// Smoke, fire or flames.
    SmokeFire,
    /// A sparking, smoking or burning outlet, plug, cord, switch, breaker or panel.
    Electrical,
    /// A downed or sparking power line.
    PowerLine,
    /// A person or a pet hurt, or trapped and unable to get out.
    PersonHurt,
}

impl Hazard {
    /// Every entry.
    pub const ALL: [Self; 6] = [
        Self::Gas,
        Self::CoAlarm,
        Self::SmokeFire,
        Self::Electrical,
        Self::PowerLine,
        Self::PersonHurt,
    ];

    /// The stored code of the entry (`intake.emergency_event.matched`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::CoAlarm => "co_alarm",
            Self::SmokeFire => "smoke_fire",
            Self::Electrical => "electrical",
            Self::PowerLine => "power_line",
            Self::PersonHurt => "person_hurt",
        }
    }

    /// The entry stored as `code`, `None` for another event such as `beep_question`.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    /// The template of the 911 text this entry gets (INT-004): "get everyone out" is wrong
    /// for someone who may not be safe to move, so a person hurt or trapped has a text of its own.
    #[must_use]
    pub fn template(self) -> &'static str {
        match self {
            Self::PersonHurt => HURT_TEMPLATE,
            Self::Gas | Self::CoAlarm | Self::SmokeFire | Self::Electrical | Self::PowerLine => {
                SAFETY_TEMPLATE
            }
        }
    }
}

/// What [`check`] found in one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// A 911-list match: the INT-004 text goes and cards wait for SAFE (INT-004, INT-005).
    Match(Hazard),
    /// A smoke or CO alarm said only to beep: ask the INT-037 question.
    BeepQuestion,
    /// Nothing on the list.
    Clear,
}

/// The 911-list check of one message (INT-002, INT-037): `address_answer`
/// is true for the answer to the name-and-address question, which is never checked.
#[must_use]
pub fn check(words: &str, address_answer: bool) -> Check {
    if address_answer {
        return Check::Clear;
    }
    let text = Folded::screen(&strip_addresses(words));
    if let Some(hazard) = hazard(&text) {
        return Check::Match(hazard);
    }
    if names_person_hurt(words) {
        return Check::Match(Hazard::PersonHurt);
    }
    let beeps = text.any_stem(BEEP_WORDS) && home_alarms(&text).any_stem(ALARM_WORDS);
    if beeps && !text.any_stem(CHIRP_WORDS) && !text.any_whole_phrase(BATTERY_CLUES) {
        Check::BeepQuestion
    } else {
        Check::Clear
    }
}

/// Whether the message says a person or a pet is hurt or trapped now (INT-002), the entry
/// [`check`] reports last. It reads the words with their street addresses: "the tree fell on my leg
/// elm st" would lose "my leg" with the street, and no street name matches by itself.
pub(crate) fn names_person_hurt(words: &str) -> bool {
    person_hurt::person_hurt(&Folded::screen(words))
}

/// One 911-list entry's test: true when the folded message names that entry (INT-002).
type HazardTest = fn(&Folded) -> bool;

/// The 911-list entries in the order [`hazard`] reports them, each with its own test (INT-002).
/// Every test reads the whole message, so [`safety_call_trigger`] can ask for each entry
/// whatever comes first (CALL-022). [`names_person_hurt`] is not among them, so a person hurt
/// never starts the voice call and never makes a street name a hazard.
const HAZARD_TESTS: [(Hazard, HazardTest); 5] = [
    (Hazard::PowerLine, power_line),
    (Hazard::Gas, gas),
    (Hazard::Electrical, electrical),
    (Hazard::CoAlarm, alarm_going_off),
    (Hazard::SmokeFire, smoke_fire),
];

/// The first 911-list entry the folded message names (INT-002): the stored code of the
/// match.
fn hazard(text: &Folded) -> Option<Hazard> {
    hazards(text).next()
}

/// Every 911-list entry the folded message names, in [`HAZARD_TESTS`] order (INT-002).
fn hazards(text: &Folded) -> impl Iterator<Item = Hazard> + '_ {
    HAZARD_TESTS
        .iter()
        .filter(move |(_, test)| test(text))
        .map(|(entry, _)| *entry)
}

/// A downed or sparking power line, not one of the [`NOT_POWER_LINE`] phrases (INT-002).
fn power_line(text: &Folded) -> bool {
    Folded::new(&text.without(NOT_POWER_LINE)).any_phrase(POWER_LINE)
}

/// A gas word with a sign anywhere in the message, or a gas phrase (INT-002).
fn gas(text: &Folded) -> bool {
    (text.any_word(GAS_WORDS) && text.any_stem(GAS_SIGNS))
        || text.any_phrase(GAS_PHRASES)
        || text.any_whole_phrase(GAS_PHRASES_WHOLE)
}

/// INT-002: spark plugs, smoke equipment names, stove burners and the verb "tomar" alone do not
/// signal electrical damage.
fn electrical(text: &Folded) -> bool {
    let wiring = Folded::new(&text.without_equipment(NOT_ELECTRIC));
    let wiring = Folded::new(&wiring.without(BURNERS_ES));
    let damaged = wiring.any_word(BURNING) || wiring.smoke_or(ELECTRIC_STEMS);
    // "No smoking outlet", typed without its stop, may answer "No" and then report.
    let smoking = |p: &&str| text.any_phrase(&[&format!("no smoking {p}")]);
    let words: Vec<&str> = wiring.words().collect();
    let part = |i: usize| {
        ELECTRIC_PARTS.iter().any(|s| words[i].starts_with(s)) && !names_no_outlet(&words, i)
    };
    (damaged && (0..words.len()).any(part)) || ELECTRIC_PARTS.iter().any(smoking)
}

/// Whether the "toma" word at `i` is the verb "tomar" or "tomate", not an outlet, misspelled ones
/// included (INT-002).
fn names_no_outlet(words: &[&str], i: usize) -> bool {
    let word = words[i];
    let after = words[i + 1..].iter().find(|w| **w != "de");
    let current = CURRENT_STEMS
        .iter()
        .any(|s| word.contains(s) || after.is_some_and(|w| w.starts_with(s)));
    let noun = !word.starts_with("tomat") && i > 0 && ARTICLES_ES.contains(&words[i - 1]);
    let verb = NOT_OUTLET.contains(&word) || NOT_OUTLET_STEMS.iter().any(|s| word.starts_with(s));
    verb && !current && !noun
}

/// The message without its car, burglar and security alarms and alarm clocks ([`NOT_HOME_ALARM`]),
/// whole when it names carbon monoxide (INT-002, INT-037).
fn home_alarms(text: &Folded) -> Folded {
    let named = |w: &str| CO_PARTS.iter().any(|part| w.contains(part));
    if text.words().any(named) || text.any_whole_phrase(CO_WORDS) {
        return Folded(text.0.clone(), None);
    }
    Folded::new(&text.without(NOT_HOME_ALARM))
}

/// A home alarm or detector going off, or loud with no chirp or beep (INT-002, INT-037).
fn alarm_going_off(text: &Folded) -> bool {
    let alarms = home_alarms(text);
    let going_off = alarms.any_phrase(GOING_OFF)
        || (alarms.any_stem(&["loud"])
            && !alarms.any_stem(CHIRP_WORDS)
            && !alarms.any_stem(BEEP_WORDS));
    alarms.any_stem(ALARM_WORDS) && going_off
}

/// Smoke, fire, flames or something burning, the
/// detectors and fire features aside (INT-002).
fn smoke_fire(text: &Folded) -> bool {
    let fire = Folded::new(&text.without_equipment(&[]));
    let burning = fire.any_word(&["fire", "fires"]) || fire.any_phrase(FIRE_PHRASES);
    burning || fire.smoke_or(FIRE_STEMS) || burning_smell(&fire) || lumbre(&fire)
}

/// "Lumbre" after a [`LUMBRE_LEADS`] word ("hay lumbre", "agarro lumbre", "con lumbre"), never
/// "no hay lumbre" nor a "cocinar" word before "con lumbre": alone it is a stove flame (INT-002).
/// "Cocina" after an article or owner ("mi cocina con lumbre") is the kitchen, a fire.
fn lumbre(text: &Folded) -> bool {
    let words: Vec<&str> = text.words().collect();
    let back = |i: usize, n: usize| i.checked_sub(n).map_or("", |j| words[j]);
    (1..words.len()).any(|i| {
        let lead = words[i - 1];
        let kitchen = back(i, 2) == KITCHEN_ES && PLACE_ARTICLES_ES.contains(&back(i, 3));
        let cooking = back(i, 2).starts_with(COOK_STEM_ES) && !kitchen;
        let no_fire = (lead == "hay" && back(i, 2) == NOT_LUMBRE_HAY) || (lead == "con" && cooking);
        words[i] == LUMBRE && LUMBRE_LEADS.contains(&lead) && !no_fire
    })
}

/// Whether the folded message names something burning with no electric part (INT-002):
/// a [`BURNING_PHRASES`] phrase, a place burning ([`place_burning`]), or a burning word
/// (`BURNING`, any [`quem_word`]) beside a smell word.
fn burning_smell(text: &Folded) -> bool {
    let burnt = text.any_word(BURNING) || text.words().any(quem_word);
    let smell = burnt && text.any_stem(SMELL_STEMS);
    text.any_phrase(BURNING_PHRASES) || place_burning(text) || smell
}

/// Whether a folded word is a Spanish burning word: any `BURN_STEM_ES` form but the
/// `NOT_BURNT_ES` words (INT-002).
pub(crate) fn quem_word(word: &str) -> bool {
    !NOT_BURNT_ES.contains(&word) && BURN_STEM_ES.iter().any(|s| word.starts_with(s))
}

/// Whether a place burns (INT-002): "burning" after one of [`BURNING_PLACES`]
/// (or its folded possessive, "kitchens"), directly or after one of [`BURNING_LINKS`] ("my house
/// is burning", "the kitchen's burning"), or one of [`BURNING_PLACES_ES`] before "se" and a
/// [`quem_word`] ("mi casa se quema").
fn place_burning(text: &Folded) -> bool {
    let words: Vec<&str> = text.words().collect();
    let place = |i: usize| {
        let w = words[i];
        BURNING_PLACES.contains(&w)
            || w.strip_suffix('s')
                .is_some_and(|b| BURNING_PLACES.contains(&b))
    };
    let link = |i: usize| BURNING_LINKS.contains(&words[i]);
    let english = words.iter().enumerate().any(|(i, w)| {
        *w == "burning" && i > 0 && (place(i - 1) || (i > 1 && link(i - 1) && place(i - 2)))
    });
    english
        || words
            .windows(3)
            .any(|w| BURNING_PLACES_ES.contains(&w[0]) && w[1] == "se" && quem_word(w[2]))
        || spanish_place_burning(&words)
}

/// A [`BURN_LEADS_ES`] word, a [`quem_word`] or "prendio", a [`PLACE_ARTICLES_ES`] word and a
/// [`BURNING_PLACES_ES`] place ("se quema mi cocina", "se prendio la casa"); never a bulb, so
/// "se quema mi foco de la cocina" stays clear (INT-002).
fn spanish_place_burning(words: &[&str]) -> bool {
    words.windows(4).any(|w| {
        BURN_LEADS_ES.contains(&w[0])
            && (quem_word(w[1]) || w[1] == CAUGHT_FIRE_ES)
            && PLACE_ARTICLES_ES.contains(&w[2])
            && BURNING_PLACES_ES.contains(&w[3])
    })
}

/// INT-002: strip a street name and suffix in any case.
/// [`street_start`] protects hazard words. Keep line breaks between the remaining words.
pub(crate) fn strip_addresses(words: &str) -> String {
    let mut kept = Vec::new();
    let mut lines = Vec::new();
    for (line, token) in line_tokens(words) {
        let bare = token.trim_matches(|c: char| !c.is_alphanumeric());
        let suffix = STREET_SUFFIXES.contains(&bare.to_lowercase().as_str());
        if let Some(start) = suffix.then(|| street_start(&kept)).flatten() {
            kept.truncate(start);
            lines.truncate(start);
        } else {
            kept.push(token);
            lines.push(line);
        }
    }
    join_lines(kept, lines)
}

/// Where the street address ending at a suffix starts in `kept`, if the words before the suffix
/// are one: after a house number only when they can be a street name
/// ([`names_a_street`]), so "2 lines down hwy 95" keeps its hazard.
fn street_start(kept: &[&str]) -> Option<usize> {
    let named = trailing(kept, street_word);
    let numbered = kept.len() - named;
    let house = numbered > 0 && kept[numbered - 1].chars().all(|c| c.is_ascii_digit());
    if named > 0 && house && names_a_street(&kept[numbered..].join(" ")) {
        return Some(numbered - 1);
    }
    let plain = trailing(kept, |w| street_word(w) && !hazard_word(w));
    let start = kept.len() - plain;
    let after_hazard = start > 0 && hazard_word(kept[start - 1]);
    (plain > 0 && !after_hazard).then_some(start)
}

/// Whether `words`, the words after a house number, can be a street name that an address shape
/// may hide from the 911-list screen (INT-002): they make no 911-list
/// match, or their only match is one smoke or flame word in a street name's form
/// ([`street_name_word`]: "Smoke Tree", "Smoky Hill", "Flame Tree", "Smoketree") that names the
/// same entry as the whole. A match that needs two words ("lines down", "gas leak", "outlet
/// sparking", "house on fire"), "fire" itself, and a plural or verb form ("fires", "flames",
/// "smoking") are never a street name.
fn names_a_street(words: &str) -> bool {
    let text = Folded::new(words);
    let Some(found) = hazard(&text) else {
        return true;
    };
    let all: Vec<&str> = text.words().collect();
    // A place beside a hazard can say where it is, even with a street suffix
    // ("400 smoke kitchen dr"). Keep the report for the 911 screen.
    if all
        .iter()
        .any(|w| BURNING_PLACES.contains(w) || BURNING_PLACES_ES.contains(w))
    {
        return false;
    }
    let alone = |w: &str| hazard(&Folded::new(w));
    let matching: Vec<usize> = (0..all.len())
        .filter(|&i| alone(all[i]).is_some())
        .collect();
    let [one] = matching[..] else {
        return false;
    };
    let rest: Vec<&str> = (0..all.len())
        .filter(|&i| i != one)
        .map(|i| all[i])
        .collect();
    street_name_word(all[one])
        && alone(all[one]) == Some(found)
        && hazard(&Folded::new(&rest.join(" "))).is_none()
}

/// Whether a folded word is a smoke or flame word in a street name's form:
/// a [`STREET_NAME_STEMS`] stem with a [`STREET_NAME_ENDINGS`] ending ("smoke",
/// "smoky", "flame") or joined to more name ("smoketree"); never a plural or verb ending.
fn street_name_word(word: &str) -> bool {
    STREET_NAME_STEMS.iter().any(|stem| {
        word.strip_prefix(stem)
            .is_some_and(|end| STREET_NAME_ENDINGS.contains(&end) || !HAZARD_ENDINGS.contains(&end))
    })
}

/// Count matching words from the end, stopping at the longest possible street name.
fn trailing(kept: &[&str], test: impl Fn(&str) -> bool) -> usize {
    kept.iter()
        .rev()
        .take(MAX_STREET_WORDS)
        .take_while(|w| test(w))
        .count()
}

/// Whether a word can be part of a street name, whatever its case: it holds a letter (a
/// bare number is the house number) and is not a joining word (`NOT_STREET_WORDS`) or a call for
/// help (`NOT_STREET_CALLS`).
fn street_word(word: &str) -> bool {
    let bare = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    let on = |list: &[&str]| list.contains(&bare.as_str());
    bare.chars().any(char::is_alphabetic) && !on(NOT_STREET_WORDS) && !on(NOT_STREET_CALLS)
}

/// Whether a word is a hazard word (INT-002): a stem of `HAZARD_LISTS` with at most one
/// of `HAZARD_ENDINGS` after it, so "whistling", "chispas" and "caído" are while "smoketree" is
/// not.
pub(crate) fn hazard_word(word: &str) -> bool {
    Folded::new(word).words().any(|w| {
        HAZARD_LISTS
            .iter()
            .flat_map(|list| list.iter())
            .any(|stem| {
                w.strip_prefix(stem)
                    .is_some_and(|end| HAZARD_ENDINGS.contains(&end))
            })
    })
}

/// Preserve line breaks for equipment names without changing which street
/// names the address screen removes across multiple lines.
fn line_tokens(words: &str) -> impl Iterator<Item = (usize, &str)> {
    words
        .split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .enumerate()
        .flat_map(|(line, text)| text.split_whitespace().map(move |token| (line, token)))
}

fn join_lines(kept: Vec<&str>, lines: Vec<usize>) -> String {
    let mut output = String::new();
    let mut previous = 0;
    for (token, line) in kept.into_iter().zip(lines) {
        if !output.is_empty() {
            output.push(if previous == line { ' ' } else { '\n' });
        }
        output.push_str(token);
        previous = line;
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{MAX_STREET_WORDS, street_start, trailing};
    use std::cell::Cell;

    /// INT-002. A street suffix needs only the last possible name words.
    #[test]
    fn street_scan_stops_at_the_name_limit() {
        let checked = Cell::new(0);
        let count = trailing(&["Mesa"; 1000], |_| {
            checked.set(checked.get() + 1);
            true
        });
        assert_eq!(checked.get(), MAX_STREET_WORDS);
        assert_eq!(count, MAX_STREET_WORDS);
    }

    /// The hazard just before a full-length name still protects those words.
    #[test]
    fn keep_a_hazard_on_the_street_boundary() {
        assert_eq!(street_start(&["fire", "Red", "Sky", "Hill"]), None);
        assert_eq!(street_start(&["201", "Red", "Sky", "Hill"]), Some(0));
    }
}
