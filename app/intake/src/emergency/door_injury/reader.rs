//! Reads the words of one message for the garage door entry (INT-002, D-7643): is there a garage
//! door, is this word a living being or a part of a body, and does a "no" or a "could" take the harm
//! back. Every look reaches at most a few words, so the whole read stays linear.

use super::words::{
    ADJECTIVES, ASKS, BODY, CAUSED, CLITICS, DENIES, DETERMINERS, DOORS, FINGERS, GOES_ON, HEDGES,
    LIVING, OBJECTS, ONE_WORD, OTHER_DOORS, OWNER_OR_BEING, OWNERS, PARTS, REACHED_OVER, ROOMS,
    THINGS, WORRIES,
};
use crate::emergency::STREET_SUFFIXES;
use crate::emergency::safe_reply::FAMILY;

/// The mark between two clauses in a screened message.
const CLAUSE: &str = "|";
/// The most small words read between two that matter.
const REACH: usize = 6;

/// Who a verb hurt, with the place of the word that says so.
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
    /// The word at `i`, empty past either end.
    pub(super) fn word(&self, i: usize) -> &'a str {
        self.0.get(i).copied().unwrap_or_default()
    }

    /// The word before `i`, empty at the start.
    pub(super) fn before(&self, i: usize) -> &'a str {
        i.checked_sub(1).map_or("", |p| self.word(p))
    }

    /// Whether the word at `i` is in `list`.
    pub(super) fn is(&self, i: usize, list: &[&str]) -> bool {
        list.contains(&self.word(i))
    }

    /// The first place from `at` past at most `most` words that pass `test`.
    pub(super) fn skip(&self, at: usize, most: usize, test: impl Fn(&str) -> bool) -> usize {
        let small = (at..at + most).take_while(|&i| i < self.0.len() && test(self.word(i)));
        at + small.count()
    }

    /// Whether a clause starts at `i`.
    pub(super) fn starts(&self, i: usize) -> bool {
        matches!(self.before(i), "" | CLAUSE)
    }

    /// Whether the words before `i` are complete: a stop, or a word that starts something new.
    pub(super) fn ends_at(&self, i: usize) -> bool {
        matches!(self.word(i), "" | CLAUSE) || self.is(i, GOES_ON) || self.word(i).ends_with("ing")
    }

    /// Whether the message names a garage door: the room, and a door or spring that is not said to be
    /// another door, or a cable or a panel right beside the room.
    pub(super) fn names_garage_door(&self) -> bool {
        let all = 0..self.0.len();
        // "Overhead" is a garage door's word only right before "door".
        let light = |i| self.is(i, &["overhead"]) && !self.is(i + 1, DOORS);
        let room = all.clone().any(|i| self.is(i, ROOMS) && !light(i));
        let door = |i| {
            self.is(i, DOORS)
                && !OTHER_DOORS.contains(&self.before(i))
                && !self.other_door(i)
                && !self.season_or_street(i)
        };
        let part = |i| {
            let of = self.skip(i + 1, 3, |w| {
                matches!(w, "de" | "del" | "la" | "el" | "mi" | "of" | "the")
            });
            self.is(i, PARTS) && (ROOMS.contains(&self.before(i)) || self.is(of, ROOMS))
        };
        all.clone().any(|i| self.is(i, ONE_WORD))
            || (room && all.into_iter().any(|i| door(i) || part(i)))
    }

    /// "Spring cleaning", "on Spring St".
    fn season_or_street(&self, i: usize) -> bool {
        let clean = self.word(i + 1).starts_with("clean");
        self.is(i, &["spring"]) && (clean || self.is(i + 1, STREET_SUFFIXES))
    }

    /// "Puerta del cuarto", "puerta trasera".
    fn other_door(&self, i: usize) -> bool {
        let of = self.skip(i + 1, 3, |w| matches!(w, "de" | "del" | "la" | "el" | "mi"));
        self.word(i).starts_with("puerta") && self.is(of, OTHER_DOORS)
    }

    /// Whether the word at `i` names the door, a part of it or its room.
    pub(super) fn doorish(&self, i: usize) -> bool {
        [ROOMS, ONE_WORD, DOORS, PARTS]
            .iter()
            .any(|list| self.is(i, list))
    }

    /// The place after a door's whole name that starts at `i` ("the garage door track", "la puerta de la
    /// cochera"), and whether it named a door or only the room.
    pub(super) fn door_name(&self, i: usize) -> Option<(usize, bool)> {
        let small = |w: &str| matches!(w, "de" | "del" | "of" | "to") || DETERMINERS.contains(&w);
        let (mut end, mut door) = (i, false);
        loop {
            let next = self.skip(end, 3, small);
            // "Stuck in the garage the door is loud": after the room, "the door" starts anew.
            let anew = next > end && end > i && self.is(end - 1, ROOMS);
            if anew || next >= i + 2 * REACH || !self.doorish(next) {
                return (end > i).then_some((end, door));
            }
            door |= !self.is(next, ROOMS);
            end = next + 1;
        }
    }

    /// A person or a pet by a noun, one or many: "wife", "sons", "3 year old".
    pub(super) fn living(&self, i: usize) -> bool {
        let known = |w: &str| FAMILY.contains(&w) || LIVING.contains(&w);
        let word = self.word(i);
        let age = matches!(word, "old" | "olds")
            && matches!(self.before(i), "year" | "yr" | "years" | "month");
        known(word)
            || word.strip_suffix('s').is_some_and(known)
            || (age && !known(self.word(i + 1)))
    }

    /// Whether the being at `i` owns the thing meant: "la bici de mi hijo".
    pub(super) fn owns_thing(&self, i: usize) -> bool {
        let of = (0..i)
            .rev()
            .find(|&p| !self.is(p, OWNERS) && !matches!(self.word(p), "the" | "la" | "el"));
        of.is_some_and(|p| self.is(p, &["de", "del", "of"]) && THINGS.contains(&self.before(p)))
    }

    /// Whether the noun at `i` may own what follows it: "my sons" is also "my son's".
    pub(super) fn may_own(&self, i: usize) -> bool {
        let word = self.word(i);
        let spanish = (word.ends_with("os") || word.ends_with("as")) && !word.starts_with("grand");
        (word.ends_with('s') && !spanish) || word.starts_with("old")
    }

    /// The last word of the being at `i`, past the "in law" of "my mother in law".
    pub(super) fn last(&self, i: usize) -> usize {
        let law = self.is(i + 1, &["in"]) && self.is(i + 2, &["law", "laws"]);
        i + 2 * usize::from(law)
    }

    /// Whether the being ending at `last` is meant itself, not as the owner of a car or a house.
    fn whole(&self, last: usize) -> bool {
        !self.is(last + 1, THINGS) && (!self.may_own(last) || self.ends_at(last + 1))
    }

    /// A part of a living body, not "the arm of the opener", "left hand side" or "a foot of gap".
    pub(super) fn body(&self, i: usize) -> bool {
        if !self.is(i, BODY) || self.is(i + 1, THINGS) {
            return false;
        }
        let first = (0..i).rev().take(REACH).find(|&p| !self.is(p, ADJECTIVES));
        let owner = first.map_or("", |p| self.word(p));
        let of = self.skip(i + 2, 3, |w| DETERMINERS.contains(&w));
        let of_thing = matches!(self.word(i + 1), "of" | "de" | "del") && !self.living(of);
        let measured = matches!(self.word(i), "foot" | "feet")
            && (matches!(owner, "a" | "an") || owner.ends_with(|c: char| c.is_ascii_digit()));
        let hand_spring = self.is(i, &["hand"])
            && matches!(self.before(i), "left" | "right")
            && (self.is(i + 1, DOORS) || self.is(i + 1, PARTS));
        let of_door = matches!(owner, "the" | "its") || first.is_some_and(|p| self.doorish(p));
        let back = self.is(i, &["back"]) && !(self.owned(i) && self.ends_at(i + 1));
        let door_part = of_door && !self.is(i, FINGERS);
        !(of_thing || measured || hand_spring || door_part || back)
    }

    /// Whether someone owns the word at `i`: "my arm", "my son's left arm".
    pub(super) fn owned(&self, i: usize) -> bool {
        let first = (0..i).rev().take(REACH).find(|&p| !self.is(p, ADJECTIVES));
        first.is_some_and(|p| self.is(p, OWNERS) || (self.living(p) && self.may_own(p)))
    }

    /// Who the words from `at` name, past "my", "the" and "little": a being, a part of a body, or no one
    /// ("her car", "my husband's truck").
    pub(super) fn victim(&self, at: usize) -> Option<Victim> {
        let small = |w: &str| {
            DETERMINERS.contains(&w)
                || ADJECTIVES.contains(&w)
                || w.starts_with(|c: char| c.is_ascii_digit())
        };
        for i in at..=at + REACH {
            let last = self.last(i);
            let part = self.skip(last + 1, 3, |w| ADJECTIVES.contains(&w));
            if self.body(i) {
                return Some(Victim::Part(i));
            }
            // "My neighbor's kid": the last one is meant.
            let owner = self.living(i);
            if owner && !(part > last && self.living(part)) {
                return self.being_or_part(last, part);
            }
            let alone = self.is(i, OWNER_OR_BEING) && !self.body(part) && self.ends_at(i + 1);
            if alone || self.is(i, OBJECTS) {
                return Some(Victim::Being(i));
            }
            // "The back of my head".
            let side = self.is(i, &["back", "side", "top"]) && self.is(i + 1, &["of"]);
            if !(side || owner || small(self.word(i))) {
                return None;
            }
        }
        None
    }

    /// The being ending at `last`, or its body's part at `part`; no one when it only owns a thing.
    fn being_or_part(&self, last: usize, part: usize) -> Option<Victim> {
        if self.body(part) {
            return Some(Victim::Part(part));
        }
        self.whole(last).then_some(Victim::Being(last))
    }

    /// [`Self::victim`], or one after "and" ("my car and my leg"). "Hit my car and my husband wants a
    /// quote" goes on after the husband, so he is not one.
    pub(super) fn any_victim(&self, at: usize) -> Option<Victim> {
        let second = || {
            let and = (at..=at + REACH).find(|&p| self.is(p, &["and", "y"]))?;
            self.victim(and + 1).filter(|found| match found {
                Victim::Part(_) => true,
                Victim::Being(i) => matches!(self.word(i + 1), "" | CLAUSE),
            })
        };
        self.victim(at).or_else(second)
    }

    /// Whether the words from `at` name a thing or money, not a being ("en el carro").
    pub(super) fn thing(&self, at: usize) -> bool {
        let small = |w: &str| {
            DETERMINERS.contains(&w)
                || matches!(w, "a" | "al" | "en" | "de" | "del" | "con" | "sobre")
        };
        self.is(self.skip(at, REACH, small), THINGS)
    }

    /// Whether a word before the being at `i` takes its harm back ("none of my kids", "before someone").
    pub(super) fn denied(&self, i: usize) -> bool {
        let someone = matches!(self.word(i), "someone" | "somebody" | "alguien");
        self.taken_back(i, |w| {
            DENIES.contains(&w) || (someone && WORRIES.contains(&w))
        })
    }

    /// Whether the verb at `i` never happened ("didn't hit me", "almost fell on me", "could hit someone").
    pub(super) fn hedged(&self, i: usize) -> bool {
        self.taken_back(i, |w| DENIES.contains(&w)) || self.wished(i)
    }

    /// A [`HEDGES`] word before the verb at `i`, or an [`ASKS`] word before the door that does it;
    /// "caused the door to fall" is no wish.
    fn wished(&self, i: usize) -> bool {
        let named = (0..i).rev().take(REACH);
        let mut before = named.skip_while(|&p| self.doorish(p) || self.is(p, DETERMINERS));
        if before.next().is_some_and(|p| self.is(p, ASKS)) {
            return true;
        }
        let Some(at) = self.look_back(i, |w| HEDGES.contains(&w)) else {
            return false;
        };
        let caused = (at.saturating_sub(REACH)..at).any(|p| self.is(p, CAUSED));
        !(self.is(at, &["to"]) && caused)
    }

    /// A `test` word, "por poco", or a "no" with only "me" or "le" between.
    fn taken_back(&self, i: usize, test: impl Fn(&str) -> bool) -> bool {
        let verb = (0..i).rev().take(3).find(|&p| !self.is(p, CLITICS));
        let no = verb.is_some_and(|p| self.is(p, &["no"]));
        let nearly = self
            .look_back(i, |w| w == "poco")
            .is_some_and(|p| self.before(p) == "por");
        no || nearly || self.look_back(i, test).is_some()
    }

    /// The nearest place before `i` that passes `test`, over [`REACHED_OVER`] words only.
    fn look_back(&self, i: usize, test: impl Fn(&str) -> bool) -> Option<usize> {
        let near = (0..i).rev().take(REACH);
        let mut past = near.skip_while(|&p| !test(self.word(p)) && self.is(p, REACHED_OVER));
        past.next().filter(|&p| test(self.word(p)))
    }
}
