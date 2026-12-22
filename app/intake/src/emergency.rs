//! The 911-list stem matcher and the pure answers of the emergency flow (INT-002, INT-003,
//! INT-025, INT-030, INT-037, D-137, D-165, D-361, D-436).
//!
//! [`check`] runs on every inbound message before anything else (`service::receive_text`). It
//! folds the words (lower case, Spanish accents and apostrophes dropped), removes street-address
//! patterns first so "100 Smoketree Test Ave" is not smoke (D-165), and never looks at the answer to the
//! name-and-address question. It holds only the INT-004 911 list: a gas or propane smell or hiss, a
//! CO alarm or detector going off, smoke, fire, flames or a burning smell (D-4777), a sparking, smoking or burning outlet,
//! plug, cord, switch, breaker or panel, and a downed power line. Floods, heat, no heat, symptoms
//! and a detector that chirps are not on it (D-436); a smoke or CO alarm said only to beep gets the
//! INT-037 question instead. The AI's emergency field never stands in for this match (INT-026).
//!
//! [`is_safe_reply`], [`urgency`], [`choice`] and [`beep_is_alarm`] read the homeowner's answers
//! to the SAFE request, "How soon?", the emergency-or-regular choice and the INT-037 question,
//! with the negation, not-sure, hedge and question tests of `reply_words` (D-7406).
//!
//! T080 (CALL-019, CALL-022, D-384, D-491, D-1705): [`safety_call_trigger`] is the narrower
//! voice-call trigger, and [`enqueue_safety_call`] queues the one `core.task` event `calls`
//! handles to place the safety voice call, since intake may not call `calls`.

use askhava_core::api::{NewTask, enqueue};
use jiff::Timestamp;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;
use crate::reply_words;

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
}

impl Hazard {
    /// The stored code of the entry (`intake.emergency_event.matched`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::CoAlarm => "co_alarm",
            Self::SmokeFire => "smoke_fire",
            Self::Electrical => "electrical",
            Self::PowerLine => "power_line",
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

const GAS_WORDS: &[&str] = &["gas", "propane", "propano"];
/// The signs a gas word needs, English and Spanish stems, anywhere in the message ("huelo gas en
/// la cocina", "hay una fuga en la tuberia de gas", D-4777).
const GAS_SIGNS: &[&str] = &[
    "leak", "hiss", "whistl", "smell", "odor", "odour", "stink", "fume", "huel", "olor", "fuga",
    "escap",
];
const GAS_PHRASES: &[&str] = &[
    "rotten egg",
    "sulfur",
    "sulphur",
    "fuga de gas",
    "escape de gas",
    "huele a gas",
    "olor a gas",
    "sale gas",
    "huevo podrido",
];
const ALARM_WORDS: &[&str] = &["alarm", "detector", "alarma"];
const GOING_OFF: &[&str] = &[
    "going off",
    "goes off",
    "went off",
    "sounding",
    "ringing",
    "wont stop",
    "suena",
    "sonando",
];
const CHIRP_WORDS: &[&str] = &["chirp"];
const BEEP_WORDS: &[&str] = &["beep", "pita", "pitando"];
/// INT-037: only complete clues clear a beep. "Lower floor" gives a location.
const BATTERY_CLUES: &[&str] = &[
    "battery",
    "batterys", // Folded drops the apostrophe in "battery's dead".
    "batteries",
    "bateria",
    "baterias",
    "low",
    "every minute",
    "once a minute",
    "cada minuto",
];
/// Phrases that never count as smoke or fire by themselves (INT-002): the detectors and alarms,
/// the fire features INT-002 names and a fire extinguisher (D-982).
const NOT_SMOKE: &[&str] = &[
    "smoke detector",
    "smoke detectors",
    "smoke alarm",
    "smoke alarms",
    "detector de humo",
    "detector de humos",
    "detectores de humo",
    "detectores de humos",
    "alarma de humo",
    "alarma de humos",
    "alarmas de humo",
    "alarmas de humos",
    "fire alarm",
    "fire alarms",
    "fire pit",
    "fire pits",
    "fire table",
    "fire tables",
    "fire sprinkler",
    "fire sprinklers",
    "fire extinguisher",
    "fire extinguishers",
];
/// Words beginning with a smoke stem that name no smoke (D-982).
const NOT_SMOKE_WORDS: &[&str] = &["smoker", "smokers", "smokeless", "nonsmoker"];
const FIRE_PHRASES: &[&str] = &["en llamas"];
const FIRE_STEMS: &[&str] = &["smok", "flame", "humo", "fuego", "incendi"];
/// Something burning with no electric part named, a smoke or fire report (D-4777): these phrases,
/// or a burning word beside a smell word ("burning smell", "burnt toast smell": any burning smell
/// errs toward 911), never "se quema el foco" or "the bulb burned out", which name no smell.
const BURNING_PHRASES: &[&str] = &[
    "something is burning",
    "something burning",
    "somethings burning",
    "se esta quemando",
    "se estan quemando",
    "algo se quema",
    "se quema algo",
    "se quema la casa",
    "se quema mi casa",
    "se quema la cocina",
];
/// Spanish burnt words, kept whole for the street-name check (D-3438).
const BURNT_ES: &[&str] = &["quemado", "quemada", "quemados", "quemadas"];
/// The Spanish burning stem read beside a smell word, any form ("huele a quemado", "quemándose",
/// "se quemó y hay olor", D-4777); with no smell word "se quemó el motor" stays clear.
const BURN_STEM_ES: &[&str] = &["quem"];
/// Words with the burning stem that name no fire, a stove burner or a burn on the skin (D-4777).
const NOT_BURNT_ES: &[&str] = &["quemador", "quemadores", "quemadura", "quemaduras"];
/// Places that, burning, are a fire however it is said ("my house is burning", D-4777); never a
/// bulb, a hand or toast, so "the bulb burned out" and "the toast burned" stay clear. Each is also
/// read with an "s" after it, the folded possessive ("the kitchen's burning", D-4802).
const BURNING_PLACES: &[&str] = &[
    "house",
    "home",
    "garage",
    "kitchen",
    "roof",
    "attic",
    "wall",
    "yard",
    "shed",
    "trailer",
    "building",
    "apartment",
    "room",
];
/// Spanish places that, before "se" and a `quem` word, are a fire ("mi casa se quema", D-4802);
/// never a bulb, a fuse or a motor, so "el foco se quemó" stays clear.
const BURNING_PLACES_ES: &[&str] = &[
    "casa",
    "cocina",
    "garaje",
    "cochera",
    "techo",
    "cuarto",
    "recamara",
    "habitacion",
    "sala",
    "pared",
    "atico",
    "edificio",
    "apartamento",
    "departamento",
    "traila",
];
/// The linking words allowed between a place and "burning" ("the garage is burning", D-4777).
const BURNING_LINKS: &[&str] = &["is", "are", "s"];
/// Smell stems a burning word needs to name a burning smell (D-4777).
const SMELL_STEMS: &[&str] = &["smell", "odor", "odour", "stink", "huel", "olor"];
const ELECTRIC_PARTS: &[&str] = &[
    "outlet",
    "plug",
    "cord",
    "switch",
    "breaker",
    "panel",
    "enchufe",
    "toma",
    "cable",
    "interruptor",
];
/// Parts that are not an electrical hazard however they are described (D-982).
const NOT_ELECTRIC: &[&str] = &["spark plug", "spark plugs"];
const ELECTRIC_STEMS: &[&str] = &["spark", "smok", "chispa", "quema"];
/// Burning as a whole word, so a stove "burner" is not burning (D-982).
const BURNING: &[&str] = &["burn", "burns", "burning", "burned", "burnt"];
/// Alarms that are never a CO or smoke alarm going off (D-982).
const NOT_HOME_ALARM: &[&str] = &[
    "car alarm",
    "car alarms",
    "burglar alarm",
    "burglar alarms",
    "security alarm",
    "security alarms",
    "alarm clock",
    "alarm clocks",
];
const POWER_LINE: &[&str] = &[
    "power line down",
    "power lines down",
    "line down",
    "lines down",
    "line is down",
    "lines are down",
    "line fell",
    "lines fell",
    "line came down",
    "lines came down",
    "line fallen",
    "wire down",
    "wires down",
    "wire fell",
    "wires fell",
    "downed power line",
    "downed line",
    "downed wire",
    "fallen power line",
    "fallen line",
    "power line sparking",
    "power lines sparking",
    "sparking power line",
    "sparking line",
    "sparking wire",
    "wire sparking",
    "wires sparking",
    "wire is sparking",
    "wires are sparking",
    "line is sparking",
    "lines are sparking",
    "cable caido",
];
/// Lines that are not power lines (D-982): removed before the power-line phrases.
const NOT_POWER_LINE: &[&str] = &[
    "phone line",
    "phone lines",
    "telephone line",
    "telephone lines",
    "internet line",
    "internet lines",
    "fiber line",
    "fiber lines",
    "phone wire",
    "phone wires",
];
/// Street suffixes whose name before them is removed before matching (D-165).
const STREET_SUFFIXES: &[&str] = &[
    "ave", "avenue", "st", "street", "ln", "lane", "rd", "road", "dr", "drive", "blvd", "ct",
    "court", "pl", "cir", "circle", "trl", "trail", "pkwy", "hwy", "loop",
];
/// At most this many name words are removed before a street suffix (D-982).
const MAX_STREET_WORDS: usize = 3;
/// Words never taken as part of a street name, whatever their case: small joining words (English
/// and Spanish), so "gas leak at house on main st" keeps its hazard (D-982, D-2202). Never a
/// street name of any market (national-ready: market values come from data).
const NOT_STREET_WORDS: &[&str] = &[
    "on", "at", "by", "near", "in", "of", "the", "from", "to", "off", "and", "a", "an", "is",
    "are", "my", "our", "your", "her", "his", "their", "this", "that", "it", "its", "i", "we",
    "there", "here", "with", "for", "next", "behind", "over", "under", "outside", "inside", "en",
    "de", "del", "la", "las", "el", "los", "y", "con", "por", "cerca", "mi", "un", "una",
];
/// Hazard stems beside the matcher's own lists (`HAZARD_LISTS`) that a street name without a
/// house number never takes: fire, a loud, sounding or ringing alarm, llamas, caído, a line or
/// wire (D-3438).
const HAZARD_STEMS: &[&str] = &[
    "fire", "loud", "sound", "ring", "llama", "caid", "line", "wire",
];
/// The endings a hazard stem may carry and still be a hazard word ("whistl" + "ing", "chispa" +
/// "s", "quema" + "ndo"); any other ending is a street name ("smoketree", D-3438).
const HAZARD_ENDINGS: &[&str] = &[
    "", "s", "es", "e", "ed", "d", "t", "ing", "y", "ey", "ly", "a", "o", "as", "os", "do", "da",
    "ndo", "ido",
];
/// The only 911-list stems a street name after a house number may hold (D-165, D-3438, D-7400):
/// "Smoke Tree", "Smoky Hill", "Flame Tree". Never "fire", whose word is the 911 list's own.
const STREET_NAME_STEMS: &[&str] = &["smok", "flame"];
/// The endings a [`STREET_NAME_STEMS`] stem takes in a street name: bare or an adjective
/// ("smoke", "smoky", "smokey"), never a plural or verb ending (D-7400).
const STREET_NAME_ENDINGS: &[&str] = &["", "e", "y", "ey"];
/// The stems of a hazard word (D-3438).
const HAZARD_LISTS: &[&[&str]] = &[
    GAS_WORDS,
    GAS_SIGNS,
    ALARM_WORDS,
    BEEP_WORDS,
    FIRE_STEMS,
    ELECTRIC_PARTS,
    ELECTRIC_STEMS,
    BURNING,
    BURNT_ES,
    HAZARD_STEMS,
];
#[cfg(test)]
/// Every word list of the matcher, so a test can check that no street name was written into one
/// (TD-INT-40, D-2202).
pub(crate) const WORD_LISTS: &[&[&str]] = &[
    GAS_WORDS,
    GAS_SIGNS,
    GAS_PHRASES,
    ALARM_WORDS,
    GOING_OFF,
    CHIRP_WORDS,
    BEEP_WORDS,
    BATTERY_CLUES,
    NOT_SMOKE,
    NOT_SMOKE_WORDS,
    FIRE_PHRASES,
    FIRE_STEMS,
    BURNING_PHRASES,
    BURNT_ES,
    BURN_STEM_ES,
    NOT_BURNT_ES,
    BURNING_PLACES,
    BURNING_PLACES_ES,
    BURNING_LINKS,
    SMELL_STEMS,
    ELECTRIC_PARTS,
    NOT_ELECTRIC,
    ELECTRIC_STEMS,
    BURNING,
    NOT_HOME_ALARM,
    POWER_LINE,
    NOT_POWER_LINE,
    STREET_SUFFIXES,
    NOT_STREET_WORDS,
    HAZARD_STEMS,
    HAZARD_ENDINGS,
    STREET_NAME_STEMS,
    STREET_NAME_ENDINGS,
];

/// The 911-list check of one message (INT-002, INT-037, D-165, D-361, D-436): `address_answer`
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
    let beeps = text.any_stem(BEEP_WORDS) && text.any_stem(ALARM_WORDS);
    if beeps && !text.any_stem(CHIRP_WORDS) && !text.any_whole_phrase(BATTERY_CLUES) {
        Check::BeepQuestion
    } else {
        Check::Clear
    }
}

/// One 911-list entry's test: true when the folded message names that entry (INT-002).
type HazardTest = fn(&Folded) -> bool;

/// The 911-list entries in the order [`hazard`] reports them, each with its own test (INT-002,
/// D-982). Every test reads the whole message, so [`safety_call_trigger`] can ask for each entry
/// whatever comes first (CALL-022, D-7414).
const HAZARD_TESTS: [(Hazard, HazardTest); 5] = [
    (Hazard::PowerLine, power_line),
    (Hazard::Gas, gas),
    (Hazard::Electrical, electrical),
    (Hazard::CoAlarm, alarm_going_off),
    (Hazard::SmokeFire, smoke_fire),
];

/// The first 911-list entry the folded message names (INT-002, D-982): the stored code of the
/// match.
fn hazard(text: &Folded) -> Option<Hazard> {
    hazards(text).next()
}

/// Every 911-list entry the folded message names, in [`HAZARD_TESTS`] order (INT-002, D-7414).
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

/// A gas word with a sign anywhere in the message, or a gas phrase (INT-002, D-4777).
fn gas(text: &Folded) -> bool {
    (text.any_word(GAS_WORDS) && text.any_stem(GAS_SIGNS)) || text.any_phrase(GAS_PHRASES)
}

/// INT-002: spark plugs and smoke equipment names alone do not signal electrical damage.
fn electrical(text: &Folded) -> bool {
    let wiring = Folded::new(&text.without_equipment(NOT_ELECTRIC));
    let damaged = wiring.any_word(BURNING) || wiring.smoke_or(ELECTRIC_STEMS);
    wiring.any_stem(ELECTRIC_PARTS) && damaged
}

/// A home alarm or detector going off, or loud with no chirp or beep (INT-002, INT-037, D-982).
fn alarm_going_off(text: &Folded) -> bool {
    let alarms = Folded::new(&text.without(NOT_HOME_ALARM));
    let going_off = alarms.any_phrase(GOING_OFF)
        || (alarms.any_stem(&["loud"])
            && !alarms.any_stem(CHIRP_WORDS)
            && !alarms.any_stem(BEEP_WORDS));
    alarms.any_stem(ALARM_WORDS) && going_off
}

/// Smoke, fire, flames or something burning, the detectors and fire features aside (INT-002,
/// D-982, D-4777).
fn smoke_fire(text: &Folded) -> bool {
    let fire = Folded::new(&text.without_equipment(&[]));
    let burning = fire.any_word(&["fire", "fires"]) || fire.any_phrase(FIRE_PHRASES);
    burning || fire.smoke_or(FIRE_STEMS) || burning_smell(&fire)
}

/// Whether the folded message names something burning with no electric part (INT-002, D-4777):
/// a [`BURNING_PHRASES`] phrase, a place burning ([`place_burning`]), or a burning word
/// (`BURNING`, any [`quem_word`]) beside a smell word.
fn burning_smell(text: &Folded) -> bool {
    let burnt = text.any_word(BURNING) || text.words().any(quem_word);
    let smell = burnt && text.any_stem(SMELL_STEMS);
    text.any_phrase(BURNING_PHRASES) || place_burning(text) || smell
}

/// Whether a folded word is a Spanish burning word: any `BURN_STEM_ES` form but the
/// `NOT_BURNT_ES` words (INT-002, D-4777).
fn quem_word(word: &str) -> bool {
    !NOT_BURNT_ES.contains(&word) && BURN_STEM_ES.iter().any(|s| word.starts_with(s))
}

/// Whether a place burns (INT-002, D-4777, D-4802): "burning" after one of [`BURNING_PLACES`]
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
}

/// INT-002, D-165, D-982, D-2202, D-3438: strip a street name and suffix in any case.
/// [`street_start`] protects hazard words. Keep line breaks between the remaining words.
fn strip_addresses(words: &str) -> String {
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
/// are one (D-165, D-3438, D-7400): after a house number only when they can be a street name
/// ([`names_a_street`]), so "2 lines down hwy 95" keeps its hazard.
fn street_start(kept: &[&str]) -> Option<usize> {
    let named = trailing(kept, street_word).min(MAX_STREET_WORDS);
    let numbered = kept.len() - named;
    let house = numbered > 0 && kept[numbered - 1].chars().all(|c| c.is_ascii_digit());
    if named > 0 && house && names_a_street(&kept[numbered..].join(" ")) {
        return Some(numbered - 1);
    }
    let plain = trailing(kept, |w| street_word(w) && !hazard_word(w)).min(MAX_STREET_WORDS);
    let start = kept.len() - plain;
    let after_hazard = start > 0 && hazard_word(kept[start - 1]);
    (plain > 0 && !after_hazard).then_some(start)
}

/// Whether `words`, the words after a house number, can be a street name that an address shape
/// may hide from the 911-list screen (INT-002, D-165, D-3438, D-7400): they make no 911-list
/// match, or their only match is one smoke or flame word in a street name's form
/// ([`street_name_word`]: "Smoke Tree", "Smoky Hill", "Flame Tree", "Smoketree") that names the
/// same entry as the whole. A match that needs two words ("lines down", "gas leak", "outlet
/// sparking", "house on fire"), "fire" itself, and a plural or verb form ("fires", "flames",
/// "smoking") are never a street name.
pub(crate) fn names_a_street(words: &str) -> bool {
    let text = Folded::new(words);
    let Some(found) = hazard(&text) else {
        return true;
    };
    let all: Vec<&str> = text.words().collect();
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

/// Whether a folded word is a smoke or flame word in a street name's form (D-165, D-3438,
/// D-7400): a [`STREET_NAME_STEMS`] stem with a [`STREET_NAME_ENDINGS`] ending ("smoke",
/// "smoky", "flame") or joined to more name ("smoketree"); never a plural or verb ending.
fn street_name_word(word: &str) -> bool {
    STREET_NAME_STEMS.iter().any(|stem| {
        word.strip_prefix(stem)
            .is_some_and(|end| STREET_NAME_ENDINGS.contains(&end) || !HAZARD_ENDINGS.contains(&end))
    })
}

/// How many words at the end of `kept` pass `test`.
fn trailing(kept: &[&str], test: impl Fn(&str) -> bool) -> usize {
    kept.iter().rev().take_while(|w| test(w)).count()
}

/// Whether a word can be part of a street name, whatever its case (D-2202): it holds a letter (a
/// bare number is the house number) and is not a joining word (`NOT_STREET_WORDS`).
fn street_word(word: &str) -> bool {
    let bare = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    bare.chars().any(char::is_alphabetic) && !NOT_STREET_WORDS.contains(&bare.as_str())
}

/// Whether a word is a hazard word (INT-002, D-3438): a stem of `HAZARD_LISTS` with at most one
/// of `HAZARD_ENDINGS` after it, so "whistling", "chispas" and "caído" are while "smoketree" is
/// not.
fn hazard_word(word: &str) -> bool {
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

/// A message folded for matching: lower case, accents folded, apostrophes dropped, every other
/// non-letter a space, padded with one space each side. For the 911 screen,
/// a second form also keeps clause boundaries for equipment exclusions.
struct Folded(String, Option<String>);

impl Folded {
    fn new(words: &str) -> Self {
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

    fn words(&self) -> impl Iterator<Item = &str> {
        self.0.split_whitespace()
    }

    /// A whole word from `list`.
    fn any_word(&self, list: &[&str]) -> bool {
        self.words().any(|w| list.contains(&w))
    }

    /// A word beginning with a stem from `list`.
    fn any_stem(&self, list: &[&str]) -> bool {
        self.words().any(|w| list.iter().any(|s| w.starts_with(s)))
    }

    /// A word beginning with a stem from `list`, not counting the smoke-stem words that name no
    /// smoke ("smoker", D-982).
    fn smoke_or(&self, list: &[&str]) -> bool {
        self.words()
            .filter(|w| !NOT_SMOKE_WORDS.contains(w))
            .any(|w| list.iter().any(|s| w.starts_with(s)))
    }

    /// A run of whole words from `list` (a phrase may also be the start of the last word).
    fn any_phrase(&self, list: &[&str]) -> bool {
        list.iter().any(|p| self.0.contains(&format!(" {p}")))
    }

    /// Require both word boundaries, including after the last word.
    fn any_whole_phrase(&self, list: &[&str]) -> bool {
        list.iter().any(|p| self.0.contains(&format!(" {p} ")))
    }

    /// INT-002, CALL-022: exclude whole phrases only. "fire alarming" still reports fire.
    /// The folded text ends in a space, so the same boundary check works at the end and
    /// between adjacent devices ("fire alarm fire alarm").
    fn without(&self, list: &[&str]) -> String {
        Self::remove(&self.0, list, &[])
    }

    /// An equipment name cannot span clauses. Keep ordinary folding for all
    /// other matches, including gas phrases, and allow hyphenated device names.
    fn screen(words: &str) -> Self {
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

    fn without_equipment(&self, other: &[&str]) -> String {
        Self::remove(self.1.as_ref().unwrap_or(&self.0), NOT_SMOKE, other)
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

/// The safe words of INT-025 (D-128).
const SAFE_WORDS: &[&str] = &["safe", "seguro", "segura", "seguros", "seguras"];
/// The words that, after "we're", "I'm" and the like, make the safe reply (D-419).
const OK_WORDS: &[&str] = &["ok", "okay", "fine"];
/// The words before an [`OK_WORDS`] word that make it the safe reply ("we're ok").
const OK_SUBJECTS: &[&str] = &["were", "are", "im", "am"];
/// The words a negation turns into "not safe" anywhere in a reply ("I'm ok but we're not ok",
/// "no estamos bien", D-7406).
const DENIED_WORDS: &[&str] = &[
    "safe", "seguro", "segura", "seguros", "seguras", "ok", "okay", "fine", "bien",
];
/// The one-word safe replies (D-419).
const ONE_WORD: &[&str] = &["ok", "okay", "yes", "si", "yep", "yeah"];
/// Phrases that take back a safe word said earlier ("safe, well not really", D-7406).
const TAKE_BACK: &[&str] = &[
    "not really",
    "not anymore",
    "not quite",
    "not exactly",
    "but not",
    "pero no",
    "ya no",
    "no tanto",
    "no realmente",
];

/// Whether a reply is the safe reply (INT-025, D-128, D-419, D-982, D-7406): safe, seguro or
/// segura, "we're safe", "we're ok" or "we're fine", or a plain OK or Yes. An unclear reply never
/// is: a question (a "?" or "¿" anywhere, "ok?" too, or a first word such as "is" or "can"), a
/// not-sure or hedged one ("not sure", "I think so", "creo que sí"), one with a negation ("not",
/// "don't", "no", "nadie", ...) anywhere before a safe word, or one that negates or takes back a
/// safe or ok word later ("I'm ok but we're not safe", "safe, well not really"). Read with
/// [`reply_words`], as every safety-answer reader is.
#[must_use]
pub fn is_safe_reply(words: &str) -> bool {
    let folded = reply_words::fold_words(words);
    let all: Vec<&str> = folded.iter().map(String::as_str).collect();
    let unclear = reply_words::asks(words, &all)
        || reply_words::unsure(&all)
        || reply_words::hedged(&all)
        || reply_words::holds(&all, TAKE_BACK);
    if unclear {
        return false;
    }
    if matches!(reply_words::bare(&all).as_slice(), [one] if ONE_WORD.contains(one)) {
        return true;
    }
    let negated = |i: usize| all[..i].iter().any(|w| reply_words::negation(w));
    let safe_at = |i: usize| {
        let ok = OK_WORDS.contains(&all[i]) && i > 0 && OK_SUBJECTS.contains(&all[i - 1]);
        SAFE_WORDS.contains(&all[i]) || ok
    };
    let said = (0..all.len()).any(|i| safe_at(i) && !negated(i));
    let denied = (0..all.len()).any(|i| DENIED_WORDS.contains(&all[i]) && negated(i));
    said && !denied
}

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
];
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
/// only as the first word, so "by 12/1" is not answer 1).
fn answer_text(words: &str) -> (Folded, String) {
    // The urgency options match stems, so their negations must too ("not urgently").
    let answer = NEGATED.iter().fold(Folded::new(words).0, |text, p| {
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
    } else if pick("1", &["today", "urgent", "hoy", "urgente"]) {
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

/// The `core.task` kind `calls` handles to place the safety voice call (CALL-019, D-491); equal
/// to `calls::api::SAFETY_CALL_KIND`, which intake may not name (`tests/integration/tests/voice_calls.rs`).
pub const SAFETY_CALL_KIND: &str = "calls.safety_call";
/// CALL-022's spark, burning and electrocution words beyond the 911 list's own matches, English
/// and Spanish, as whole words only ("sparkling", "quemador" and "quemadura" never count).
const CALL_WORDS: &[&str] = &[
    "spark",
    "sparks",
    "sparked",
    "sparking",
    "chispa",
    "chispas",
    "chispea",
    "chispean",
    "chispeando",
    "electrocuted",
    "electrocution",
    "electrocutado",
    "electrocutada",
    "quema",
    "quemando",
    "quemado",
    "quemada",
];
/// CALL-022's electrical-shock words: they count only beside an electric word or part, so
/// "shocked by the price" or "la descarga del inodoro" never call.
const SHOCK_WORDS: &[&str] = &["shock", "shocks", "shocked", "descarga", "descargas"];
/// CALL-022, L-1671: complete electrical words and inflections beyond the
/// singular ELECTRIC_PARTS. Prefixes would include "wireless" and "cordless".
const ELECTRIC_WORDS: &[&str] = &[
    "electric",
    "electrical",
    "electricity",
    "electricidad",
    "electrica",
    "electricas",
    "electrico",
    "electricos",
    "corriente",
    "corrientes",
    "wire",
    "wires",
    "wiring",
    "wired",
    "outlets",
    "plugs",
    "cords",
    "switches",
    "breakers",
    "panels",
    "paneles",
    "enchufes",
    "tomas",
    "tomacorriente",
    "tomacorrientes",
    "cables",
    "interruptores",
];
/// Phrases that name none of them.
const NOT_CALL: &[&str] = &[
    "spark plug",
    "spark plugs",
    "shock absorber",
    "shock absorbers",
];
/// CALL-022, L-1670: keep compounds together before folding turns "co-op" into "co op".
/// A hyphen may join CO to the device itself in either language.
fn names_co(words: &str) -> bool {
    // Sentence dashes separate reports, as in "going off—CO detected".
    let hyphen = |c: char| matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{fe63}' | '\u{ff0d}');
    let boundary = |c: char| !c.is_alphanumeric() && !hyphen(c) && c != '_';
    let device = |name: &str| {
        matches!(
            name,
            "alarm" | "alarms" | "alarma" | "alarmas" | "detector" | "detectors" | "detectores"
        )
    };
    words.to_lowercase().split(boundary).any(|word| {
        let word = word.trim_matches(hyphen);
        match word.split_once(hyphen) {
            Some(("co", name) | (name, "co")) => device(name),
            _ => word == "co",
        }
    })
}

/// CALL-022: voice qualifiers use complete words even when the text screen accepts stems.
fn alarm_qualifies(words: &str, text: &Folded) -> bool {
    text.any_word(&["monoxido", "smoke", "humo", "humos"])
        || text.0.contains(" carbon monoxide ")
        || text.0.contains(" fire alarm ")
        || text.0.contains(" fire alarms ")
        || names_co(words)
}

/// CALL-022, D-384, D-1705, D-7414: whether `words` may trigger the safety voice call. Only a
/// 911-list match ([`check`] gives `Match`, so the INT-004 text and Casey's critical alert exist)
/// may call, and then for a gas phrase (INT-004), smoke, fire or electrical match, or a CO, smoke
/// or fire alarm or detector going off, wherever it stands in the message (each entry is read on
/// its own, so "the alarm is going off and the kitchen is on fire" calls); a match with none of
/// those calls only with whole spark, burning, electrocution or electrical-shock words, English
/// or Spanish. Never a bare smell, odor, buzz, hot, alarm, flood, dizzy or heat-only message, and
/// never a street name (D-165).
#[must_use]
pub fn safety_call_trigger(words: &str) -> bool {
    let stripped = strip_addresses(words);
    let text = Folded::screen(&stripped);
    let found: Vec<Hazard> = hazards(&text).collect();
    let always = found.iter().any(|entry| match entry {
        Hazard::Gas | Hazard::SmokeFire | Hazard::Electrical => true,
        Hazard::CoAlarm => alarm_qualifies(&stripped, &text),
        Hazard::PowerLine => false,
    });
    let own = Folded::new(&text.without(NOT_CALL));
    let shock =
        own.any_word(SHOCK_WORDS) && (own.any_word(ELECTRIC_PARTS) || own.any_word(ELECTRIC_WORDS));
    let named = shock || own.any_word(CALL_WORDS) || own.any_word(BURNING);
    always || (!found.is_empty() && named)
}

/// One safety voice call to ask `calls` for: IDs and the message's arrival time only (PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyCallAsk {
    /// The homeowner's vault contact ID, the only number the call may go to.
    pub contact: Uuid,
    /// The triggering message's `messaging.inbox` ID.
    pub message: Uuid,
    /// When it arrived; the call goes only within 30 minutes of it (CALL-022).
    pub arrived_at: Timestamp,
    /// Casey's critical alert about it, acknowledged when a person answers (OPS-028).
    pub alert: Uuid,
}

/// CALL-019, CALL-022, D-491, D-1705: enqueues one [`SAFETY_CALL_KIND`] task in the caller's
/// transaction when the safety voice call is on (`switch_on`) and `words` pass
/// [`safety_call_trigger`]; deduped on the critical alert, so a second message about the same
/// emergency queues no second call. Returns whether a task was queued. The caller (T096's
/// suspension path, TXT-024) decides that texting cannot reach her.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn enqueue_safety_call(
    tx: &mut PgConnection,
    words: &str,
    ask: SafetyCallAsk,
    switch_on: bool,
) -> Result<bool, IntakeError> {
    if !switch_on || !safety_call_trigger(words) {
        return Ok(false);
    }
    let payload = json!({
        "contact": ask.contact, "message": ask.message,
        "arrived_at": ask.arrived_at.to_string(), "alert": ask.alert,
    });
    let mut task = NewTask::new(SAFETY_CALL_KIND, payload, ask.arrived_at);
    task.dedupe_key = Some(format!("{SAFETY_CALL_KIND}.{}", ask.alert));
    let queued = enqueue(tx, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(queued.is_some())
}
