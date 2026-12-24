//! The keyword rule that reads a text as Spanish (CON-026, TXT-039, D-065, D-7666).
//!
//! Two different listed words read as Spanish. Place names here are full of Spanish words ("Paseo del
//! Rio, El Paso"), so when every listed word is one of [`SHARED_WORDS`] the rest of the text decides:
//! more English marks than Spanish ones is English, and so is a bare street address. The 911 list
//! never asks this rule: a hazard matches in either language (INT-002).

use crate::rules::fold;

/// Common Spanish words that are not English words or place names, folded (no accents, lower case).
#[rustfmt::skip]
const SPANISH_WORDS: &[&str] = &[
    "necesito", "tengo", "tiene", "por", "que", "para", "gotea", "fuga", "bano", "funciona",
    "puede", "rompio", "calentador", "lavabo", "techo", "estufa", "huele",
];

/// Spanish words that English texts hold too, in place names ("Las Vegas", "Casa Grande"), greetings
/// or brand names (L-1877).
#[rustfmt::skip]
const SHARED_WORDS: &[&str] = &[
    "el", "los", "las", "del", "una", "mis", "con", "esta", "agua", "casa", "cocina", "aire",
    "puerta", "luz", "hola", "buenos", "buenas", "gracias", "favor",
];

/// Words that mark an English text and no short Spanish one.
#[rustfmt::skip]
const ENGLISH_MARKS: &[&str] = &[
    "the", "my", "our", "is", "are", "isnt", "wont", "not", "it", "its", "in", "at", "from", "for",
    "with", "near", "and", "out", "off", "have", "need", "needs", "leaks", "leaking", "broken",
    "clogged", "working", "repair", "replace", "install",
];

/// Words that mark a Spanish text and no English one. "no", "de" and "la" are left out: English texts
/// and street names hold them.
#[rustfmt::skip]
const SPANISH_MARKS: &[&str] = &[
    "en", "se", "hay", "y", "un", "mi", "es", "al", "ya", "su", "muy", "sin", "sale", "sirve",
    "prende", "quiero", "vivo", "cuarto", "ayuda", "dias", "tardes",
];

/// The keyword rule of D-065: two different Spanish words, or a letter only Spanish uses here; two
/// [`SHARED_WORDS`] alone are Spanish only where the text around them is not English (D-7666).
#[must_use]
pub fn reads_spanish(words: &str) -> bool {
    if words.chars().any(|c| matches!(c, 'ñ' | 'Ñ' | '¿' | '¡')) {
        return true;
    }
    let folded = fold(words);
    let all: Vec<&str> = folded.split(' ').collect();
    let own = distinct(&all, SPANISH_WORDS);
    if own + distinct(&all, SHARED_WORDS) < 2 {
        return false;
    }
    own > 0 || shared_read_spanish(&all)
}

/// Whether a text whose only listed words are [`SHARED_WORDS`] is Spanish. With no mark of either
/// language, those after a house number are an address.
fn shared_read_spanish(all: &[&str]) -> bool {
    let (english, spanish) = (distinct(all, ENGLISH_MARKS), distinct(all, SPANISH_MARKS));
    if english + spanish > 0 {
        return spanish >= english;
    }
    let number = |w: &&str| w.len() > 1 && w.starts_with(|c: char| c.is_ascii_digit());
    let before = all.iter().position(number).unwrap_or(all.len());
    distinct(&all[..before], SHARED_WORDS) >= 2
}

/// How many words of `list` are in `all`.
fn distinct(all: &[&str], list: &[&str]) -> usize {
    list.iter().filter(|w| all.contains(w)).count()
}
