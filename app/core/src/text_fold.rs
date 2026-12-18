//! One normalization for every text screen, so a screen reads what a reader sees.
//! Requirements: AI-020, AI-021, BIZ-022, CARD-008, OPS-005, PICK-007, PRIV-031. Decisions: D-7425.
//!
//! Each screen used to keep its own short list of look-alikes (three digit blocks here, two dashes
//! there), so a spelling one list missed slipped past that screen. Every screen now reads text
//! through these three steps instead: [`visible`] (NFKC with every invisible code point dropped),
//! [`unify`] (every decimal digit, dash, curly apostrophe and full stop written in ASCII) and
//! [`fold`] (accents dropped and lower-cased, the form whole-word lists are kept in).
//! [`disguises`] gives the hostile spellings each screen's class-guard test feeds it.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The zero of every block of ten Unicode decimal digits (general category Nd, Unicode 17),
/// ASCII first. Each block runs zero to nine on consecutive code points.
const DIGIT_ZEROS: &[u32] = &[
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
    0x114D0, 0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50,
    0x11D50, 0x11DA0, 0x11DE0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0,
    0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950,
    0x1FBF0,
];

/// The dashes written as `-`: every dash punctuation (general category Pd) and the minus sign.
const DASHES: &[char] = &[
    '\u{058A}',
    '\u{05BE}',
    '\u{1400}',
    '\u{1806}',
    '\u{2010}',
    '\u{2011}',
    '\u{2012}',
    '\u{2013}',
    '\u{2014}',
    '\u{2015}',
    '\u{2212}',
    '\u{2E17}',
    '\u{2E1A}',
    '\u{2E3A}',
    '\u{2E3B}',
    '\u{2E40}',
    '\u{2E5D}',
    '\u{301C}',
    '\u{3030}',
    '\u{30A0}',
    '\u{FE31}',
    '\u{FE32}',
    '\u{FE58}',
    '\u{FE63}',
    '\u{FF0D}',
    '\u{10EAD}',
];

/// Whether `c` draws nothing: a format character (general category Cf, the tag block too) or
/// another default-ignorable code point (the combining grapheme joiner, variation selectors,
/// Hangul fillers, Mongolian free variation selectors). A screen drops them before it reads, so a
/// word with one inside still reads as the word (AI-020, AI-021, D-814, D-1362, D-7425).
#[must_use]
pub fn is_invisible(c: char) -> bool {
    matches!(u32::from(c),
        0x00AD | 0x034F | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2
        | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB
        | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A
        | 0xE0000..=0xE0FFF)
}

/// Whether `c` changes the order text is drawn in (the bidi embeddings, overrides, isolates and
/// marks), so the words a reader sees are not in the order a screen reads them (BIZ-022, D-7425).
#[must_use]
pub fn is_bidi_control(c: char) -> bool {
    matches!(u32::from(c), 0x061C | 0x200E..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069)
}

/// The ASCII digit a Unicode decimal digit (Nd) of any script stands for, or none.
#[must_use]
pub fn ascii_digit(c: char) -> Option<char> {
    let code = u32::from(c);
    let zero = DIGIT_ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))?;
    char::from_u32(u32::from('0') + code - zero)
}

/// Whether `c` is a dash or minus sign that [`unify`] writes as `-`.
#[must_use]
pub fn is_dash(c: char) -> bool {
    c == '-' || DASHES.contains(&c)
}

/// Whether `label` can end a domain name: 2 to 24 letters of any script ("com", "рф", "موقع") or
/// a punycode label ("xn--p1ai"), so a link screen is not ASCII-only (AI-021, PRIV-031, D-7425).
#[must_use]
pub fn is_top_label(label: &str) -> bool {
    let puny = label
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("xn--"))
        && label.len() > 4
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let letters = label.chars().count();
    puny || ((2..=24).contains(&letters) && label.chars().all(char::is_alphabetic))
}

/// `text` in NFKC (fullwidth and other compatibility forms as their plain letters, digits and
/// signs) with every [`is_invisible`] code point dropped, before and after, so an invisible mark
/// never splits a word and none is left over (AI-021, D-814, D-7425).
#[must_use]
pub fn visible(text: &str) -> String {
    text.chars()
        .filter(|c| !is_invisible(*c))
        .nfkc()
        .filter(|c| !is_invisible(*c))
        .collect()
}

/// [`visible`], then every decimal digit as its ASCII digit, every dash and the minus sign as
/// `-`, curly apostrophes as `'` and the ideographic full stop as `.` (AI-020, CARD-008, PRIV-031,
/// D-6166, D-7425): "٩٢٨–５５５" reads "928-555".
#[must_use]
pub fn unify(text: &str) -> String {
    visible(text).chars().map(unify_char).collect()
}

fn unify_char(c: char) -> char {
    match c {
        _ if c.is_ascii() => c,
        '\u{2018}' | '\u{2019}' | '\u{02BC}' => '\'',
        '\u{3002}' => '.',
        _ if DASHES.contains(&c) => '-',
        _ => ascii_digit(c).unwrap_or(c),
    }
}

/// [`unify`], lower-cased, then accents (every combining mark left by a canonical decomposition)
/// dropped: the form a whole-word list is kept in, so "LLÁMAME", "lla\u{301}mame" and "llamame"
/// all read "llamame" (AI-019, BIZ-022, OPS-005, D-7425).
#[must_use]
pub fn fold(text: &str) -> String {
    unify(text)
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// The hostile spellings of `plain` each screen's class-guard test feeds it: fullwidth forms,
/// the digits of other scripts, an invisible mark between every character, decomposed accents,
/// and every dash, apostrophe and full stop swapped for a look-alike. Each one gives back `plain`'s
/// [`fold`], so a screen that reads through [`fold`] or [`unify`] refuses all of them alike
/// (`src/tests/text_fold.rs`, D-7425).
#[must_use]
pub fn disguises(plain: &str) -> Vec<String> {
    let mut out = vec![plain.chars().map(fullwidth).collect::<String>()];
    for zero in [0x0660, 0x09E6, 0x0E50, 0x1D7CE, 0x1E950] {
        out.push(plain.chars().map(|c| in_digits(c, zero)).collect());
    }
    for mark in ['\u{200B}', '\u{034F}', '\u{FE0F}', '\u{00AD}', '\u{2060}'] {
        out.push(plain.chars().flat_map(|c| [c, mark]).collect());
    }
    out.push(plain.nfd().collect());
    for (from, to) in [
        ('-', '\u{2011}'),
        ('-', '\u{2012}'),
        ('-', '\u{2015}'),
        ('-', '\u{2212}'),
    ] {
        out.push(plain.replace(from, &to.to_string()));
    }
    out.push(plain.replace('\'', "\u{2019}").replace('.', "\u{3002}"));
    out.push(plain.replace('.', "\u{FF61}").replace('@', "\u{FE6B}"));
    out.retain(|d| d != plain);
    out
}

/// The fullwidth form of a printable ASCII character; a space and anything else stays.
fn fullwidth(c: char) -> char {
    match c {
        '!'..='~' => char::from_u32(u32::from(c) - 0x21 + 0xFF01).unwrap_or(c),
        _ => c,
    }
}

/// An ASCII digit as the digit of the block starting at `zero`; anything else stays.
fn in_digits(c: char, zero: u32) -> char {
    c.to_digit(10)
        .and_then(|d| char::from_u32(zero + d))
        .unwrap_or(c)
}
