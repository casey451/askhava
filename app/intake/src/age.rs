//! Reads a homeowner's stated age, to stop a request from someone under 18.
//!
//! Fixed rules, no AI and no "are you sure?" question. A lead ("I'm", "my age", "tengo"), then a
//! number, then a unit make one possible age. The words after it drop durations and comparisons
//! ("tengo 20 años trabajando aquí").
//! The lowest age found wins, the school half's included.
//! Requirements: INT-038.

use crate::age_school::school_stop;
use laftly_privacy::api::REMOVED;

mod claims;
mod leads;
mod limits;
mod units;
mod words;

use leads::{i_leads, spanish_leads};
pub(crate) use limits::gerund;
pub(crate) use words::HEDGES;

/// The age a sender stated (INT-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeStop {
    /// Under 18, or in school: the request closes and no card goes.
    Under18,
    /// Under 13: as [`AgeStop::Under18`], and the request and its data are deleted too.
    Under13,
}

/// An age unit's reading.
#[derive(Debug, Clone, Copy)]
struct AgeUnit {
    /// After it any boundary counts (`years old`, `años`).
    full: bool,
    /// A Spanish year unit, the only one `tengo` takes.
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

/// Whether a matching quotation opened before a prime mark (INT-038).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quotation {
    Unseen,
    Open,
    Closed,
}

/// One lexeme: a folded word, a digit run, one mark or the scrubber's cut.
#[derive(Debug)]
struct Lex {
    kind: Kind,
    text: String,
    /// Whether a space comes before it.
    sp: bool,
    /// State before this mark, independent of the other kinds of quotes.
    quotation: Quotation,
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
    /// A separator bridged lead and number: the strict boundary looks past later ones.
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
/// (`age_school`, TD-INT-66: grade K to 6, elementary school or `primaria` Under13) (INT-038):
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
                    quotation: Quotation::Unseen,
                });
            } else {
                lex_token(token, &mut out);
            }
        }
        let mut text = Self(out);
        limits::index_quotes(&mut text);
        text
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
                out.push(Lex {
                    kind,
                    text,
                    sp,
                    quotation: Quotation::Unseen,
                });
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
