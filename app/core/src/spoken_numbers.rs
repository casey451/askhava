//! The number words a phone number can be spelled in, English and Spanish, for every text screen.
//! Requirements: BIZ-022, CARD-008, PICK-007. Decisions: D-7426, D-7653.
//!
//! `ai`'s output checks and `businesses`' About us screen each kept a list of single digits, so
//! "fifty-five, fifty-five, twelve" or "cincuenta y cinco, doce" passed (Hermes L-2582). Words are
//! given folded ([`crate::text_fold::fold`]): no accents, lower case.

/// Words for one digit.
const UNITS: &[&str] = &[
    "zero", "oh", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "cero",
    "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve",
];
/// Words for two digits, but "once" ([`ELEVEN`]) and the Spanish tens ([`SPANISH_TENS`]).
const TWO_DIGITS: &[&str] = &[
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciseis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veintiuno",
    "veintiun",
    "veintiuna",
    "veintidos",
    "veintitres",
    "veinticuatro",
    "veinticinco",
    "veintiseis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
/// The tens that take "y" and a unit: "treinta y cinco" is one number of two digits, and so are
/// the older spellings "diez y seis" and "veinte y dos".
const SPANISH_TENS: &[&str] = &[
    "diez",
    "veinte",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
/// The units after "y".
const SPANISH_UNITS: &[&str] = &[
    "un", "una", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve",
];
/// Spanish for eleven, and an everyday English word: a number only beside another number word.
const ELEVEN: &str = "once";

fn plain(word: &str) -> Option<usize> {
    if UNITS.contains(&word) {
        Some(1)
    } else {
        (TWO_DIGITS.contains(&word) || SPANISH_TENS.contains(&word)).then_some(2)
    }
}

/// How many digits word `i` of `words` spells: 1 for "five", 2 for "fifty", "doce" or "treinta",
/// and `Some(0)` for the "y" and the unit of "treinta y cinco", whose ten already gave both.
/// `None` for a word that is no number (CARD-008, PICK-007, D-7653).
#[must_use]
pub fn spoken_digits(words: &[&str], i: usize) -> Option<usize> {
    let at = |n: Option<usize>| n.and_then(|n| words.get(n)).copied().unwrap_or_default();
    let (one, two) = (at(i.checked_sub(1)), at(i.checked_sub(2)));
    let (word, next) = (at(Some(i)), at(Some(i + 1)));
    let ten = |w: &str| SPANISH_TENS.contains(&w);
    let unit = |w: &str| SPANISH_UNITS.contains(&w);
    if (word == "y" && ten(one) && unit(next)) || (unit(word) && one == "y" && ten(two)) {
        Some(0)
    } else if word == ELEVEN {
        (plain(one).is_some() || plain(next).is_some()).then_some(2)
    } else {
        plain(word)
    }
}

/// The words of `folded`, cut at every mark and between a letter and a digit, each with whether it
/// touches the word before it: "5five 01" is "5", "five" (touching) and "01" (CARD-008, D-7653).
/// `char::is_numeric` is a digit in any script.
#[must_use]
pub fn number_tokens(folded: &str) -> Vec<(&str, bool)> {
    let mut tokens = Vec::new();
    for piece in folded.split(|c: char| !c.is_alphanumeric()) {
        let (mut from, mut digit) = (0, None);
        for (at, c) in piece.char_indices() {
            let now = c.is_numeric();
            if digit.replace(now).is_some_and(|before| before != now) {
                tokens.push((&piece[from..at], from > 0));
                from = at;
            }
        }
        if !piece.is_empty() {
            tokens.push((&piece[from..], from > 0));
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::{SPANISH_TENS, SPANISH_UNITS, TWO_DIGITS, UNITS, number_tokens, spoken_digits};

    fn read(text: &str) -> Vec<Option<usize>> {
        let words: Vec<&str> = text.split(' ').collect();
        (0..words.len()).map(|i| spoken_digits(&words, i)).collect()
    }

    /// L-2582, D-7653: tens and teens spell two digits, "treinta y cinco" is one number, and "y",
    /// "un" and "once" are no number on their own.
    #[test]
    fn number_words_give_their_digits() {
        assert_eq!(read("nine fifty doce"), [Some(1), Some(2), Some(2)]);
        assert_eq!(
            read("cincuenta y cinco doce"),
            [Some(2), Some(0), Some(0), Some(2)]
        );
        assert_eq!(read("diez y seis"), [Some(2), Some(0), Some(0)]);
        assert_eq!(read("veinte y treinta"), [Some(2), None, Some(2)]);
        assert_eq!(read("once cuatro"), [Some(2), Some(1)]);
        assert_eq!(read("only once"), [None, None]);
        assert_eq!(read("un dia y una noche"), [None; 5]);
        assert_eq!(read("dos y tres"), [Some(1), None, Some(1)]);
        assert_eq!(spoken_digits(&[], 0), None);
    }

    /// L-2592, D-7653: a letter beside a digit starts a new word, any mark ends one.
    #[test]
    fn tokens_part_letters_and_digits() {
        assert_eq!(
            number_tokens("5five-01, x\u{0669}"),
            [
                ("5", false),
                ("five", true),
                ("01", false),
                ("x", false),
                ("\u{0669}", true)
            ]
        );
        assert_eq!(number_tokens(" - "), []);
    }

    /// D-7425: every listed word is kept folded, so none is one a folded text can never match.
    #[test]
    fn every_number_word_is_folded() {
        for word in [UNITS, TWO_DIGITS, SPANISH_TENS, SPANISH_UNITS].concat() {
            assert_eq!(crate::text_fold::fold(word), word);
        }
    }
}
