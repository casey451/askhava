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

mod ages;
mod names;
mod numbers;
mod streets;
mod words;

use ages::age_guard;
pub(crate) use names::name_parts;
use names::{mark_known, mark_stated};
use numbers::{mark_codes, mark_contacts, mark_digit_runs, mark_spelled_emails};
use streets::{mark_bare_houses, mark_streets};
pub use words::{DEFAULT_COMMON_WORDS, NEVER_A_NAME, REPLY_WORDS};

/// What replaces each removed run of words.
pub const REMOVED: &str = "[removed]";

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
pub use laftly_core::api::is_invisible as is_format;
/// NFKC, invisible characters dropped, every script's digits as ASCII, curly apostrophes
/// straight, every dash and the minus sign as `-` ("12–34" is a code, AI-020, D-6166) and the
/// ideographic full stop as `.`: `core`'s one normalization (`laftly_core::api::unify_text`),
/// which every text screen reads through, so the scrubber, [`crate::models::phone_shaped`] and
/// the AI, business and quote screens never disagree on a spelling (D-7425). So "৯২৮" reads
/// "928", "928‒555" and "12―34" are one run, and a joiner or selector inside a word leaves it
/// whole. The scrub cuts on this copy and returns it, so what it checked is what the AI sees
/// (AI-002, AI-020).
/// Before D-7425 its own short lists missed Bengali or Thai digits, a figure dash and a combining
/// grapheme joiner (Hermes L-0886, L-0887, L-2601); `phone_shaped`'s joiners are dashes (D-6388).
pub(crate) fn normalize(raw: &str) -> String {
    laftly_core::api::unify_text(raw)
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
