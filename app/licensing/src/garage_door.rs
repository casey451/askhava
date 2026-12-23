//! The garage door half of the handyman block (LIC-005, D-7629): garage door work never goes to a
//! handyman at any price, read from the homeowner's own words in English and Spanish so a wrong
//! trade reading cannot send one.
//!
//! It fails closed: any words naming a garage door count, whatever is said about it, with two ways
//! out. One is work beside the door ("the drywall by the garage door"); the other is paint, a
//! rubber seal or trim ("the weather strip on my garage door"). Neither holds when the same words
//! name a fault or a part under tension. A door fault with a garage or opener nearby counts too
//! ("a bang in the garage and now the door won't open"); a room's door does not. Pure functions
//! over words `handyman` has already folded and split.

use std::ops::Range;

/// The catalog's garage door job types; as a candidate, each blocks a handyman by itself.
const JOB_TYPES: [&[&str]; 5] = [
    &["spring", "repair"],
    &["cable", "or", "track", "repair"],
    &["opener", "repair"],
    &["opener", "replacement"],
    &["door", "replacement"],
];

/// The room, English and Spanish.
const GARAGES: &[&str] = &[
    "garage", "garages", "garaje", "garajes", "cochera", "cocheras",
];
/// A door, English and Spanish ("portón" is the usual word for a garage's).
const DOORS: &[&str] = &["door", "doors", "puerta", "puertas", "porton", "portones"];
/// Parts of a garage door named with the room ("garage spring", "motor de la cochera").
const PARTS: &[&str] = &[
    "spring", "springs", "opener", "openers", "remote", "keypad", "cable", "cables", "roller",
    "rollers", "resorte", "resortes", "muelle", "muelles", "abridor", "motor", "control", "riel",
    "rieles",
];
/// Words that may stand between a verb or a place word and the door.
const FILLERS: &[&str] = &[
    "the", "my", "our", "a", "an", "to", "of", "la", "las", "el", "los", "mi", "su", "nuestra",
    "nuestro", "de", "del", "new",
];
/// Place words: right before the door they say the work is beside it.
const BESIDE: &[&str] = &[
    "by",
    "near",
    "next",
    "above",
    "over",
    "beside",
    "around",
    "behind",
    "junto",
    "cerca",
    "arriba",
    "lado",
    "encima",
    "alrededor",
    "sobre",
];
/// Paint, seal and trim words: work on the door that a handyman may do.
const SURFACE: &[&str] = &[
    "paint",
    "painted",
    "painting",
    "repaint",
    "repainted",
    "repainting",
    "peeling",
    "stain",
    "stained",
    "strip",
    "stripping",
    "weatherstrip",
    "weatherstripping",
    "weatherseal",
    "seal",
    "seals",
    "rubber",
    "sweep",
    "caulk",
    "caulking",
    "draft",
    "trim",
    "molding",
    "pintar",
    "pintada",
    "pintado",
    "pintarla",
    "pintura",
    "burlete",
    "burletes",
    "empaque",
    "empaques",
    "hule",
    "goma",
    "sello",
    "moldura",
    "molduras",
];
/// Words joining a surface word to the door it is on ("the rubber on my garage door").
const PART_OF: &[&str] = &["on", "of", "for", "at", "under", "de", "del", "en", "a"];
/// Repair verbs: right before the door they mean the door itself.
const FIX_VERBS: &[&str] = &[
    "fix",
    "fixing",
    "repair",
    "repairing",
    "replace",
    "replacing",
    "install",
    "installing",
    "adjust",
    "adjusting",
    "arreglar",
    "reparar",
    "componer",
    "cambiar",
    "reemplazar",
    "instalar",
    "ajustar",
];
/// The same after the door ("the garage door needs to be fixed and painted").
const FIXED: &[&str] = &[
    "fix",
    "fixed",
    "fixing",
    "repair",
    "repaired",
    "repairs",
    "replaced",
    "replacing",
    "installed",
    "adjusted",
    "arreglar",
    "reparar",
    "reparacion",
    "cambiar",
];
/// Words that name a fault, an impact or a part under tension.
const FAULTS: &[&str] = &[
    "stuck",
    "jammed",
    "jams",
    "sticks",
    "sticking",
    "crooked",
    "fell",
    "falling",
    "dropped",
    "bent",
    "dent",
    "dents",
    "dented",
    "snapped",
    "reverses",
    "reverse",
    "reversing",
    "halfway",
    "itself",
    "noise",
    "noisy",
    "loud",
    "bang",
    "squeaks",
    "squeaking",
    "grinding",
    "hit",
    "backed",
    "crashed",
    "ran",
    "drove",
    "trapped",
    "pinned",
    "crushed",
    "spring",
    "springs",
    "cable",
    "cables",
    "roller",
    "rollers",
    "hinge",
    "hinges",
    "opener",
    "openers",
    "motor",
    "remote",
    "keypad",
    "sensor",
    "sensors",
    "track",
    "tracks",
    "atorada",
    "atorado",
    "atora",
    "trabada",
    "trabado",
    "traba",
    "chueca",
    "chueco",
    "doblada",
    "doblado",
    "abollada",
    "abollado",
    "cayo",
    "caida",
    "resorte",
    "resortes",
    "muelle",
    "muelles",
    "riel",
    "rieles",
    "rodillo",
    "rodillos",
    "bisagra",
    "bisagras",
    "abridor",
    "sensores",
    "ruido",
    "golpe",
    "choque",
    "choco",
    "regresa",
    "atrapado",
    "atrapada",
    "aplasto",
];
/// Faults read only right beside the door, since the same words describe a seal or a shelf.
const NEXT_TO_FAULTS: &[&str] = &[
    "broken",
    "broke",
    "hanging",
    "rota",
    "roto",
    "quebrada",
    "quebrado",
    "descompuesta",
    "colgando",
];
/// Words that turn a movement into a fault ("won't open", "no sube").
const NEGATIONS: &[&str] = &[
    "wont", "doesnt", "dont", "didnt", "isnt", "arent", "cant", "cannot", "not", "never", "no",
    "stopped", "stops", "quit", "wouldnt",
];
/// The movements of a door.
const MOVES: &[&str] = &[
    "open",
    "opens",
    "opening",
    "close",
    "closes",
    "closing",
    "shut",
    "shuts",
    "go",
    "goes",
    "going",
    "move",
    "moves",
    "moving",
    "lift",
    "lifts",
    "raise",
    "lower",
    "work",
    "works",
    "working",
    "budge",
    "latch",
    "abre",
    "abren",
    "abrir",
    "cierra",
    "cierran",
    "cerrar",
    "sube",
    "suben",
    "subir",
    "baja",
    "bajan",
    "bajar",
    "funciona",
    "funcionan",
    "sirve",
    "jala",
    "mueve",
    "levanta",
    "responde",
];
/// The movements only a door makes, for "my garage won't open".
const OPENINGS: &[&str] = &[
    "open", "opens", "opening", "close", "closes", "closing", "shut", "abre", "abren", "abrir",
    "cierra", "cierran", "cerrar",
];
/// Words before a door that is not the garage's ("the closet door").
const HOUSE_BEFORE: &[&str] = &[
    "side", "entry", "walk", "service", "back", "front", "closet", "kitchen", "bathroom",
    "bedroom", "screen", "storm", "sliding", "patio", "dog", "cabinet", "fridge", "oven", "dryer",
    "washer", "shower", "house", "shed", "car", "truck",
];
/// Words after a door that is not the garage's ("the door to the garage", "door knob").
const HOUSE_AFTER: &[&str] = &[
    "to",
    "into",
    "from",
    "between",
    "knob",
    "handle",
    "de",
    "del",
    "entre",
    "a",
    "al",
    "lateral",
    "principal",
    "trasera",
];
/// What beside a door fault makes it a garage door: the room, the opener or the spring's bang.
const GARAGE_SIGNS: &[&str] = &["garage", "garaje", "cochera", "opener", "abridor", "bang"];

/// How far around a garage door its faults and surfaces are read, in words.
const REACH: usize = 8;
/// How far after a door its own fault is read, in words.
const FAULT_REACH: usize = 6;

/// LIC-005, D-7629: whether these folded request words are garage door work no handyman may take.
#[must_use]
pub(crate) fn in_request(folded: &[String]) -> bool {
    let words = plain(folded);
    let text: Vec<&str> = words.iter().map(String::as_str).collect();
    let named = named_doors(&text).iter().any(|door| door_work(&text, door));
    named || named_part(&text) || garage_wont_open(&text) || fault_in_a_garage(&text)
}

/// LIC-005, D-7629: whether a folded candidate job type is garage door work.
#[must_use]
pub(crate) fn in_candidate(folded: &[String]) -> bool {
    let words = plain(folded);
    let text: Vec<&str> = words.iter().map(String::as_str).collect();
    JOB_TYPES.contains(&text.as_slice()) || !named_doors(&text).is_empty() || named_part(&text)
}

/// The words without apostrophes, so "won't" and "wont" are one word.
fn plain(folded: &[String]) -> Vec<String> {
    folded.iter().map(|w| w.replace('\'', "")).collect()
}

/// Whether `list` holds `word`.
fn is(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// Whether any of `words` is in `list`.
fn any(words: &[&str], list: &[&str]) -> bool {
    words.iter().any(|w| is(list, w))
}

/// The words of `text` in `range`, cut to its length.
fn part<'a, 'b>(text: &'a [&'b str], range: Range<usize>) -> &'a [&'b str] {
    let end = range.end.min(text.len());
    &text[range.start.min(end)..end]
}

/// Every garage door the words name: "garage door", "garagedoor", "overhead door", "door of the
/// garage", "puerta nueva de la cochera".
fn named_doors(text: &[&str]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for (i, word) in text.iter().enumerate() {
        let next = text.get(i + 1).copied().unwrap_or_default();
        if matches!(*word, "garagedoor" | "garagedoors") {
            found.push(i..i + 1);
        } else if (is(GARAGES, word) || *word == "overhead") && is(&DOORS[..2], next) {
            found.push(i..i + 2);
        } else if is(DOORS, word)
            && let Some(end) = of_the_garage(text, i + 1)
        {
            found.push(i..end);
        }
    }
    found
}

/// Where "of the garage" ends when it starts at `at` or one word later ("nueva de la cochera").
fn of_the_garage(text: &[&str], at: usize) -> Option<usize> {
    let of = |i: &usize| matches!(text.get(*i), Some(&("of" | "de" | "del")));
    let start = [at, at + 1].into_iter().find(of)?;
    let garage = (start + 1..text.len()).find(|i| !is(FILLERS, text[*i]))?;
    is(GARAGES, text[garage]).then_some(garage + 1)
}

/// A part named with the room or by its own name: "garage spring", "torsion spring", "resorte de
/// la cochera".
fn named_part(text: &[&str]) -> bool {
    text.iter().enumerate().any(|(i, word)| {
        let next = text.get(i + 1).copied().unwrap_or_default();
        (is(GARAGES, word) && is(PARTS, next))
            || (*word == "torsion" && matches!(next, "spring" | "springs"))
            || (is(PARTS, word) && of_the_garage(text, i + 1).is_some())
    })
}

/// Whether what is said about the garage door at `door` is work on the door itself.
fn door_work(text: &[&str], door: &Range<usize>) -> bool {
    let around = part(text, door.start.saturating_sub(REACH)..door.end + REACH);
    let beside_door = [
        part(text, door.start.saturating_sub(1)..door.start),
        part(text, door.end..door.end + 2),
    ];
    if has_fault(around) || beside_door.iter().any(|w| any(w, NEXT_TO_FAULTS)) {
        return true;
    }
    let before = text[..door.start].iter().rev();
    let lead = before.copied().find(|w| !is(FILLERS, w));
    if lead.is_some_and(|w| is(BESIDE, w)) {
        return false;
    }
    !any(around, SURFACE) || fixes_the_door(text, door, lead) || new_door(text, door)
}

/// A fault, an impact or a part under tension, or a movement the door will not make.
fn has_fault(words: &[&str]) -> bool {
    any(words, FAULTS) || wont(words, MOVES)
}

/// A negation with one of `moves` in the three words after it: "won't open", "no se abre".
fn wont(words: &[&str], moves: &[&str]) -> bool {
    words
        .iter()
        .enumerate()
        .any(|(i, w)| is(NEGATIONS, w) && any(part(words, i + 1..i + 4), moves))
}

/// Whether a repair verb names the door and not its paint, seal or trim: "fix the garage door and
/// paint it", "the garage door needs to be fixed and painted". "The rubber on the garage door needs
/// to be replaced" names the rubber.
fn fixes_the_door(text: &[&str], door: &Range<usize>, lead: Option<&str>) -> bool {
    let after = part(text, door.end..door.end + 5);
    let surface_next = after
        .first()
        .is_some_and(|w| *w == "weather" || is(SURFACE, w));
    if lead.is_some_and(|w| is(FIX_VERBS, w)) && !surface_next {
        return true;
    }
    let before = part(text, door.start.saturating_sub(REACH)..door.start);
    let on_the_door = any(before, SURFACE)
        && before
            .iter()
            .rev()
            .find(|w| !is(&["the", "my", "our", "la", "el", "mi"], w))
            .is_some_and(|w| is(PART_OF, w));
    let fixed = after.iter().position(|w| is(FIXED, w));
    !on_the_door && fixed.is_some_and(|at| !any(&after[..at], SURFACE))
}

/// Whether the words ask for a new garage door, not for paint or a seal on one.
fn new_door(text: &[&str], door: &Range<usize>) -> bool {
    let new = |i: usize| matches!(text.get(i), Some(&("new" | "nueva" | "nuevo")));
    let named_new = (door.start > 0 && new(door.start - 1)) || new(door.end);
    named_new
        && !any(
            part(text, door.start.saturating_sub(4)..door.start),
            SURFACE,
        )
}

/// "My garage won't open", "la cochera no abre", "no abre el garaje": the room said for its door.
/// "The window in the garage won't open" is not the room.
fn garage_wont_open(text: &[&str]) -> bool {
    text.iter().enumerate().any(|(i, word)| {
        if !is(GARAGES, word) {
            return false;
        }
        let lead = text[..i]
            .iter()
            .rev()
            .copied()
            .find(|w| !is(FILLERS, w) || matches!(*w, "of" | "de" | "del" | "to"));
        let inside =
            lead.is_some_and(|w| matches!(w, "in" | "on" | "of" | "en" | "de" | "del" | "to"));
        let negated = text.get(i + 1).is_some_and(|w| is(NEGATIONS, w));
        let after = negated && wont(part(text, i + 1..i + 4), OPENINGS);
        let before = lead.is_some_and(|w| is(OPENINGS, w))
            && wont(part(text, i.saturating_sub(4)..i), OPENINGS);
        !inside && (after || before)
    })
}

/// A door fault with the garage, its opener or a bang nearby, when the door is not named as a
/// room's; and "the door reverses", which only a garage door does.
fn fault_in_a_garage(text: &[&str]) -> bool {
    text.iter().enumerate().any(|(i, word)| {
        let before = i.checked_sub(1).map_or("", |b| text[b]);
        let after = text.get(i + 1).copied().unwrap_or_default();
        let named = is(GARAGES, before) || before == "overhead";
        if !is(DOORS, word) || named || is(HOUSE_BEFORE, before) || is(HOUSE_AFTER, after) {
            return false;
        }
        let near = part(text, i.saturating_sub(REACH)..i + REACH);
        let fault = part(text, i.saturating_sub(3)..i + 1 + FAULT_REACH);
        matches!(after, "reverses" | "reversing") || (any(near, GARAGE_SIGNS) && has_fault(fault))
    })
}
