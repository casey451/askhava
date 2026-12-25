//! A person or pet hurt or trapped by a garage door, the 911 list's sixth entry (INT-002, D-7643).
//!
//! A message matches when it names a garage door and holds one of six ways to say the harm, in English
//! or Spanish. They read who was hurt, not only that a harm word stands beside a being:
//!
//! - [`is_harmed`]: a being, then its harm ("my son was hit by", "she is stuck under the garage door");
//! - [`struck`]: a harm verb, then who took it ("hit her", "broke my finger", "golpeó al perro");
//! - [`fell_on`]: the door came down on someone ("fell on top of my dad", "cayó sobre mi hijo");
//! - [`harm_to`]: Spanish harm with the hurt one before the verb ("me aplastó", "le cayó encima");
//! - [`hurt_self`]: Spanish harm to oneself ("mi hijo se lastimó", "me machuqué el dedo");
//! - [`pulled_out`]: a call to free someone ("get my son out from under the garage door").
//!
//! [`stuck`] adds another person or a pet stuck in the garage behind a door that won't open, and a hand
//! that won't come out of the door.
//!
//! So a door that broke, that fell on a car, or that someone's wife smashed is a repair, and so is harm
//! that did not happen ("almost hit me", "nobody was hurt"). The lists are in [`words`]. The entry reads
//! the message before street addresses are removed, since "fell on my leg elm st" would lose the leg.

mod reader;
mod stuck;
pub(super) mod words;

use super::Folded;
use reader::{Said, Victim};
use stuck::{cannot_free, door_shut, locked_in};
use words::{
    ADJECTIVES, BEFORE_DOOR, BETWEEN, BODY, BROKEN, BURSTS, CLITICS, CRUSHED, DENIES, DETERMINERS,
    DOOR_DOES, FACE, FALL_WORDS, FALLS, FALLS_ES, HARMS, HARMS_BODY, HARMS_BODY_ES, HARMS_ES,
    HEDGES, HELD, HELP, HIT_ME, HURT, HURT_MYSELF, IS_DONE, LINKS, MONEY, NOT_A_FALL, OBJECTS, ON,
    OWNERS, STRUCK, SUBJECTS, SUBJECTS_ARE, THINGS, UNDER,
};

/// Who a [`is_harmed`] report is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// A person or pet by a noun, which a name may follow ("my son Jake").
    Named,
    /// A pronoun; "they" and "we" may also be things ("we were hit by a storm").
    Pronoun,
    /// A part of a body.
    Part,
    /// Nobody named: "stuck under the garage door", "got hit by the garage door".
    Missing,
}

/// INT-002, D-7643: whether the message names a person or pet hurt or trapped by a garage door.
pub(super) fn door_injury(text: &Folded) -> bool {
    let said = Said(text.clauses().split_whitespace().collect());
    if !said.names_garage_door() {
        return false;
    }
    let harm = (0..said.0.len()).any(|i| {
        is_harmed(&said, i)
            || struck(&said, i)
            || fell_on(&said, i)
            || harm_to(&said, i)
            || hurt_self(&said, i)
            || pulled_out(&said, i)
            || cannot_free(&said, i)
            || burst(&said, i)
    });
    harm || ((0..said.0.len()).any(|i| locked_in(&said, i)) && door_shut(&said))
}

/// The subject at `i` with the place after it, and whether it already holds its "is" ("I'm").
fn subject(said: &Said, i: usize) -> Option<(Subject, usize, bool)> {
    if said.body(i) {
        return Some((Subject::Part, i + 1, false));
    }
    let opens = said.starts(i) || HELP.contains(&said.before(i));
    // "We're" is typed "were" once its apostrophe is dropped.
    if said.is(i, SUBJECTS_ARE) || (opens && said.is(i, &["were"])) {
        return Some((Subject::Pronoun, i + 1, true));
    }
    if said.living(i) {
        return (!said.owns_thing(i)).then_some((Subject::Named, said.last(i) + 1, false));
    }
    if said.is(i, SUBJECTS) || said.is(i, OBJECTS) {
        return Some((Subject::Pronoun, i + 1, false));
    }
    (opens || elided(said, i)).then_some((Subject::Missing, i, false))
}

/// A being or a part of a body, a few linking words, then its harm.
fn is_harmed(said: &Said, i: usize) -> bool {
    let Some((who, start, mut done)) = subject(said, i) else {
        return false;
    };
    if said.denied(i) {
        return false;
    }
    let link = |w: &str| LINKS.contains(&w) || IS_DONE.contains(&w);
    let name =
        who == Subject::Named && !said.may_own(start - 1) && names_someone(said, start, link);
    let from = start + usize::from(name);
    let at = said.skip(from, 5, link);
    done |= (from..at).any(|p| said.is(p, IS_DONE));
    harm_at(said, (who, i), at, done) || held(said, who, at, name && !done)
}

/// Whether the word at `i`, right after a being, can be its name ("my son Jake is trapped").
fn names_someone(said: &Said, i: usize, link: impl Fn(&str) -> bool) -> bool {
    let known = [
        HURT,
        CRUSHED,
        STRUCK,
        HELD,
        UNDER,
        BETWEEN,
        DENIES,
        HEDGES,
        THINGS,
        DETERMINERS,
    ];
    let word = said.word(i);
    !said.ends_at(i) && !link(word) && !known.iter().any(|l| l.contains(&word)) && !said.doorish(i)
}

/// Whether the word at `at` is harm done to the subject. `done` is true after "is", "was" or "got":
/// without one, "my wife smashed" and "I hurt" need no object after them.
fn harm_at(said: &Said, (who, i): (Subject, usize), at: usize, done: bool) -> bool {
    let next = said.word(at + 1);
    let by_door = blames_door(said, at + 1, &["by", "por"]);
    // "Trapped in a contract with my garage door company".
    let deal = said.skip(at + 2, 2, |w| DETERMINERS.contains(&w));
    if next == "in" && said.is(deal, MONEY) {
        return false;
    }
    if said.is(at, STRUCK) {
        return blow_at(said, (who, i), at, done);
    }
    if who == Subject::Missing {
        return unnamed_harm(said, i, at, by_door);
    }
    let part = who == Subject::Part;
    if by_door == Some(false) {
        return false;
    }
    if said.is(at, HURT) {
        // "My wife hurt the garage door fell" lacks its stop; "hurt the garage door frame" does not.
        let door = said.door_name(at + 1).map_or(at + 1, |(end, _)| end);
        let the_thing = next == "the" && !said.is(door, FALLS);
        return done || !(owned_next(next) || the_thing);
    }
    let object = has_object(said, at);
    if said.is(at, CRUSHED) {
        let they = matches!(said.word(i), "they" | "theyre" | "them");
        let place = matches!(next, "by" | "por") || UNDER.contains(&next);
        let said_so = done || part || said.is(i, SUBJECTS_ARE);
        return !they && (place || (said_so && !object));
    }
    let stuck = done && said.is(at, HELD) && matches!(next, "" | "|" | "and" | "help");
    // The opener has an arm too, so "arm is broken" needs its owner.
    let whose = said.owned(i) || !matches!(said.word(i), "arm" | "arms" | "brazo" | "brazos");
    let broken = said.is(at, BROKEN) && whose && (done || !object);
    part && (stuck || broken)
}

/// "My", "it" or "a" after a harm word starts what the subject itself harmed.
fn owned_next(next: &str) -> bool {
    OWNERS.contains(&next) || matches!(next, "it" | "a" | "an")
}

/// Whether the harm word at `at` has an object: "smashed the garage door", "crashed into".
fn has_object(said: &Said, at: usize) -> bool {
    let next = said.word(at + 1);
    let other = DETERMINERS.contains(&next) || matches!(next, "into" | "up");
    owned_next(next) || other || said.doorish(at + 1)
}

/// "Was hit by the garage door", "got knocked down", "hit in the head"; "we were hit by a storm" and
/// "my husband hit the garage door" are not.
fn blow_at(said: &Said, (who, i): (Subject, usize), at: usize, done: bool) -> bool {
    let next = said.word(at + 1);
    let with_door = blames_door(said, at + 1, &["by", "por", "with", "con"]);
    let hard = said.is(at, &["hit", "struck"]) || matches!(next, "down" | "over" | "out");
    let things = ["we", "were", "us", "they", "theyre", "them"];
    let someone = who != Subject::Missing && !said.is(i, &things);
    let plain = with_door.is_none() && hard && someone && !has_object(said, at);
    let hurt = with_door == Some(true) || on_body(said, at + 1) || plain || who == Subject::Part;
    (done || matches!(next, "by" | "in" | "on")) && !HIT_ME.contains(&next) && hurt
}

/// Harm with nobody named: "hurt by the garage door", "trapped" as a clause of its own, or after the one
/// who was hurt ("my husband was fixing the garage door and got hurt").
fn unnamed_harm(said: &Said, i: usize, at: usize, by_door: Option<bool>) -> bool {
    let hurt = said.is(at, HURT);
    let alone = at == i && said.starts(i) && matches!(said.word(at + 1), "" | "|");
    let after = at > i && elided(said, i) && by_door != Some(false);
    let blamed = by_door == Some(true) && (hurt || said.is(at, CRUSHED));
    (hurt && (alone || after)) || blamed
}

/// "My husband was fixing the garage door and got hurt": the one hurt stands before the "and".
fn elided(said: &Said, i: usize) -> bool {
    let near = i.saturating_sub(12)..i;
    matches!(said.before(i), "and" | "y") && near.into_iter().any(|p| said.living(p))
}

/// Whether the harm is blamed on the door (`Some(true)`), on something else, or on nothing: a `by`
/// word within a few words of `at`, then the door before any other thing. "Por favor" blames no one.
fn blames_door(said: &Said, at: usize, by: &[&str]) -> Option<bool> {
    let from = (at..at + 5).take_while(|&p| !matches!(said.word(p), "" | "|"));
    let mut found = from.filter(|&p| said.is(p, by) && !said.is(p + 1, &["favor", "que"]));
    let by = found.next()?;
    let joins = ["", "|", "and", "but", "in", "on", "last", "when", "y", "en"];
    let named = (by + 1..by + 7)
        .take_while(|&p| !joins.contains(&said.word(p)))
        .find(|&p| said.doorish(p) || said.is(p, THINGS) || said.is(p, MONEY));
    let door = named.is_some_and(|p| said.doorish(p));
    Some(door || said.is(by + 1, &["it"]))
}

/// "In the face", "on her left leg".
fn on_body(said: &Said, at: usize) -> bool {
    let part = said.skip(at + 1, 4, |w| {
        DETERMINERS.contains(&w) || ADJECTIVES.contains(&w)
    });
    let whose = !matches!(said.word(part + 1), "of" | "de" | "del");
    said.is(at, &["in", "on", "across", "en"])
        && said.is(part, BODY)
        && !said.is(part + 1, THINGS)
        && whose
}

/// Held by the door: "stuck under", "caught in", or only "under the garage door". `guess` is true when
/// a word that may be no name stands before it ("mi hijo dejó debajo de la puerta").
fn held(said: &Said, who: Subject, at: usize, guess: bool) -> bool {
    let stuck = [HELD, HURT, CRUSHED].iter().any(|list| said.is(at, list));
    let place = at + usize::from(stuck);
    let pronoun_alone = who == Subject::Pronoun && !said.is(place.wrapping_sub(1), IS_DONE);
    if !stuck && (guess || pronoun_alone || who == Subject::Missing) {
        return said.is(place.wrapping_sub(1), SUBJECTS_ARE) && under_door(said, place, false);
    }
    if under_door(said, place, stuck) {
        return true;
    }
    let to = said.skip(place + 1, 5, |w| BEFORE_DOOR.contains(&w));
    let Some((end, true)) = said.door_name(to) else {
        return false;
    };
    // "Stuck in the garage door won't open" is someone waiting in the garage.
    let waits = who != Subject::Part && said.is(end, DOOR_DOES);
    stuck && said.is(place, BETWEEN) && who != Subject::Missing && !waits
}

/// "Under the garage door"; after "stuck", also "under it" and "under the garage".
fn under_door(said: &Said, place: usize, stuck: bool) -> bool {
    let to = said.skip(place + 1, 5, |w| BEFORE_DOOR.contains(&w));
    let door = said.door_name(to).is_some_and(|(_, door)| door || stuck);
    // "The garage door fell while my son was under it".
    let fell = (place.saturating_sub(10)..place).any(|p| said.is(p, FALLS));
    said.is(place, UNDER) && (door || ((stuck || fell) && said.is(to, &["it", "there"])))
}

/// A verb that hurts whoever follows it.
fn struck(said: &Said, i: usize) -> bool {
    let spanish = said.is(i, HARMS_ES) || said.is(i, HARMS_BODY_ES);
    let any = said.is(i, HARMS) || said.is(i, HARMS_ES);
    if !(spanish || any || said.is(i, HARMS_BODY)) || said.hedged(i) {
        return false;
    }
    let to = i + 1 + usize::from(said.is(i + 1, if spanish { &["a", "al"] } else { &["off"] }));
    match said.any_victim(to) {
        // "Got my hands full", "got my foot in the door".
        Some(Victim::Part(part)) => {
            !(said.is(i, &["got"])
                && (said.is(part, &["back"]) || said.is(part + 1, &["full", "on", "in"])))
        }
        // "Golpeó mi hijo la puerta" is the son's doing; "la puerta golpeó a mi hijo" is not.
        Some(Victim::Being(_)) if spanish => any && (to > i + 1 || said.doorish(i.wrapping_sub(1))),
        Some(Victim::Being(who)) => {
            (any && !asks_price(said, i, who))
                || on_body(said, who + 1)
                || (said.is(i, &["cut"]) && said.word(who).ends_with("self"))
        }
        None => false,
    }
}

/// "Hit me up", "hit me with a price": a request, unless the door did it.
fn asks_price(said: &Said, verb: usize, who: usize) -> bool {
    let money = said.is(who + 1, &["with", "for"]) && (who + 2..who + 8).any(|p| said.is(p, MONEY));
    (said.is(who + 1, HIT_ME) || money) && !said.doorish(verb.wrapping_sub(1))
}

/// A door that came down on someone. "Shut down on me" and "came off the track on me" are how people
/// say it stopped working.
fn fell_on(said: &Said, i: usize) -> bool {
    if said.is(i, &["top"]) {
        return said.before(i) == "on" && said.is(i + 1, &["of"]) && said.victim(i + 2).is_some();
    }
    let rests = said.is(i, &["is"]);
    let now = !said.is(i, &["falling"]) || matches!(said.before(i), "is" | "its");
    if !(rests || said.is(i, FALLS)) || !now || said.hedged(i) {
        return false;
    }
    let on = (i + 1..i + 12)
        .find(|&p| !(said.is(p, FALL_WORDS) || said.doorish(p)))
        .unwrap_or(i);
    let personal = said.is(on, &["a", "al"]);
    let se = (i.saturating_sub(2)..i).any(|p| said.is(p, &["se"]));
    let came = said.is(i, &["came"]);
    if !said.is(on, ON)
        || (personal && (se || !said.is(i, FALLS_ES)))
        || (came && said.is(on, &["over"]))
    {
        return false;
    }
    let near = |w: &str| ON.contains(&w) || matches!(w, "top" | "of" | "de" | "del" | "|");
    let to = said.skip(on + 1, 3, near);
    let has = |word: &str| (i + 1..on).any(|p| said.word(p) == word);
    let stopped = (came && has("off")) || (said.is(i, &["shut"]) && has("down"));
    match said.any_victim(to) {
        Some(Victim::Part(_)) => true,
        // "I ran into my neighbor" is a meeting.
        Some(Victim::Being(_)) if said.is(i, &["ran"]) => said.doorish(i.wrapping_sub(1)),
        // "The new door is on me" is who pays.
        Some(Victim::Being(who)) => !((rests || stopped) && said.is(who, &["me", "us"])),
        // "Them" may be boxes a car hit, but a door falls on someone.
        None => !rests && said.is(to, &["them"]),
    }
}

/// Spanish harm to the one named before the verb: "me aplastó", "le cayó encima a mi papá". "Se me
/// cayó" alone only says the door fell, and "me golpeó el carro" that it hit the car.
fn harm_to(said: &Said, i: usize) -> bool {
    let verb = said.skip(i + 1, 1, |w| matches!(w, "esta" | "estan"));
    let falls = said.is(verb, FALLS);
    let harms = said.is(verb, HARMS_ES);
    if !said.is(i, CLITICS) || !(falls || harms || said.is(verb, HARMS_BODY_ES)) || said.hedged(i) {
        return false;
    }
    let after = said.door_name(verb + 1).map_or(verb + 1, |(end, _)| end);
    if took_part(said, after) {
        return true;
    }
    let over = said.is(after, &["encima", "arriba"]);
    let what = after + usize::from(over);
    let hit_door =
        said.is(what, &["en", "a", "al", "de", "del"]) && said.door_name(what + 1).is_some();
    if hit_door || said.thing(what) || said.is(i, &["se"]) {
        return false;
    }
    if falls && over {
        return true;
    }
    let idiom = said.is(verb + 1, NOT_A_FALL) || said.is(verb + 2, NOT_A_FALL);
    let se = said.before(i) == "se";
    if se || idiom || !(harms || said.is(verb, FALLS_ES)) {
        return false;
    }
    if said.is(after, &["a", "al"]) {
        return said.victim(after + 1).is_some();
    }
    // "Alguien me golpeó la puerta": the door was hit.
    let doer = said.is(i, &["me", "nos"]) && i > 0 && after > verb + 1 && said.living(i - 1);
    !doer && said.ends_at(after) && !said.is(after, &["la", "el"]) && whom(said, i, falls)
}

/// "Le pegó en la cabeza", "le aplastó los dedos", "le dio a mi hijo en la cabeza".
fn took_part(said: &Said, after: usize) -> bool {
    let to = after + usize::from(said.is(after, &["en", "a", "al", "sobre"]));
    match said.victim(to) {
        Some(Victim::Part(_)) => true,
        Some(Victim::Being(who)) => to > after && on_body(said, who + 1),
        None => false,
    }
}

/// Whether the "me", "le" or "lo" at `i` is a being with nobody named after the verb: "le pegó" needs
/// the door before it, and "lo aplastó" a being ("a mi perro lo aplastó"), or it may be the car.
fn whom(said: &Said, i: usize, falls: bool) -> bool {
    let door = said.doorish(i.wrapping_sub(1));
    match said.word(i) {
        "me" | "nos" => true,
        "le" | "les" => !THINGS.contains(&said.before(i)) && (falls || door),
        _ if i > 0 && said.living(i - 1) => {
            (i.saturating_sub(3)..i).any(|p| said.is(p, &["a", "al"]))
        }
        _ => door && (i.saturating_sub(12)..i).any(|p| said.living(p)),
    }
}

/// "The spring exploded in my face".
fn burst(said: &Said, i: usize) -> bool {
    let face = said.skip(i + 2, 3, |w| DETERMINERS.contains(&w));
    said.is(i, BURSTS) && said.is(i + 1, &["in", "into"]) && said.is(face, FACE) && said.owned(face)
}

/// "Get my son out from under the garage door", "she can't get out from under it".
fn pulled_out(said: &Said, i: usize) -> bool {
    let near = || i.saturating_sub(8)..i;
    let being = near().any(|p| said.living(p) || said.is(p, SUBJECTS) || said.is(p, OBJECTS));
    let asks = near().any(|p| said.is(p, &["cant", "cannot", "couldnt", "get", "help", "pull"]));
    let can = near().any(|p| said.is(p, &["can", "keep"]));
    let out = said.is(i, &["out"]) && said.is(i + 1, &["from"]);
    out && being && asks && !can && under_door(said, i + 2, true)
}

/// Spanish harm to oneself: "me machuqué el dedo", "mi hijo se lastimó con la puerta".
fn hurt_self(said: &Said, i: usize) -> bool {
    if said.hedged(i) || said.thing(i + 2) {
        return false;
    }
    let being = |p: usize| said.living(p) && !said.denied(p);
    let who = i > 0 && (being(i - 1) || (i > 1 && being(i - 2) && !said.is(i - 1, CLITICS)));
    let harms = said.is(i + 1, HARMS_ES) || said.is(i + 1, &["corto"]);
    (said.is(i, &["me"]) && said.is(i + 1, HURT_MYSELF)) || (said.is(i, &["se"]) && who && harms)
}
