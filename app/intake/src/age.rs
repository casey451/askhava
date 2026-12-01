//! The INT-038 own-age check (T898; D-6047, D-6062, D-6087, D-6090, D-6102, D-6147 to D-6151).
//!
//! One deterministic grammar, no AI and no confirm question, over the scrubbed words both paths
//! pass (`rules.rs:31`, `web_chat.rs:126`). The words are cut into lexemes (folded words, digit
//! runs, single marks and the scrubber's `[removed]`), so case, punctuation and spacing survive.
//! A lead ("I'm", "my age", "I turned", "tengo", "cumplí", "soy ... de", "I have" and the rest),
//! then a number (digits or a number word), then a unit decide one candidate age; the boundary
//! after it and the Spanish exclusions drop durations and comparisons ("tengo 20 años trabajando
//! aquí"). Every candidate, and the school form, joins one choice: the lowest age wins.

use crate::rules::fold;
use askhava_privacy::api::REMOVED;

/// The age a sender stated (INT-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeStop {
    /// Under 18, or in school: the request closes and no card goes.
    Under18,
    /// Under 13: as [`AgeStop::Under18`], and the request and its data are deleted too.
    Under13,
}

/// Hedges after an `I'm` lead (up to two) or `my age`, folded; `true` marks an N-minus-1 form.
#[rustfmt::skip]
const HEDGES: &[(&str, bool)] = &[
    ("only", false), ("just", false), ("like", false), ("barely", false), ("actually", false),
    ("really", false), ("currently", false), ("still", false), ("literally", false),
    ("kinda", false), ("lowkey", false), ("almost", true), ("nearly", true), ("turning", true),
    ("turnin", true), ("going to be", true), ("going to turn", true), ("gonna be", true),
    ("bout to be", true), ("about to be", true), ("about to turn", true), ("casi", true),
];
/// Hedges before or after `tengo` (D-6102), folded; `casi` is N minus 1.
#[rustfmt::skip]
const TENGO_HEDGES: &[(&str, bool)] = &[
    ("solo", false), ("apenas", false), ("solamente", false), ("nomas", false), ("como", false),
    ("casi", true),
];
/// `cumplir` leads, folded; `true` marks a strong lead (any boundary), the rest are N minus 1.
#[rustfmt::skip]
const CUMPLIR: &[(&str, bool)] = &[
    ("cumpli", true), ("acabo de cumplir", true), ("voy a cumplir", false),
    ("estoy por cumplir", false), ("casi cumplo", false), ("cumplo", false),
];
/// Words that may follow a bare `I'm N` and still mean the sender's own age (D-6062, D-6102).
#[rustfmt::skip]
const AFTER_AGE: &[&str] = &[
    "and", "but", "so", "my", "our", "the", "a", "we", "can", "need", "have", "please", "pls",
    "plz", "i", "help", "now", "rn", "btw", "last", "next", "yesterday", "today", "what", "how",
    "where", "who", "why", "dont", "cant", "mom", "mommy", "dad", "parents", "alone", "nobody",
    "n", "do", "does", "u", "you", "if", "tbh", "idk", "lol", "cuz", "bc", "because", "ok", "tho",
    "im", "is", "thanks", "thx", "home", "soon", "ayer", "hoy", "ahora", "porfa",
];
/// Units that make a number no age (D-6062, D-6090, D-6102), folded.
#[rustfmt::skip]
const NON_AGE: &[&str] = &[
    "minutes", "minute", "mins", "min", "hours", "hour", "hrs", "hr", "seconds", "second", "secs",
    "sec", "days", "day", "weeks", "week", "months", "month", "miles", "mile", "mi", "blocks",
    "block", "yards", "yard", "yd", "foot", "feet", "ft", "inches", "inch", "pounds", "pound",
    "lbs", "lb", "dollars", "bucks", "$", "minutos", "horas", "dias", "semanas", "meses", "millas",
    "cuadras", "yardas", "pies", "pulgadas", "libras", "dolares", "%", "percent", "por ciento",
];
/// Exact "now" phrases that are a boundary before a clause end (D-6186).
const NOW: &[&str] = &["right now", "at the moment"];
/// Months after `in` or `en`: a birthday-calendar boundary after a future or `I turned` lead
/// (D-6186), folded.
#[rustfmt::skip]
const MONTHS: &[&str] = &[
    "january", "february", "march", "april", "may", "june", "july", "august", "september",
    "october", "november", "december", "enero", "febrero", "marzo", "abril", "mayo", "junio",
    "julio", "agosto", "septiembre", "setiembre", "octubre", "noviembre", "diciembre",
];
/// Marks that end a sentence: a comparison word after one starts a new clause (D-6186).
const SENTENCE_END: &[&str] = &[".", "?", "!"];
/// Calendar words after `on` that `I turned N on` reads as a boundary (D-6186, D-6213), folded.
#[rustfmt::skip]
const DAYS: &[&str] = &[
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "mon", "tue",
    "tues", "wed", "thu", "thur", "thurs", "fri", "sat", "sun", "jan", "feb", "mar", "apr", "jun",
    "jul", "aug", "sep", "sept", "oct", "nov", "dec", "birthday", "bday", "christmas", "xmas",
    "easter", "halloween", "thanksgiving", "weekend",
];
/// The most separator lexemes (a colon or emoji pieces) one bridge crosses (D-6186).
const MAX_SEPS: usize = 3;
/// Marks that are a non-age unit only right after the digits (D-6102).
const PRIMES: &[&str] = &["'", "\"", "′", "″"];
/// Age units, folded, read longest first: (full, Spanish, bare for the exclusions).
#[rustfmt::skip]
const AGE_UNITS: &[(&str, AgeUnit)] = &[
    ("years of age", EN_FULL), ("years old", EN_FULL), ("year old", EN_FULL), ("yrs old", EN_FULL),
    ("yr old", EN_FULL), ("y . o .", EN_FULL), ("y . o", EN_FULL), ("y / o", EN_FULL),
    ("yo", EN_FULL), ("years", EN_BARE), ("year", EN_BARE), ("yrs", EN_BARE), ("yr", EN_BARE),
    ("anos de edad", ES_FULL), ("anos y medio", ES_BARE), ("ano y medio", ES_BARE),
    ("anos", ES_BARE), ("ano", ES_BARE),
];
const EN_FULL: AgeUnit = AgeUnit::new(true, false, false);
const EN_BARE: AgeUnit = AgeUnit::new(false, false, false);
const ES_FULL: AgeUnit = AgeUnit::new(true, true, false);
const ES_BARE: AgeUnit = AgeUnit::new(true, true, true);
/// Number words one to nineteen and uno to diecinueve, with the seseo spellings, folded; 19 lets
/// an adult first claim take a correction (D-6186).
#[rustfmt::skip]
const NUMBERS: &[(&str, u32)] = &[
    ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7),
    ("eight", 8), ("nine", 9), ("ten", 10), ("eleven", 11), ("twelve", 12), ("thirteen", 13),
    ("fourteen", 14), ("fifteen", 15), ("sixteen", 16), ("seventeen", 17), ("eighteen", 18),
    ("uno", 1), ("dos", 2), ("tres", 3), ("cuatro", 4), ("cinco", 5), ("seis", 6), ("siete", 7),
    ("ocho", 8), ("nueve", 9), ("diez", 10), ("once", 11), ("onse", 11), ("doce", 12),
    ("dose", 12), ("trece", 13), ("trese", 13), ("catorce", 14), ("catorse", 14), ("quince", 15),
    ("quinse", 15), ("dieciseis", 16), ("diesiseis", 16), ("diecisiete", 17), ("diesisiete", 17),
    ("dieciocho", 18), ("diesiocho", 18), ("diez y seis", 16), ("diez y siete", 17),
    ("diez y ocho", 18), ("nineteen", 19), ("diecinueve", 19), ("diesinueve", 19),
];
/// Child nouns of the `soy [un|una] <noun> de N` lead, folded.
const CHILD_NOUNS: &[&str] = &["nino", "nina", "chico", "chica", "muchacho", "muchacha"];
/// Words right after a bare `años` that make it a duration (D-6087, D-6102); `en` and `asi`
/// are read apart.
#[rustfmt::skip]
const DIRECT: &[&str] = &[
    "con", "de", "aqui", "aca", "ahi", "alli", "alla", "desde", "sin", "que", "casado", "casada",
];
/// Words ending like a gerund that are none.
const NOT_GERUNDS: &[&str] = &["cuando", "ando", "mando", "entiendo", "atiendo", "tiendo"];
/// Clitics a gerund may carry, longest first (AR-23).
const CLITICS: &[&str] = &[
    "los", "las", "les", "nos", "me", "te", "se", "lo", "la", "le",
];
/// Words that must come directly before a school phrase for it to be the sender's own school.
const BEFORE_SCHOOL: &[&[&str]] = &[&["im", "in"], &["i", "am", "in"], &["i", "go", "to"]];
/// School phrases a sender uses about themselves (INT-038), folded.
const SCHOOLS: &[&[&str]] = &[
    &["middle", "school"],
    &["junior", "high"],
    &["high", "school"],
];

/// An age unit's reading.
#[derive(Debug, Clone, Copy)]
struct AgeUnit {
    /// After it any boundary counts (`years old`, `años`).
    full: bool,
    /// A Spanish year unit, the only one `tengo` takes (D-996).
    spanish: bool,
    /// A bare `años` or `año`, after which the exclusions read.
    bare: bool,
}

impl AgeUnit {
    const fn new(full: bool, spanish: bool, bare: bool) -> Self {
        Self {
            full,
            spanish,
            bare,
        }
    }
}

/// What follows a number.
#[derive(Debug, Clone, Copy)]
enum Unit {
    None,
    NonAge,
    Age(AgeUnit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Num,
    Mark,
    Cut,
}

/// One lexeme: a folded word, a digit run, one mark or the scrubber's cut.
#[derive(Debug)]
struct Lex {
    kind: Kind,
    text: String,
    /// Whether a space comes before it.
    sp: bool,
}

/// The lexemes of the words, read by the grammar.
struct Text(Vec<Lex>);

/// How a candidate is read after its lead.
#[derive(Debug, Clone, Copy, Default)]
struct Ctx {
    /// Any boundary counts (`cumplí`, `acabo de cumplir`, the child-noun lead).
    strong: bool,
    /// The unit the lead needs.
    need: Need,
    /// The whole Spanish exclusion list after a bare `años` (`tengo`, `cumplir` leads); other
    /// leads read only `de experiencia` (D-6186).
    excl: bool,
    /// N minus 1 (`almost N`, `I'll be N`).
    minus1: bool,
    /// A `[removed]` came between lead and number: a full unit needs the strict boundary.
    cut: bool,
    /// The `I turned` lead: `on` and `N <time unit> ago` are boundaries too.
    turned: bool,
    /// A hedge came first, so English `one` may be an age.
    hedged: bool,
    /// A separator bridged lead and number: the strict boundary looks past later ones (D-6186).
    sep: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Need {
    #[default]
    Any,
    Spanish,
    Full,
}

/// A number read at a position.
struct Num {
    val: u32,
    next: usize,
    one: bool,
}

/// Whether the sender gives their own age as under 18, or says they are in middle school, junior
/// high or high school (INT-038): every own-age form the grammar reads ("I'm only 12", "my age is
/// 11", "tengo doce años"), the lowest stated age deciding, never a duration or comparison
/// ("I'm 15 years older than my wife", "tengo 20 años trabajando aquí"). Someone else's age ("my
/// 15-year-old broke the door") is a normal request. An emergency keyword is handled first by
/// the caller (INT-002).
#[must_use]
pub fn age_stop(words: &str) -> Option<AgeStop> {
    let t = Text::new(words);
    let mut out = Vec::new();
    for i in 0..t.0.len() {
        i_leads(&t, i, &mut out);
        spanish_leads(&t, i, &mut out);
    }
    let folded = fold(words);
    let w: Vec<&str> = folded.split(' ').collect();
    if in_school(&w) {
        out.push(AgeStop::Under18);
    }
    out.iter()
        .copied()
        .find(|s| *s == AgeStop::Under13)
        .or_else(|| out.first().copied())
}

/// Whether the sender says "I'm in", "I am in" or "I go to" directly before a school phrase.
/// "I live near the high school" is a normal request.
fn in_school(t: &[&str]) -> bool {
    SCHOOLS.iter().any(|school| {
        t.windows(school.len()).enumerate().any(|(at, w)| {
            w == *school
                && BEFORE_SCHOOL
                    .iter()
                    .any(|lead| at >= lead.len() && t[at - lead.len()..at] == **lead)
        })
    })
}

/// The tier of a stated age (INT-038).
fn tier(age: u32) -> Option<AgeStop> {
    match age {
        0..13 => Some(AgeStop::Under13),
        13..18 => Some(AgeStop::Under18),
        _ => None,
    }
}

/// The tier of `under N`, `not N yet` or `menor de N`: up to 13 Under13, 14 to 18 Under18.
fn under_tier(n: u32) -> Option<AgeStop> {
    match n {
        0..=13 => Some(AgeStop::Under13),
        14..=18 => Some(AgeStop::Under18),
        _ => None,
    }
}

impl Text {
    fn new(words: &str) -> Self {
        let mut out = Vec::new();
        for token in words.split_whitespace() {
            if token == REMOVED {
                out.push(Lex {
                    kind: Kind::Cut,
                    text: String::new(),
                    sp: true,
                });
            } else {
                lex_token(token, &mut out);
            }
        }
        Self(out)
    }

    fn word(&self, i: usize) -> Option<&str> {
        self.0
            .get(i)
            .filter(|l| l.kind == Kind::Word)
            .map(|l| l.text.as_str())
    }

    fn mark(&self, i: usize) -> Option<&str> {
        self.0
            .get(i)
            .filter(|l| l.kind == Kind::Mark)
            .map(|l| l.text.as_str())
    }

    fn is(&self, i: usize, w: &str) -> bool {
        self.word(i) == Some(w)
    }

    fn kind(&self, i: usize) -> Option<Kind> {
        self.0.get(i).map(|l| l.kind)
    }

    /// Whether lexeme `i` is joined to the one before it.
    fn joined(&self, i: usize) -> bool {
        self.0.get(i).is_some_and(|l| !l.sp)
    }

    /// The end of `phrase` (pieces split by spaces) at `i`; a joined `-` may come before a piece.
    fn phrase(&self, i: usize, phrase: &str) -> Option<usize> {
        let mut k = i;
        for piece in phrase.split(' ') {
            if self.mark(k) == Some("-") && self.joined(k) {
                k += 1;
            }
            let l = self.0.get(k).filter(|l| l.kind != Kind::Cut)?;
            if l.text != piece {
                return None;
            }
            k += 1;
        }
        Some(k)
    }

    /// The longest of `phrases` at `i`: its end and its index.
    fn longest<'a>(
        &self,
        i: usize,
        phrases: impl Iterator<Item = &'a str>,
    ) -> Option<(usize, usize)> {
        phrases
            .enumerate()
            .filter_map(|(n, p)| Some((self.phrase(i, p)?, n)))
            .max_by_key(|(end, n)| (*end, usize::MAX - n))
    }

    /// Up to `max` hedges of `list` at `i`: the position after them, their count and whether one
    /// is an N-minus-1 form.
    fn hedges(&self, i: usize, list: &[(&str, bool)], max: usize) -> (usize, usize, bool) {
        let (mut k, mut count, mut minus1) = (i, 0, false);
        while count < max {
            let Some((end, n)) = self.longest(k, list.iter().map(|h| h.0)) else {
                break;
            };
            (k, count, minus1) = (end, count + 1, minus1 || list[n].1);
        }
        (k, count, minus1)
    }
}

/// Cuts one whitespace token into lexemes: letter runs (folded), digit runs and single marks.
fn lex_token(token: &str, out: &mut Vec<Lex>) {
    let start = out.len();
    for c in token.chars() {
        let kind = if c.is_ascii_digit() {
            Kind::Num
        } else if c.is_alphabetic() {
            Kind::Word
        } else {
            Kind::Mark
        };
        let joins = kind != Kind::Mark && out.len() > start;
        match out.last_mut() {
            Some(last) if joins && last.kind == kind => fold_into(&mut last.text, c),
            _ => {
                let mut text = String::new();
                fold_into(&mut text, c);
                let sp = out.len() == start;
                out.push(Lex { kind, text, sp });
            }
        }
    }
}

/// Lower case with the Spanish accents folded.
fn fold_into(text: &mut String, c: char) {
    for l in c.to_lowercase() {
        text.push(match l {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            l => l,
        });
    }
}

/// The leads that start with `I` (INT-038): `I'm` (any mark or space between, `im`, `iam`, `I
/// am`), `I'll be` (`ill be`, `I will be`), `I turned`, `I just turned` and `I have`.
fn i_leads(t: &Text, i: usize, out: &mut Vec<AgeStop>) {
    let (form, j) = match t.word(i) {
        Some("im" | "iam") => ("m", i + 1),
        Some("ill") => ("ll", i + 1),
        Some("i") => {
            let mut k = i + 1;
            while t.mark(k).is_some() {
                k += 1;
            }
            (t.word(k).unwrap_or_default(), k + 1)
        }
        _ => return,
    };
    let weak = Ctx::default();
    match form {
        "m" | "am" => after_im(t, j, out),
        "ll" | "will" if t.is(j, "be") => {
            let c = Ctx {
                minus1: true,
                hedged: true,
                ..weak
            };
            found(t, claim(t, j + 1, c), out);
        }
        "turned" | "just" => {
            let j = if form == "just" && t.is(j, "turned") {
                j + 1
            } else {
                j
            };
            let c = Ctx {
                turned: true,
                ..weak
            };
            if form == "turned" || t.is(j - 1, "turned") {
                found(t, claim(t, j, c), out);
            }
        }
        "have" => {
            let c = Ctx {
                need: Need::Full,
                cut: true,
                ..weak
            };
            found(t, claim(t, j, c), out);
        }
        _ => {}
    }
}

/// What may follow `I'm`: a colon or emoji separator, a cut name, the `under` and minor forms
/// (`under` and `not` also after non-future hedges, D-6186), `age`, up to two hedges, `a` before
/// a full unit, then the number.
fn after_im(t: &Text, lead: usize, out: &mut Vec<AgeStop>) {
    let s = skip_seps(t, lead);
    let (j, cut) = skip_cut(t, s);
    under_forms(t, j, cut, out);
    let (k, count, minus1) = t.hedges(j, HEDGES, 2);
    if count > 0 && !minus1 {
        under_forms(t, k, cut, out);
    }
    if let Some(e) = minor_end(t, k) {
        found_tier(t, Some(AgeStop::Under18), e, out);
    }
    let k = if count == 0 && t.is(k, "age") {
        k + 1
    } else {
        k
    };
    let c = Ctx {
        minus1,
        hedged: count > 0,
        cut,
        sep: s > lead,
        ..Ctx::default()
    };
    if t.is(k, "a") {
        found(
            t,
            claim(
                t,
                k + 1,
                Ctx {
                    need: Need::Full,
                    ..c
                },
            ),
            out,
        );
    }
    found(t, claim(t, k, c), out);
}

/// `under N`, `not N yet` and `not even N` (`yet` optional) after `I'm` (D-6087), then a
/// correction (D-6186).
fn under_forms(t: &Text, j: usize, cut: bool, out: &mut Vec<AgeStop>) {
    if let Some((n, end)) = under_form(t, j, cut) {
        found_tier(t, under_tier(n), end, out);
    }
}

/// The N of an `under N`, `not N yet` or `not even N` form at `j`, and its end.
fn under_form(t: &Text, j: usize, cut: bool) -> Option<(u32, usize)> {
    if t.is(j, "under") {
        under_claim(t, j + 1, Some(false), cut)
    } else if t.phrase(j, "not even").is_some() {
        under_claim(t, j + 2, Some(false), cut)
    } else if t.is(j, "not") {
        under_claim(t, j + 1, Some(true), cut)
    } else {
        None
    }
}

/// The end of `a minor`, `underage` or `under age` at `k` at the strict boundary.
fn minor_end(t: &Text, k: usize) -> Option<usize> {
    ["a minor", "underage", "under age"]
        .iter()
        .find_map(|m| t.phrase(k, m).filter(|&e| strict(t, e, false)))
}

/// The N of an `under`, `not ... yet` or `menor de` form at `k`, and its end: a non-age unit, a
/// comparison or a Spanish exclusion drops it (D-6186); with no unit, a bare English unit or after
/// a cut it needs the strict boundary. `yet`: `Some(true)` needs it, `Some(false)` skips it, `None`
/// reads none.
fn under_claim(t: &Text, k: usize, yet: Option<bool>, cut: bool) -> Option<(u32, usize)> {
    let n = number(t, k)?;
    if no_age_after(t, n.next, n.val) {
        return None;
    }
    let (unit, mut end) = read_unit(t, n.next);
    if compared(t, unit, end) {
        return None;
    }
    match yet {
        Some(true) if !t.is(end, "yet") => return None,
        Some(_) if t.is(end, "yet") => end += 1,
        _ => {}
    }
    let open = match unit {
        Unit::NonAge => return None,
        Unit::Age(u) if u.bare && excluded(t, end, false) => return None,
        Unit::Age(u) => u.full && !cut,
        Unit::None => false,
    };
    (open || strict(t, end, false)).then_some((n.val, end))
}

/// The Spanish leads: `tengo` (hedges before or after), the `cumplir` leads, `soy` and `mi edad`;
/// `my age` too.
fn spanish_leads(t: &Text, i: usize, out: &mut Vec<AgeStop>) {
    if t.is(i, "tengo") {
        let before = i > 0
            && t.word(i - 1)
                .is_some_and(|w| TENGO_HEDGES.iter().any(|h| h.0 == w));
        let s = skip_seps(t, i + 1);
        let (k, count, minus1) = t.hedges(s, TENGO_HEDGES, 2);
        let c = Ctx {
            need: Need::Spanish,
            excl: true,
            minus1: minus1 || (before && t.is(i - 1, "casi")),
            hedged: count > 0 || before,
            sep: s > i + 1,
            ..Ctx::default()
        };
        found(t, claim(t, k, c), out);
    }
    if let Some((end, n)) = t.longest(i, CUMPLIR.iter().map(|c| c.0)) {
        let k = if t.is(end, "los") { end + 1 } else { end };
        let strong = CUMPLIR[n].1;
        let c = Ctx {
            strong,
            excl: true,
            minus1: !strong,
            ..Ctx::default()
        };
        found(t, claim(t, k, c), out);
    }
    if t.is(i, "soy") {
        after_soy(t, i + 1, out);
    }
    if let Some(end) = t.phrase(i, "my age").or_else(|| t.phrase(i, "mi edad")) {
        my_age(t, end, out);
    }
}

/// `my age` or `mi edad`, then `is` or `es`, punctuation or nothing, then hedges and N.
fn my_age(t: &Text, end: usize, out: &mut Vec<AgeStop>) {
    let mut k = if t.is(end, "is") || t.is(end, "es") {
        end + 1
    } else {
        end
    };
    while t.mark(k).is_some() {
        k += 1;
    }
    let (k, count, minus1) = t.hedges(k, HEDGES, 2);
    let c = Ctx {
        minus1,
        hedged: count > 0,
        ..Ctx::default()
    };
    found(t, claim(t, k, c), out);
}

/// What may follow `soy`: a cut word, the `menor` forms, `de` N with a full unit, or an optional
/// hedge, `un` or `una`, a child noun, `de` and N (a strong lead).
fn after_soy(t: &Text, j: usize, out: &mut Vec<AgeStop>) {
    let (j, cut) = skip_cut(t, j);
    if let Some((tier, end)) = menor_form(t, j, cut) {
        found_tier(t, tier, end, out);
    }
    if t.is(j, "de") {
        let c = Ctx {
            need: if cut { Need::Any } else { Need::Full },
            strong: cut,
            cut,
            ..Ctx::default()
        };
        found(t, claim(t, j + 1, c), out);
    }
    let (k, _, _) = t.hedges(j, TENGO_HEDGES, 1);
    let k = if t.is(k, "un") || t.is(k, "una") {
        k + 1
    } else {
        k
    };
    if t.word(k).is_some_and(|w| CHILD_NOUNS.contains(&w)) && t.is(k + 1, "de") {
        let c = Ctx {
            strong: true,
            ..Ctx::default()
        };
        found(t, claim(t, k + 2, c), out);
    }
}

/// The tier and end of a `menor` form at `j`: `menor de edad` is Under18; `menor de N` (also
/// after `un` or `una`, read first, D-6186) reads as `under N`; then `un menor` or `una menor` and
/// a bare `menor` at a boundary are Under18; `menor que` is a comparison. Each reading
/// is in [`menor_de`].
fn menor_form(t: &Text, j: usize, cut: bool) -> Option<(Option<AgeStop>, usize)> {
    let k = if t.is(j, "un") || t.is(j, "una") {
        j + 1
    } else {
        j
    };
    if !t.is(k, "menor") {
        return None;
    }
    if let Some(e) = t.phrase(k + 1, "de edad") {
        return Some((Some(AgeStop::Under18), e));
    }
    if t.is(k + 1, "de") && number(t, k + 2).is_some() {
        return menor_de(t, k, cut, k > j);
    }
    let compared = t.is(k + 1, "que")
        && (t.kind(k + 2) == Some(Kind::Cut)
            || t.word(k + 2).is_some_and(|w| QUE_PERSON.contains(&w)));
    let generic = (k > j && !compared) || strict(t, k + 1, false);
    generic.then_some((Some(AgeStop::Under18), k + 1))
}

/// Skips one scrubber cut: the rest reads as if it were absent, with the strict boundary.
fn skip_cut(t: &Text, j: usize) -> (usize, bool) {
    if t.kind(j) == Some(Kind::Cut) {
        (j + 1, true)
    } else {
        (j, false)
    }
}

/// Adds a numeric candidate's tier, then its correction (INT-038).
fn found(t: &Text, claim: Option<(u32, usize)>, out: &mut Vec<AgeStop>) {
    if let Some((age, end)) = claim {
        found_tier(t, tier(age), end, out);
    }
}

/// Adds a first claim's tier (none for an adult), then the tier of one correction after its end:
/// the lowest tier decides (D-6090, D-6186).
fn found_tier(t: &Text, first: Option<AgeStop>, end: usize, out: &mut Vec<AgeStop>) {
    out.extend(first);
    out.extend(correction(t, end));
}

/// The tier after one of the three exact correction phrases (`but actually`, `but really`, `pero
/// en realidad`) at `end`, across up to [`MAX_SEPS`] marks (INT-038, D-6186). One hop only: the
/// target is read once and never looks for another correction, so a long chain is linear.
fn correction(t: &Text, end: usize) -> Option<AgeStop> {
    let mut k = end;
    while k < end + MAX_SEPS && t.mark(k).is_some() {
        k += 1;
    }
    let p = ["but actually", "but really", "pero en realidad"]
        .iter()
        .find_map(|p| t.phrase(k, p))?;
    let mut k = p;
    while k < p + MAX_SEPS && t.mark(k).is_some() {
        k += 1;
    }
    let (j, count, minus1) = t.hedges(k, HEDGES, 2);
    if let Some((n, _)) = under_form(t, j, false).filter(|_| !minus1) {
        return under_tier(n);
    }
    if minor_end(t, j).is_some() {
        return Some(AgeStop::Under18);
    }
    if let Some((tier, _)) = menor_form(t, j, false) {
        return tier;
    }
    let c = Ctx {
        minus1,
        hedged: count > 0,
        ..Ctx::default()
    };
    claim(t, j, c).and_then(|(age, _)| tier(age))
}

/// One candidate at `j` after a lead: the number, its unit and the boundary after it. `None`
/// when no age is read there; the age is N minus 1 for the N-minus-1 forms.
fn claim(t: &Text, j: usize, c: Ctx) -> Option<(u32, usize)> {
    let n = number(t, j)?;
    let k = skip_ish(t, n.next);
    if no_age_after(t, k, n.val) {
        return None;
    }
    let (unit, end) = unit_after(t, k);
    if compared(t, unit, end) {
        return None;
    }
    let age = match unit {
        Unit::NonAge => return None,
        Unit::Age(u) => Some(u),
        Unit::None => None,
    };
    let fits = match c.need {
        Need::Any => true,
        Need::Spanish => age.is_some_and(|u| u.spanish),
        Need::Full => age.is_some_and(|u| u.full),
    };
    let unitless = age.is_none();
    if !fits || (unitless && (n.val < 6 || (n.one && !c.hedged))) {
        return None;
    }
    let full = age.is_some_and(|u| u.full);
    let open = if c.cut {
        c.strong && full
    } else {
        full || c.strong
    };
    let ok = if open {
        !(age.is_some_and(|u| u.bare) && excluded(t, end, c.excl))
    } else {
        let b = if c.sep { skip_seps(t, end) } else { end };
        strict(t, b, c.turned) || clause_phrase(t, end, c)
    };
    ok.then(|| (n.val.saturating_sub(u32::from(c.minus1)), end))
}

/// A number at `j`: digits or a number word. `None` for a `#` or `$` number, a thousands comma,
/// a joined range or more than three digits. `N 1/2`, `N½` and `N and a half` read N.
fn number(t: &Text, j: usize) -> Option<Num> {
    match t.kind(j)? {
        Kind::Word => {
            let (end, n) = t.longest(j, NUMBERS.iter().map(|n| n.0))?;
            Some(Num {
                val: NUMBERS[n].1,
                next: half(t, end),
                one: NUMBERS[n].0 == "one",
            })
        }
        Kind::Num => digits(t, j),
        Kind::Mark | Kind::Cut => None,
    }
}

/// A digit run at `j` (D-6090): a joined comma or point then digits is a decimal (its whole part
/// counts) unless the comma has exactly three digits after it; a joined `-` or `/` is a range.
fn digits(t: &Text, j: usize) -> Option<Num> {
    if j > 0 && t.joined(j) && matches!(t.mark(j - 1), Some("#" | "$")) {
        return None;
    }
    let text = t.0.get(j).filter(|l| l.kind == Kind::Num)?.text.as_str();
    let (text, mut k) = if t.mark(j + 1) == Some("⁄") && t.joined(j + 1) && text.len() > 1 {
        let whole = text.strip_suffix('1').filter(|_| num_is(t, j + 2, "2"));
        whole.map_or((text, j + 1), |w| (w, j + 3))
    } else {
        (text, j + 1)
    };
    if text.len() > 3 {
        return None;
    }
    let val = text.parse().ok()?;
    let next = t.0.get(k + 1).filter(|l| !l.sp && l.kind == Kind::Num);
    if let Some(after) = next.filter(|_| t.joined(k)).map(|l| l.text.len()) {
        let list = t.mark(k + 2) == Some(",") && t.kind(k + 3) == Some(Kind::Num);
        match t.mark(k) {
            Some(",") if list => return None,
            Some(",") if after != 3 => k += 2,
            Some(".") if after <= 2 => k += 2,
            Some(_) => return None,
            None => {}
        }
    }
    Some(Num {
        val,
        next: half(t, k),
        one: false,
    })
}

fn num_is(t: &Text, i: usize, digits: &str) -> bool {
    t.0.get(i)
        .is_some_and(|l| !l.sp && l.kind == Kind::Num && l.text == digits)
}

/// Skips `and a half` or a spaced `1/2` after a number.
fn half(t: &Text, k: usize) -> usize {
    if let Some(end) = t.phrase(k, "and a half") {
        return end;
    }
    let one =
        t.0.get(k)
            .is_some_and(|l| l.kind == Kind::Num && l.text == "1");
    if one && matches!(t.mark(k + 1), Some("/" | "⁄")) && t.joined(k + 1) && num_is(t, k + 2, "2")
    {
        k + 3
    } else {
        k
    }
}

/// Skips an `ish` after a number: `12ish`, `12 -ish`, `12 (ish)`.
fn skip_ish(t: &Text, k: usize) -> usize {
    let mut m = k;
    while matches!(t.mark(m), Some("(" | "-" | "~")) {
        m += 1;
    }
    if !t.is(m, "ish") {
        return k;
    }
    m += 1;
    while t.mark(m) == Some(")") {
        m += 1;
    }
    m
}

/// Whether what follows a number at `k` makes it no age (D-6090, D-6186): a comma list, a comma
/// then a number with a non-age unit, a spaced range, a comma then a non-age unit then `away` or
/// the end, a bracket then a non-age unit, or a colon or emoji separator then a non-age unit.
fn no_age_after(t: &Text, k: usize, val: u32) -> bool {
    let non_age = |i| t.longest(i, NON_AGE.iter().copied()).map(|(end, _)| end);
    let comma_tail =
        t.mark(k) == Some(",") && non_age(k + 1).is_some_and(|e| duration_tail(t, e, false));
    let bracket = matches!(t.mark(k), Some("(" | "["))
        && non_age(k + 1).is_some_and(|e| duration_tail(t, e, true));
    let s = skip_seps(t, k);
    let sep_tail = s > k && non_age(s).is_some_and(|e| duration_tail(t, e, false));
    comma_list(t, k) || comma_unit(t, k) || range(t, k, val) || comma_tail || bracket || sep_tail
}

/// A Spanish word after `menor que` that names the person compared ("menor que mi hermano").
#[rustfmt::skip]
const QUE_PERSON: &[&str] = &[
    "mi", "mis", "tu", "tus", "su", "sus", "el", "la", "los", "las", "yo", "ella", "ellas",
    "ellos", "usted", "nuestro", "nuestra", "nuestros", "nuestras",
];

/// Whether a bare English year unit is followed, across marks, by a comparison or duration word
/// ("I'm 12 years, older than my wife", D-6186).
fn compared(t: &Text, unit: Unit, end: usize) -> bool {
    if !matches!(unit, Unit::Age(u) if !u.full) {
        return false;
    }
    let mut g = end;
    while g < end + MAX_SEPS && t.mark(g).is_some_and(|m| !SENTENCE_END.contains(&m)) {
        g += 1;
    }
    let than = (t.is(g, "older") || t.is(g, "younger")) && t.is(g + 1, "than");
    g > end && (than || (t.is(g, "away") && g + 1 >= t.0.len()))
}

/// The end of the text or a sentence-end mark at `k`: `I turned N on` may end here (D-6213).
fn tail_end(t: &Text, k: usize) -> bool {
    k >= t.0.len() || t.mark(k).is_some_and(|m| SENTENCE_END.contains(&m))
}

/// After a non-age unit ending at `e`: `away`, the end of the text, or with `bracket` a `)`
/// (D-6213: "I'm 12 😭 day 2 home alone" stays an age).
fn duration_tail(t: &Text, e: usize, bracket: bool) -> bool {
    t.is(e, "away") || e >= t.0.len() || (bracket && t.mark(e) == Some(")"))
}

/// A run of three or more comma-joined numbers is no age (D-6090).
fn comma_list(t: &Text, k: usize) -> bool {
    let num = |i| t.kind(i) == Some(Kind::Num);
    t.mark(k) == Some(",") && num(k + 1) && t.mark(k + 2) == Some(",") && num(k + 3)
}

/// A comma, then another number (optionally after `maybe`, `or` or `to`) with a non-age unit.
fn comma_unit(t: &Text, k: usize) -> bool {
    if t.mark(k) != Some(",") {
        return false;
    }
    let j = k + usize::from(["maybe", "or", "to"].iter().any(|w| t.is(k + 1, w)));
    number(t, j + 1).is_some_and(|n| matches!(read_unit(t, skip_ish(t, n.next)).0, Unit::NonAge))
}

/// A range: a `-`, `–`, `—`, `/` or `~` spaced from the number after it, then a number with a
/// non-age unit, larger or not (D-6186: the dash joined to the first or not, "I'm 10– 15 min
/// away", "I'm 15 - 10 minutes away"), or, with the dash spaced from both (D-6149), a plain
/// larger number with nothing joined after it ("I'm 10 – 15");
/// an ordinal, a `#` number or a smaller count is no range ("I'm 12 - 7th grade").
fn range(t: &Text, k: usize, val: u32) -> bool {
    let dash = matches!(t.mark(k), Some("-" | "–" | "—" | "/" | "~"));
    let Some(second) = t.0.get(k + 1).filter(|l| l.kind == Kind::Num) else {
        return false;
    };
    let unit = matches!(read_unit(t, k + 2).0, Unit::NonAge);
    let away = t
        .longest(k + 2, NON_AGE.iter().copied())
        .is_some_and(|(e, _)| t.is(e, "away"));
    let larger = second.text.parse::<u32>().is_ok_and(|v| v > val);
    let plain = larger && second.text.len() <= 3 && !t.joined(k) && !t.joined(k + 2);
    dash && ((unit && (larger || away)) || plain)
}

/// The unit at `k` and the position after it; a year unit takes `and M months` or `y M meses`.
fn read_unit(t: &Text, k: usize) -> (Unit, usize) {
    if t.longest(k, NON_AGE.iter().copied()).is_some() {
        return (Unit::NonAge, k);
    }
    let prime = t.mark(k).is_some_and(|m| PRIMES.contains(&m)) && t.joined(k);
    if prime && !quoted(t, k) {
        return (Unit::NonAge, k);
    }
    let Some((end, n)) = t.longest(k, AGE_UNITS.iter().map(|u| u.0)) else {
        return (Unit::None, k);
    };
    if possessive(t, end) {
        return (Unit::NonAge, k);
    }
    let more = ["and", "y"].iter().find(|w| t.is(end, w)).and_then(|_| {
        let m = number(t, end + 1)?;
        ["months", "month", "meses", "mes"]
            .iter()
            .find_map(|u| t.phrase(m.next, u))
    });
    let unit = AGE_UNITS[n].1;
    match more {
        Some(m) if t.is(m, "old") => (Unit::Age(EN_FULL), m + 1),
        Some(m) => t
            .phrase(m, "de edad")
            .map_or((Unit::Age(unit), m), |e| (Unit::Age(ES_FULL), e)),
        None => (Unit::Age(unit), end),
    }
}

/// `menor de N` with `menor` at `k`: `under N`; when that fails, `un menor` or `una menor` (`un`)
/// stays Under18 unless N has a non-age unit or `de experiencia` (D-6214).
fn menor_de(t: &Text, k: usize, cut: bool, un: bool) -> Option<(Option<AgeStop>, usize)> {
    if let Some((n, e)) = under_claim(t, k + 2, None, cut) {
        return Some((under_tier(n), e));
    }
    let n = number(t, k + 2)?;
    let (unit, end) = read_unit(t, n.next);
    let other = no_age_after(t, n.next, n.val) || matches!(unit, Unit::NonAge);
    let other = other || t.phrase(end, "de experiencia").is_some();
    (un && !other).then_some((Some(AgeStop::Under18), k + 1))
}

/// A joined `'s` then a word right after an age unit ("I'm a 12-year-old's parent"): someone
/// else's age, never an own-age claim (D-6186; any noun, no role list). `old` is no noun:
/// "12 year's old" is a misspelt own age (D-6214).
fn possessive(t: &Text, end: usize) -> bool {
    matches!(t.mark(end), Some("'" | "’"))
        && t.joined(end)
        && t.is(end + 1, "s")
        && t.joined(end + 1)
        && t.word(end + 2).is_some_and(|w| w != "old")
}

/// The unit at `k`; across a bounded colon or emoji separator only an age unit is read, so a
/// separator never bridges to a non-age unit (D-6186).
fn unit_after(t: &Text, k: usize) -> (Unit, usize) {
    let s = skip_seps(t, k);
    match read_unit(t, s) {
        (Unit::Age(u), end) if s > k => (Unit::Age(u), end),
        _ => read_unit(t, k),
    }
}

/// Skips up to [`MAX_SEPS`] separators at `k`: a colon or an emoji piece (D-6186).
fn skip_seps(t: &Text, k: usize) -> usize {
    let mut m = k;
    while m < k + MAX_SEPS && t.mark(m).is_some_and(|s| s == ":" || s.chars().all(emoji)) {
        m += 1;
    }
    m
}

/// An emoji piece: a pictograph, a dingbat, a variation selector or a joiner.
fn emoji(c: char) -> bool {
    matches!(u32::from(c), 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F | 0x200D)
}

/// An exact "now" phrase, or after an N-minus-1 or `I turned` lead `in` or `en` and a month,
/// at a clause end (the strict boundary) at `k` (INT-038, D-6186).
fn clause_phrase(t: &Text, k: usize, c: Ctx) -> bool {
    let month = (c.minus1 || c.turned)
        && (t.is(k, "in") || t.is(k, "en"))
        && t.word(k + 1).is_some_and(|w| MONTHS.contains(&w));
    NOW.iter()
        .find_map(|p| t.phrase(k, p))
        .or(month.then_some(k + 2))
        .is_some_and(|e| strict(t, e, false))
}

/// Whether the mark at `k` closes a quote of its own type that an earlier spaced mark opened and
/// none closed since ("'I'm 12'"); a mark inside a word neither opens nor closes, and a prime is
/// never a quote (D-6186).
fn quoted(t: &Text, k: usize) -> bool {
    let Some(close) = t.0.get(k).filter(|l| !matches!(l.text.as_str(), "′" | "″")) else {
        return false;
    };
    let mut open = false;
    for (i, l) in t.0.iter().enumerate().take(k) {
        if l.kind != Kind::Mark || l.text != close.text {
            continue;
        }
        if l.sp && t.joined(i + 1) {
            open = true;
        } else if !l.sp && !t.joined(i + 1) {
            open = false;
        }
    }
    open
}

/// The strict boundary after a bare unit or no unit: the end, a mark or symbol (AR-21), a cut, an
/// `AFTER_AGE` word, the pair `at home`, an N-minus-1 hedge, a run of 7 or more digits; after `I
/// turned` also `on` and `N <time unit> ago`.
fn strict(t: &Text, k: usize, turned: bool) -> bool {
    let Some(l) = t.0.get(k) else {
        return true;
    };
    match l.kind {
        Kind::Mark | Kind::Cut => true,
        Kind::Num => phone_run(t, k) || (turned && ago(t, k)),
        Kind::Word => {
            AFTER_AGE.contains(&l.text.as_str())
                || t.phrase(k, "at home").is_some()
                || t.longest(k, HEDGES.iter().filter(|h| h.1).map(|h| h.0))
                    .is_some()
                || (turned && l.text == "on" && calendar(t, k + 1))
        }
    }
}

/// A weekday, a month, a birthday or holiday (`my bday`, `christmas`, `the weekend`, `new
/// years`, `valentine's day`), a day of the month (`the 3rd`, `3rd`, `15 March`), a joined date
/// (`3/15`) or the end at `k`: `I turned N on` reads only these (D-6186, D-6213, D-6214).
fn calendar(t: &Text, k: usize) -> bool {
    let w = if t.is(k, "my") || t.is(k, "the") {
        k + 1
    } else {
        k
    };
    let month_day =
        t.kind(k) == Some(Kind::Num) && t.word(k + 1).is_some_and(|m| MONTHS.contains(&m));
    let d = if possessive(t, w + 1) { w + 3 } else { w + 1 };
    let named_day = t.word(w).is_some() && (t.is(d, "day") || t.is(d, "eve"));
    let holiday = named_day || (t.is(w, "new") && t.word(d).is_some_and(|y| y.starts_with("year")));
    let date = t.kind(k) == Some(Kind::Num)
        && t.joined(k + 1)
        && matches!(t.mark(k + 1), Some("/" | "-"))
        && t.joined(k + 2)
        && t.kind(k + 2) == Some(Kind::Num);
    t.word(w)
        .is_some_and(|w| DAYS.contains(&w) || MONTHS.contains(&w))
        || day_of_month(t, w)
        || date
        || month_day
        || holiday
        || tail_end(t, k)
}

/// A day number 1 to 31 at `k` with a joined ordinal ending (`3rd`, `15th`).
fn day_of_month(t: &Text, k: usize) -> bool {
    let day = t.kind(k) == Some(Kind::Num)
        && t.0[k]
            .text
            .parse::<u32>()
            .is_ok_and(|d| (1..=31).contains(&d));
    let suffix = t.joined(k + 1)
        && t.word(k + 1)
            .is_some_and(|w| ["st", "nd", "rd", "th"].contains(&w));
    day && suffix
}

/// Whether 7 or more digits follow at `k` (a phone number), across marks such as `-` and `.`.
fn phone_run(t: &Text, k: usize) -> bool {
    let mut digits = 0;
    let mut i = k;
    while let Some(l) =
        t.0.get(i)
            .filter(|l| l.kind != Kind::Word && l.kind != Kind::Cut)
    {
        if l.kind == Kind::Num {
            digits += l.text.len();
        }
        i += 1;
    }
    digits >= 7
}

/// `N <time unit> ago` at `k` (D-6102).
fn ago(t: &Text, k: usize) -> bool {
    t.longest(k + 1, NON_AGE.iter().copied())
        .is_some_and(|(end, _)| t.is(end, "ago"))
}

/// The Spanish exclusions after a bare `años` (D-6087, D-6102): one `ya` skipped, then `de
/// experiencia` even after a comma or emoji (every lead, D-6186); with `all` (the `tengo` and
/// `cumplir` leads) also a word of the direct-follow list right after it, or a gerund after marks.
fn excluded(t: &Text, k: usize, all: bool) -> bool {
    let k = if t.is(k, "ya") { k + 1 } else { k };
    let direct = match t.word(k) {
        Some("en") => !en_allowed(t, k + 1),
        Some("asi") => !t.is(k + 1, "que"),
        Some(w) => DIRECT.contains(&w),
        None => false,
    };
    let mut g = k;
    while t.mark(g).is_some() {
        g += 1;
    }
    let word = direct || t.word(g).is_some_and(gerund);
    (all && word) || t.phrase(g, "de experiencia").is_some()
}

/// After `en`: `este momento`, `casa`, or `la casa` or `mi casa` then `sola`, `solo` or `solita`.
fn en_allowed(t: &Text, k: usize) -> bool {
    let alone = || ["sola", "solo", "solita"].iter().any(|w| t.is(k + 2, w));
    t.phrase(k, "este momento").is_some()
        || t.is(k, "casa")
        || ((t.is(k, "la") || t.is(k, "mi")) && t.is(k + 1, "casa") && alone())
}

/// A Spanish gerund: `-ando`, `-iendo` or `-yendo` plus up to two clitics (AR-23), never `cuando`
/// and the other [`NOT_GERUNDS`].
fn gerund(w: &str) -> bool {
    let mut stem = w;
    for _ in 0..3 {
        if NOT_GERUNDS.contains(&stem) {
            return false;
        }
        if ["ando", "iendo", "yendo"].iter().any(|e| stem.ends_with(e)) {
            return true;
        }
        match CLITICS.iter().find(|c| stem.ends_with(*c)) {
            Some(c) => stem = &stem[..stem.len() - c.len()],
            None => return false,
        }
    }
    false
}
