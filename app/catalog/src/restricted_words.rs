//! The carrier-restricted content list (CARD-010, AI-021; D-485, D-492, D-813).
//!
//! The CTIA SHAFT categories (sex, hate, alcohol, firearms, tobacco) plus cannabis and other
//! drugs, in English and Spanish. `quotes` (T185) removes every phrase on it from a description
//! before it goes on a job card (CARD-010), and `ai` refuses any AI-written text holding one
//! (AI-021). Matching is on whole words, case-insensitive, so "Essex" or "gunk" never match, and
//! a hit names the list entry, never the text around it (D-485). Words that are also everyday
//! trade words ("weed" in a yard, "joint" in a pipe, "nail gun", "pistola de calor", a "wine"
//! fridge, "crack" in a wall) are left off on purpose (D-813).

/// Every phrase on the list, lower-case, one or more whole words (CARD-010).
pub const RESTRICTED_WORDS: &[&str] = &[
    // Sex.
    "sex",
    "sexual",
    "sexy",
    "porn",
    "porno",
    "pornography",
    "nude",
    "nudes",
    "escort",
    "escorts",
    "sexo",
    "desnudo",
    "desnuda",
    // Hate.
    "nazi",
    "nazis",
    "neo nazi",
    "white power",
    "kkk",
    // Alcohol.
    "alcohol",
    "beer",
    "beers",
    "liquor",
    "vodka",
    "whiskey",
    "tequila",
    "cerveza",
    "licor",
    // Firearms.
    "firearm",
    "firearms",
    "handgun",
    "handguns",
    "rifle",
    "rifles",
    "shotgun",
    "ammo",
    "ammunition",
    "arma de fuego",
    "armas de fuego",
    "escopeta",
    "municiones",
    // Tobacco.
    "tobacco",
    "cigarette",
    "cigarettes",
    "cigar",
    "cigars",
    "vape",
    "vapes",
    "vaping",
    "nicotine",
    "tabaco",
    "cigarro",
    "cigarrillo",
    "cigarrillos",
    // Cannabis and other drugs.
    "cannabis",
    "marijuana",
    "marihuana",
    "mota",
    "cbd",
    "thc",
    "kratom",
    "cocaine",
    "cocaína",
    "heroin",
    "heroína",
    "meth",
    "methamphetamine",
    "fentanyl",
    "fentanilo",
    "opioid",
    "opioids",
];

/// Whether the words on either side of `gap` can belong to one phrase: "white power" and
/// "white-power", never "white. Power" or "white, power", where a sentence or clause ends
/// (CARD-010, AI-021, D-7641, L-2954).
#[must_use]
pub fn same_phrase(gap: &str) -> bool {
    let ends = |c: char| ".,;:!?\u{a1}\u{bf}\u{2026}()[]\"\u{201c}\u{201d}\u{ab}\u{bb}".contains(c);
    !(gap.contains(ends) && gap.contains(char::is_whitespace))
}

/// The first list entry `text` holds as whole words of one phrase ([`same_phrase`]), or none
/// (CARD-010, AI-021).
#[must_use]
pub fn restricted_match(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    let mut words: Vec<&str> = Vec::new();
    // What stands between each word and the next.
    let mut gaps: Vec<String> = Vec::new();
    let mark = |c: char| !c.is_alphanumeric();
    for piece in lower.split_inclusive(mark) {
        let word = piece.trim_end_matches(mark);
        if !word.is_empty() {
            words.push(word);
            gaps.push(String::new());
        }
        if let Some(gap) = gaps.last_mut() {
            gap.push_str(&piece[word.len()..]);
        }
    }
    RESTRICTED_WORDS.iter().copied().find(|entry| {
        let phrase: Vec<&str> = entry.split(' ').collect();
        words.windows(phrase.len()).enumerate().any(|(i, window)| {
            let inner = &gaps[i..i + phrase.len() - 1];
            window == phrase.as_slice() && inner.iter().all(|gap| same_phrase(gap))
        })
    })
}
