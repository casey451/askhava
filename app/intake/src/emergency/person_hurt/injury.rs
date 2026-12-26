//! Falls and injuries that people also give as the reason for a job, and harm told by what did it.
//! Requirements: INT-002. Decisions: D-7690.
//!
//! "My mom fell in the shower" is a person hurt now; "my mom fell in the shower and we need grab bars"
//! is a job. So a fall, a burn or a broken bone with nothing worse beside it counts only when the
//! message asks for no work ([`asks_work`]).

use super::now;
use super::reader::{Said, Subject, Victim, Who};
use super::words::{
    BODY, BROKEN, DETERMINERS, DROPS, FALL_PLACES, FELL, FELL_IDIOMS, FLOORS, HEAVY, HELP, JOINS,
    LYING, OWNERS, SHARP, SLIPS, STILL, URGENT, WORK, WORK_PHRASES,
};

/// Whether the message asks for work and says nothing of an emergency.
pub(super) fn asks_work(said: &Said) -> bool {
    let any = |list| (0..said.0.len()).any(|p| said.is(p, list));
    let phrase = |p| WORK_PHRASES.contains(&(said.word(p), said.word(p + 1)));
    !any(URGENT) && (any(WORK) || (0..said.0.len()).any(phrase))
}

/// The one who fell at `i`: right before the fall, or who did something "and fell" ("he slipped and
/// fell", "my husband was painting and fell").
pub(super) fn faller(said: &Said, i: usize) -> Option<Subject> {
    let subject = said.subject(i)?;
    if subject.who != Who::Nobody || !said.is(subject.at.saturating_sub(1), &["and", "y"]) {
        return Some(subject);
    }
    let and = subject.at - 1;
    let same = (and.saturating_sub(8)..and)
        .rev()
        .take_while(|&p| !said.ends(p) && !said.is(p, JOINS));
    let doer = same.into_iter().find(|&p| said.is(p, SLIPS) && p > 0);
    let doing = doer.and_then(|p| said.subject(p));
    doing.filter(|s| s.who != Who::Nobody).or(Some(subject))
}

/// "My mom fell in the shower", "I fell and can't move", "se cayó mi mamá", never "fell in love" or
/// "the fence fell".
pub(super) fn just_fell(said: &Said, i: usize) -> bool {
    if !said.is(i, FELL) || said.word(i) == "falling" || !said.happened(i) {
        return false;
    }
    if fell_idiom(said, i) {
        return false;
    }
    let after = matches!(said.victim(i + 1), Some(Victim::Being(_))) && said.back(i, 1) == "se";
    let bare = (i == 0 || said.is(i - 1, HELP)) && said.soon(i + 1, 4, FALL_PLACES);
    let fell = if after || bare || said.word(i) == "cai" {
        said.told_now(i, i, false)
    } else {
        faller(said, i).is_some_and(|s| {
            let one = s.who == Who::Other || said.is(s.at, &["i", "ive", "yo"]);
            one && now(said, s, i)
        })
    };
    fell && (said.back(i, 1) == "just" || !asks_work(said))
}

/// "Fell asleep", "the deal fell through", "fell in love", "fell out with", "fell a tree".
fn fell_idiom(said: &Said, i: usize) -> bool {
    let (next, then) = (said.word(i + 1), said.word(i + 2));
    said.is(i + 1, FELL_IDIOMS)
        || (next == "through" && !said.is(i + 2, DETERMINERS))
        || (next == "out" && then == "with")
        || matches!(then, "love" | "cuenta" | "amor")
}

/// "His leg is broken", "my mom's hip is broken".
pub(super) fn broken_part(said: &Said, i: usize) -> bool {
    // "Back" is mostly a small word, so it is no part of a body in the lists.
    let owner = i.wrapping_sub(3);
    let back = said.back(i, 1) == "is"
        && said.back(i, 2) == "back"
        && (said.is(owner, OWNERS) || said.living(owner));
    said.is(i, BROKEN)
        && (said.part_before(i).is_some() || back)
        && said.happened(i)
        && !said.old_after(i)
        && !said.healing()
        && !asks_work(said)
}

/// "A nail in his foot", "glass in my eye", "nail through my hand", "stepped on a nail".
pub(super) fn pierced(said: &Said, i: usize) -> bool {
    let stepped = said.back(i, 1) == "stepped" && said.word(i) == "on" || said.word(i) == "pise";
    if stepped && said.is(said.noun(i + 1), SHARP) {
        return said.happened(i - usize::from(i > 0)) && !said.old_after(i + 1) && !asks_work(said);
    }
    let kicked = said.word(i) == "into" && said.back(i, 1) == "back" && said.back(i, 2) == "kicked";
    let thing = kicked || i > 0 && (said.is(i - 1, SHARP) || (i > 1 && said.is(i - 2, SHARP)));
    let part = matches!(said.victim(i + 1), Some(Victim::Part(_)))
        || (said.word(i) == "en" && said.is(said.noun(i + 1), BODY));
    said.is(i, &["in", "through", "into", "en"]) && thing && part && !said.old_after(i + 1)
}

/// "The trench collapsed with a worker inside", "my husband is under the car, the jack fell", "mi perro
/// quedó debajo del portón".
pub(super) fn beneath(said: &Said, i: usize) -> bool {
    let under = said.is(i, &["under", "underneath", "debajo", "abajo"]);
    let there = said.is(i, &["in", "inside", "on", "arriba", "adentro"]);
    if !(under || there) || i == 0 {
        return false;
    }
    let came_down = |from, to| (from..to).any(|p| said.is(p, DROPS) && said.happened(p));
    let with = (i.saturating_sub(5)..i).any(|p| matches!(said.word(p), "with" | "con"));
    if with && said.living(i - 1) && came_down(i.saturating_sub(12), i) {
        return !said.old_after(i);
    }
    // "My son's arm is under the garage door".
    if under && said.part_before(i).is_some() {
        return said.is(said.noun(i + 1), HEAVY) || said.word(said.noun(i + 1) + 1) == "door";
    }
    let left = said.back(i, 1) == "quedo";
    under
        && said.is(said.noun(i + 1), HEAVY)
        && (left || came_down(i.saturating_sub(12), i + 12))
        && said
            .subject(i)
            .is_some_and(|s| s.done && s.who == Who::Other && now(said, s, i))
}

/// "My husband isn't hurt but my son is", "mi papá no está herido pero mi hijo sí".
pub(super) fn but_is(said: &Said, i: usize) -> bool {
    said.is(i, &["is", "esta", "si"])
        && said.ends(i + 1)
        && i > 0
        && said.living(i - 1)
        && (i.saturating_sub(4)..i).any(|p| said.is(p, &["but", "pero"]))
        && said.harm_earlier(i)
}

/// "My dad is laying on the ground not moving", "she fell and is still on the floor", "he got a shock
/// and passed out".
pub(super) fn down(said: &Said, i: usize) -> bool {
    let out = said.word(i) == "passed"
        && said.word(i + 1) == "out"
        && (said.ends(i + 2)
            || said.is(
                i + 2,
                &["and", "in", "on", "from", "at", "cant", "he", "she"],
            ));
    let lying = said.is(i, LYING) && said.soon(i + 1, 4, FLOORS) && said.near(i, 12, STILL);
    if !(out || lying) || !said.happened(i) {
        return false;
    }
    said.subject(i).is_some_and(|s| {
        now(said, s, i) && (s.who == Who::Other || (s.who == Who::Nobody && said.being_earlier(i)))
    })
}
