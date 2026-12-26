//! Tells whether a message says a person or a pet is hurt, or trapped and can't get out, now.
//! Requirements: INT-002, INT-004. Decisions: D-7690.
//!
//! The 911 list's last entry, for every trade. It reads who was harmed, not only that a harm word
//! stands in the message, so "my dad is trapped under the deck" matches and "water is trapped under
//! the deck" does not. Each rule below looks for one way people say it, in English or Spanish:
//!
//! - [`harmed`]: a being in harm ("my dad is trapped", "she's unconscious", "está herido");
//! - [`struck_by`]: harm done to a being ("my son got hit by a car");
//! - [`stuck`]: a being or a hand held somewhere ("the dog is stuck under the deck");
//! - [`no_sign_of_life`]: "isn't breathing", "isn't moving", "no despierta";
//! - [`no_way_out`]: "can't get out", "can't get my dog out", "no puede salir";
//! - [`fell`]: a fall from a height or into water ("my son fell off the roof");
//! - [`fell_on`], [`fell_on_es`] and [`under_it`]: a thing that came down on someone;
//! - [`hit`], [`wound`] and [`harm_es`]: a harm verb, then who or what part of the body took it;
//! - [`shocked`]: a shock from something electric;
//! - [`injury`]: a fall, a burn or a broken bone, unless the message gives it as the reason for a job.
//!
//! In real doubt about a person in danger now it matches: a needless 911 text costs little, a missed
//! one a lot. A denial ("nobody was hurt"), a worry ("before someone gets hurt"), an old injury and a
//! back that hurts are job talk. The word lists are in [`words`]; what it is known to miss is in D-7690.
//! It reads the message with its street addresses, since "fell on my leg elm st" would lose the leg.

mod injury;
mod reader;
pub(super) mod words;

use super::Folded;
use injury::{asks_work, beneath, broken_part, but_is, down, faller, just_fell, pierced};
use reader::{Said, Subject, Victim, Who};
use words::{
    BLED, BODY, CANT, CHORES, CLITICS, CLOSED_IN, DROP_WORDS, DROPS, FELL, FINGERS, GOES_ON, HABIT,
    HARMED, HARMS, HARMS_ALONE_ES, HARMS_ES, HEAD, HEAVY, HEIGHTS, HELP, HOLDS, HOMES, INJURES,
    JOINS, LIFE, LIMBS, MOTION, NO_PLACE, NOT_THINGS, ON, OUT_OF, OWNERS, PESTS, PHRASES, PLACED,
    SENT_OUT, SEVERE, SHOCKERS, SHUT, SMALL, STINGS, STRUCK_BY, STUCK, TALK, THINGS, TRAPPED,
    UNHURT, WEATHER, WHOLE, WOUNDS,
};

/// INT-002, D-7690: whether the message says a person or a pet is hurt or trapped now.
pub(super) fn person_hurt(text: &Folded) -> bool {
    let joined = [(" can not ", " cannot "), (" can t ", " cant ")]
        .iter()
        .fold(text.clauses().to_owned(), |t, (two, one)| {
            t.replace(two, one)
        });
    let said = Said(joined.split_whitespace().collect());
    let unhurt = text.any_whole_phrase(UNHURT);
    text.any_whole_phrase(PHRASES)
        || (0..said.0.len()).any(|i| {
            harmed(&said, i)
                || struck_by(&said, i)
                || stuck(&said, i)
                || no_sign_of_life(&said, i)
                || no_way_out(&said, i)
                || but_is(&said, i)
                || down(&said, i)
                || (!unhurt && blow(&said, i))
        })
}

/// The ways told as something that happened, which "nobody was hurt" clears.
fn blow(said: &Said, i: usize) -> bool {
    fell(said, i)
        || fell_on(said, i)
        || fell_on_es(said, i)
        || hit(said, i)
        || wound(said, i)
        || harm_es(said, i)
        || shocked(said, i)
        || under_it(said, i)
        || just_fell(said, i)
        || broken_part(said, i)
        || pierced(said, i)
        || beneath(said, i)
}

/// Whether the harm at `i` is told of `subject` as real and now.
fn now(said: &Said, subject: Subject, i: usize) -> bool {
    said.told_now(subject.at, i, subject.present)
}

/// Whether "trapped in" or "stuck in" at `i` goes on to no real place ("in a contract", "at work").
fn no_place(said: &Said, i: usize) -> bool {
    said.is(said.noun(i + 2), NO_PLACE) || said.word(i + 1) == "at"
}

/// "My dad is trapped", "she's bleeding", "hay alguien herido", or the harm alone after someone
/// named before it ("my wife cut herself, bleeding").
fn harmed(said: &Said, i: usize) -> bool {
    if !said.is(i, HARMED) {
        return false;
    }
    let (word, next) = (said.word(i), said.word(i + 1));
    let holds = said.is(i, TRAPPED);
    let old = matches!(word, "hurt" | "injured")
        || word.starts_with("lastimad")
        || word.starts_with("lesionad");
    let blames = matches!(next, "by" | "from" | "por") && said.soon(i + 2, 4, TALK);
    if (word == "bleeding" && BLED.contains(&next))
        || (holds && no_place(said, i))
        || (old && said.healing())
        || blames
        || (word.starts_with("drown") && drowns_in_work(said, i))
        || TALK.contains(&next)
        || (next == "by" && said.soon(i + 2, 4, &["contractor", "company"]))
    {
        return false;
    }
    if said.part_before(i).is_some() {
        return !old && said.happened(i);
    }
    let Some(subject) = said.subject(i) else {
        // "My dad is on the floor unconscious".
        return word.starts_with("uncon") && said.happened(i) && said.being_earlier(i);
    };
    // "My dad trapped a mouse", "my son hurt the frame".
    let takes = OWNERS.contains(&next)
        || THINGS.contains(&next)
        || next.parse::<u32>().is_ok()
        || matches!(
            next,
            "the" | "a" | "an" | "it" | "some" | "that" | "this" | "water" | "air"
        );
    if (takes && !subject.done) || !now(said, subject, i) {
        return false;
    }
    subject.who != Who::Nobody || unnamed(said, i, (holds, subject.done))
}

/// "Drowning in weeds", never "drowning in the pool".
fn drowns_in_work(said: &Said, i: usize) -> bool {
    said.word(i + 1) == "in" && (said.soon(i + 2, 4, TALK) || said.soon(i + 2, 4, CHORES))
}

/// Harm with nobody named beside it.
fn unnamed(said: &Said, i: usize, (holds, done): (bool, bool)) -> bool {
    let next = said.word(i + 1);
    let placed = said.is(i + 1, PLACED) || said.ends(i + 1);
    let bleeds = matches!(
        next,
        "badly" | "bad" | "heavily" | "a" | "from" | "everywhere" | "mucho"
    );
    (holds && placed)
        || (said.word(i) == "bleeding" && bleeds)
        || said.being_earlier(i)
        || (done && said.harm_earlier(i))
        || (done && matches!(said.victim(i + 1), Some(Victim::Being(_))))
}

/// "My son was hit by a car", "she got cut", "I got bitten", "my foot got run over". "We were hit by
/// hail" is a roof job.
fn struck_by(said: &Said, i: usize) -> bool {
    let next = said.word(i + 1);
    let fits = match said.word(i) {
        "knocked" => matches!(next, "out" | "down" | "over" | "unconscious"),
        "run" => next == "over",
        _ => said.is(i, STRUCK_BY) && !matches!(next, "up" | "back" | "off" | "out" | "with"),
    };
    let severed = said.is(i, &["cut", "chopped", "severed"]) && said.part_before(i).is_some();
    let fits = fits || severed;
    if !fits
        || said.soon(i + 1, 6, TALK)
        || (said.is(i, STINGS) && asks_work(said))
        || (next == "by" && said.soon(i + 2, 3, PESTS))
    {
        return false;
    }
    if said.part_before(i).is_some() {
        // "My shoulder is shot" is worn out.
        return said.happened(i) && !(said.word(i) == "shot" && said.back(i, 1) == "is");
    }
    let Some(subject) = said.subject(i).filter(|s| s.done && now(said, *s, i)) else {
        return false;
    };
    let on_body = said.is(i + 1, &["in", "on", "en"]) && said.is(said.noun(i + 2), BODY);
    let blow = matches!(
        said.word(i),
        "hit" | "struck" | "smashed" | "golpeado" | "golpeada"
    );
    let vague = blow && !matches!(next, "by" | "in" | "on" | "por" | "en");
    // "I got burned on the last job", "by the last roofer".
    let burned = matches!(said.word(i), "burned" | "burnt");
    let cheated = burned && (i + 1..i + 6).any(|p| said.word(p) == "job" || said.is(p, SENT_OUT));
    match subject.who {
        Who::Other => true,
        Who::Speaker => !said.soon(i + 1, 6, WEATHER) && !vague && !cheated,
        Who::Nobody => on_body,
    }
}

/// "The dog is stuck under the deck", "I'm stuck in the attic", "his arm is caught". "I'm stuck on
/// what to pick", "stuck at work" and "the window is stuck" are not.
fn stuck(said: &Said, i: usize) -> bool {
    if !said.is(i, STUCK) {
        return false;
    }
    if said.word(i) == "locked" && locked_in(said, i) {
        return true;
    }
    let next = said.word(i + 1);
    // "Hand stuck in the disposal", typed with no "my".
    let limb = i > 0 && said.is(i - 1, LIMBS) && said.opens(i - 1) && said.is(i + 1, PLACED);
    if limb || said.part_before(i).is_some() {
        return !matches!(next, "on" | "with" | "out" | "up") && said.happened(i);
    }
    let Some(subject) = said.subject(i).filter(|s| now(said, *s, i)) else {
        return false;
    };
    let they = matches!(said.word(subject.at), "they" | "theyre");
    let asks = i > 0 && said.is(i - 1, HELP);
    // "My dog's locked in" is typed "dogs locked".
    let locked = said.word(i) == "locked"
        && !subject.done
        && !said.word(subject.at).ends_with('s')
        && !said.is(said.noun(i + 2), CLOSED_IN);
    // "Stuck under my car, help".
    let beneath = i == 0
        && said.is(i + 1, &["under", "underneath", "beneath"])
        && said.is(said.noun(i + 2), HEAVY);
    if they || locked || (subject.who == Who::Nobody && !(asks || beneath)) {
        return false;
    }
    if said.ends(i + 1) && said.is(subject.at, SMALL) {
        return true;
    }
    held(said, i, subject.who)
}

/// Whether the word at `i` holds someone in a real place.
fn held(said: &Said, i: usize, who: Who) -> bool {
    let next = said.word(i + 1);
    if matches!(next, "on" | "up" | "at" | "arriba" | "en") && said.soon(i + 2, 5, HEIGHTS) {
        return true;
    }
    let place = said.noun(i + 2);
    if next == "on" && who == Who::Other && said.is(place, &["floor", "ground", "toilet"]) {
        return true;
    }
    // Pool suction: "my daughter is stuck to the pool drain".
    if next == "to" && who == Who::Other && said.soon(i + 2, 4, &["drain"]) {
        return true;
    }
    let shut = (0..said.0.len()).any(|p| said.is(p, SHUT) && p != i);
    let home = said.is(i + 1, &["in", "inside", "en"]) && said.is(place, HOMES) && !shut;
    let bare = said.ends(place) && who != Who::Other;
    said.is(i + 1, PLACED) && !said.is(place, NO_PLACE) && !home && !bare
}

/// "Locked himself in the bathroom", "locked the baby in the car".
fn locked_in(said: &Said, i: usize) -> bool {
    let own = said.word(i + 1).ends_with("self") || said.word(i + 1) == "themselves";
    let to = match said.victim(i + 1) {
        Some(Victim::Being(who)) => who + 1,
        _ => i + 2,
    };
    let car = said.is(
        said.noun(to + 1),
        &["car", "truck", "van", "suv", "vehicle"],
    );
    let someone = own || (car && said.victim(i + 1).is_some());
    said.happened(i) && someone && said.is(to, &["in", "inside"]) && !said.old_after(to)
}

/// Whether a "can't", "isn't" or "no" stands right before `i`, past "puede" or "even", with its place.
fn denied(said: &Said, i: usize) -> Option<usize> {
    let small = [
        "puede", "puedo", "pueden", "podemos", "se", "me", "even", "really", "able", "to", "is",
        "longer",
    ];
    let mut at = i;
    while at > 0 && i - at < 3 && said.is(at - 1, &small) {
        at -= 1;
    }
    at.checked_sub(1).filter(|&p| said.is(p, CANT))
}

/// "He isn't breathing", "my son isn't moving", "can't wake her up", "mi papá no despierta". A fan
/// that isn't moving air is a job.
fn no_sign_of_life(said: &Said, i: usize) -> bool {
    let life = said.is(i, LIFE);
    if !(life || said.is(i, MOTION)) {
        return false;
    }
    let Some(cant) = denied(said, i) else {
        return false;
    };
    let woken = said.word(i) == "wake" && said.victim(i + 1).is_some();
    // "We can't move until June."
    let moves = said.word(i).starts_with("mov")
        && matches!(
            said.word(i + 1),
            "to" | "i" | "we" | "on" | "from" | "at" | "after" | "now"
        );
    // "Can't move his legs", never "can't move the couch".
    let takes = OWNERS.contains(&said.word(i + 1)) || said.is(i + 1, &["la", "las", "el", "los"]);
    let thing = takes && !said.is(said.noun(i + 1), BODY);
    let whole =
        life || woken || (said.is(i + 1, WHOLE) && !thing && !(said.word(i) == "move" && moves));
    // "He isn't responding to my texts", "my plumber is not responding".
    let away = said.subject(cant).is_some_and(|s| said.is(s.at, SENT_OUT));
    let silent = said.word(i) == "responding"
        && ((said.word(i + 1) == "to" && said.word(i + 2) != "me") || away);
    if silent {
        return false;
    }
    let Some(subject) = said.subject(cant).filter(|s| whole && now(said, *s, i)) else {
        return false;
    };
    match subject.who {
        Who::Other => true,
        Who::Speaker => life || woken || said.is(subject.at, &["i", "yo"]),
        Who::Nobody => life || woken || (said.being_earlier(cant) && said.harm_earlier(cant)),
    }
}

/// "My mom can't get out", "can't get up", "I can't get my hand out", "no puede salir". "So the dog
/// can't get out" is a fence job, and "can't get a plumber out" a complaint.
fn no_way_out(said: &Said, i: usize) -> bool {
    match said.word(i) {
        "out" => {}
        "up" => return cannot_rise(said, i),
        "salir" | "sacar" => return no_way_out_es(said, i),
        _ => return false,
    }
    let to = if said.is(i + 1, &["of", "from"]) {
        said.noun(i + 2)
    } else {
        i + 1
    };
    let leads = said.is(i + 1, &["of", "from"]) && !said.is(to, NO_PLACE);
    if !(leads
        || said.ends(i + 1)
        || said.is(i + 1, &["and", "help", "please", "he", "she", "its"]))
    {
        return false;
    }
    if said.soon(to, 4, &["easily", "safely", "without"]) {
        return false;
    }
    let Some(get) = (i.saturating_sub(6)..i)
        .rev()
        .find(|&p| said.is(p, &["get", "come"]))
    else {
        return false;
    };
    let cant = denied(said, get);
    if get + 1 == i {
        return cant.is_some_and(|c| said.part_before(c).is_some() || shut_in(said, c));
    }
    let under = said.word(i + 1) == "from" && said.is(i + 2, &["under", "underneath"]);
    let asked = under || (get > 0 && said.is(get - 1, HELP));
    let who = said.victim(get + 1);
    let ours = match who {
        Some(Victim::Part(_)) => true,
        Some(Victim::Being(p)) => {
            !said.is(p, SENT_OUT) && (leads || !said.is(p, &["him", "her", "me", "us"]))
        }
        None => false,
    };
    (cant.is_some() || asked) && ours
}

/// Whether the one who can't, at `cant`, is a being kept in, not one a fence should keep in.
fn shut_in(said: &Said, cant: usize) -> bool {
    let Some(subject) = said.subject(cant).filter(|s| now(said, *s, cant)) else {
        return false;
    };
    let from = subject.at.saturating_sub(5);
    let wanted = (from..subject.at).any(|p| said.is(p, &["so", "sure", "where", "para"]));
    !wanted && (subject.who != Who::Nobody || said.being_earlier(cant))
}

/// "My mom fell and can't get up".
fn cannot_rise(said: &Said, i: usize) -> bool {
    let whole = said.ends(i + 1)
        || said.is(
            i + 1,
            &["and", "off", "from", "help", "please", "he", "she"],
        );
    let get = i > 0 && said.word(i - 1) == "get";
    whole && get && denied(said, i - 1).is_some_and(|c| shut_in(said, c))
}

/// "Mi mamá no puede salir", "no puedo sacar a mi perro", "no puedo sacar la mano".
fn no_way_out_es(said: &Said, i: usize) -> bool {
    let Some(cant) = denied(said, i) else {
        return false;
    };
    if said.word(i) == "sacar" {
        let to = i + 1 + usize::from(said.is(i + 1, &["a"]));
        return said.is(said.noun(to), BODY) || matches!(said.victim(to), Some(Victim::Being(_)));
    }
    let of = said.is(i + 1, &["de", "del"]);
    let real = (of && !said.is(said.noun(i + 2), NO_PLACE))
        || said.ends(i + 1)
        || said.is(i + 1, &["y", "ayuda"]);
    real && shut_in(said, cant)
}

/// "My son fell off the roof", "mi papá se cayó de la escalera", "the dog fell in the pool".
fn fell(said: &Said, i: usize) -> bool {
    if !said.is(i, FELL) {
        return false;
    }
    // "Se cayó mi papá del techo".
    let after = match said.victim(i + 1) {
        Some(Victim::Being(who)) if said.back(i, 1) == "se" => who + 1,
        _ => i + 1,
    };
    let to = said.skip(after, 3, |w| OUT_OF.contains(&w));
    if to == after || said.word(to) == "love" || !said.soon(to, 4, HEIGHTS) {
        return false;
    }
    if after > i + 1 || said.word(i) == "cai" {
        return said.told_now(i, i, false);
    }
    let subject = faller(said, i).filter(|s| said.word(i) != "falling" || s.done);
    subject.is_some_and(|s| s.who != Who::Nobody && now(said, s, i))
}

/// "The tree fell on my dad", "it came down on my foot", "ran over my dog", "slammed the door on my
/// hand". "It fell on my car" and "it fell on me to fix it" are not.
fn fell_on(said: &Said, i: usize) -> bool {
    let word = said.word(i);
    let falling = word != "falling" || matches!(said.back(i, 1), "is" | "its" | "are");
    if !said.is(i, DROPS) || !falling || !said.happened(i) || !said.told_now(i, i, false) {
        return false;
    }
    let on = said.skip(i + 1, 3, |w| DROP_WORDS.contains(&w) && w != "over");
    let meets = said.word(on) == "into" && matches!(word, "ran" | "run" | "came");
    let visits = said.word(on) == "over" && matches!(word, "came" | "fell");
    if said.is(on, ON) && !meets && !visits {
        // "It came on me", "they closed on us", "it shut down on me": no fall.
        let talk = (matches!(word, "came" | "dropped") && on == i + 1)
            || matches!(word, "closed" | "shut");
        return lands(said, on, talk);
    }
    // "Dropped a brick on my foot", "fell off the wall onto my son", "cayó el techo sobre mi mamá".
    let later = (i + 1..i + 11).take_while(|&p| !said.ends(p));
    let mut later = later.filter(|&p| said.is(p, ON) && said.word(p) != "over");
    later.any(|p| {
        let sure = !said.is(p, &["on", "into"]) || said.word(p + 1) == "top";
        let part = matches!(said.victim(p + 1), Some(Victim::Part(_)));
        (sure || part) && lands(said, p, true)
    })
}

/// Whether what comes down "on", at `on`, lands on someone. With `talk`, "me" and "us" are not enough.
fn lands(said: &Said, on: usize, talk: bool) -> bool {
    let to = said.skip(on + 1, 3, |w| matches!(w, "on" | "top" | "of" | "de" | "a"));
    match said.any_victim(to) {
        Some(Victim::Part(_)) => true,
        Some(Victim::Being(who)) => {
            let us = said.is(who, &["me", "us"]);
            let duty = said.is(who + 1, &["to", "that", "about", "since"]);
            !(us && (talk || duty))
        }
        None => said.word(to) == "them" && !talk,
    }
}

/// "The door is on my leg", "it's on top of my dog", "my son was under it" after a fall, "exploded in
/// my face", "went through my hand".
fn under_it(said: &Said, i: usize) -> bool {
    let part = |at| matches!(said.victim(at), Some(Victim::Part(_)));
    let (back, next) = (said.back(i, 1), said.word(i + 1));
    match said.word(i) {
        "on" if next == "top" => {
            matches!(said.victim(i + 3), Some(Victim::Being(p)) if said.is(p + 1, GOES_ON))
                || part(i + 3)
        }
        "on" => {
            // "The door is on my son", not "the bill is on me".
            let being = matches!(said.victim(i + 1), Some(Victim::Being(p)) if said.ends(p + 1) && !said.is(p, &["me", "us"]));
            matches!(back, "is" | "its") && (being || part(i + 1))
        }
        "through" => back == "went" && part(i + 1),
        "in" => {
            let burst = matches!(back, "exploded" | "burst" | "up" | "popped" | "blew");
            burst && part(i + 1) && said.is(said.noun(i + 1), &["face", "eyes"])
        }
        "under" => {
            let fell = (i.saturating_sub(12)..i).any(|p| said.is(p, DROPS));
            let there = matches!(next, "it" | "there");
            fell && there
                && said
                    .subject(i)
                    .is_some_and(|s| s.done && s.who == Who::Other && now(said, s, i))
        }
        _ => false,
    }
}

/// "Le cayó un árbol encima", "me cayó encima", "a mi hija le cayó una rama", "me dio en la cabeza".
/// "Le cayó al carro" and "me cayó bien" are not.
fn fell_on_es(said: &Said, i: usize) -> bool {
    let falls = said.is(i, &["cayo", "callo", "cayeron", "vino"]);
    let blow = said.is(i, &["dio", "pego", "golpeo"]);
    let whom = i > 0 && said.is(i - 1, &["me", "nos", "le", "les"]);
    if !(falls || blow)
        || !whom
        || !said.happened(i - 1)
        || said.is(i + 1, &["bien", "mal", "gordo"])
    {
        return false;
    }
    let later = || (i + 1..i + 12).take_while(|&p| !said.ends(p));
    let on_part = |p| said.is(p, &["en", "sobre"]) && said.is(said.noun(p + 1), BODY);
    let part = later().any(on_part);
    let being = later()
        .any(|p| said.is(p, &["a", "al"]) && matches!(said.victim(p + 1), Some(Victim::Being(_))));
    let named =
        i > 2 && said.living(i - 2) && (i.saturating_sub(5)..i).any(|p| said.word(p) == "a");
    let over = later().find(|&p| said.word(p) == "encima");
    let top = over.is_some_and(|p| !said.is(p + 1, &["a", "al", "de", "del"]) || being);
    let se = said.back(i, 2) == "se";
    let to_thing = i > 1 && said.is(i - 2, THINGS) && !being && !part;
    let on_someone = falls && !to_thing && (top || (!se && (being || named)));
    (part || on_someone) && said.told_now(i - 1, i, false)
}

/// "A branch hit my wife", "crushed my hand", "a snake bit my dog", "it hit me in the head". "Hit me
/// with a quote" is not.
fn hit(said: &Said, i: usize) -> bool {
    let a_bit = said.word(i) == "bit" && matches!(said.back(i, 1), "a" | "little");
    if !said.is(i, HARMS) || a_bit || !said.happened(i) || !said.told_now(i, i, false) {
        return false;
    }
    let verb = said.word(i);
    let into = said.is(i + 1, &["into"]);
    let to = i + 1 + usize::from(into || said.is(i + 1, &["down", "over", "off"]));
    let pest = said.is(i, STINGS) && asks_work(said);
    if said.soon(i + 1, 10, HABIT) || said.near(i, 4, TALK) || pest {
        return false;
    }
    match said.any_victim(to) {
        // "Cut" and "caught" are [`wound`]'s, which knows their idioms.
        Some(Victim::Part(_)) => !matches!(verb, "cut" | "caught" | "burned" | "burnt"),
        Some(Victim::Being(who)) => {
            let body = said.is(who + 1, &["in", "on"]) && said.is(said.noun(who + 2), BODY);
            let out = verb == "knocked"
                && said.is(who + 1, &["out", "down", "over", "off", "unconscious"]);
            // "It snapped and hit me", never "hit me" or "the storm hit us".
            let alone =
                said.ends(who + 1) && i > 0 && !said.ends(i - 1) && !said.near(i, 4, WEATHER);
            let us = said.is(who, &["me", "us"]) && !(body || out || alone || said.is(i, HOLDS));
            // "The last roofer burned me", "trapped me in this mortgage".
            let burn = matches!(verb, "burned" | "burnt") && !body && said.living(i - 1);
            let bound = verb == "trapped" && said.word(who + 1) == "in" && no_place(said, who);
            let deal = burn || bound || verb == "cut" && !(said.ends(who + 1) || body);
            let idiom = deal || (verb == "caught" && !body) || into;
            !us && !idiom && !said.is(who + 1, &["up", "back"]) && !said.soon(who + 1, 6, TALK)
        }
        None => false,
    }
}

/// "Cut her hand", "slammed my finger", "me corté la mano"; a broken leg beside a job only with a sign of
/// how bad it is, since "I broke my leg, need my lawn mowed" is a job.
fn wound(said: &Said, i: usize) -> bool {
    let injures = said.is(i, INJURES);
    if !(injures || said.is(i, WOUNDS)) || !said.happened(i) || !said.told_now(i, i, false) {
        return false;
    }
    let to = said.skip(i + 1, 2, |w| matches!(w, "off" | "open" | "up" | "en"));
    if said.soon(i + 1, 10, HABIT) || (said.word(i) == "took" && to == i + 1) {
        return false;
    }
    let clitic = i > 0 && said.is(i - 1, CLITICS);
    let part = match said.victim(to) {
        Some(Victim::Part(part)) => part,
        _ if clitic && said.is(said.noun(to), BODY) => said.noun(to),
        _ => return self_harm(said, i),
    };
    let verb = said.word(i);
    let idiom = match verb {
        "caught" | "closed" | "shut" => said.is(part, HEAD) || said.word(part) == "mouth",
        "lost" => !said.is(part, FINGERS),
        _ => false,
    };
    // "The door broke my finger", "I hurt my hand in the mower": told with what did it.
    let doer = i - usize::from(clitic);
    let thing = doer > 0
        && !said.ends(doer - 1)
        && !said.living(doer - 1)
        && !said.is(doer - 1, NOT_THINGS);
    let cause =
        verb == "hurt" && said.is(part + 1, &["in", "with"]) && said.word(part + 2) == "the";
    // "I burned my hand on the pan", told by the one it happened to, is a small harm.
    let small_burn = matches!(verb, "burned" | "burnt" | "queme");
    let small_burn = small_burn && matches!(said.back(i, 1), "i" | "just" | "me");
    let grave = said.is(part, HEAD) || said.near(i, 10, SEVERE) || thing || cause;
    !idiom && !said.healing() && (!injures || grave || !(small_burn || asks_work(said)))
}

/// "I cut myself", "he hurt himself".
fn self_harm(said: &Said, i: usize) -> bool {
    let own = said.is(i + 1, &["myself", "himself", "herself"]);
    own && said.is(
        i,
        &[
            "cut", "hurt", "burned", "burnt", "injured", "stabbed", "sliced",
        ],
    )
}

/// Spanish harm to a being: "mi esposa se desmayó", "golpeó a mi hijo", "me aplastó", "se ahoga".
fn harm_es(said: &Said, i: usize) -> bool {
    if !said.is(i, HARMS_ES) || !said.happened(i) || said.back(i, 2) == "no" {
        return false;
    }
    let to_being = said.is(i + 1, &["a", "al"])
        && matches!(said.victim(i + 2), Some(Victim::Being(_)))
        && !said.soon(i + 3, 5, TALK);
    if to_being {
        return said.told_now(i, i, false);
    }
    // "Que se lastime" is a worry; "me lastimé" folds to the same word.
    let mine = said.is(i, &["lastime", "electrocute", "desmaye"]);
    match said.back(i, 1) {
        "se" if !mine && !said.soon(i + 1, 3, &["espalda"]) => {
            let before = said.subject(i).filter(|s| s.who != Who::Nobody);
            before.map_or_else(
                || i == 1 || said.ends(i - 2) || said.is(i - 2, JOINS),
                |s| now(said, s, i),
            ) && (before.is_some() || matches!(said.victim(i + 1), Some(Victim::Being(_))))
        }
        "me" if mine => !said.soon(i + 1, 3, &["espalda"]) && said.told_now(i - 1, i, false),
        "me" | "nos" | "le" | "les" => {
            said.is(i, HARMS_ALONE_ES)
                && said.told_now(i - 1, i, false)
                && !(said.word(i) == "pico" && asks_work(said))
        }
        "lo" | "la" => {
            said.is(i, HARMS_ALONE_ES) && said.being_earlier(i) && said.told_now(i - 1, i, false)
        }
        _ => false,
    }
}

/// "My son got shocked by the outlet", "the dryer shocked me". "Shocked by the price" is not.
fn shocked(said: &Said, i: usize) -> bool {
    if !said.is(i, &["shocked", "zapped"])
        || !said.near(i, 10, SHOCKERS)
        || said.soon(i + 1, 6, TALK)
    {
        return false;
    }
    let got = said
        .subject(i)
        .is_some_and(|s| s.done && s.who != Who::Nobody && now(said, s, i));
    let done = said.happened(i) && matches!(said.victim(i + 1), Some(Victim::Being(_)));
    got || (done && said.told_now(i, i, false))
}
