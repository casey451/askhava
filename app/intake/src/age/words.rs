//! The own-age check's word lists: hedges, leads, units, number words and the exclusions' words.
//!
//! Data only, every word folded (lower case, no accents) as the lexer folds her text.
//! Requirements: INT-038.

use super::AgeUnit;

/// Hedges after an `I'm` lead (up to two) or `my age`, folded; `true` marks an N-minus-1 form.
#[rustfmt::skip]
pub(crate) const HEDGES: &[(&str, bool)] = &[
    ("only", false), ("just", false), ("like", false), ("barely", false), ("actually", false),
    ("really", false), ("currently", false), ("still", false), ("literally", false),
    ("kinda", false), ("lowkey", false), ("almost", true), ("nearly", true), ("turning", true),
    ("turnin", true), ("going to be", true), ("going to turn", true), ("gonna be", true),
    ("bout to be", true), ("about to be", true), ("about to turn", true), ("casi", true),
];
/// Hedges before or after `tengo` (D-6102), folded; `casi` is N minus 1.
#[rustfmt::skip]
pub(super) const TENGO_HEDGES: &[(&str, bool)] = &[
    ("solo", false), ("apenas", false), ("solamente", false), ("nomas", false), ("como", false),
    ("casi", true),
];
/// `cumplir` leads, folded; `true` marks a strong lead (any boundary), the rest are N minus 1.
#[rustfmt::skip]
pub(super) const CUMPLIR: &[(&str, bool)] = &[
    ("cumpli", true), ("acabo de cumplir", true), ("voy a cumplir", false),
    ("estoy por cumplir", false), ("casi cumplo", false), ("cumplo", false), ("cumplire", false),
];
/// Words that may follow a bare `I'm N` and still mean the sender's own age (D-6062, D-6102).
#[rustfmt::skip]
pub(super) const AFTER_AGE: &[&str] = &[
    "and", "but", "so", "my", "our", "the", "a", "we", "can", "need", "have", "please", "pls",
    "plz", "i", "help", "now", "rn", "btw", "last", "next", "yesterday", "today", "what", "how",
    "where", "who", "why", "dont", "cant", "mom", "mommy", "dad", "parents", "alone", "nobody",
    "n", "do", "does", "u", "you", "if", "tbh", "idk", "lol", "cuz", "bc", "because", "ok", "tho",
    "im", "is", "thanks", "thx", "home", "soon", "ayer", "hoy", "ahora", "porfa",
];
/// Units that make a number no age (D-6062, D-6090, D-6102), folded.
#[rustfmt::skip]
pub(super) const NON_AGE: &[&str] = &[
    "minutes", "minute", "mins", "min", "hours", "hour", "hrs", "hr", "seconds", "second", "secs",
    "sec", "days", "day", "weeks", "week", "months", "month", "miles", "mile", "mi", "blocks",
    "block", "yards", "yard", "yd", "foot", "feet", "ft", "inches", "inch", "pounds", "pound",
    "lbs", "lb", "dollars", "bucks", "$", "minutos", "horas", "dias", "semanas", "meses", "millas",
    "cuadras", "yardas", "pies", "pulgadas", "libras", "dolares", "%", "percent", "por ciento",
];
/// Exact "now" phrases that are a boundary before a clause end (D-6186).
pub(super) const NOW: &[&str] = &["right now", "at the moment"];
/// Months after `in` or `en`: a birthday-calendar boundary after a future or `I turned` lead
/// (D-6186), folded.
#[rustfmt::skip]
pub(super) const MONTHS: &[&str] = &[
    "january", "february", "march", "april", "may", "june", "july", "august", "september",
    "october", "november", "december", "enero", "febrero", "marzo", "abril", "mayo", "junio",
    "julio", "agosto", "septiembre", "setiembre", "octubre", "noviembre", "diciembre",
];
/// The most separator lexemes (a colon or emoji pieces) one bridge crosses (D-6186).
pub(super) const MAX_SEPS: usize = 3;
/// Marks that are a non-age unit only right after the digits (D-6102).
pub(super) const PRIMES: &[&str] = &["'", "\"", "′", "″"];
/// Age units, folded, read longest first: (full, Spanish, bare for the exclusions).
#[rustfmt::skip]
pub(super) const AGE_UNITS: &[(&str, AgeUnit)] = &[
    ("years of age", EN_FULL), ("years old", EN_FULL), ("year old", EN_FULL), ("yrs old", EN_FULL),
    ("yr old", EN_FULL), ("y . o .", EN_FULL), ("y . o", EN_FULL), ("y / o", EN_FULL),
    ("yo", EN_FULL), ("years", EN_BARE), ("year", EN_BARE), ("yrs", EN_BARE), ("yr", EN_BARE),
    ("anos de edad", ES_FULL), ("anos y medio", ES_BARE), ("ano y medio", ES_BARE),
    ("anos", ES_BARE), ("ano", ES_BARE),
];
const EN_FULL: AgeUnit = AgeUnit::new(true, false, false);
const EN_BARE: AgeUnit = AgeUnit::new(false, false, false);
pub(super) const ES_FULL: AgeUnit = AgeUnit::new(true, true, false);
const ES_BARE: AgeUnit = AgeUnit::new(true, true, true);
/// Number words one to eighteen and uno to dieciocho, with the seseo spellings, folded.
#[rustfmt::skip]
pub(super) const NUMBERS: &[(&str, u32)] = &[
    ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7),
    ("eight", 8), ("nine", 9), ("ten", 10), ("eleven", 11), ("twelve", 12), ("thirteen", 13),
    ("fourteen", 14), ("fifteen", 15), ("sixteen", 16), ("seventeen", 17), ("eighteen", 18),
    ("uno", 1), ("dos", 2), ("tres", 3), ("cuatro", 4), ("cinco", 5), ("seis", 6), ("siete", 7),
    ("ocho", 8), ("nueve", 9), ("diez", 10), ("once", 11), ("onse", 11), ("doce", 12),
    ("dose", 12), ("trece", 13), ("trese", 13), ("catorce", 14), ("catorse", 14), ("quince", 15),
    ("quinse", 15), ("dieciseis", 16), ("diesiseis", 16), ("diecisiete", 17), ("diesisiete", 17),
    ("dieciocho", 18), ("diesiocho", 18), ("diez y seis", 16), ("diez y siete", 17),
    ("diez y ocho", 18),
];
/// Child nouns of the `soy [un|una] <noun> de N` lead, folded.
pub(super) const CHILD_NOUNS: &[&str] = &["nino", "nina", "chico", "chica", "muchacho", "muchacha"];
/// Words right after a bare `años` that make it a duration (D-6087, D-6102); `en` and `asi`
/// are read apart.
#[rustfmt::skip]
pub(super) const DIRECT: &[&str] = &[
    "con", "de", "aqui", "aca", "ahi", "alli", "alla", "desde", "sin", "que", "casado", "casada",
];
/// Words ending like a gerund that are none.
pub(super) const NOT_GERUNDS: &[&str] =
    &["cuando", "ando", "mando", "entiendo", "atiendo", "tiendo"];
/// Clitics a gerund may carry, longest first (AR-23).
pub(super) const CLITICS: &[&str] = &[
    "los", "las", "les", "nos", "me", "te", "se", "lo", "la", "le",
];

/// Adult number words read only as a first claim before a correction ("I'm nineteen but actually
/// 12", D-6237; the tens, D-6213), folded; they give no tier themselves.
#[rustfmt::skip]
pub(super) const ADULT: &[(&str, u32)] = &[
    ("nineteen", 19), ("diecinueve", 19), ("diesinueve", 19), ("twenty", 20), ("veinte", 20),
    ("thirty", 30), ("treinta", 30), ("forty", 40), ("cuarenta", 40), ("fifty", 50),
    ("cincuenta", 50), ("sesenta", 60), ("sixty", 60), ("seventy", 70), ("setenta", 70),
    ("eighty", 80), ("ochenta", 80), ("ninety", 90), ("noventa", 90),
];

/// The roles a joined possessive (`-year-old's`, `yo's`) may name before the end (D-6237), folded.
#[rustfmt::skip]
pub(super) const ROLES: &[&str] = &[
    "parent", "mom", "mother", "dad", "father", "guardian", "teacher", "coach", "babysitter",
    "nanny", "aunt", "uncle", "grandma", "grandpa",
];
/// The comparisons a closed tail reads after an English bare year unit (D-6237), folded; never
/// after `años`, where `tengo 12 años, mayor que mi hermano` is a child's own age.
pub(super) const COMPARE: &[&str] = &["older than", "younger than"];
/// The words that may come before a compared person (D-6237), folded.
#[rustfmt::skip]
pub(super) const DETERMINERS: &[&str] = &[
    "my", "his", "her", "our", "their", "the", "mi", "mis", "su", "sus", "el", "la",
];
/// The people a comparison tail may name before the end (D-6237), folded.
#[rustfmt::skip]
pub(super) const PEOPLE: &[&str] = &[
    "wife", "husband", "brother", "sister", "mom", "mother", "dad", "father", "son", "daughter",
    "cousin", "friend", "neighbor", "partner", "boyfriend", "girlfriend", "boss", "roommate",
    "esposa", "esposo", "hermano", "hermana", "mama", "papa", "hijo", "hija", "primo", "prima",
    "amigo", "amiga", "vecino", "vecina", "novio", "novia", "jefe", "jefa",
];
/// The marks a range tail starts with, any spacing (D-6149, D-6237).
pub(super) const DASHES: &[&str] = &["-", "–", "—", "~", "/"];
