//! The AI-019 code checks every AI-written question, job card and project file passes (AI-019,
//! AI-021, CARD-008, WORD-003, WORD-022, D-492, D-493).
//!
//! [`check_output`] runs, in order: the AI-021 screen (length cap, CARD-010 list, URL ban), then
//! on a folded copy (accents dropped, lower-cased, spaces collapsed) dollar amounts and price
//! words, the English and Spanish cause words, the WORD-022 phrases of
//! `data/word_022_phrases.json` (kept equal to `scripts/trace_spec.py` by
//! `tests/docs/test_word_022_phrases.py`), the WORD-003 claims, the business names the caller
//! passes (D-493: `ai` cannot call `businesses`), a fact absent from her own words (a number or a
//! capitalized name, a sentence-start word too unless it is an ordinary opener of
//! `data/sentence_openers.json`), and last the CARD-008 contact shapes. Any hit refuses the whole text; the
//! writer then uses the fixed template or her scrubbed words (D-988).

use std::collections::HashSet;
use std::sync::OnceLock;

use laftly_core::api::{brand, is_dash, number_tokens, spoken_digits};
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::schemas::{ScreenHit, Screened, TextKind, screen_text};

/// The WORD-022 phrase file, compiled in (WORD-022, D-493).
const WORD_022_FILE: &str = include_str!("../data/word_022_phrases.json");
/// The ordinary sentence openers, compiled in (AI-019, D-2209, D-3083).
const OPENERS_FILE: &str = include_str!("../data/sentence_openers.json");

/// Dollar and price words, folded (AI-019); the Spanish fee words are [`SPANISH_PRICE_WORDS`].
pub(crate) const PRICE_WORDS: &[&str] = &[
    "usd",
    "dollar",
    "dollars",
    "buck",
    "bucks",
    "dolar",
    "dolares",
    "price",
    "prices",
    "priced",
    "pricing",
    "cost",
    "costs",
    "costing",
    "estimate",
    "estimates",
    "estimated",
    "cheap",
    "expensive",
    "precio",
    "precios",
    "costo",
    "costos",
    "cuesta",
    "cuestan",
    "barato",
    "barata",
    "caro",
    "cara",
    "presupuesto",
    "presupuestos",
    "cotizacion",
    "cotizaciones",
    "cobrar",
    "cobra",
    "cobro",
    "fee",
    "fees",
    "charge",
    "charges",
    "quote",
    "quotes",
    "quoted",
];
/// The AI-019 cause words, English and Spanish, folded (AI-019, D-492).
pub(crate) const CAUSE_WORDS: &[&str] = &[
    "probably",
    "likely",
    "sounds like",
    "needs a new",
    "the problem is",
    "probablemente",
    "parece que",
    "seguramente",
    "suena a",
    "suena al",
    "el problema es",
    "necesita un nuevo",
    "necesita uno nuevo",
    "necesita una nueva",
    "necesita unos nuevos",
    "necesita unas nuevas",
];
/// The WORD-003 claims, folded (WORD-003); their Spanish forms are [`SPANISH_CLAIMS`].
pub(crate) const CLAIM_WORDS: &[&str] = &[
    "vetted",
    "background-checked",
    "background checked",
    "best",
    "top-rated",
    "top rated",
    "el mejor",
    "la mejor",
    "los mejores",
    "las mejores",
];
/// CARD-008 contact phrases, folded (CARD-008).
pub(crate) const CONTACT_PHRASES: &[&str] = &[
    "text me",
    "call me",
    "email me",
    "message me",
    "dm me",
    "reach me",
    "contact me",
    "ask for",
    "my number",
    "my phone",
    "my cell",
    "my email",
    "whatsapp",
    "llamame",
    "mandame",
    "escribeme",
    "mi numero",
    "mi telefono",
    "mi celular",
    "mi correo",
    "pregunte por",
    "pregunta por",
];
/// A run of this many number words is a contact detail (CARD-008, D-988).
const DIGIT_WORD_RUN: usize = 3;
/// This many digits in a run, separators allowed, is a contact detail (CARD-008).
const DIGIT_RUN: usize = 7;

/// Why an AI-written text was refused (AI-019, AI-021). Names the check, never the text (D-485).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckHit {
    /// The AI-021 screen: length cap, CARD-010 list or link.
    Screen(ScreenHit),
    /// A dollar amount or a price word.
    Price,
    /// A cause word, English or Spanish.
    Cause,
    /// A WORD-022 phrase (or the phrase file failed to load: fail closed).
    NotAContractor,
    /// A WORD-003 claim.
    Claim,
    /// A business name the caller passed.
    BusinessName,
    /// A number or capitalized name absent from her words, answers and photo notes.
    AddedFact,
    /// A CARD-008 contact shape: 7 or more digits, number words, an email sign or a contact phrase.
    Contact,
}

/// What an AI-written text is checked against: everything she gave and the names it must not hold.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Against<'a> {
    pub(crate) sources: &'a [&'a str],
    pub(crate) business_names: &'a [String],
}

/// Runs every AI-019 and AI-021 check on `text`; returns the screened text or the first hit.
pub(crate) fn check_output(
    kind: TextKind,
    text: &str,
    against: &Against<'_>,
) -> Result<String, CheckHit> {
    let text = match screen_text(kind, text) {
        Screened::Use(text) => text,
        Screened::Fallback(hit) => return Err(CheckHit::Screen(hit)),
    };
    let folded = fold(&text);
    if let Some(hit) = price_or_cause(&text, &folded) {
        return Err(hit);
    }
    if word_022().is_none_or(|list| list.iter().any(|p| has_phrase(&folded, p))) {
        return Err(CheckHit::NotAContractor);
    }
    if is_claim(&folded) {
        return Err(CheckHit::Claim);
    }
    let names = against.business_names.iter().map(|n| fold(n));
    if names
        .filter(|n| !n.is_empty())
        .any(|n| occurs(&folded, &n, false))
    {
        return Err(CheckHit::BusinessName);
    }
    if adds_fact(&text, against.sources) {
        return Err(CheckHit::AddedFact);
    }
    if is_contact(&text, &folded) {
        return Err(CheckHit::Contact);
    }
    Ok(text)
}

/// The two checks that run before WORD-022: a `$` or price word, then a cause word (AI-019).
pub(crate) fn price_or_cause(text: &str, folded: &str) -> Option<CheckHit> {
    let any = |list: &[&str]| list.iter().any(|p| has_phrase(folded, p));
    if text.contains('$') || any(PRICE_WORDS) || any(SPANISH_PRICE_WORDS) {
        Some(CheckHit::Price)
    } else if any(CAUSE_WORDS) {
        Some(CheckHit::Cause)
    } else {
        None
    }
}

/// Accents dropped, lower-cased, curly apostrophes and dashes made plain ([`plain_mark`]) and
/// spaces collapsed, so "PROBABLEMENTE" and "próbablemente" fold alike (AI-019, D-492, D-7425).
pub(crate) fn fold(text: &str) -> String {
    let plain: String = text
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .map(plain_mark)
        .flat_map(char::to_lowercase)
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A digit in any script: `char::is_numeric` covers every Unicode decimal digit (Nd), so
/// "٩٢٨" or "９２８" count like "928"; it also takes other number signs such as "½", which only
/// makes the checks refuse more (CARD-008, AI-019).
fn is_digit(c: char) -> bool {
    c.is_numeric()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether the listed `phrase` occurs in `hay` between word edges; a trailing `*` lets word letters
/// follow. A business name is no pattern: check it with [`occurs`] (Hermes L-2585).
fn has_phrase(hay: &str, phrase: &str) -> bool {
    phrase
        .strip_suffix('*')
        .map_or_else(|| occurs(hay, phrase, false), |s| occurs(hay, s, true))
}

/// Whether `stem` occurs in `hay` as written, starting at a word edge and ending at one unless
/// `wild`. Every start is looked at, overlapping ones too, so "bo bo" is found in "xbo bo bo"
/// (AI-019, Hermes L-2584).
fn occurs(hay: &str, stem: &str, wild: bool) -> bool {
    let mut before = None;
    hay.char_indices().any(|(at, c)| {
        let edge = before.replace(c).is_none_or(|b| !is_word(b));
        let rest = hay[at..].strip_prefix(stem).filter(|_| edge);
        rest.is_some_and(|r| wild || r.chars().next().is_none_or(|n| !is_word(n)))
    })
}

#[derive(Deserialize)]
struct PhraseFile {
    patterns: Vec<PhrasePattern>,
}

#[derive(Deserialize)]
struct PhrasePattern {
    slots: Vec<Vec<String>>,
}

/// The WORD-022 phrases, expanded from their slots and folded once; `None` if the file is broken.
pub(crate) fn word_022() -> Option<&'static [String]> {
    static PHRASES: OnceLock<Option<Vec<String>>> = OnceLock::new();
    PHRASES
        .get_or_init(|| {
            let file: PhraseFile = serde_json::from_str(WORD_022_FILE).ok()?;
            let mut out = Vec::new();
            for pattern in file.patterns {
                let mut phrases = vec![String::new()];
                for slot in &pattern.slots {
                    phrases = phrases
                        .iter()
                        .flat_map(|p| slot.iter().map(move |alt| format!("{p}{alt}")))
                        .collect();
                }
                out.extend(phrases.iter().map(|p| fold(p)));
            }
            (!out.is_empty()).then_some(out)
        })
        .as_deref()
}

/// The numbers of `text`, each folded and whole: digits joined by `.` or `,`, with the commas of
/// thousands dropped, so "1,500" is 1500 and never holds a 500 (AI-019, Hermes L-2595). More marks
/// than one number can hold ("928,555,0142") make a list, read part by part.
fn numbers(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for run in text.split(|c| !(is_digit(c) || matches!(c, '.' | ','))) {
        let run = run.trim_matches(['.', ',']);
        let whole = run.split('.').next().unwrap_or_default();
        let mut groups = whole.split(',');
        let first = groups.next().map_or(0, |g| g.chars().count());
        let thousands = (1..=3).contains(&first) && groups.all(|g| g.chars().count() == 3);
        let points = run.matches('.').count();
        if thousands && points <= 1 && !run.contains(".,") {
            all.push(fold(&run.replace(',', "")));
        } else if run.matches([',', '.']).count() <= 1 {
            all.push(fold(run));
        } else {
            all.extend(run.split([',', '.']).map(fold));
        }
    }
    all.retain(|number| !number.is_empty());
    all
}

/// Whether the word after `token` starts a sentence: the token ends in `.`, `!`, `?` or `:`, with
/// any closing quote or bracket after the mark left aside (AI-019, Hermes L-2589).
fn ends_sentence(token: &str) -> bool {
    token
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']'])
        .ends_with(['.', '!', '?', ':'])
}

/// AI-019's "adds no fact": a number (any script, read whole by [`numbers`]), or a capitalized
/// word, that her words, answers and photo notes do not hold (D-988). A word starting a line or following `.`, `!`, `?`
/// or `:` (a label such as "Note:" too) counts unless it is an ordinary opener ([`is_opener`]), so
/// "Rheem unit is leaking." and "Rheem: unit is leaking." add a fact (D-2209, D-3083). A word
/// joined by `-` or `'` is known when each part is, as her words are split there ("Wi-Fi", D-3227).
fn adds_fact(text: &str, sources: &[&str]) -> bool {
    let known: HashSet<String> = sources
        .iter()
        .map(|s| fold(s))
        .flat_map(|s| {
            let words = s.split(|c| !is_word(c));
            let digits = s.split(|c: char| !is_digit(c));
            words.chain(digits).map(str::to_owned).collect::<Vec<_>>()
        })
        .collect();
    let unknown = |w: &str| !w.is_empty() && !known.contains(&fold(w));
    let given: HashSet<String> = sources.iter().flat_map(|s| numbers(s)).collect();
    if numbers(text).iter().any(|n| !given.contains(n)) {
        return true;
    }
    text.lines().any(|line| {
        let mut starts = true;
        line.split_whitespace().any(|token| {
            let word = token.trim_matches(|c: char| !is_word(c));
            let named = word.chars().next().is_some_and(char::is_uppercase)
                && word != "I"
                && !(starts && is_opener(word))
                && !is_brand_word(word);
            starts = ends_sentence(token);
            named && word.split(|c| !is_word(c)).any(unknown)
        })
    })
}

/// Whether `word` is on the ordinary-opener list of `data/sentence_openers.json`, folded (AI-019,
/// D-2209). The list is read once; a broken file leaves it empty, so every unknown capitalized
/// sentence start counts (fail closed).
pub(crate) fn is_opener(word: &str) -> bool {
    static OPENERS: OnceLock<HashSet<String>> = OnceLock::new();
    OPENERS
        .get_or_init(|| {
            serde_json::from_str::<OpenerFile>(OPENERS_FILE)
                .map(|file| file.openers.iter().map(|w| fold(w)).collect())
                .unwrap_or_default()
        })
        .contains(&fold(word))
}

#[derive(Deserialize)]
struct OpenerFile {
    openers: Vec<String>,
}

/// A word of the brand's display or short name, English or Spanish, which a question may name
/// capitalised without adding a fact (AI-019, WORD-001, D-1932).
fn is_brand_word(word: &str) -> bool {
    let names = brand();
    [
        names.display_name(),
        names.short_name(),
        names.es().display_name(),
        names.es().short_name(),
    ]
    .iter()
    .any(|name| name.split_whitespace().any(|part| part == word))
}

/// CARD-008's shapes: 7 or more digits in any script with no letter between (a space, line break,
/// tab or any punctuation may part them: "928/555/0142", "928,555,0142", as the scrubber cuts any
/// token holding 7 digits; D-7426, Hermes L-2591), a run of number words ([`spelled_number`]), an
/// email sign or a contact phrase.
fn is_contact(text: &str, folded: &str) -> bool {
    let mut run = 0;
    for c in text.chars() {
        if is_digit(c) {
            run += 1;
        } else if c.is_alphabetic() {
            run = 0;
        }
        if run >= DIGIT_RUN {
            return true;
        }
    }
    spelled_number(folded)
        || text.contains('@')
        || CONTACT_PHRASES.iter().any(|p| has_phrase(folded, p))
}

/// CARD-008's run of number words: [`DIGIT_WORD_RUN`] in a row, or [`DIGIT_RUN`] digits typed and
/// spelled together ("5 five 5 five 1 two 3", "fifty-five 5501 dos"; D-7653, Hermes L-2582,
/// L-2592). "Treinta y cinco" is one number word. "And" or "y" between two number words ends the
/// row but not the digit count, so "rooms one, two and three" stays; an "o" beside a typed digit
/// is a zero; any other word ends both.
pub(crate) fn spelled_number(folded: &str) -> bool {
    let tokens = number_tokens(folded);
    let words: Vec<&str> = tokens.iter().map(|t| t.0).collect();
    let typed = |i: Option<usize>| {
        i.and_then(|i| words.get(i))
            .is_some_and(|w| w.starts_with(is_digit))
    };
    let zero = |i: usize| {
        let glued = |i: usize| tokens.get(i).is_some_and(|t| t.1);
        let single =
            |i: Option<usize>| typed(i) && i.is_some_and(|i| words[i].chars().count() == 1);
        (typed(i.checked_sub(1)) && glued(i))
            || (typed(Some(i + 1)) && glued(i + 1))
            || (single(i.checked_sub(1)) && single(Some(i + 1)))
    };
    let (mut said, mut digits) = (0, 0);
    for (i, word) in words.iter().enumerate() {
        let spelled = |i: Option<usize>| i.is_some_and(|i| spoken_digits(&words, i).is_some());
        match (*word, spoken_digits(&words, i)) {
            (_, Some(n)) => (said, digits) = (said + usize::from(n > 0), digits + n),
            _ if typed(Some(i)) => digits += word.chars().count(),
            ("o", _) if zero(i) => digits += 1,
            ("double" | "doble", _) => digits += 1,
            ("triple", _) => digits += 2,
            ("and" | "y", _) if spelled(i.checked_sub(1)) && spelled(Some(i + 1)) => said = 0,
            _ => (said, digits) = (0, 0),
        }
        if said >= DIGIT_WORD_RUN || digits >= DIGIT_RUN {
            return true;
        }
    }
    false
}

/// A curly apostrophe as `'` and every dash or minus sign as `-` (`core`'s one list, D-7425), so
/// a claim written "top\u{2011}rated" or "background\u{2010}checked" is the claim (Hermes L-2581).
fn plain_mark(c: char) -> char {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{02BC}' => '\'',
        _ if is_dash(c) => '-',
        _ => c,
    }
}

/// A WORD-003 claim, English or Spanish, in the folded text (WORD-003, D-7426).
fn is_claim(folded: &str) -> bool {
    let mut claims = CLAIM_WORDS.iter().chain(SPANISH_CLAIMS);
    claims.any(|p| has_phrase(folded, p))
}

/// The Spanish forms of the WORD-003 claims, folded, beside [`CLAIM_WORDS`]: vetted, background
/// checked, top rated and number one (WORD-003, D-7426, Hermes L-2578). A hit only falls back.
pub(crate) const SPANISH_CLAIMS: &[&str] = &[
    "verificado",
    "verificada",
    "verificados",
    "verificadas",
    "con antecedentes verificados",
    "mejor calificado",
    "mejor calificada",
    "mejores calificados",
    "mejores calificadas",
    "el numero uno",
];

/// The Spanish fee and charge words, folded, beside [`PRICE_WORDS`]'s "fee" and "charge" (AI-019,
/// D-7426, Hermes L-2579). "cargo" alone also means "in charge", so only "cargo por" and the
/// plural are listed.
pub(crate) const SPANISH_PRICE_WORDS: &[&str] = &["tarifa", "tarifas", "cargos", "cargo por"];
