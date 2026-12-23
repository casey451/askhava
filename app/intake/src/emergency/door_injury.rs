//! A person or pet hurt or trapped by a garage door, the 911 list's sixth entry (INT-002, D-7643).
//!
//! It needs three things in one message: a garage door, a living being, and harm said of that
//! being ("fell on my leg", "my dog is trapped", "me aplastó la mano"). A door that fell on a car, a
//! hit by a car, a broken spring and "nobody was hurt" are repairs, not this.

use super::Folded;

/// The room a garage door belongs to, English and Spanish.
pub(super) const DOOR_ROOMS: &[&str] = &["garage", "garaje", "cochera"];
/// The door itself, or the part that moves it.
pub(super) const DOOR_WORDS: &[&str] = &[
    "door", "doors", "puerta", "puertas", "porton", "opener", "spring", "resorte",
];
/// People, pets and the parts of a body, English and Spanish, as whole words.
pub(super) const LIVING: &[&str] = &[
    "me", "im", "i", "him", "someone", "somebody", "person", "kid", "kids", "child", "children",
    "baby", "toddler", "son", "daughter", "boy", "girl", "husband", "wife", "mom", "mother", "dad",
    "father", "brother", "sister", "grandma", "grandpa", "grandson", "friend", "neighbor", "man",
    "woman", "dog", "cat", "puppy", "kitten", "pet", "leg", "legs", "arm", "arms", "hand", "hands",
    "finger", "fingers", "foot", "feet", "toe", "toes", "head", "neck", "shoulder", "knee",
    "ankle", "alguien", "persona", "hijo", "hija", "nino", "nina", "bebe", "esposo", "esposa",
    "mama", "papa", "hermano", "hermana", "abuelo", "abuela", "amigo", "amiga", "vecino", "vecina",
    "perro", "perra", "gato", "gata", "mascota", "pierna", "piernas", "brazo", "mano", "manos",
    "dedo", "dedos", "pie", "pies", "cabeza", "espalda", "cuello", "hombro", "rodilla",
];
/// Harm said of a living being just before it: "my dog is trapped", "mi hijo quedó atrapado".
pub(super) const HARMED: &[&str] = &[
    "trapped",
    "pinned",
    "crushed",
    "hurt",
    "injured",
    "bleeding",
    "smashed",
    "unconscious",
    "atrapado",
    "atrapada",
    "atrapados",
    "aplastado",
    "aplastada",
    "herido",
    "herida",
    "lastimado",
    "lastimada",
    "prensado",
    "prensada",
    "sangrando",
];
/// Words that may stand between the being and the harm.
pub(super) const HARM_LINKS: &[&str] = &[
    "is", "are", "am", "was", "got", "gets", "has", "have", "been", "s", "still", "just", "badly",
    "really", "esta", "estan", "estoy", "quedo", "se", "muy", "sigue",
];
/// Harm done to what follows: "fell on my leg", "crushed my hand", "landed on the dog".
pub(super) const HARMS: &[&str] = &[
    "fell on",
    "fell onto",
    "fell down on",
    "came down on",
    "dropped on",
    "landed on",
    "closed on",
    "shut on",
    "slammed on",
    "hit",
    "trapped",
    "pinned",
    "crushed",
    "hurt",
    "injured",
    "smashed",
    "aplasto",
    "atrapo",
    "cayo encima a",
    "cayo encima de",
    "cayo a",
    "cayo en",
    "golpeo",
    "lastimo",
    "pego a",
    "pego en",
    "machuco",
];
/// Words that may stand between the harm and the being.
pub(super) const HARM_FILLERS: &[&str] = &[
    "the", "a", "my", "our", "his", "her", "their", "little", "old", "left", "right", "la", "el",
    "mi", "su", "un", "una",
];
/// Being caught under the door: "my cat is stuck under the garage door".
pub(super) const UNDER: &[&str] = &[
    "stuck under",
    "stuck underneath",
    "stuck beneath",
    "caught under",
    "caught in",
    "debajo de",
];
/// Spanish harm to the speaker ("me cayó encima"); "se me cayó" only says the door fell.
pub(super) const HARM_ME: &[&str] = &[
    "me cayo",
    "me aplasto",
    "me golpeo",
    "me lastimo",
    "me atrapo",
    "me machuco",
    "me pego",
];

/// INT-002, D-7643: whether the folded message names a person or pet hurt or trapped by a
/// garage door.
pub(super) fn door_injury(text: &Folded) -> bool {
    if !(text.any_word(DOOR_ROOMS) && text.any_word(DOOR_WORDS)) {
        return false;
    }
    let words: Vec<&str> = text.words().collect();
    harmed(&words) || harms(&words) || under(&words) || harm_to_me(&words)
}

/// A being, at most two linking words, then its harm; a "no" before the being clears it.
fn harmed(words: &[&str]) -> bool {
    (0..words.len()).any(|i| {
        let links = skip(words, i + 1, HARM_LINKS, 2);
        living(words, i) && words.get(links).is_some_and(|w| HARMED.contains(w))
    })
}

/// A harm, at most three small words, then a being: "fell on my little brother". "A car hit it, I
/// need a new one" and "hit me up" name no one hurt.
fn harms(words: &[&str]) -> bool {
    HARMS.iter().any(|harm| {
        starts(words, harm).any(|after| {
            let at = skip(words, after, HARM_FILLERS, 3);
            let next = words.get(at + 1).copied().unwrap_or_default();
            let new_sentence = matches!(words.get(at), Some(&("i" | "im")));
            living(words, at) && !new_sentence && next != "up"
        })
    })
}

/// A being in the four words before "stuck under", "caught in" or "debajo de".
fn under(words: &[&str]) -> bool {
    UNDER.iter().any(|place| {
        let length = place.split(' ').count();
        starts(words, place).any(|after| {
            let start = after - length;
            (start.saturating_sub(4)..start).any(|i| living(words, i))
        })
    })
}

/// Spanish harm to the speaker, not the "se me" of a thing that fell.
fn harm_to_me(words: &[&str]) -> bool {
    HARM_ME.iter().any(|harm| {
        starts(words, harm).any(|after| {
            let start = after - 2;
            start == 0 || !matches!(words[start - 1], "se" | "no")
        })
    })
}

/// Whether the word at `i` is a living being and no "no" stands before it.
fn living(words: &[&str], i: usize) -> bool {
    let denied = i > 0 && matches!(words[i - 1], "no" | "ningun" | "ninguna");
    words.get(i).is_some_and(|w| LIVING.contains(w)) && !denied
}

/// The first index from `at` that is past at most `most` words of `list`.
fn skip(words: &[&str], at: usize, list: &[&str], most: usize) -> usize {
    let rest = words.get(at..).unwrap_or_default();
    at + rest
        .iter()
        .take(most)
        .take_while(|w| list.contains(w))
        .count()
}

/// The index after each place `phrase` stands as whole words.
fn starts<'a>(words: &'a [&'a str], phrase: &'a str) -> impl Iterator<Item = usize> + 'a {
    let phrase: Vec<&str> = phrase.split(' ').collect();
    (0..words.len())
        .filter_map(move |i| words[i..].starts_with(&phrase).then_some(i + phrase.len()))
}
