//! Someone the garage door keeps in: another person or a pet stuck in the garage behind a door that
//! will not open, and a hand that will not come out of the door (INT-002, D-7643).

use super::reader::Said;
use super::words::{
    BEFORE_DOOR, BODY, CANT, DETERMINERS, FINGERS, INSIDE, IS_DONE, JAMMED, LINKS, LOCKED, OPENS,
    OWNERS, ROOMS, SHE, SUBJECTS_ARE, THINGS, WORKS,
};
use super::{Subject, subject};

/// The end of a clause.
fn stops(word: &str) -> bool {
    matches!(word, "" | "|")
}

/// "My son is stuck in the garage", "she's locked inside". Never "I", "we" or "they": a caller waiting
/// for a repair says "I'm stuck in the garage", and "they" may be cars.
pub(super) fn locked_in(said: &Said, i: usize) -> bool {
    let Some((who, start, name, implied)) = other_being(said, i) else {
        return false;
    };
    let link = |w: &str| LINKS.contains(&w) || IS_DONE.contains(&w);
    let from = start + usize::from(who == Subject::Named && name);
    let at = said.skip(from, 5, link);
    let done = implied || (from..at).any(|p| said.is(p, IS_DONE));
    done && said.is(at, LOCKED) && in_garage(said, at + 1)
}

/// The being at `i`, the place after it, whether a name follows, and whether its "is" is inside the word
/// ("she's", "my son's stuck").
fn other_being(said: &Said, i: usize) -> Option<(Subject, usize, bool, bool)> {
    let (who, start, _) = subject(said, i)?;
    let she = said.is(i, SHE);
    if !(who == Subject::Named || she) || said.denied(i) {
        return None;
    }
    let last = start - 1;
    let name = !said.may_own(last)
        && super::names_someone(said, start, |w| LINKS.contains(&w) || IS_DONE.contains(&w));
    let implied = if she {
        said.is(i, SUBJECTS_ARE)
    } else {
        said.may_own(last) && said.is(start, LOCKED)
    };
    Some((who, start, name, implied))
}

/// "In the garage", "en la cochera", or a bare "inside" or "locked in"; not "inside the car".
fn in_garage(said: &Said, place: usize) -> bool {
    let to = said.skip(place + 1, 4, |w| BEFORE_DOOR.contains(&w));
    let next = said.word(place + 1);
    let bare = match said.word(place) {
        "in" => stops(next) || next == "there",
        "inside" | "adentro" | "dentro" => said.ends_at(place + 1) && !said.is(to, THINGS),
        _ => false,
    };
    said.is(place, INSIDE) && (bare || said.is(to, ROOMS))
}

/// Whether the message says the door won't open: "won't open", "can't open the door", "no abre", "the door
/// is jammed", "the spring broke", "the door is not working". A door "stuck open" keeps no one in.
pub(super) fn door_shut(said: &Said) -> bool {
    (0..said.0.len()).any(|i| {
        let opens = (i + 1..i + 6)
            .take_while(|&p| !stops(said.word(p)))
            .any(|p| said.is(p, OPENS));
        (said.is(i, CANT) && opens) || door_fails(said, i)
    })
}

/// "The door is jammed", "the spring broke", "la puerta no funciona", with the door's name at `i`.
fn door_fails(said: &Said, i: usize) -> bool {
    let Some((end, true)) = said.door_name(i) else {
        return false;
    };
    let small = |w: &str| LINKS.contains(&w) || IS_DONE.contains(&w) || CANT.contains(&w);
    let at = said.skip(end, 5, small);
    if (end..at).any(|p| said.is(p, CANT)) {
        return said.is(at, WORKS);
    }
    said.is(at, JAMMED) && !said.is(at + 1, &["open", "abierta"])
}

/// "Can't get his arm out of the garage door", "no puedo sacar la mano de la puerta".
pub(super) fn cannot_free(said: &Said, i: usize) -> bool {
    if !said.is(i, BODY) || said.is(i + 1, THINGS) {
        return false;
    }
    if stays_in(said, i) {
        return true;
    }
    let near = (0..i).rev().take(7).take_while(|&p| said.word(p) != "|");
    let mut near = near.skip_while(|&p| !said.is(p, CANT) && !said.is(p, &["help", "ayuda"]));
    let Some(cant) = near.next() else {
        return false;
    };
    let spanish = (cant..i).any(|p| said.is(p, &["sacar", "saco", "sacarme", "sacarle"]));
    let out = if spanish {
        i
    } else {
        said.skip(i + 1, 2, |w| matches!(w, "back" | "out")) - 1
    };
    let mine = spanish || (out > i && (said.owned(i) || said.is(i, FINGERS)));
    mine && (stops(said.word(out + 1)) || from_door(said, out + 1))
}

/// "My hand won't come out of the garage door", "mi mano no sale de la puerta".
fn stays_in(said: &Said, i: usize) -> bool {
    let small = |w: &str| LINKS.contains(&w) || CANT.contains(&w);
    let at = said.skip(i + 1, 4, small);
    let spanish = said.is(at, &["sale", "salen", "salir"]);
    let comes = said.is(at, &["come", "get"]) && said.is(at + 1, &["out"]);
    let out = at + 1 + usize::from(comes);
    (i + 1..at).any(|p| said.is(p, CANT))
        && (spanish || comes)
        && (said.owned(i) || said.is(i, FINGERS))
        && (stops(said.word(out)) || from_door(said, out))
}

/// "Of the garage door", "from under it", "del portón de la cochera".
fn from_door(said: &Said, of: usize) -> bool {
    let small = |w: &str| {
        DETERMINERS.contains(&w) || OWNERS.contains(&w) || matches!(w, "under" | "debajo" | "de")
    };
    let to = said.skip(of + 1, 4, small);
    said.is(of, &["of", "from", "de", "del"])
        && (said.door_name(to).is_some() || said.is(to, &["it"]))
}
