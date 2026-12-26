//! Reads the words of one message for the person-hurt entry: who is meant, and whether it is now.
//! Requirements: INT-002. Decisions: D-7690.
//!
//! Every look reaches at most a few words back or forward, so a long message is still read in one
//! quick pass.

use super::words::{
    ADJECTIVES, BODY, DETERMINERS, DONE, FELL, FINGERS, GOES_ON, HARMED, HEALING, HEIGHTS, HELP,
    JOINS, LAST, LINKS, LIVING, LONG, MAY, NONE, NOT_A_NAME, NOT_DONE, NOW, OBJECTS, OWNERS,
    SPEAKER, STORIES, SUBJECTS, SUBJECTS_ARE, THINGS, UNSURE, WORRIES,
};
use crate::emergency::safe_reply::FAMILY;

/// The mark between two clauses in a screened message.
const CLAUSE: &str = "|";
/// The most small words read between two that matter.
const REACH: usize = 8;

/// Who a harm word is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Who {
    /// "I" or "we", who also say "I'm stuck" as talk, or "they", who may be pipes.
    Speaker,
    /// Another person, or a pet.
    Other,
    /// Nobody named: the clause starts with the harm ("trapped under the deck", "and is bleeding").
    Nobody,
}

/// The subject of a harm word.
#[derive(Debug, Clone, Copy)]
pub(super) struct Subject {
    /// Who it is.
    pub(super) who: Who,
    /// The place of the word that says so, or of the first word of the harm.
    pub(super) at: usize,
    /// An "is", "was" or "got" stands between, so the harm was done to the subject.
    pub(super) done: bool,
    /// It is told as true now ("is", "está", "still"), so no "last year" makes it old.
    pub(super) present: bool,
}

/// Who took a harm, with the place of the word that says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Victim {
    /// A person or a pet.
    Being(usize),
    /// A part of a body.
    Part(usize),
}

/// The words of one message, with a [`CLAUSE`] mark at every stop or comma.
pub(super) struct Said<'a>(pub(super) Vec<&'a str>);

impl<'a> Said<'a> {
    /// The word at `i`, empty past the end.
    pub(super) fn word(&self, i: usize) -> &'a str {
        self.0.get(i).copied().unwrap_or_default()
    }

    /// The word `n` places before `i`, empty before the start.
    pub(super) fn back(&self, i: usize, n: usize) -> &'a str {
        i.checked_sub(n).map_or("", |p| self.word(p))
    }

    /// Whether the word at `i` is in `list`.
    pub(super) fn is(&self, i: usize, list: &[&str]) -> bool {
        list.contains(&self.word(i))
    }

    /// Whether the word at `i` is empty or ends a clause.
    pub(super) fn ends(&self, i: usize) -> bool {
        matches!(self.word(i), "" | CLAUSE)
    }

    /// The first place from `at`, past at most `most` words that pass `test`.
    pub(super) fn skip(&self, at: usize, most: usize, test: impl Fn(&str) -> bool) -> usize {
        let small = (at..at + most).take_while(|&i| i < self.0.len() && test(self.word(i)));
        at + small.count()
    }

    /// Past "the", "my", "old" and numbers from `at`.
    pub(super) fn noun(&self, at: usize) -> usize {
        self.skip(at, 6, small)
    }

    /// Whether one of the `most` words from `at`, in the same clause, is in `list`.
    pub(super) fn soon(&self, at: usize, most: usize, list: &[&str]) -> bool {
        (at..at + most)
            .take_while(|&i| !self.ends(i))
            .any(|i| self.is(i, list))
    }

    /// Whether a word of `list` stands within `most` words before or after `i`, in any clause.
    pub(super) fn near(&self, i: usize, most: usize, list: &[&str]) -> bool {
        (i.saturating_sub(most)..=i + most).any(|p| self.is(p, list))
    }

    /// A person or a pet by a noun, one or many ("wife", "sons", "mother in law", "3 year old").
    pub(super) fn living(&self, i: usize) -> bool {
        let word = self.word(i);
        let known = |w: &str| FAMILY.contains(&w) || LIVING.contains(&w);
        let age = matches!(word, "old" | "olds")
            && matches!(
                self.back(i, 1),
                "year" | "yr" | "years" | "month" | "months"
            );
        let law =
            matches!(word, "law" | "laws") && self.back(i, 1) == "in" && known(self.back(i, 2));
        known(word) || word.strip_suffix('s').is_some_and(known) || age || law
    }

    /// Whether the being at `i` owns the thing meant: "la bici de mi hijo", "the car of my son".
    fn owned_by(&self, i: usize) -> bool {
        let of = (i.saturating_sub(4)..i)
            .rev()
            .find(|&p| !self.is(p, OWNERS) && !matches!(self.word(p), "the" | "la" | "el"));
        of.is_some_and(|p| {
            let one = matches!(self.back(p, 1), "one" | "two" | "three" | "some" | "uno");
            self.is(p, &["de", "del", "of"]) && !one && !(p > 0 && self.living(p - 1))
        })
    }

    /// Whether the noun at `i` may own what follows it: "sons" is also "son's".
    fn may_own(&self, i: usize) -> bool {
        self.word(i).ends_with('s')
    }

    /// Who the harm word at `i` is about: the nearest being before it, past words that say nothing
    /// against it. `None` when another word stands between ("my son's bike is", "isn't", "will").
    pub(super) fn subject(&self, i: usize) -> Option<Subject> {
        let mut found = Subject {
            who: Who::Nobody,
            at: i,
            done: false,
            present: false,
        };
        for _ in 0..REACH {
            let Some(p) = found.at.checked_sub(1) else {
                break;
            };
            let word = self.word(p);
            // "We're" is typed "were" once its apostrophe is dropped.
            if SUBJECTS_ARE.contains(&word) || (word == "were" && self.opens(p)) {
                return Some(Subject {
                    who: who(word),
                    at: p,
                    done: true,
                    present: true,
                });
            }
            let may_be = matches!(word, "be" | "have" | "estar" | "haber") && p > 0;
            if may_be && self.is(p - 1, MAY) {
                (found.at, found.done, found.present) = (p - 1, true, true);
            } else if LINKS.contains(&word) {
                found.done |= DONE.contains(&word);
                found.present |= NOW.contains(&word);
                found.at = p;
            } else {
                break;
            }
        }
        self.named(found)
    }

    /// Whether a clause, or a new part of one, starts at `p`.
    pub(super) fn opens(&self, p: usize) -> bool {
        p == 0 || self.is(p - 1, JOINS) || self.is(p - 1, HELP) || self.ends(p - 1)
    }

    /// `found` with the being right before it, or as it is when a clause starts there.
    fn named(&self, found: Subject) -> Option<Subject> {
        let at = |who, at| Some(Subject { who, at, ..found });
        if self.opens(found.at) {
            return Some(found);
        }
        let p = found.at - 1;
        if self.is(p, SUBJECTS) {
            return at(who(self.word(p)), p);
        }
        if self.living(p) {
            return at(Who::Other, p).filter(|_| !self.owned_by(p));
        }
        // "My son Jake is trapped": one unknown word may be a name.
        let fell = self.is(found.at, FELL) && p > 0 && self.is(p - 1, FAMILY);
        let after = (found.done || fell) && p > 0 && self.living(p - 1) && !self.may_own(p - 1);
        let name = [NOT_A_NAME, THINGS, HEIGHTS].iter().all(|l| !self.is(p, l));
        at(Who::Other, p.saturating_sub(1)).filter(|_| after && name)
    }

    /// The part of a body right before the harm word at `i` ("his arm is", "finger"), past the words
    /// that say nothing against it.
    pub(super) fn part_before(&self, i: usize) -> Option<usize> {
        let mut at = i;
        while at > 0 && i - at < REACH && self.is(at - 1, LINKS) {
            at -= 1;
        }
        let p = at.checked_sub(1).filter(|&p| self.is(p, BODY))?;
        let first = (p.saturating_sub(3)..p)
            .rev()
            .find(|&o| !self.is(o, ADJECTIVES));
        let owned = first.is_some_and(|o| self.is(o, OWNERS) || self.living(o));
        (owned || self.is(p, FINGERS)).then_some(p)
    }

    /// Who the words from `at` name, past "my", "the" and "little": a being, a part of a body, or no
    /// one ("her car", "my husband's truck").
    pub(super) fn victim(&self, at: usize) -> Option<Victim> {
        let i = self.noun(at);
        if self.is(i, BODY) && !self.is(i + 1, THINGS) {
            let owned = (at..i).any(|p| self.is(p, OWNERS));
            return (owned || self.is(i, FINGERS)).then_some(Victim::Part(i));
        }
        if self.is(i, OBJECTS) {
            return Some(Victim::Being(i));
        }
        if i > at && matches!(self.word(i - 1), "her" | "mi") && self.is(i, GOES_ON) {
            return Some(Victim::Being(i - 1));
        }
        // "3 year old" was read as small words.
        let i = if i > at && !self.living(i) && self.living(i - 1) {
            i - 1
        } else {
            i
        };
        if !self.living(i) {
            return None;
        }
        let last =
            i + 2 * usize::from(self.word(i + 1) == "in" && self.word(i + 2).starts_with("law"));
        let next = self.skip(last + 1, 2, |w| ADJECTIVES.contains(&w));
        if self.is(next, BODY) && !self.is(next + 1, THINGS) {
            return Some(Victim::Part(next));
        }
        let plain = !self.is(last + 1, THINGS) && !self.may_own(last);
        let kin = self.living(next) && !self.is(next + 1, THINGS);
        (plain || kin || self.is(last + 1, GOES_ON)).then_some(Victim::Being(last))
    }

    /// Whether a being that owns nothing stands within 14 words before `i`, in any clause.
    pub(super) fn being_earlier(&self, i: usize) -> bool {
        (i.saturating_sub(14)..i).any(|p| {
            (self.living(p) && matches!(self.victim(p), Some(Victim::Being(_))))
                || self.is(p, &["he", "she", "him", "hes", "shes"])
        })
    }

    /// Whether a fall or another harm stands within 14 words before `i`.
    pub(super) fn harm_earlier(&self, i: usize) -> bool {
        (i.saturating_sub(14)..i).any(|p| self.is(p, FELL) || self.is(p, HARMED))
    }

    /// Whether the harm at `harm`, told of the being at `at`, is told as real and now: nothing before
    /// the being takes it back ("nobody", "before someone", "since my husband") and nothing makes it old.
    pub(super) fn told_now(&self, at: usize, harm: usize, present: bool) -> bool {
        let mut start = at;
        while start > 0 && at - start < 5 && small(self.word(start - 1)) {
            start -= 1;
        }
        while start > 0 && matches!(self.word(start - 1), "que" | "even" | "that" | "of") {
            start -= 1;
        }
        let before = start.wrapping_sub(1);
        let unsure = start > 1 && self.is(start - 2, UNSURE);
        // "Sí me cayó encima" opens with a yes, not an "if".
        let yes = self.word(before) == "si" && (before == 0 || self.ends(before - 1));
        let worry = self.is(before, WORRIES) && !unsure && !yes;
        let none = self.is(before, NONE) || (start == at && self.word(before) == "no");
        let story = self.is(before, STORIES) && !present;
        let old = !present
            && (self.old(harm + 1, REACH) || self.old(start.saturating_sub(5), start.min(5)));
        !(none || worry || story || old)
    }

    /// Whether the verb at `i` happened, by the two words before it ("almost hit", "could fall", "por
    /// poco le cayó").
    pub(super) fn happened(&self, i: usize) -> bool {
        let back = |n| i >= n && self.is(i - n, NOT_DONE);
        let near = i >= 2 && !self.ends(i - 1) && back(2);
        let nearly = self.back(i, 1) == "poco" && self.back(i, 2) == "por";
        !(back(1) || near || nearly || self.back(i, 1) == "no")
    }

    /// [`Self::victim`], or one after "and" ("my car and my leg").
    pub(super) fn any_victim(&self, at: usize) -> Option<Victim> {
        let second = || {
            let and = (at..at + 6).find(|&p| self.is(p, &["and", "y"]))?;
            self.victim(and + 1).filter(|found| match found {
                Victim::Part(_) => true,
                Victim::Being(i) => self.ends(i + 1),
            })
        };
        self.victim(at).or_else(second)
    }

    /// Whether the message says someone is getting better.
    pub(super) fn healing(&self) -> bool {
        (0..self.0.len()).any(|p| self.is(p, HEALING))
    }

    /// Whether the words after `at` make it old.
    pub(super) fn old_after(&self, at: usize) -> bool {
        self.old(at + 1, REACH)
    }

    /// Whether the `most` words from `at` date the harm: "2 years ago", "last summer", "yesterday",
    /// "hace un año", "in 2019". A new "we" or "that" ends the look: "the roof we built last year".
    fn old(&self, at: usize, most: usize) -> bool {
        let stop = |i: usize| self.ends(i) || self.is(i, &["we", "i", "that", "which", "you"]);
        let mut words = (at..at + most).take_while(|&i| !stop(i));
        words.any(|i| {
            let since = matches!(self.back(i, 1), "since" | "desde");
            let long = self.is(i, LONG);
            let year = self.word(i).len() == 4
                && self
                    .word(i)
                    .parse()
                    .is_ok_and(|y: u16| (1950..2100).contains(&y));
            (long && matches!(self.word(i + 1), "ago" | "back" | "pasado" | "pasada"))
                || (!since && matches!(self.word(i), "yesterday" | "ayer"))
                || (!since && self.word(i) == "last" && self.is(i + 1, LAST))
                || (!since && self.word(i) == "hace" && (i + 1..i + 4).any(|p| self.is(p, LONG)))
                || (year && matches!(self.back(i, 1), "in" | "en"))
        })
    }
}

/// Whether a word is small: "the", "my", "little" or a number.
fn small(word: &str) -> bool {
    let number = !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    [OWNERS, DETERMINERS, ADJECTIVES]
        .iter()
        .any(|list| list.contains(&word))
        || number
}

/// Who a pronoun is.
fn who(word: &str) -> Who {
    if SPEAKER.contains(&word) {
        Who::Speaker
    } else {
        Who::Other
    }
}
