//! The plain-code scrubber and `ScrubbedText` (AI-002, AI-003, AI-004, AI-020; D-146, D-373, D-800).
//!
//! Every text bound for the AI, homeowner or business (quote wording too, D-373), passes
//! [`scrub`] first. It matches on a normalized copy: NFKC, Unicode format characters (category Cf,
//! the tag block included) removed, Arabic-Indic and Devanagari digits read as ASCII digits, curly
//! apostrophes made straight (AI-020). It then removes, each run replaced by [`REMOVED`]: up to two
//! words after "this is", "my name is", "I'm", "im", "it's", "soy", "me llamo" or "mi nombre es"
//! unless the first is a common word (D-146); any phone-shaped run of 7 or more digits, digits and
//! English or Spanish number words mixed ("nine two eight", "9two8", "twenty-eight", "double
//! five", "555-O1l2"); emails, "at"/"dot" spelled emails, @handles, links and bare domains; street
//! numbers with their street names or a capitalised name ("2150 Mesquite"); gate codes;
//! sign-off names; and the vault name and every name the person stated earlier (AI-003, AI-020).
//! No word of `messaging`'s opt-out, HELP and START lists ([`NEVER_A_NAME`]) is ever cut, kept or
//! removed as a name, so an opt-out after a name is still heard (CON-010, D-2621).
//! [`ScrubbedText`] has a private field and no public constructor, so only this crate can make one
//! and `ai` never receives unscrubbed text (AI-004; `tests/security/ui/forge_scrubbed_text.rs`).

use std::collections::HashSet;
use std::fmt;

use secrecy::{ExposeSecret, SecretString};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// What replaces each removed run of words.
pub const REMOVED: &str = "[removed]";

/// The default common-words list (AI-002, D-146, D-800): a word after "I'm" and the like that is
/// on it is kept, so "I'm having a leak" keeps every word. The owner's setting replaces it.
pub const DEFAULT_COMMON_WORDS: &[&str] = &[
    "a",
    "an",
    "the",
    "and",
    "or",
    "but",
    "not",
    "no",
    "so",
    "very",
    "really",
    "just",
    "also",
    "still",
    "here",
    "there",
    "home",
    "back",
    "out",
    "in",
    "on",
    "at",
    "of",
    "to",
    "for",
    "with",
    "from",
    "about",
    "by",
    "up",
    "down",
    "off",
    "over",
    "sorry",
    "sure",
    "ok",
    "okay",
    "fine",
    "good",
    "great",
    "glad",
    "happy",
    "ready",
    "available",
    "interested",
    "looking",
    "having",
    "getting",
    "going",
    "trying",
    "wondering",
    "calling",
    "texting",
    "writing",
    "asking",
    "needing",
    "hoping",
    "leaving",
    "moving",
    "selling",
    "buying",
    "renting",
    "new",
    "owner",
    "homeowner",
    "renter",
    "tenant",
    "landlord",
    "broken",
    "leaking",
    "dripping",
    "running",
    "stuck",
    "making",
    "been",
    "done",
    "gone",
    "hot",
    "cold",
    "warm",
    "too",
    "again",
    "now",
    "today",
    "tomorrow",
    "tonight",
    "late",
    "early",
    "my",
    "your",
    "our",
    "his",
    "her",
    "their",
    "it",
    "its",
    "this",
    "that",
    "is",
    "was",
    "be",
    "me",
    "you",
    "he",
    "she",
    "we",
    "they",
    "what",
    "when",
    "where",
    "why",
    "how",
    "all",
    "some",
    "any",
    "probably",
    "maybe",
    "actually",
    "currently",
    "never",
    "always",
    "urgent",
    "emergency",
    "worried",
    "afraid",
    "concerned",
    "free",
    "away",
    "busy",
    "outside",
    "inside",
    "upstairs",
    "downstairs",
    "like",
    "call",
    "please",
    "thanks",
    "el",
    "la",
    "los",
    "las",
    "un",
    "una",
    "de",
    "del",
    "y",
    "o",
    "que",
    "en",
    "con",
    "por",
    "para",
    "muy",
    "si",
    "sí",
    "aquí",
    "dueño",
    "dueña",
    "inquilino",
    "inquilina",
    "nuevo",
    "nueva",
    "propietario",
    "propietaria",
    "bien",
    "mal",
    "tan",
];

const TRIGGERS: &[&[&str]] = &[
    &["this", "is"],
    &["my", "name", "is"],
    &["my", "name's"],
    &["i'm"],
    &["im"],
    &["i", "am"],
    &["it's"],
    &["call", "me"],
    &["soy"],
    &["me", "llamo"],
    &["mi", "nombre", "es"],
];
/// Name phrases that are also everyday job words ("its compressor died", "it is rusty"): a
/// trigger only right after a greeting ("Hey its steve", "Hi, it is Steve", D-3317).
const LOOSE_TRIGGERS: &[&[&str]] = &[&["it", "is"], &["its"]];
/// Greetings that make a loose trigger or a one-word "<name> here" a name phrase (D-3317).
const GREETINGS: &[&str] = &["hi", "hey", "hello", "hiya", "howdy", "hola", "buenas"];
/// Words never cut as a stated or sign-off name, remembered as one or removed as one, a vault name
/// word included (CON-010, CON-013, CON-035, AI-020, D-2621): every word of `messaging`'s opt-out
/// phrases and of its sole opt-out, HELP and START words, English and Spanish, folded (lower case,
/// no accents, no apostrophes). `privacy` may not depend on `messaging`, so the list is kept here;
/// `tests/integration/tests/optout_after_name.rs` fails when a word of messaging's lists is missing.
pub const NEVER_A_NAME: &[&str] = &[
    "stop",
    "stopall",
    "unsubscribe",
    "cancel",
    "end",
    "revoke",
    "optout",
    "quit",
    "parar",
    "alto",
    "cancelar",
    "baja",
    "opt",
    "out",
    "start",
    "unstop",
    "help",
    "info",
    "ayuda",
    "texting",
    "messaging",
    "sending",
    "dont",
    "do",
    "not",
    "text",
    "texts",
    "me",
    "no",
    "more",
    "remove",
    "take",
    "off",
    "escriban",
    "manden",
    "mensajes",
    "ya",
    "quiero",
    "dejen",
    "de",
    "escribirme",
    "quitenme",
    "la",
    "lista",
];
const SIGN_OFFS: &[&str] = &[
    "thanks",
    "thx",
    "regards",
    "cheers",
    "gracias",
    "saludos",
    "atentamente",
    "sincerely",
];
/// Sign-offs that are also everyday words ("best price"): a cue only with a comma after them.
const COMMA_SIGN_OFFS: &[&str] = &["best"];
/// TD-AI-33's first list (AI-002, INT-038, D-6062, D-6087, D-6090, D-6102), folded like
/// [`never_a_name`]: number words and age hedges never cut as a stated name or removed as a vault
/// or remembered one, whatever the common-words setting holds. Code, not a setting.
const AGE_WORDS: &[&str] = &[
    "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen",
    "sixteen seventeen eighteen nineteen uno dos tres cuatro cinco seis siete ocho nueve diez",
    "once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve onse dose trese",
    "catorse quinse diesiseis diesisiete diesiocho",
    "only just like almost nearly barely turning attending actually really currently going under",
    "in a un una solo apenas casi menor gonna bout turnin literally kinda lowkey still about even",
    "underage estudiante not-even",
];
/// The number-word lines of [`AGE_WORDS`]; the rest are hedges (D-6090).
const AGE_NUMBER_LINES: usize = 4;
/// T911's age guard (INT-038, D-6090, D-6102): the words between an own-age or own-school lead
/// and its number besides the hedges ("my age is 12"); the grade, school and minor words that end
/// a form; the words after its number ("12 years old"); and the words after which a period ends no
/// sentence ("123 N. Test St", AR-04; "no" and "num" only before digits, Fable G1).
const FORM_WORDS: &[&str] = &[
    "am is es be to de la el en turned cumplir cumpli age edad not go attend nino nina chico",
    "chica muchacho muchacha yet solamente",
];
const SCHOOL_WORDS: &[&str] = &[
    "grade grado school primaria secundaria secu prepa preparatoria bachillerato kindergarten",
    "elementary middle high junior freshman sophomore grader schooler minor menor underage",
    "student first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth",
    "primer primero segundo tercer tercero cuarto quinto sexto septimo octavo noveno decimo",
    "undecimo duodecimo",
];
const TAIL_WORDS: &[&str] = &["years year yrs yr ano anos old de edad"];
const ORDINAL_ENDINGS: &[&str] = &[
    "st", "nd", "rd", "th", "o", "ro", "do", "er", "to", "mo", "vo",
];
const ABBREVIATIONS: &[&str] = &[
    "st ave dr rd ln blvd ct pl cir ter pkwy hwy trl mr mrs ms apt ste ne nw se sw mt jr sr ft lk",
    "mtn sta sto gral av",
];
/// TD-AI-33's second list (AI-003, INT-038, D-6087, D-6090, D-6102), folded: the other words the
/// INT-038 stop (T898) and its pickup exemptions (T912) read. Never removed as a vault or
/// remembered name; after a trigger kept as a second word (AR-01 in [`second_kept`]).
const READ_WORDS: &[&str] = &[
    "im my mi age edad turned tengo soy minor student junior high middle elementary kindergarten",
    "school grade grado primaria secundaria prepa preparatoria bachillerato nino nina chico chica",
    "muchacho muchacha ano anos years year old yrs yr yo estoy voy attend acabo cumplir cumpli cumplire",
    "am is es go to at of en el este momento older younger sober married la but pero realidad",
    "not yet be now rn btw last yesterday today please help casa freshman sophomore pick drop",
    "recoger dejar por para con de next pls plz and so our the we can need have i lol cuz bc",
    "because ok tho thanks thx home soon ayer hoy ahora porfa ill will turn on what how where who",
    "why dont cant mom mommy dad parents alone nobody n do does u you if tbh idk hace secu vengo",
    "vine paso pickup pick-up drop-off dropoff solamente nomas como los cumplo medio ya y aqui aca",
    "ahi alli alla desde asi sin que casado casada sola solita months meses iam maybe or half",
    "grader schooler todavia escuela estudio ando jr hs graduation into behind ago away late out",
    "from with minute minutes min mins hour hours hr hrs second seconds sec secs day days week",
    "weeks month mile miles block blocks yard yards yd foot feet ft inch inches pound pounds lb",
    "lbs dollars bucks minutos horas dias semanas millas cuadras yardas pies pulgadas libras",
    "dolares percent ciento first third fourth fifth sixth seventh eighth ninth tenth eleventh",
    "twelfth primer primero segundo tercer tercero cuarto quinto sexto septimo octavo noveno",
    "decimo undecimo duodecimo recojo dejo llevo traigo porque cuando si mientras quien otro",
    "otra otros otras hijo hija hijos hijas hijastro hijastra hijastros hijastras esposa esposo",
    "marido mujer suegra suegro alumno alumna alumnos alumnas estudiantes ahorita luego rapido",
    "tambien viene vienen va mama nuestro nuestra nuestros nuestras unos unas hijito hijita hijitos",
    "hijitas mijo mija mijos mijas nietito nietita nietitos nietitas ninito ninita ninitos ninitas",
];
/// The T898 and T912 lead words (D-6102): a first word after a trigger or sign-off that is one
/// is never cut, so "Thanks, I'm 11" and "Gracias, cumplí 12" keep their lead.
const AGE_LEADS: &[&str] = &[
    "im", "i", "iam", "ill", "my", "mi", "age", "edad", "tengo", "yo", "cumpli", "acabo", "cumplo",
    "casi", "estoy", "voy", "ando", "estudio", "soy", "turned", "cumplire",
];
/// The T898 age units that, right after a second word, mark it as part of an age (AR-01).
const AGE_UNITS: &[&str] = &["years", "year", "yrs", "yr", "yo", "ano", "anos"];
/// Number words and the digits each spells; a tens word ("twenty", "veinte") spells two digits,
/// its zero taken by a unit word joined to it ("twenty-eight" is 28).
const NUMBER_WORDS: &[(&str, &str)] = &[
    ("zero", "0"),
    ("cero", "0"),
    ("oh", "0"),
    ("one", "1"),
    ("uno", "1"),
    ("two", "2"),
    ("dos", "2"),
    ("three", "3"),
    ("tres", "3"),
    ("four", "4"),
    ("cuatro", "4"),
    ("five", "5"),
    ("cinco", "5"),
    ("six", "6"),
    ("seis", "6"),
    ("seven", "7"),
    ("siete", "7"),
    ("eight", "8"),
    ("ocho", "8"),
    ("nine", "9"),
    ("nueve", "9"),
    ("ten", "10"),
    ("diez", "10"),
    ("eleven", "11"),
    ("once", "11"),
    ("twelve", "12"),
    ("doce", "12"),
    ("thirteen", "13"),
    ("trece", "13"),
    ("fourteen", "14"),
    ("catorce", "14"),
    ("fifteen", "15"),
    ("quince", "15"),
    ("sixteen", "16"),
    ("seventeen", "17"),
    ("eighteen", "18"),
    ("nineteen", "19"),
    ("twenty", "20"),
    ("veinte", "20"),
    ("veinti", "20"),
    ("thirty", "30"),
    ("treinta", "30"),
    ("forty", "40"),
    ("cuarenta", "40"),
    ("fifty", "50"),
    ("cincuenta", "50"),
    ("sixty", "60"),
    ("sesenta", "60"),
    ("seventy", "70"),
    ("setenta", "70"),
    ("eighty", "80"),
    ("ochenta", "80"),
    ("ninety", "90"),
    ("noventa", "90"),
];
/// "double five" is 55, "triple oh" is 000 (AI-020).
const MULTIPLIERS: &[(&str, usize)] = &[("double", 2), ("doble", 2), ("triple", 3)];
const TLDS: &[&str] = &[
    "com", "net", "org", "edu", "gov", "us", "io", "co", "mx", "info", "biz", "me", "app", "dev",
];
const STREET_SUFFIXES: &[&str] = &[
    "st",
    "street",
    "ave",
    "avenue",
    "way",
    "dr",
    "drive",
    "rd",
    "road",
    "ln",
    "lane",
    "blvd",
    "boulevard",
    "ct",
    "court",
    "pl",
    "place",
    "cir",
    "circle",
    "ter",
    "terrace",
    "pkwy",
    "parkway",
    "hwy",
    "highway",
    "trl",
    "trail",
    "loop",
];
const STREET_PREFIXES: &[&str] = &["calle", "avenida", "camino"];
const CODE_CUES: &[&str] = &["code", "codigo", "código", "gate", "pin", "clave", "portón"];
const AT_WORDS: &[&str] = &["at", "arroba"];
/// Words that join a spoken digit run ("928 dash 555 dash 0134", D-2622).
const SPOKEN_SEPARATORS: &[&str] = &["dash", "guion", "guión", "space", "espacio"];
/// Words before a bare house number that put an address next ("i live at 2150 mesquite", "mi
/// casa es 2150 mesquite"; D-3314, D-4327).
#[rustfmt::skip]
const HOUSE_CUES: &[&str] = &[
    "at", "live", "address", "is", "vivo", "dirección", "direccion", "casa", "es",
];
/// "en" and "el" cue a house only after "vivo" or "estoy" ("estoy en el 3301", D-4327).
const PLACE_WORDS: &[&str] = &["en", "el"];
/// The cues that name an address, after which a house number joins its street across a period
/// ("Address: 1234. Test", D-6166).
const ADDRESS_CUES: &[&str] = &["address", "dirección", "direccion", "domicilio"];
const PLACE_VERBS: &[&str] = &["vivo", "estoy"];
/// The reply and command words the texting code reads, which the all-caps rule never takes as a
/// street name ("CLOSE 1042 YES", D-4327). `privacy` may not depend on those crates, so this is
/// a copy of: `businesses::consent` `COMMAND_WORDS`; `messaging::rules` `PROVIDER_OPT_OUT_WORDS`
/// and `RESUBSCRIBE_WORDS` (both checked by `tests/integration/tests/scrub_reply_words.rs`); the
/// help words of `server::inbound_text`; the card replies of `intake::summary_step`; the check-in
/// answers of `jobs::followups`; "close"/"cerrar" (`intake::rules`) and "list"/"lista"
/// (`intake::handlers`). A word missing here is only over-scrubbed, never kept as an address.
#[rustfmt::skip]
pub const REPLY_WORDS: &[&str] = &[
    "confirm", "confirmar", "yes", "si", "sí", "hold", "espera", "away", "ausente", "pause",
    "pausa", "resume", "reanudar", "busy", "ocupado", "start", "unstop", "link", "stop", "stopall",
    "unsubscribe", "cancel", "end", "revoke", "optout", "quit", "parar", "alto", "cancelar",
    "baja", "help", "info", "ayuda", "send", "ok", "enviar", "edit", "cambiar", "problem",
    "problema", "done", "listo", "no", "later", "mas", "más", "tarde", "ongoing", "continuo",
    "other", "otro", "close", "cerrar", "list", "lista",
];
/// Measures after a number that make it a size, not a house ("is 1500 square feet").
#[rustfmt::skip]
const MEASURES: &[&str] = &[
    "square", "sq", "sqft", "feet", "foot", "ft", "inch", "inches", "gallon", "gallons", "gal",
    "dollars", "bucks", "watts", "volts", "amps", "btu", "pounds", "lbs", "miles", "years",
    "degrees", "psi", "cfm", "tons", "yards", "meters", "metros", "pies", "pesos", "dolares",
    "dollar", "usd", "watt", "volt", "amp", "kw", "kwh", "kva", "hp", "sf", "sqm", "gpm", "gph",
    "mph", "pound", "lb", "mile", "year", "yrs", "degree", "ton", "yard", "meter", "metro", "pie",
    "mm", "cm", "cuadrados", "galones", "años", "voltios", "grados", "libras", "pulgadas",
    "millas", "dólares",
];
/// How many words after a code cue its digits may start, and how far a spaced run may reach.
const CODE_REACH: usize = 3;
const DOT_WORDS: &[&str] = &["dot", "punto"];
/// Words that may join two digit runs into one phone number ("928 and 555 and 0142", D-4765).
const CONNECTORS: &[&str] = &["y", "and", "then", "luego"];
/// The only totals a connector-joined run may have: a phone number's 7, 10 or 11 digits (D-4765).
const PHONE_LENGTHS: &[usize] = &[7, 10, 11];
/// The marks that turn a digit into a keycap emoji: variation selector 16 and the enclosing keycap.
const KEYCAP_MARKS: &[char] = &['\u{FE0F}', '\u{20E3}'];

/// Text that passed [`scrub`]; the only text type `ai` accepts (AI-004). Its field is private and
/// it has no public constructor, so no other crate can build one (`forge_scrubbed_text.rs`).
#[derive(Clone, PartialEq, Eq)]
pub struct ScrubbedText {
    text: String,
}

/// AI-004, PRIV-016 (CR-VAULT V08, D-6391): a fixed redacted form, so no processed word reaches a
/// log or panic message through `{:?}`.
impl fmt::Debug for ScrubbedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ScrubbedText([redacted])")
    }
}

impl ScrubbedText {
    /// The scrubbed words, for the AI request body or `messaging.inbox`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// The words a stated name is checked against (AI-002, D-146), lower-cased.
#[derive(Debug, Clone)]
pub struct CommonWords(HashSet<String>);

impl CommonWords {
    /// The list from the owner's setting.
    pub fn new<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        Self(words.into_iter().map(str::to_lowercase).collect())
    }

    fn has(&self, word: &str) -> bool {
        self.0.contains(word)
    }
}

impl Default for CommonWords {
    fn default() -> Self {
        Self::new(DEFAULT_COMMON_WORDS.iter().copied())
    }
}

/// The names a person stated earlier in this conversation, carried from turn to turn by the
/// caller without being readable outside `privacy` (AI-020). `Debug` shows only a count.
#[derive(Default)]
pub struct NameMemory {
    names: Vec<SecretString>,
}

impl fmt::Debug for NameMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NameMemory({} redacted)", self.names.len())
    }
}

/// What the scrubber knows about the person besides the text (AI-003, AI-020).
#[derive(Debug)]
pub struct Known<'a> {
    /// The common-words list (AI-002).
    pub common: &'a CommonWords,
    /// The homeowner's name from the vault, if any (AI-003).
    pub vault_name: Option<&'a SecretString>,
}

struct Token {
    text: String,
    key: String,
    /// Whether a line break follows the token (a sentence end, D-6090).
    brk: bool,
}

/// Scrubs `raw` and remembers any name it states in `memory` (AI-002, AI-003, AI-020). Removes
/// stated names, every vault and remembered name, phone-shaped numbers in any spelling, emails,
/// handles, links, bare domains, street numbers and gate codes.
pub fn scrub(raw: &str, known: &Known<'_>, memory: &mut NameMemory) -> ScrubbedText {
    let tokens = tokenize(&normalize(raw));
    let guard = age_guard(&tokens);
    let mut cut = vec![false; tokens.len()];
    mark_contacts(&tokens, &mut cut);
    mark_digit_runs(&tokens, &guard, &mut cut);
    mark_spelled_emails(&tokens, &guard, &mut cut);
    mark_streets(&tokens, known.common, &guard, &mut cut);
    mark_bare_houses(&tokens, known.common, &guard, &mut cut);
    mark_codes(&tokens, &guard, &mut cut);
    let stated = mark_stated(&tokens, known.common, &mut cut);
    for part in stated.iter().flat_map(|name| name_parts(name)) {
        if !memory.names.iter().any(|n| n.expose_secret() == part) {
            memory.names.push(SecretString::from(part));
        }
    }
    mark_known(&tokens, known, memory, &mut cut);
    ScrubbedText {
        text: render(&tokens, &cut),
    }
}

/// Every invisible formatting character, `core`'s one list (D-7425); `messaging` reads it too.
pub use askhava_core::api::is_invisible as is_format;
/// NFKC, invisible characters dropped, every script's digits as ASCII, curly apostrophes
/// straight, every dash and the minus sign as `-` ("12–34" is a code, AI-020, D-6166) and the
/// ideographic full stop as `.`: `core`'s one normalization (`askhava_core::api::unify_text`),
/// which every text screen reads through, so the scrubber, [`crate::models::phone_shaped`] and
/// the AI, business and quote screens never disagree on a spelling (D-7425). So "৯২৮" reads
/// "928", "928‒555" and "12―34" are one run, and a joiner or selector inside a word leaves it
/// whole. The scrub cuts on this copy and returns it, so what it checked is what the AI sees
/// (AI-002, AI-020).
/// Before D-7425 its own short lists missed Bengali or Thai digits, a figure dash and a combining
/// grapheme joiner (Hermes L-0886, L-0887, L-2601); `phone_shaped`'s joiners are dashes (D-6388).
pub(crate) fn normalize(raw: &str) -> String {
    askhava_core::api::unify_text(raw)
}

/// The whitespace-split words of `text`, each noting whether a line break follows it (D-6090).
fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    for line in text.split([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ]) {
        if let Some(last) = tokens.last_mut() {
            last.brk = true;
        }
        let token = |t: &str| Token {
            text: t.to_owned(),
            key: key_of(t),
            brk: false,
        };
        tokens.extend(line.split_whitespace().map(token));
    }
    tokens
}

/// Whether a sentence ends after token `j` by `.`, `?` or `!` (D-6090, D-6102): never a period
/// after a [`short`] word.
fn stops(tokens: &[Token], j: usize) -> bool {
    let t = &tokens[j];
    let trail = &t.text[t
        .text
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .len()..];
    trail.contains(['?', '!']) || (trail.contains('.') && !short(tokens, j))
}

/// Whether token `j` is a one-letter word, an [`ABBREVIATIONS`] word, or "No."/"Núm."/"num"
/// before digits, after which a period ends no sentence (D-6090, D-6102).
fn short(tokens: &[Token], j: usize) -> bool {
    let word = fold(&tokens[j].key);
    let digits_next = tokens
        .get(j + 1)
        .is_some_and(|n| n.key.starts_with(|c: char| c.is_ascii_digit()));
    (word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
        || on(ABBREVIATIONS, &word)
        || (["no", "num"].contains(&word.as_str()) && digits_next)
}

/// Whether a street or house scan may step from token `j` to `j + 1` (AI-002, INT-038, D-6090):
/// never onto or off a guarded token; across a sentence end only right after the scan's own cue
/// (`cued`); across a line break also when either side is a house number ("123\nTest St") or
/// after a [`short`] word ("1234 N.\nTest St", D-6166).
fn joins(tokens: &[Token], guard: &[bool], j: usize, cued: bool) -> bool {
    let number = |k: usize| is_house_number(&tokens[k].key);
    let wrap = !tokens[j].brk || number(j) || number(j + 1) || short(tokens, j);
    let open = !stops(tokens, j) && wrap;
    !guard[j] && !guard[j + 1] && (cued || open)
}

/// Whether a house number at `j` may join the street word after it across a period (not a `?`
/// or `!`) or a line break: "1234. Test St", "Address: 1234. Test" (AI-002, D-6166).
fn house_edge(tokens: &[Token], guard: &[bool], j: usize) -> bool {
    !guard[j] && !guard[j + 1] && !tokens[j].text.contains(['?', '!'])
}

/// The tokens of each own-age or own-school form (INT-038, AI-002, D-6090, D-6102, D-6166): an
/// [`AGE_LEADS`] word, the words after it ([`form_anchor`]), then a [`child_age`] number, an
/// age number word, a digit ordinal or a [`SCHOOL_WORDS`] word, and its [`TAIL_WORDS`]; or a
/// leadless child age with a full age unit right after it ("12 years old"). The street, house,
/// code, digit-run and spelled-email passes never take a guarded token, so the age reaches T898.
/// A number whose digits only reach a phone with the digits after it yields ([`yields`]).
fn age_guard(tokens: &[Token]) -> Vec<bool> {
    let mut guard = vec![false; tokens.len()];
    let ahead = runs_ahead(tokens);
    let word = |k: usize| tokens.get(k).map(|t| fold(&t.key)).unwrap_or_default();
    let open = |k: usize| !stops(tokens, k) && !tokens[k].brk;
    for i in 0..tokens.len() {
        let unit = AGE_UNITS.contains(&word(i + 1).as_str()) && word(i + 1) != "yo";
        let Some((found, hole)) = (if age_lead(&word(i)) {
            form_anchor(tokens, i)
        } else {
            (age_number(&word(i)) && unit && open(i)).then_some((i, None))
        }) else {
            continue;
        };
        let mut end = found + 1;
        let tail = |k: usize| on(TAIL_WORDS, &word(k)) || on(SCHOOL_WORDS, &word(k));
        while end < tokens.len().min(found + 4) && open(end - 1) && tail(end) {
            end += 1;
        }
        if yields(tokens, &ahead, found) {
            end = found;
        }
        let hole = hole.unwrap_or(end);
        guard[i..hole.min(end)].fill(true);
        guard[(hole + 1).min(end)..end].fill(true);
    }
    guard
}

/// For each token, the digits of the number run starting there up to its first sentence end or
/// line break (as [`digit_run`] counts them), and whether that run is a comma list of child ages
/// ("13, 14, 15"); a [`CONNECTORS`] word before digits carries the count on, as
/// [`connected`] joins runs ("I'm 15 and 5 0142"); one backward pass, so the guard stays linear
/// (D-6166, D-6178).
fn runs_ahead(tokens: &[Token]) -> Vec<(usize, bool)> {
    let mut ahead = vec![(0, true); tokens.len() + 1];
    let ends = |k: usize| stops(tokens, k) || tokens[k].brk;
    for k in (0..tokens.len()).rev() {
        let next = if ends(k) { (0, true) } else { ahead[k + 1] };
        let key = tokens[k].key.as_str();
        let repeat = MULTIPLIERS.iter().find(|(w, _)| *w == key);
        ahead[k] = match (repeat, digit_form(key)) {
            (Some(&(_, n)), _) => {
                let first = tokens.get(k + 1).and_then(|t| digit_form(&t.key));
                let more = if ends(k) {
                    0
                } else {
                    first.map_or(0, |d| d.len())
                };
                (next.0 + more * (n - 1), false)
            }
            (None, Some(d)) => {
                let item = listed(&d) && (next.0 == 0 || tokens[k].text.ends_with(','));
                (next.0 + d.len(), next.1 && item)
            }
            (None, None) if spoken_gap(key) => (next.0, false),
            (None, None) if CONNECTORS.contains(&key) && next.0 > 0 => next,
            (None, None) => (0, true),
        };
    }
    ahead
}

/// Whether the digits `d` are a child age from 1 to 19 without a leading zero (D-6174).
fn listed(d: &str) -> bool {
    !d.starts_with('0') && d.parse::<u32>().is_ok_and(|v| (1..=19).contains(&v))
}

/// Whether the age number at `found` yields to the number run after it (AI-002, D-6166, D-6176):
/// the run's digits up to a sentence end are under seven on their own but reach seven with the
/// number's own, unless the run is a comma list of child ages ("I'm 12, 13, 14, 15?") whose digits
/// with the number's are not exactly seven, the one total a whole phone fits ("I'm 5, 5, 5, 5, 1,
/// 4, 2" yields).
fn yields(tokens: &[Token], ahead: &[(usize, bool)], found: usize) -> bool {
    let own = digit_form(&tokens[found].key).map_or(0, |d| d.len());
    let ends = stops(tokens, found) || tokens[found].brk;
    let (after, list) = if ends { (0, true) } else { ahead[found + 1] };
    let listed = list && tokens[found].text.ends_with(',') && own + after != 7;
    own > 0 && after < 7 && own + after >= 7 && !listed
}

/// The anchor a form starting at `lead` reads, within six words, and the stated-name slot it
/// skips, if any ("I'm Zelda, 12 years old"): [`FORM_WORDS`] and hedges between, "have" only
/// after "I", "por" only after "estoy"; a sentence end stops it, and after a line break only a
/// school anchor counts ("I'm in\n7th grade") (INT-038, D-6090, D-6166).
fn form_anchor(tokens: &[Token], lead: usize) -> Option<(usize, Option<usize>)> {
    let (mut hole, mut wrapped) = (None, false);
    for j in lead + 1..tokens.len().min(lead + 7) {
        let word = fold(&tokens[j].key);
        let prev = fold(&tokens[j - 1].key);
        let digits = word.chars().take_while(char::is_ascii_digit).count();
        let ordinal = (1..=2).contains(&digits) && ORDINAL_ENDINGS.contains(&&word[digits..]);
        if stops(tokens, j - 1) {
            return None;
        }
        wrapped |= tokens[j - 1].brk;
        if (age_number(&word) && !wrapped) || ordinal || on(SCHOOL_WORDS, &word) {
            return Some((j, hole));
        }
        let narrow = (word == "have" && prev == "i") || (word == "por" && prev == "estoy");
        if hole.is_none() && name_slot(tokens, j, &prev) {
            hole = Some(j);
        } else if !on(FORM_WORDS, &word) && !on(AGE_WORDS, &word) && !narrow {
            return None;
        }
    }
    None
}

/// Whether word `j`, right after "I'm", "am" or "soy", is a stated name before an age number,
/// hedge or school word ("I'm Zelda, 12", "soy Zelda menor"): the name is cut as usual, the form
/// around it kept (INT-038, AI-002, D-6166).
fn name_slot(tokens: &[Token], j: usize, prev: &str) -> bool {
    let word = fold(&tokens[j].key);
    let next = tokens.get(j + 1).map(|t| fold(&t.key)).unwrap_or_default();
    let named = word.chars().all(char::is_alphabetic)
        && !word.is_empty()
        && !never_a_name(&word)
        && ![READ_WORDS, FORM_WORDS, AGE_WORDS]
            .iter()
            .any(|l| on(l, &word));
    ["im", "am", "iam", "soy"].contains(&prev)
        && named
        && (age_number(&next) || on(AGE_WORDS, &next) || on(SCHOOL_WORDS, &next))
}

/// A child age in digits ([`child_age`]) or an age number word (D-6090, D-6166).
fn age_number(word: &str) -> bool {
    child_age(word) || on(&AGE_WORDS[..AGE_NUMBER_LINES], word)
}

/// A one- or two-digit number from 1 to 19, alone, with a decimal part ("12.5", "12,5") or
/// joined to a year unit ("12yrs", "12yo", "12años", "12y/o", "12-year-old"), the ages the
/// INT-038 stop reads (D-6166).
fn child_age(word: &str) -> bool {
    let digits = word.chars().take_while(char::is_ascii_digit).count();
    let (whole, rest) = word.split_at(digits);
    let decimal = rest
        .strip_prefix(['.', ','])
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
    let unit = rest.strip_prefix('-').unwrap_or(rest);
    let joined = AGE_UNITS.contains(&unit) || ["y/o", "year-old", "years-old"].contains(&unit);
    (1..=2).contains(&digits)
        && whole.parse::<u32>().is_ok_and(|v| (1..=19).contains(&v))
        && (rest.is_empty() || decimal || joined)
}

/// The lower-cased token, percent-decoded once ("name%40example.com" is checked as
/// "name@example.com", D-4765) and then [`normalize`]d, so a percent-encoded fullwidth or
/// Arabic-Indic digit is the digit it spells ("555%EF%BC%91234" holds 7, D-7425, Hermes L-0889),
/// without edge punctuation (a leading `@` kept), `(at)`, `[at]`, `(dot)` and `[dot]` read as `@`
/// and `.` ("steve(at)gmail(dot)com", AI-020, D-2622).
fn key_of(token: &str) -> String {
    let mut lower = normalize(&percent_decode(token)).to_lowercase();
    for (spelled, mark) in [("(at)", "@"), ("[at]", "@"), ("(dot)", "."), ("[dot]", ".")] {
        lower = lower.replace(spelled, mark);
    }
    lower
        .trim_matches(|c: char| !(c.is_alphanumeric() || c == '@'))
        .to_owned()
}

/// One pass of percent-decoding, so the result never depends on a second look ("%2540" gives
/// "%40", which stays). A `%` without two hex digits, and a decoded byte that is not UTF-8,
/// stays as typed, so a bad sequence cannot hide the address beside it (AI-020, D-4765).
fn percent_decode(token: &str) -> String {
    let bytes = token.as_bytes();
    let hex = |i: usize| bytes.get(i).and_then(|b| char::from(*b).to_digit(16));
    let (mut decoded, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                decoded.push(u8::try_from(high * 16 + low).unwrap_or(b'%'));
                i += 3;
            }
            (byte, _, _) => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    let mut out = String::with_capacity(decoded.len());
    for chunk in decoded.utf8_chunks() {
        out.push_str(chunk.valid());
        for byte in chunk.invalid() {
            out.push_str(&format!("%{byte:02x}"));
        }
    }
    out
}

fn render(tokens: &[Token], cut: &[bool]) -> String {
    let mut out: Vec<&str> = Vec::with_capacity(tokens.len());
    for (token, &gone) in tokens.iter().zip(cut) {
        match (gone, out.last()) {
            (true, Some(&REMOVED)) => {}
            (true, _) => out.push(REMOVED),
            (false, _) => out.push(&token.text),
        }
    }
    out.join(" ")
}

/// Emails, @handles, links, bare domains and any token holding 7 or more digits (AI-002, AI-020).
fn mark_contacts(tokens: &[Token], cut: &mut [bool]) {
    for (i, t) in tokens.iter().enumerate() {
        let k = t.key.as_str();
        let email = k.find('@').is_some_and(|at| at > 0 || k.len() > 1);
        let digits = k.chars().filter(char::is_ascii_digit).count();
        if email || is_link(k) || digits >= 7 {
            cut[i] = true;
        }
    }
}

fn is_link(key: &str) -> bool {
    key.contains("://") || key.starts_with("www.") || is_domain(key)
}

/// A bare domain such as `example.com/x`: dotted labels ending in a known top-level domain.
fn is_domain(key: &str) -> bool {
    let host = key.split('/').next().unwrap_or_default();
    let labels: Vec<&str> = host.split('.').collect();
    let well_formed = labels
        .iter()
        .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'));
    labels.len() >= 2
        && well_formed
        && labels[0].chars().any(char::is_alphabetic)
        && labels.last().is_some_and(|tld| TLDS.contains(tld))
}

/// The digits a token spells, mixing digits, separators, keycap marks, number words ("9two8",
/// "twenty-eight") and, beside a digit, "o" for zero and "l" for one ("555-O1l2"), if it spells nothing else (AI-020).
fn digit_form(key: &str) -> Option<String> {
    let lookalikes = key.len() == 1 || key.contains(|c: char| c.is_ascii_digit());
    let (mut rest, mut out, mut tens) = (key, String::new(), false);
    while let Some(c) = rest.chars().next() {
        if let Some((word, digits)) = number_word(rest) {
            if tens && digits.len() == 1 {
                out.pop();
            }
            out.push_str(digits);
            tens = digits.len() == 2 && digits.ends_with('0') && digits != "10";
            rest = &rest[word.len()..];
            continue;
        }
        let digit = match c {
            '0'..='9' => Some(c),
            'o' if lookalikes => Some('0'),
            'l' if lookalikes => Some('1'),
            _ if ".-()/+#".contains(c) || KEYCAP_MARKS.contains(&c) => None,
            _ => return None,
        };
        if let Some(d) = digit {
            out.push(d);
            tens = false;
        }
        rest = &rest[c.len_utf8()..];
    }
    (!out.is_empty()).then_some(out)
}

/// The longest number word `rest` starts with ("seventeen" before "seven").
fn number_word(rest: &str) -> Option<(&'static str, &'static str)> {
    NUMBER_WORDS
        .iter()
        .filter(|(w, _)| rest.starts_with(w))
        .max_by_key(|(w, _)| w.len())
        .copied()
}

/// One run of number-spelling tokens: `start..=last`, holding `digits` digits.
struct DigitRun {
    start: usize,
    last: usize,
    digits: usize,
}

/// Runs of number-spelling tokens (separator-only tokens, a spoken "dash", "guion" or "space" and
/// "double"/"triple" between them allowed) that together hold 7 or more digits: a phone number in
/// any spelling (AI-002, AI-020, D-2622). Runs a connector word joins ("928 and 555 and 0142",
/// "nueve dos ocho y cinco cinco cinco y ...") go together when their digits total a phone
/// length, exactly 7, 10 or 11, so "2 and 3 bedrooms" and "the 1200 and 1300 block" keep every
/// word (PRIV-005, D-4765). A guarded age number is never in a run; the rest is judged alone
/// ("I'm 12 928 555 0134" keeps "12", D-6102), and a number that only reaches seven digits with
/// the run after it is not guarded ([`yields`], D-6176).
fn mark_digit_runs(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let (mut runs, mut start) = (Vec::new(), 0);
    while start < tokens.len() {
        let (run, end) = digit_run(tokens, guard, start);
        runs.extend(run);
        start = end.max(start + 1);
    }
    for (n, run) in runs.iter().enumerate() {
        if run.digits >= 7 {
            cut[run.start..=run.last].fill(true);
        }
        let mut total = run.digits;
        for (before, after) in runs[n..].iter().zip(&runs[n + 1..]) {
            if total >= 11 || !connected(tokens, before.last, after.start) {
                break;
            }
            total += after.digits;
            if PHONE_LENGTHS.contains(&total) {
                cut[run.start..=after.last].fill(true);
            }
        }
    }
}

/// The digit run that starts at `start`, if one does, and the index of the first token after it.
fn digit_run(tokens: &[Token], guard: &[bool], start: usize) -> (Option<DigitRun>, usize) {
    let (mut end, mut digits, mut last, mut times) = (start, 0, None, 1);
    while end < tokens.len() && !guard[end] {
        let key = tokens[end].key.as_str();
        let repeat = MULTIPLIERS.iter().find(|(w, _)| *w == key);
        match (repeat, digit_form(key)) {
            (Some(&(_, n)), _) => times = n,
            (None, Some(d)) => (digits, last, times) = (digits + d.len() * times, Some(end), 1),
            (None, None) if spoken_gap(key) && last.is_some() => {}
            (None, None) => break,
        }
        end += 1;
    }
    let run = last.map(|last| DigitRun {
        start,
        last,
        digits,
    });
    (run, end)
}

/// A token that may sit inside a digit run: separators only, or a spoken separator (D-2622).
fn spoken_gap(key: &str) -> bool {
    key.is_empty() || SPOKEN_SEPARATORS.contains(&key)
}

/// Whether only connector words and separators, with at least one connector, lie between the
/// digit run ending at `last` and the one starting at `next`: digits on both sides (D-4765).
fn connected(tokens: &[Token], last: usize, next: usize) -> bool {
    let between = &tokens[last + 1..next];
    let connector = |t: &Token| CONNECTORS.contains(&t.key.as_str());
    between.iter().any(connector) && between.iter().all(|t| connector(t) || spoken_gap(&t.key))
}

/// "steve at gmail dot com", "steve at gmail.com", "gmail dot com", and a spaced `@` with both
/// its sides ("steve @ gmail.com", "steve @gmail.com") (AI-020, D-2622). A lone "." before a
/// top-level domain is a dot only in a run with an at ("steve at gmail . com", D-4765). A guarded
/// age word is never marked ("I'm 12. At example.com" keeps "I'm 12.", INT-038, D-6166).
fn mark_spelled_emails(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let key = |i: usize| tokens.get(i).map_or("", |t| t.key.as_str());
    let mut mark = |range: std::ops::RangeInclusive<usize>| {
        for k in range.filter(|&k| !guard[k]) {
            cut[k] = true;
        }
    };
    for i in 0..tokens.len() {
        if i > 0
            && tokens[i].text == "."
            && TLDS.contains(&key(i + 1))
            && let Some(start) = at_run_start(tokens, i - 1)
        {
            mark(start..=i + 1);
        }
        let dotted = DOT_WORDS.contains(&key(i)) && TLDS.contains(&key(i + 1)) && i > 0;
        if dotted {
            mark(i - 1..=i + 1);
            let mut j = i - 1;
            while j >= 2 && (DOT_WORDS.contains(&key(j - 1)) || AT_WORDS.contains(&key(j - 1))) {
                mark(j - 2..=j - 1);
                j -= 2;
            }
        }
        if AT_WORDS.contains(&key(i)) && i > 0 && is_domain(key(i + 1)) {
            mark(i - 1..=i + 1);
        }
        let spaced_at = key(i) == "@" || key(i).strip_prefix('@').is_some_and(is_domain);
        if spaced_at && i > 0 {
            mark(i - 1..=(i + 1).min(tokens.len() - 1));
        }
    }
}

/// Where the spelled address ending at the label `end` starts, walking back over labels joined by
/// "at", "arroba", `@`, "dot", "punto" or a lone "."; `None` when no at or `@` is in the run, since
/// the top-level domains hold everyday words ("the AC died . me and my husband"; AI-020, D-4765).
fn at_run_start(tokens: &[Token], end: usize) -> Option<usize> {
    let at = |t: &Token| AT_WORDS.contains(&t.key.as_str()) || t.key == "@";
    let dot = |t: &Token| DOT_WORDS.contains(&t.key.as_str()) || t.text == ".";
    let (mut start, mut seen) = (end, tokens[end].key.contains('@'));
    while start >= 2 && (at(&tokens[start - 1]) || dot(&tokens[start - 1])) {
        seen |= at(&tokens[start - 1]);
        start -= 2;
    }
    seen.then_some(start)
}

fn is_wordish(key: &str, common: &CommonWords) -> bool {
    !key.is_empty()
        && !common.has(key)
        && key.chars().all(|c| c.is_alphabetic() || "-'".contains(c))
}

fn is_house_number(key: &str) -> bool {
    let digits = key.chars().take_while(char::is_ascii_digit).count();
    (1..=6).contains(&digits) && key.len() <= digits + 1
}

/// A street suffix with up to three name words before it and a house number before those, and
/// "calle", "avenida" or "camino" with the words and number after it (AI-002). Neither scan
/// crosses a sentence end or takes a guarded age word ([`joins`]); the prefix's own sentence end
/// is crossed ("calle\nPalo Verde 1234") (INT-038, D-6090).
fn mark_streets(tokens: &[Token], common: &CommonWords, guard: &[bool], cut: &mut [bool]) {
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
fn mark_bare_houses(tokens: &[Token], common: &CommonWords, guard: &[bool], cut: &mut [bool]) {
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
fn titled(t: &Token, common: &CommonWords) -> bool {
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

/// The number after "gate code", "code", "pin", "código" or "clave": the first digit-spelling
/// token within three words and every one right after it, when the run holds 3 or more digits
/// ("Gate code is 4 4 1 2", "gate code 44 12"; "error code 41" stays) (AI-002, D-2622). Its reach
/// crosses sentence ends ("Gate code? Yes. 4821", D-6102), but a guarded age word ends it ("Gate
/// code? I'm 12, 13 next month" keeps every word; INT-038, D-6090).
fn mark_codes(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let digits_of = |j: usize| digit_form(&tokens[j].key).map_or(0, |d| d.len());
    for (c, t) in tokens.iter().enumerate() {
        if !CODE_CUES.contains(&t.key.as_str()) {
            continue;
        }
        let near = c + 1..tokens.len().min(c + 1 + CODE_REACH);
        let Some(first) = near
            .into_iter()
            .take_while(|&j| !guard[j])
            .find(|&j| digits_of(j) > 0)
        else {
            continue;
        };
        let end = (first..tokens.len())
            .find(|&j| digits_of(j) == 0 || guard[j])
            .unwrap_or(tokens.len());
        if (first..end).map(digits_of).sum::<usize>() >= 3 {
            cut[first..end].fill(true);
        }
    }
}

/// Names after the AI-002 phrases (up to two words, the first not a common word, D-146), after
/// a sign-off at the message's end and before "here" at a sentence's start (AI-020, D-2622); a
/// [`NEVER_A_NAME`] word is never taken, but a first one does not stop the second ("This is Do
/// Nguyen" still cuts "Nguyen", D-3277). A first word on [`AGE_WORDS`] or [`AGE_LEADS`] is kept
/// and the next judged as usual; a second word stays per [`second_kept`] (INT-038, D-6062, D-6102).
/// Returns every word removed, lower-cased.
fn mark_stated(tokens: &[Token], common: &CommonWords, cut: &mut [bool]) -> Vec<String> {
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
fn never_a_name(key: &str) -> bool {
    let folded = fold(key);
    let mut parts = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .peekable();
    parts.peek().is_some() && parts.all(|part| NEVER_A_NAME.contains(&part))
}

/// `key` lower-cased, accents off by NFD and dropping combining marks, apostrophes dropped
/// (CON-010, D-2621, D-6102).
fn fold(key: &str) -> String {
    key.to_lowercase()
        .nfd()
        .filter(|&c| c != '\'' && !is_combining_mark(c))
        .collect()
}

/// Whether the folded `word` is one of the space-separated words of `list` (D-6102).
fn on(list: &[&str], word: &str) -> bool {
    list.iter()
        .flat_map(|line| line.split_whitespace())
        .any(|w| w == word)
}

/// Whether the folded `word` starts a T898 or T912 lead (INT-038, D-6102).
fn age_lead(word: &str) -> bool {
    AGE_LEADS.contains(&word)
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
fn mark_known(tokens: &[Token], known: &Known<'_>, memory: &NameMemory, cut: &mut [bool]) {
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
