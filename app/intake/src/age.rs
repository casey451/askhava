//! The INT-038 own-age check (T898; D-6047, D-6062, D-6087, D-6090, D-6102, D-6147 to D-6151).
//!
//! One deterministic grammar, no AI and no confirm question, over the scrubbed words both paths
//! pass (`rules.rs:31`, `web_chat.rs:126`). The words are cut into lexemes (folded words, digit
//! runs, single marks and the scrubber's `[removed]`), so case, punctuation and spacing survive.
//! A lead ("I'm", "my age", "I turned", "tengo", "cumplí", "soy ... de", "I have" and the rest),
//! then a number (digits or a number word), then a unit decide one candidate age; the boundary
//! after it and the Spanish exclusions drop durations and comparisons ("tengo 20 años trabajando
//! aquí"). Every candidate, and the school form, joins one choice: the lowest age wins.

use crate::age_school::school_stop;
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
pub(crate) const HEDGES: &[(&str, bool)] = &[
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
    ("estoy por cumplir", false), ("casi cumplo", false), ("cumplo", false), ("cumplire", false),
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
/// Number words one to eighteen and uno to dieciocho, with the seseo spellings, folded.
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
    ("diez y ocho", 18),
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
    /// The Spanish exclusions read after a bare `años` (`tengo`, `cumplir` leads).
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

/// Whether the sender gives their own age as under 18, or an own school or grade form
/// (`age_school`, T912, TD-INT-66: grade K to 6, elementary school or `primaria` Under13) (INT-038):
/// every own-age form the grammar reads ("I'm only 12", "my age is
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
    out.extend(school_stop(words));
    out.iter()
        .copied()
        .find(|s| *s == AgeStop::Under13)
        .or_else(|| out.first().copied())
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
    if let Some(e) = under_forms(t, j, cut, out) {
        chain(t, e, out);
    }
    let (k, count, minus1) = t.hedges(j, HEDGES, 2);
    if count > 0
        && !minus1
        && let Some(e) = under_forms(t, k, cut, out)
    {
        chain(t, e, out);
    }
    if let Some(e) = minor(t, k, out) {
        chain(t, e, out);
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

/// `under N`, `not N yet` and `not even N` (`yet` optional) after `I'm` (D-6087): adds N's tier
/// and returns the end of the form, where a correction may follow (INT-038, D-6237).
fn under_forms(t: &Text, j: usize, cut: bool, out: &mut Vec<AgeStop>) -> Option<usize> {
    let (n, end) = if t.is(j, "under") {
        under_claim(t, j + 1, Some(false), cut)
    } else if let Some(after) = t.phrase(j, "not even") {
        under_claim(t, after, Some(false), cut)
    } else if t.is(j, "not") {
        under_claim(t, j + 1, Some(true), cut)
    } else {
        None
    }?;
    out.extend(under_tier(n));
    Some(end)
}

/// The N of an `under`, `not ... yet` or `menor de` form at `k`: a non-age unit or [`closed_tail`]
/// (D-6237) drops it; with no age unit (or after a cut) it needs the strict boundary. `yet`:
/// `Some(true)` needs it, `Some(false)` skips it, `None` reads none. Returns N and the form's end.
fn under_claim(t: &Text, k: usize, yet: Option<bool>, cut: bool) -> Option<(u32, usize)> {
    let n = number(t, k).filter(|n| !closed_tail(t, n.next))?;
    let (unit, mut end) = read_unit(t, n.next);
    match yet {
        Some(true) if !t.is(end, "yet") => return None,
        Some(_) if t.is(end, "yet") => end += 1,
        _ => {}
    }
    let open = match unit {
        Unit::NonAge => return None,
        Unit::Age(_) => !cut,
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

/// After `soy`: minor forms, `de` N with a full unit or a child noun (`casi` means N minus one).
fn after_soy(t: &Text, j: usize, out: &mut Vec<AgeStop>) {
    let (j, cut) = skip_cut(t, j);
    if let Some(e) = menor_forms(t, j, cut, out) {
        chain(t, e, out);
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
    let (k, _, minus1) = t.hedges(j, TENGO_HEDGES, 1);
    let k = if t.is(k, "un") || t.is(k, "una") {
        k + 1
    } else {
        k
    };
    if t.word(k).is_some_and(|w| CHILD_NOUNS.contains(&w)) && t.is(k + 1, "de") {
        let c = Ctx {
            strong: true,
            minus1,
            ..Ctx::default()
        };
        found(t, claim(t, k + 2, c), out);
    }
}

/// `menor de edad`, `un|una menor` (optional `de edad`), a bare `menor` at a boundary: Under18;
/// `menor de N` (also `un|una`) is `under N`, end first; no `menor que`; [`menor_tail`] drops all
fn menor_forms(t: &Text, j: usize, cut: bool, out: &mut Vec<AgeStop>) -> Option<usize> {
    let k = if t.is(j, "un") || t.is(j, "una") {
        j + 1
    } else {
        j
    };
    if !t.is(k, "menor") || menor_tail(t, k + 1) {
        return None;
    }
    let edad = t.phrase(k + 1, "de edad");
    let generic = (edad.is_some() || k > j || strict(t, k + 1, false)).then(|| {
        out.push(AgeStop::Under18);
        edad.unwrap_or(k + 1)
    });
    let of_n = t
        .is(k + 1, "de")
        .then(|| under_claim(t, k + 2, None, cut))
        .flatten();
    let Some((n, end)) = of_n else {
        return generic;
    };
    out.extend(under_tier(n));
    Some(end)
}

/// Skips one scrubber cut: the rest reads as if it were absent, with the strict boundary.
fn skip_cut(t: &Text, j: usize) -> (usize, bool) {
    if t.kind(j) == Some(Kind::Cut) {
        (j + 1, true)
    } else {
        (j, false)
    }
}

/// Adds a candidate's tier, then follows the corrections after it (INT-038, D-6090, D-6237).
fn found(t: &Text, claim: Option<(u32, usize)>, out: &mut Vec<AgeStop>) {
    if let Some((age, end)) = claim {
        out.extend(tier(age));
        chain(t, end, out);
    }
}

/// One candidate at `j` after a lead: the number, its unit and the boundary after it. `None`
/// when no age is read there; the age is N minus 1 for the N-minus-1 forms.
fn claim(t: &Text, j: usize, c: Ctx) -> Option<(u32, usize)> {
    let (n, c) = claim_number(t, j, c)?;
    let k = skip_ish(t, n.next);
    if comma_list(t, k) || comma_unit(t, k) || closed_tail(t, k) {
        return None;
    }
    let (unit, end) = unit_after(t, k);
    judge(t, &n, unit, end, c).or_else(|| {
        let (unit, end) = months_old(t, k)?;
        judge(t, &n, unit, end, c)
    })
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

/// Follows corrections from a claim's end iteratively (a long chain cannot overflow the stack);
/// each target adds its tier to the one choice, so the lowest valid tier wins (INT-038, D-6237).
fn chain(t: &Text, mut end: usize, out: &mut Vec<AgeStop>) {
    while let Some(k) = correction(t, end) {
        match target(t, k, out) {
            Some(next) => end = next,
            None => return,
        }
    }
}

/// The start of a correction's target at `end`: an optional comma or period, `but` or `pero`,
/// then `actually`, `really` or `en realidad` (D-6090; the comma, D-6237; the period, D-6213).
fn correction(t: &Text, end: usize) -> Option<usize> {
    let b = end + usize::from(matches!(t.mark(end), Some("," | ".")));
    if !(t.is(b, "but") || t.is(b, "pero")) {
        return None;
    }
    ["actually", "really", "en realidad"]
        .iter()
        .find_map(|w| t.phrase(b + 1, w))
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
        match t.mark(k) {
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

/// A range: a `-`, `–`, `—`, `/` or `~`, then a plain larger number with nothing
/// joined after it but a non-age unit ("I'm 10 – 15 min away"); an ordinal, a `#` number or a
/// smaller count is no range ("I'm 12 - 7th grade").
fn range(t: &Text, k: usize, val: u32) -> bool {
    let dash = t.mark(k).is_some_and(|m| DASHES.contains(&m));
    let Some(second) = t.0.get(k + 1).filter(|l| l.kind == Kind::Num) else {
        return false;
    };
    let larger = second.text.len() <= 3 && second.text.parse::<u32>().is_ok_and(|v| v > val);
    // L-1595, D-6847: for "12- 15" exclude only a bare interval here.
    // Let range_tail check that "minutes away" ends the entire message.
    if t.joined(k) {
        return dash && larger && tail_end(t, k + 2);
    }
    let plain = !t.joined(k + 2) || matches!(read_unit(t, k + 2).0, Unit::NonAge);
    dash && larger && plain
}

/// A correction's target at `k`, after an optional comma and up to two `I'm` hedges: an `under`
/// or `not` form, a generic minor, a `menor` form, `a` before a number with a full unit, or a
/// number with a full unit or the unitless boundary (N minus 1 after an N-minus-1 hedge). Adds
/// its tier and returns its end (INT-038, D-6237, D-6213).
fn target(t: &Text, k: usize, out: &mut Vec<AgeStop>) -> Option<usize> {
    let k = k + usize::from(t.mark(k) == Some(","));
    let (h, count, minus1) = t.hedges(k, HEDGES, 2);
    if !minus1 {
        let form = under_forms(t, h, false, out)
            .or_else(|| minor(t, h, out))
            .or_else(|| menor_forms(t, h, false, out));
        if form.is_some() {
            return form;
        }
    }
    let c = Ctx {
        minus1,
        hedged: count > 0,
        ..Ctx::default()
    };
    let full = Ctx {
        need: Need::Full,
        ..c
    };
    let a = t.is(h, "a").then(|| claim(t, h + 1, full)).flatten();
    let (age, end) = a.or_else(|| claim(t, h, c))?;
    out.extend(tier(age));
    Some(end)
}

/// An adult number word at `j` ([`ADULT`]), read only by [`claim`] so a correction after it is
/// followed (D-6237).
fn adult(t: &Text, j: usize) -> Option<Num> {
    let w = t.word(j)?;
    let val = ADULT.iter().find(|a| a.0 == w)?.1;
    Some(Num {
        val,
        next: j + 1,
        one: false,
    })
}

/// `a minor`, `underage` or `under age` at a strict boundary after `I'm`: adds Under18 and
/// returns the end of the form, where a correction may follow (INT-038, D-6237).
fn minor(t: &Text, k: usize, out: &mut Vec<AgeStop>) -> Option<usize> {
    let end = ["a minor", "underage", "under age"]
        .iter()
        .find_map(|m| t.phrase(k, m).filter(|&e| strict(t, e, false)))?;
    out.push(AgeStop::Under18);
    Some(end)
}

/// Adult number words read only as a first claim before a correction ("I'm nineteen but actually
/// 12", D-6237; the tens, D-6213), folded; they give no tier themselves.
#[rustfmt::skip]
const ADULT: &[(&str, u32)] = &[
    ("nineteen", 19), ("diecinueve", 19), ("diesinueve", 19), ("twenty", 20), ("veinte", 20),
    ("thirty", 30), ("treinta", 30), ("forty", 40), ("cuarenta", 40), ("fifty", 50),
    ("cincuenta", 50), ("sesenta", 60), ("sixty", 60), ("seventy", 70), ("setenta", 70),
    ("eighty", 80), ("ochenta", 80), ("ninety", 90), ("noventa", 90),
];

/// Whether the number `n` with `unit` ending at `end` is an age under [`claim`]'s context: the
/// unit fits the lead, and the boundary after it holds. Returns the age and the end.
fn judge(t: &Text, n: &Num, unit: Unit, end: usize, c: Ctx) -> Option<(u32, usize)> {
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
        !(c.excl && age.is_some_and(|u| u.bare) && excluded(t, end, c))
    } else {
        let b = if c.sep { skip_seps(t, end) } else { end };
        strict(t, b, c.turned) || clause_phrase(t, end, c)
    };
    ok.then(|| (n.val.saturating_sub(u32::from(c.minus1)), end))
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
    let more = ["and", "y"].iter().find(|w| t.is(end, w)).and_then(|_| {
        let m = digits(t, end + 1)?;
        ["months", "month", "meses", "mes"]
            .iter()
            .find_map(|u| t.phrase(m.next, u))
    });
    (Unit::Age(AGE_UNITS[n].1), more.unwrap_or(end))
}

/// A second reading of the unit at `k` (or across separators), tried only when [`read_unit`]'s
/// fails, so it can only add a stop: a year unit, `and|y` M (digits or a word) `months|meses`,
/// then `old` (a full unit in the year unit's language) or `de edad` (a full Spanish one), ending
/// after the tail (INT-038, D-6237, D-6275).
fn months_old(t: &Text, k: usize) -> Option<(Unit, usize)> {
    let s = skip_seps(t, k);
    let (end, n) = [s, k]
        .iter()
        .find_map(|&i| t.longest(i, AGE_UNITS.iter().map(|u| u.0)))?;
    if !(t.is(end, "and") || t.is(end, "y")) {
        return None;
    }
    let m = number(t, end + 1)?;
    let m = ["months", "month", "meses", "mes"]
        .iter()
        .find_map(|u| t.phrase(m.next, u))?;
    if t.is(m, "old") {
        let unit = AgeUnit::new(true, AGE_UNITS[n].1.spanish, false);
        return Some((Unit::Age(unit), m + 1));
    }
    t.phrase(m, "de edad").map(|e| (Unit::Age(ES_FULL), e))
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

/// INT-038, D-6149, D-6237: keep a possible quoted age unless an earlier
/// quotation closed and the message ends in an explicit feet-and-inches form.
fn quoted(t: &Text, k: usize) -> bool {
    let Some(close) = t.mark(k) else {
        return false;
    };
    let mut seen = false;
    let mut open = false;
    for i in (0..k).filter(|&i| t.mark(i) == Some(close)) {
        if !t.joined(i) {
            if t.joined(i + 1) {
                seen = true;
                open = true;
            }
            continue;
        }
        let contraction =
            close == "'" && t.joined(i + 1) && t.word(i - 1).is_some() && t.word(i + 1).is_some();
        if !contraction {
            open = false;
        }
    }
    seen && (open || !height_end(t, k))
}

/// L-1600: only a direct "I'm 6' 2" style height at the end, with or without
/// an inch mark. A distance or any following words keep T934's stop (D-6847).
fn height_end(t: &Text, k: usize) -> bool {
    if t.mark(k) != Some("'") || k < 2 || t.joined(k - 1) {
        return false;
    }
    let lead = t.is(k - 2, "im")
        || (k >= 3 && t.is(k - 3, "i") && t.is(k - 2, "am"))
        || (k >= 4 && t.is(k - 4, "i") && t.mark(k - 3) == Some("'") && t.is(k - 2, "m"));
    let (Some(feet), Some(inches)) = (t.0.get(k - 1), t.0.get(k + 1)) else {
        return false;
    };
    let inch_mark = matches!(t.mark(k + 2), Some("\"" | "″")) && t.joined(k + 2);
    // Bare numbers below six already pass through `judge`.
    lead && matches!(feet.text.as_str(), "6" | "7")
        && inches.kind == Kind::Num
        && inches.text.len() <= 2
        && inches.text.parse::<u8>().is_ok_and(|n| n < 12)
        && tail_end(t, k + 2 + usize::from(inch_mark))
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
                || (turned && l.text == "on")
        }
    }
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

/// The Spanish exclusions after a bare `años` (D-6087, D-6102): one `ya` skipped, a word of the
/// direct-follow list right after it, or a gerund, even after a comma.
fn excluded(t: &Text, k: usize, c: Ctx) -> bool {
    // Only future cumplir (not tengo) allows the same terminal birthday month
    // after año(s) as after a number alone (D-6186, L-1592).
    if c.need == Need::Any
        && c.minus1
        && matches!(t.word(k.saturating_sub(1)), Some("ano" | "anos"))
        && t.is(k, "en")
        && clause_phrase(t, k, c)
    {
        return false;
    }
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
    direct || (t.word(g).is_some_and(gerund) && !person_after_years(t, k, g))
}

/// After `en`: `este momento`, `casa`, or `la casa` or `mi casa` then `sola`, `solo` or `solita`.
fn en_allowed(t: &Text, k: usize) -> bool {
    let alone = || ["sola", "solo", "solita"].iter().any(|w| t.is(k + 2, w));
    t.phrase(k, "este momento").is_some()
        || t.is(k, "casa")
        || ((t.is(k, "la") || t.is(k, "mi")) && t.is(k + 1, "casa") && alone())
}

/// The roles a joined possessive (`-year-old's`, `yo's`) may name before the end (D-6237), folded.
#[rustfmt::skip]
const ROLES: &[&str] = &[
    "parent", "mom", "mother", "dad", "father", "guardian", "teacher", "coach", "babysitter",
    "nanny", "aunt", "uncle", "grandma", "grandpa",
];
/// The comparisons a closed tail reads after an English bare year unit (D-6237), folded; never
/// after `años`, where `tengo 12 años, mayor que mi hermano` is a child's own age.
const COMPARE: &[&str] = &["older than", "younger than"];
/// The words that may come before a compared person (D-6237), folded.
#[rustfmt::skip]
const DETERMINERS: &[&str] = &[
    "my", "his", "her", "our", "their", "the", "mi", "mis", "su", "sus", "el", "la",
];
/// The people a comparison tail may name before the end (D-6237), folded.
#[rustfmt::skip]
const PEOPLE: &[&str] = &[
    "wife", "husband", "brother", "sister", "mom", "mother", "dad", "father", "son", "daughter",
    "cousin", "friend", "neighbor", "partner", "boyfriend", "girlfriend", "boss", "roommate",
    "esposa", "esposo", "hermano", "hermana", "mama", "papa", "hijo", "hija", "primo", "prima",
    "amigo", "amiga", "vecino", "vecina", "novio", "novia", "jefe", "jefa",
];
/// The marks a range tail starts with, any spacing (D-6149, D-6237).
const DASHES: &[&str] = &["-", "–", "—", "~", "/"];

/// Whether the whole rest of the text after a number at `k` is one closed non-age tail, which
/// drops the candidate (INT-038, D-6237): a non-age unit ([`unit_tail`]), a range with a non-age
/// unit and `away` ([`range_tail`]), or after a year unit a joined possessive role, a comparison
/// with a person or `de experiencia` ([`year_tail`]). Any other tail keeps main's reading.
fn closed_tail(t: &Text, k: usize) -> bool {
    unit_tail(t, k) || range_tail(t, k) || year_tail(t, k)
}

/// The end of the text at `k`, after trailing `.`, `?` or `!` marks with nothing after them; any
/// text after a sentence mark keeps main's stop (D-6237, D-6847).
fn tail_end(t: &Text, k: usize) -> bool {
    let stop = |m| matches!(t.mark(m), Some("." | "?" | "!"));
    let mut m = k;
    while stop(m) {
        m += 1;
    }
    m == t.0.len()
}

/// An optional comma or opening bracket and separators, a non-age unit (never `mi`), `away` (only
/// after a plain comma may the unit end the text alone, RULINGS.md section 5), the closing bracket
/// if one opened, then the end: "I'm 12, minutes away", "I'm 12, minutes", "I'm 10 (minutes
/// away)", "I am 12 🔑 minutes away" (INT-038, D-6237).
fn unit_tail(t: &Text, k: usize) -> bool {
    let paren = t.mark(k) == Some("(");
    let comma = t.mark(k) == Some(",");
    let lead = k + usize::from(paren || comma);
    let s = skip_seps(t, lead);
    let Some((end, n)) = t.longest(s, NON_AGE.iter().copied()) else {
        return false;
    };
    let away = t.is(end, "away");
    let e = end + usize::from(away);
    let closed = !paren || t.mark(e) == Some(")");
    let bare_ok = away || (comma && s == lead);
    NON_AGE[n] != "mi" && bare_ok && closed && tail_end(t, e + usize::from(paren))
}

/// A dash, `~` or `/` (any spacing), a number, a non-age unit and `away` at the end, the second
/// number larger or smaller: "I'm 10– 15 min away", "I'm 15 - 10 minutes away" (INT-038, D-6237).
fn range_tail(t: &Text, k: usize) -> bool {
    if !t.mark(k).is_some_and(|m| DASHES.contains(&m)) {
        return false;
    }
    let Some(n) = number(t, k + 1) else {
        return false;
    };
    t.longest(n.next, NON_AGE.iter().copied())
        .is_some_and(|(end, _)| t.is(end, "away") && tail_end(t, end + 1))
}

/// A year unit at `k`, then a joined possessive role ("I'm 15yo's dad"), after an English bare
/// unit only a comparison with a person ("I'm 12 years, older than my wife") or `de experiencia` ("tengo 12 años y tres meses
/// de experiencia"), then the end (INT-038, D-6237).
fn year_tail(t: &Text, k: usize) -> bool {
    let Some((end, n)) = t.longest(k, AGE_UNITS.iter().map(|u| u.0)) else {
        return false;
    };
    let (name, unit) = AGE_UNITS[n];
    let bare = !unit.full;
    let comma = usize::from(t.mark(end) == Some(","));
    let compared = compare_tail(t, end + comma);
    possessive(t, end, name) || (bare && compared) || (unit.spanish && experiencia(t, end))
}

/// `'s` (or `’s`) joined after `year old` or `yo` only, then a role of [`ROLES`] and the end;
/// never `year's` or `yr's` (D-6237, overruling RULINGS.md section 4).
fn possessive(t: &Text, end: usize, unit: &str) -> bool {
    let apostrophe = matches!(t.mark(end), Some("'" | "’")) && t.joined(end);
    let s = t.is(end + 1, "s") && t.joined(end + 1);
    let role = t.word(end + 2).is_some_and(|w| ROLES.contains(&w));
    matches!(unit, "year old" | "yo") && apostrophe && s && role && tail_end(t, end + 3)
}

/// A comparison of [`COMPARE`] at `k`, an optional determiner, a person of [`PEOPLE`], the end.
fn compare_tail(t: &Text, k: usize) -> bool {
    t.longest(k, COMPARE.iter().copied())
        .is_some_and(|(e, _)| person(t, e))
}

/// An optional determiner, then a person of [`PEOPLE`], then the end.
fn person(t: &Text, k: usize) -> bool {
    let k = k + usize::from(t.word(k).is_some_and(|w| DETERMINERS.contains(&w)));
    t.word(k).is_some_and(|w| PEOPLE.contains(&w)) && tail_end(t, k + 1)
}

/// After a Spanish year unit: optional `y|and` M `meses|months`, an optional comma and
/// separators, then `de experiencia` and the end (INT-038, D-6237).
fn experiencia(t: &Text, end: usize) -> bool {
    let k = months_join(t, end).unwrap_or(end);
    let k = skip_seps(t, k + usize::from(t.mark(k) == Some(",")));
    t.phrase(k, "de experiencia")
        .is_some_and(|e| tail_end(t, e))
}

/// `y` or `and`, a number (digits or a word), then `meses`, `mes`, `months` or `month` at `k`.
fn months_join(t: &Text, k: usize) -> Option<usize> {
    if !(t.is(k, "y") || t.is(k, "and")) {
        return None;
    }
    let m = number(t, k + 1)?;
    ["meses", "mes", "months", "month"]
        .iter()
        .find_map(|u| t.phrase(m.next, u))
}

/// After `menor`: `que` and a person at the end ("soy un menor que mi hermano"), or `de` N with a
/// closed tail ("soy un menor de 12 años de experiencia"); either drops the whole form (D-6237).
fn menor_tail(t: &Text, k: usize) -> bool {
    let compared = t.is(k, "que") && person(t, k + 1);
    let of_n = t.is(k, "de") && number(t, k + 1).is_some_and(|n| closed_tail(t, n.next));
    compared || of_n
}

/// A Spanish gerund: `-ando`, `-iendo` or `-yendo` plus up to two clitics (AR-23), never `cuando`
/// and the other [`NOT_GERUNDS`].
pub(crate) fn gerund(w: &str) -> bool {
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

/// L-1595, INT-038: check explicit intervals before `digits` rejects joined
/// ranges or a mixed separator leaves the first number looking like a bare age.
/// Only the upper bound can establish a stop or deletion, even with a hedge.
fn claim_number(t: &Text, j: usize, c: Ctx) -> Option<(Num, Ctx)> {
    if let Some(upper) = age_interval(t, j) {
        return (upper.val < 18).then_some((upper, Ctx { minus1: false, ..c }));
    }
    let n = number(t, j).or_else(|| adult(t, j))?;
    (!range(t, skip_ish(t, n.next), n.val)).then_some((n, c))
}

/// A pair of digit runs with a full age unit, regardless of spaces around
/// the separator or before the unit. Leave other counts to the ordinary rules.
fn age_interval(t: &Text, j: usize) -> Option<Num> {
    if !t.mark(j + 1).is_some_and(|m| DASHES.contains(&m))
        || (j > 0 && t.joined(j) && matches!(t.mark(j - 1), Some("#" | "$")))
    {
        return None;
    }
    let first =
        t.0.get(j)
            .filter(|l| l.kind == Kind::Num && l.text.len() <= 3)?;
    let mut last = digits(t, j + 2)?;
    let (unit, _) = read_unit(t, last.next);
    if !matches!(unit, Unit::Age(age) if age.full) {
        return None;
    }
    last.val = last.val.max(first.text.parse().ok()?);
    Some(last)
}

/// INT-038, L-1604: a gerund-shaped word may instead name a person. Require a
/// new clause with a coordinated subject and plural verb ("Fernando y yo
/// necesitamos"), or an explicit relationship ("Fernando es mi hermano").
/// A comma alone never overrides a duration (D-6102, AR-23).
fn person_after_years(t: &Text, end: usize, g: usize) -> bool {
    let verb = if t.is(g + 3, "no") { g + 4 } else { g + 3 };
    let coordinated = g > end
        && t.is(g + 1, "y")
        && t.is(g + 2, "yo")
        && t.word(verb).is_some_and(|w| w.ends_with("mos"));
    let relation = t.is(g + 1, "es")
        && t.is(g + 2, "mi")
        && t.word(g + 3).is_some_and(|w| PEOPLE.contains(&w));
    coordinated || relation
}
