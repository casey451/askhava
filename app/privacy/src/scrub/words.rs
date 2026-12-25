//! The scrubber's word lists: common words, name cues, age words, number words and street words.
//!
//! Data only. [`DEFAULT_COMMON_WORDS`] is a setting's default; the rest are code, folded as each
//! list says. A new `messaging` opt-out, HELP or START word goes on [`NEVER_A_NAME`].
//! Requirements: AI-002, AI-003, AI-020, CON-010, INT-038.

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
    "safe",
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

pub(super) const TRIGGERS: &[&[&str]] = &[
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
pub(super) const LOOSE_TRIGGERS: &[&[&str]] = &[&["it", "is"], &["its"]];
/// Greetings that make a loose trigger or a one-word "<name> here" a name phrase (D-3317).
pub(super) const GREETINGS: &[&str] = &["hi", "hey", "hello", "hiya", "howdy", "hola", "buenas"];
/// Words never cut as a stated or sign-off name, remembered as one or removed as one, a vault name
/// word included (CON-010, CON-013, CON-035, AI-020, D-2621): every word of `messaging`'s opt-out
/// phrases and of its sole opt-out, HELP and START words, English and Spanish, folded (lower case,
/// no accents, no apostrophes), and "safe", so "I'm safe" still answers a 911 text (INT-025, D-7635),
/// whatever common-words list the owner sets. `privacy` may not depend on `messaging`, so the list is kept here;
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
    "safe",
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
pub(super) const SIGN_OFFS: &[&str] = &[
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
pub(super) const COMMA_SIGN_OFFS: &[&str] = &["best"];
/// TD-AI-33's first list (AI-002, INT-038, D-6062, D-6087, D-6090, D-6102), folded like
/// [`never_a_name`]: number words and age hedges never cut as a stated name or removed as a vault
/// or remembered one, whatever the common-words setting holds. Code, not a setting.
pub(super) const AGE_WORDS: &[&str] = &[
    "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen",
    "sixteen seventeen eighteen nineteen uno dos tres cuatro cinco seis siete ocho nueve diez",
    "once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve onse dose trese",
    "catorse quinse diesiseis diesisiete diesiocho",
    "only just like almost nearly barely turning attending actually really currently going under",
    "in a un una solo apenas casi menor gonna bout turnin literally kinda lowkey still about even",
    "underage estudiante not-even",
];
/// The number-word lines of [`AGE_WORDS`]; the rest are hedges (D-6090).
pub(super) const AGE_NUMBER_LINES: usize = 4;
/// T911's age guard (INT-038, D-6090, D-6102): the words between an own-age or own-school lead
/// and its number besides the hedges ("my age is 12"); the grade, school and minor words that end
/// a form; the words after its number ("12 years old"); and the words after which a period ends no
/// sentence ("123 N. Test St", AR-04; "no" and "num" only before digits, Fable G1).
pub(super) const FORM_WORDS: &[&str] = &[
    "am is es be to de la el en turned cumplir cumpli age edad not go attend nino nina chico",
    "chica muchacho muchacha yet solamente",
];
pub(super) const SCHOOL_WORDS: &[&str] = &[
    "grade grado school primaria secundaria secu prepa preparatoria bachillerato kindergarten",
    "elementary middle high junior freshman sophomore grader schooler minor menor underage",
    "student first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth",
    "primer primero segundo tercer tercero cuarto quinto sexto septimo octavo noveno decimo",
    "undecimo duodecimo",
];
pub(super) const TAIL_WORDS: &[&str] = &["years year yrs yr ano anos old de edad"];
pub(super) const ORDINAL_ENDINGS: &[&str] = &[
    "st", "nd", "rd", "th", "o", "ro", "do", "er", "to", "mo", "vo",
];
pub(super) const ABBREVIATIONS: &[&str] = &[
    "st ave dr rd ln blvd ct pl cir ter pkwy hwy trl mr mrs ms apt ste ne nw se sw mt jr sr ft lk",
    "mtn sta sto gral av",
];
/// TD-AI-33's second list (AI-003, INT-038, D-6087, D-6090, D-6102), folded: the other words the
/// INT-038 stop (T898) and its pickup exemptions (T912) read. Never removed as a vault or
/// remembered name; after a trigger kept as a second word (AR-01 in [`second_kept`]).
pub(super) const READ_WORDS: &[&str] = &[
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
    "decimo undecimo duodecimo recojo dejo llevo traigo porque cuando si mientras quien otro otra otros otras hijo hija hijos hijas hijastro hijastra hijastros hijastras esposa esposo marido mujer suegra suegro alumno alumna alumnos alumnas estudiantes ahorita luego rapido tambien viene vienen va mama nuestro nuestra nuestros nuestras unos unas hijito hijita hijitos hijitas mijo mija mijos mijas nietito nietita nietitos nietitas ninito ninita ninitos ninitas",
    "llevar traer buscar",
];
/// The T898 and T912 lead words (D-6102): a first word after a trigger or sign-off that is one
/// is never cut, so "Thanks, I'm 11" and "Gracias, cumplí 12" keep their lead.
pub(super) const AGE_LEADS: &[&str] = &[
    "im", "i", "iam", "ill", "my", "mi", "age", "edad", "tengo", "yo", "cumpli", "acabo", "cumplo",
    "casi", "estoy", "voy", "ando", "estudio", "soy", "turned", "cumplire",
];
/// The T898 age units that, right after a second word, mark it as part of an age (AR-01).
pub(super) const AGE_UNITS: &[&str] = &["years", "year", "yrs", "yr", "yo", "ano", "anos"];
/// Number words and the digits each spells; a tens word ("twenty", "veinte") spells two digits,
/// its zero taken by a unit word joined to it ("twenty-eight" is 28).
pub(super) const NUMBER_WORDS: &[(&str, &str)] = &[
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
pub(super) const MULTIPLIERS: &[(&str, usize)] = &[("double", 2), ("doble", 2), ("triple", 3)];
pub(super) const TLDS: &[&str] = &[
    "com", "net", "org", "edu", "gov", "us", "io", "co", "mx", "info", "biz", "me", "app", "dev",
];
/// More endings of a typed domain, no everyday word in English or Spanish, so they count in any
/// case ("example.xyz"; L-0891). "in", "es", "de", "la" and "link" are words and end none.
pub(super) const PLAIN_ENDINGS: &[&str] = &[
    "uk", "eu", "au", "nz", "fr", "ru", "cn", "jp", "br", "xyz", "gg", "ly",
];
/// Endings that are also words or state and medium names, so a typed one counts only in small
/// letters or in a word all in capitals ("example.shop", never "garage.Shop"; L-0891).
pub(super) const WORD_ENDINGS: &[&str] = &[
    "ca", "ai", "tv", "cc", "shop", "store", "site", "online", "website", "cloud", "club",
];
/// Endings that are everyday words, so they end no domain after a mark that may stand between two
/// words: "fix the A/C.me and my husband", "labor/parts.Net 30", "the fridge,stove.us two" (L-0893).
pub(super) const EVERYDAY_ENDINGS: &[&str] = &["me", "us", "info", "net", "co", "app"];
/// An ending that is a Spanish word, so it counts only after an at ("pat arroba yahoo.es"; L-0896).
pub(super) const AT_ENDINGS: &[&str] = &["es"];
pub(super) const STREET_SUFFIXES: &[&str] = &[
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
pub(super) const STREET_PREFIXES: &[&str] = &["calle", "avenida", "camino"];
#[rustfmt::skip]
pub(super) const CODE_CUES: &[&str] = &[
    "code", "codigo", "código", "gate", "pin", "clave", "portón", "gatecode", "doorcode",
    "passcode", "pincode",
];
/// Cues that also name the thing itself: joined to other words they read the next word alone
/// ("fence/gate for $1500", "hinge-pin 5/16"; D-7651). "porton" without its accent is read so too.
pub(super) const BARE_CUES: &[&str] = &["gate", "portón", "porton", "pin"];
/// Cues only with their digits in the same word ("códigos:4412"), since "building codes 2018" and
/// "claves" are everyday text (D-7651).
pub(super) const PLURAL_CUES: &[&str] = &["codes", "codigos", "códigos", "claves"];
/// Words that may stand between a cue and its digits inside one word ("code:is", "is:4412").
pub(super) const CODE_LINKS: &[&str] = &["is", "es", "number", "numero", "número"];
/// Words that, joined before a cue, make it building rules or a machine's message, not a code
/// that opens a home ("up-to-code 200 amp panel", "error-code 101"; L-0895).
pub(super) const NOT_A_CODE: &[&str] = &["to", "per", "by", "non", "pre", "error", "fault", "e"];
pub(super) const AT_WORDS: &[&str] = &["at", "arroba"];
/// Words that join a spoken digit run ("928 dash 555 dash 0134", D-2622).
pub(super) const SPOKEN_SEPARATORS: &[&str] = &["dash", "guion", "guión", "space", "espacio"];
/// Words before a bare house number that put an address next ("i live at 2150 mesquite", "mi
/// casa es 2150 mesquite"; D-3314, D-4327).
#[rustfmt::skip]
pub(super) const HOUSE_CUES: &[&str] = &[
    "at", "live", "address", "is", "vivo", "dirección", "direccion", "casa", "es",
];
/// "en" and "el" cue a house only after "vivo" or "estoy" ("estoy en el 3301", D-4327).
pub(super) const PLACE_WORDS: &[&str] = &["en", "el"];
/// The cues that name an address, after which a house number joins its street across a period
/// ("Address: 1234. Test", D-6166).
pub(super) const ADDRESS_CUES: &[&str] = &["address", "dirección", "direccion", "domicilio"];
pub(super) const PLACE_VERBS: &[&str] = &["vivo", "estoy"];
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
pub(super) const MEASURES: &[&str] = &[
    "square", "sq", "sqft", "feet", "foot", "ft", "inch", "inches", "gallon", "gallons", "gal",
    "dollars", "bucks", "watts", "volts", "amps", "btu", "pounds", "lbs", "miles", "years",
    "degrees", "psi", "cfm", "tons", "yards", "meters", "metros", "pies", "pesos", "dolares",
    "dollar", "usd", "watt", "volt", "amp", "kw", "kwh", "kva", "hp", "sf", "sqm", "gpm", "gph",
    "mph", "pound", "lb", "mile", "year", "yrs", "degree", "ton", "yard", "meter", "metro", "pie",
    "mm", "cm", "cuadrados", "galones", "años", "voltios", "grados", "libras", "pulgadas",
    "millas", "dólares",
];
/// How many words after a code cue its digits may start, and how far a spaced run may reach.
pub(super) const CODE_REACH: usize = 3;
pub(super) const DOT_WORDS: &[&str] = &["dot", "punto"];
/// A bracketed dot standing alone, whose key is empty ("example (dot) com", L-0896).
pub(super) const DOT_MARKS: &[&str] = &["(dot)", "[dot]"];
/// Spelled marks that join the parts of an address before its at ("pat underscore q at
/// example.com"; L-0896).
pub(super) const LOCAL_JOINERS: &[&str] = &["underscore", "dash", "hyphen", "guion", "guión"];
/// Words that may join two digit runs into one phone number ("928 and 555 and 0142", D-4765).
pub(super) const CONNECTORS: &[&str] = &["y", "and", "then", "luego"];
/// The only totals a connector-joined run may have: a phone number's 7, 10 or 11 digits (D-4765).
pub(super) const PHONE_LENGTHS: &[usize] = &[7, 10, 11];
/// The marks that turn a digit into a keycap emoji: variation selector 16 and the enclosing keycap.
pub(super) const KEYCAP_MARKS: &[char] = &['\u{FE0F}', '\u{20E3}'];
