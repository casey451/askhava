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

mod answers;
mod safety_call;

#[cfg(test)]
pub(crate) use answers::BEEP_TWO_LISTS;
pub use answers::{Choice, Urgency, beep_is_alarm, choice, is_safe_reply, urgency};
pub use safety_call::{SAFETY_CALL_KIND, SafetyCallAsk, enqueue_safety_call, safety_call_trigger};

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
/// la cocina", "hay una fuga en la tuberia de gas", D-4777; "el medidor de gas silba", D-7628).
const GAS_SIGNS: &[&str] = &[
    "leak", "hiss", "whistl", "smell", "odor", "odour", "stink", "fume", "huel", "olor", "fuga",
    "escap", "silb", "sise", "chifl",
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
/// the fire features INT-002 names, a fire extinguisher (D-982), "no smoking" and smoked food
/// (D-7632). A bare "smoked" ("the dryer smoked") still counts.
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
    "non smoking",
    "no smoking",
    "smoked brisket",
    "smoked a brisket",
    "smoked some brisket",
    "smoked ribs",
    "smoked some ribs",
    "smoked a turkey",
    "smoked turkey",
    "smoked pork",
    "smoked a pork",
    "smoked meat",
    "smoked meats",
    "smoked some meat",
    "smoked a ham",
    "smoked salmon",
    "smoked sausage",
    "smoked fish",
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
/// Words beginning with the part "toma" that name no outlet: the verb "tomar" and "tomate"
/// (D-7632). Every other form still counts as one ("tomas", "tomada", "tomacorriente").
const NOT_OUTLET_STEMS: &[&str] = &["tomar", "tomat", "tomam", "toman", "tomab", "tomast"];
/// The same as whole words: "tomada" is an outlet, "tomado" is not.
const NOT_OUTLET: &[&str] = &["tomado", "tomados"];
/// "Corriente", also misspelled: inside or after a "tomar" word it makes the word an outlet
/// ("tomarcorriente", "la tomar de corriente").
const CURRENT_STEMS: &[&str] = &["corri", "corie"];
/// Words before a "tomar" word that make it a noun, a misspelled "toma" ("la toman").
const ARTICLES_ES: &[&str] = &["la", "las", "el", "los", "una", "un", "mi", "esta", "esa"];
/// Phrases that are not an electrical hazard however they are described: a spark plug (D-982),
/// "sparkling" as clean or new, and the verb "toma" (D-7632). "My outlet is sparkling" may mean
/// sparking, so it still matches.
const NOT_ELECTRIC: &[&str] = &[
    "spark plug",
    "spark plugs",
    "sparkling clean",
    "sparkling new",
    "cuanto toma",
    "cuanto tiempo toma",
];
const ELECTRIC_STEMS: &[&str] = &["spark", "smok", "chispa", "quema"];
/// Stove burners, which hold the stem "quema" and name no burning (D-7632); "quemadura" is not
/// here, since a scorch mark beside a part is a hazard.
const BURNERS_ES: &[&str] = &["quemador", "quemadores"];
/// Burning as a whole word, so a stove "burner" is not burning (D-982).
const BURNING: &[&str] = &["burn", "burns", "burning", "burned", "burnt"];
/// Alarms that are never a CO or smoke alarm going off (D-982), in either language (D-7632). "Alarma de
/// seguridad" is not here: it also means a safety alarm.
const NOT_HOME_ALARM: &[&str] = &[
    "car alarm",
    "car alarms",
    "burglar alarm",
    "burglar alarms",
    "security alarm",
    "security alarms",
    "alarm clock",
    "alarm clocks",
    "alarma del carro",
    "alarma de carro",
    "alarma de mi carro",
    "alarma de un carro",
    "alarma del coche",
    "alarma de coche",
    "alarma de mi coche",
    "alarma de un coche",
    "alarma del auto",
    "alarma de auto",
    "alarma de mi auto",
    "alarma de la camioneta",
    "alarma de mi camioneta",
    "alarma de la troca",
    "alarma de mi troca",
    "alarmas de carros",
    "alarmas de coches",
    "alarma antirrobo",
    "alarma de robo",
    "alarma contra robo",
    "alarma contra robos",
    "alarma del despertador",
];
/// Carbon monoxide named beside a [`NOT_HOME_ALARM`] alarm: a security alarm can sense it, so then
/// no alarm is left out (D-7632). Read anywhere in a word, so a slip of the space bar still counts.
const CO_PARTS: &[&str] = &["monox", "arbon"];
/// The same as whole words ("C.O." folds to "c o"). "Co" is also a company's or a co-op's; that errs
/// toward 911.
const CO_WORDS: &[&str] = &["co", "co2", "c o", "c0", "c02"];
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
    NOT_OUTLET_STEMS,
    NOT_OUTLET,
    CURRENT_STEMS,
    ARTICLES_ES,
    NOT_ELECTRIC,
    ELECTRIC_STEMS,
    BURNERS_ES,
    BURNING,
    NOT_HOME_ALARM,
    CO_PARTS,
    CO_WORDS,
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
    let beeps = text.any_stem(BEEP_WORDS) && home_alarms(&text).any_stem(ALARM_WORDS);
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

/// INT-002: spark plugs, smoke equipment names, stove burners and the verb "tomar" alone do not
/// signal electrical damage (D-982, D-7632).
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
/// included (INT-002, D-7632, L-1655).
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
/// whole when it names carbon monoxide (INT-002, INT-037, D-982, D-7632).
fn home_alarms(text: &Folded) -> Folded {
    let named = |w: &str| CO_PARTS.iter().any(|part| w.contains(part));
    if text.words().any(named) || text.any_whole_phrase(CO_WORDS) {
        return Folded(text.0.clone(), None);
    }
    Folded::new(&text.without(NOT_HOME_ALARM))
}

/// A home alarm or detector going off, or loud with no chirp or beep (INT-002, INT-037, D-982).
fn alarm_going_off(text: &Folded) -> bool {
    let alarms = home_alarms(text);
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
pub(crate) fn quem_word(word: &str) -> bool {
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
