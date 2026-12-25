//! The "About us" line and the public business name screen (BIZ-022, PICK-007, PICK-041,
//! WORD-003; D-190, D-288, D-336, D-491).
//!
//! `businesses` cannot call `quotes`, so the PICK-007 contact rule and the channel rule are
//! applied here: no phone number (seven or more digits, however split; three number words in a
//! row, or seven digits and number words mixed), no link or email, whole, split or spelled out
//! (`contact_shapes`, D-7653), no "call me" or "call us" contact wording, no
//! direction to another channel ("find us on", "follow us", search, Google, Facebook, Yelp), none of the WORD-003 claims, no carrier-restricted phrase (CARD-010) and, on a
//! no-license card, no license claim in English or Spanish ("licensed", "con licencia", a license
//! number). Word lists match whole words, so "Asbestos" is not "best" (D-1703). A refused line
//! goes back with its reason.
//!
//! Every check reads the line as a homeowner sees it: through `core`'s one normalization
//! (`fold_text`: NFKC, invisible characters dropped, every script's digits and every dash in ASCII,
//! accents dropped, lower-cased), so "９２８", "lla\u{301}mame" and "acme.\u{200B}com" read as
//! their plain forms; a bidi control, which draws the line in another order than any check reads
//! it, is refused as a hidden contact detail (D-7425, D-7426).

use laftly_catalog::api::restricted_match;
use laftly_core::api::{
    brand, fold_text, is_bidi_control, number_tokens, spoken_digits, unify_text, visible_text,
};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::contact_shapes::{domain, national, split_phone, zeros};
use crate::models;
use crate::signup::SignupError;

/// The longest About us line (BIZ-022).
pub const ABOUT_US_MAX: usize = 140;

/// Contact wording, folded: "e-mail me" reads "e mail me", "llámame" reads "llamame" (D-7425). A
/// business writes "us" as often as "me" (L-2678), so each verb has both, English and Spanish.
pub(crate) const CONTACT: &[&str] = &[
    "call me",
    "call us",
    "text me",
    "text us",
    "email me",
    "email us",
    "e mail me",
    "e mail us",
    "mail me",
    "mail us",
    "message me",
    "message us",
    "dm me",
    "dm us",
    "contact me",
    "contact us",
    "reach me",
    "reach us",
    "reach out to me",
    "reach out to us",
    "ring me",
    "ring us",
    "phone me",
    "phone us",
    "write to us",
    "give me a call",
    "give us a call",
    "give me a ring",
    "give us a ring",
    "give me a text",
    "give us a text",
    "send me a text",
    "send us a text",
    "call or text",
    "text or call",
    "my number",
    "our number",
    "my cell",
    "our cell number",
    "whatsapp",
    "llamame",
    "llameme",
    "llamanos",
    "llamenos",
    "escribeme",
    "escribame",
    "escribenos",
    "escribanos",
    "mandame",
    "mandeme",
    "mandanos",
    "mandenos",
    "texteame",
    "texteanos",
    "contactame",
    "contacteme",
    "contactanos",
    "contactenos",
    "marcame",
    "marcanos",
    "marquenos",
    "comunicate con nosotros",
    "comuniquese con nosotros",
    "mi numero",
    "nuestro numero",
    "mi celular",
    "nuestro celular",
];
/// The [`CONTACT`] phrases a [`FIGURES_OF_SPEECH`] word may turn into a figure of speech.
const FIGURE_PHRASES: &[&str] = &["call me", "call us", "llamame", "llamanos"];
/// What makes one a figure of speech right after it: "call us old-fashioned", "llámanos
/// anticuados" (L-2678). Anything else, "old homes" or a new sentence, leaves it contact wording.
const FIGURES_OF_SPEECH: &[&str] = &[
    "old fashioned",
    "old school",
    "crazy",
    "picky",
    "fussy",
    "perfectionists",
    "anticuado",
    "anticuada",
    "anticuados",
    "locos",
    "exigentes",
    "perfeccionistas",
];
/// "Our number one rule" is a ranking, which [`CLAIMS`] refuses with its own reason.
const RANKED: &[&str] = &["our number", "nuestro numero"];
pub(crate) const CHANNELS: &[&str] = &[
    "find us on",
    "search",
    "google",
    "facebook",
    "yelp",
    "follow us",
    "siguenos",
    "siganos",
];
/// Link words matched as whole words; `@`, `(at)` and `.com` are also caught anywhere in the text.
const LINK_WORDS: &[&str] = &["http", "https", "www"];
pub(crate) const CLAIMS: &[&str] = &[
    "vetted",
    "background checked",
    "best",
    "top",
    "number one",
    "number 1",
    "no 1",
    "numero uno",
    "numero 1",
    "mejor",
    "mejores",
    "verificado",
    "verificada",
    "verificados",
    "verificadas",
];
/// Names of materials and work places that hold "top" and rank nothing (Hermes L-2681); a claim
/// beside one is still a claim.
const TOP_TERMS: &[&str] = &[
    "top coat",
    "top coats",
    "top soil",
    "counter top",
    "stove top",
    "roof top",
];
/// English number words; every other word [`spoken_digits`] reads is Spanish, and between two of
/// those "o" is "or" ("uno o dos pisos").
const ENGLISH_NUMBERS: &[&str] = &[
    "zero",
    "oh",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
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
];
/// Spoken digits beside [`spoken_digits`]' words (D-1025's list in `quotes::gate`, copied since
/// `businesses` cannot call it).
pub(crate) const NUMBER_WORDS: &[&str] = &["o", "hundred", "thousand", "double", "triple"];
/// LIC-019: a license claim a no-license card may not make, English (either spelling) and
/// Spanish, folded (D-7426).
pub(crate) const LICENSED: &[&str] = &[
    "licensed",
    "licenced",
    "con licencia",
    "licenciado",
    "licenciada",
    "licenciados",
    "licenciadas",
];
/// Words that name a license when a number follows ("License #12345", "Licencia 12345").
const LICENSE_WORDS: &[&str] = &["license", "licence", "licencia", "lic"];
/// Words after a [`LICENSE_WORDS`] word that also name its number ("license number").
const NUMBER_NAMES: &[&str] = &["number", "num", "numero"];

/// Why a line went back to the business (BIZ-022); [`AboutUsRefusal::reason`] is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutUsRefusal {
    /// Empty or over 140 characters.
    Length,
    /// A phone number, link, email or contact wording.
    Contact,
    /// A direction to another channel.
    Channel,
    /// A WORD-003 claim or a carrier-restricted phrase.
    Claim,
    /// "Licensed", "con licencia" or a license number on a no-license card.
    Licensed,
}

impl AboutUsRefusal {
    /// The reason shown beside the returned line; the contact and channel reasons name the brand's
    /// display name (WORD-001, D-1932).
    #[must_use]
    pub fn reason(self) -> String {
        let name = brand().display_name();
        match self {
            Self::Length => {
                "Write a short line about your business, up to 140 characters.".to_owned()
            }
            Self::Contact => format!(
                "Leave out phone numbers, emails, links and \"call me\". Homeowners reach you through {name}."
            ),
            Self::Channel => format!(
                "Leave out other ways to find you, like Google, Facebook, Yelp or \"search for us\". Homeowners reach you through {name}."
            ),
            Self::Claim => {
                "Leave out rankings and praise, like \"#1\" or \"top\". Say what you do instead."
                    .to_owned()
            }
            Self::Licensed => {
                "Your card shows no state license, so leave out \"licensed\".".to_owned()
            }
        }
    }
}

/// The longest run of digits, across the marks a phone number is written with. A year ending a
/// sentence ends the run: "Since 1998. 500 homes served" holds no phone number (Hermes L-2680).
fn digits_in_a_row(text: &str) -> usize {
    let mut best = 0;
    let mut run = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let year = run.len() == 4 && (run.starts_with("19") || run.starts_with("20"));
        if c.is_ascii_digit() {
            run.push(c);
            best = best.max(run.len());
        } else if !matches!(c, ' ' | '-' | '.' | '(' | ')')
            || (c == '.' && year && chars.peek() == Some(&' '))
        {
            run.clear();
        }
    }
    best
}

/// The text's lower-case words, split at every character that is not a letter or digit.
fn words(lower: &str) -> Vec<&str> {
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether `words` holds any phrase of `list` as whole words, like `catalog::restricted_match`
/// ("Asbestos" is not "best", "research" is not "search").
fn has_phrase(words: &[&str], list: &[&str]) -> bool {
    list.iter().any(|entry| {
        let phrase: Vec<&str> = entry.split(' ').collect();
        words.windows(phrase.len()).any(|w| w == phrase.as_slice())
    })
}

/// PICK-007, CARD-008: three number words in a row, or seven or more digits and number words
/// mixed ("nine two eight", "928 five five five 0142"), as `quotes::gate::number_run` reads them.
/// Words are cut at any punctuation and between a letter and a digit, so "nine,two,eight" and
/// "9two8" are three words (D-7426, D-7653).
fn spoken_number(lower: &str) -> bool {
    let (mut said, mut digits) = (0, 0);
    let words: Vec<&str> = number_tokens(lower).iter().map(|t| t.0).collect();
    for i in 0..words.len() {
        if spanish_or(&words, i) {
            (said, digits) = (0, 0);
        } else if let Some(n) = number_word(&words, i) {
            said += n;
        } else if words[i].chars().all(|c| c.is_ascii_digit()) {
            digits += words[i].len();
        } else {
            (said, digits) = (0, 0);
        }
        if said >= 3 || (said >= 1 && said + digits >= 7) {
            return true;
        }
    }
    false
}

/// What word `i` adds to a run of number words: one, or nothing for the "y" and the unit of
/// "treinta y cinco", one number with its ten (L-2582); `None` for any other word.
fn number_word(words: &[&str], i: usize) -> Option<usize> {
    spoken_digits(words, i)
        .map(|digits| digits.min(1))
        .or_else(|| NUMBER_WORDS.contains(&words[i]).then_some(1))
}

/// Whether word `i` is the Spanish "or" of a range that ends there ("uno o dos pisos"), not a spoken
/// zero: a Spanish number on each side and none after the second (Hermes L-2673).
fn spanish_or(words: &[&str], i: usize) -> bool {
    let spanish =
        |at: usize| spoken_digits(words, at).is_some() && !ENGLISH_NUMBERS.contains(&words[at]);
    let counts = |at: usize| {
        words[at].starts_with(|c: char| c.is_ascii_digit())
            || (number_word(words, at).is_some() && words[at] != "y")
    };
    words[i] == "o"
        && i > 0
        && i + 1 < words.len()
        && spanish(i - 1)
        && spanish(i + 1)
        && (i + 2 >= words.len() || !counts(i + 2))
}

/// WORD-003: whether `words` hold a claim once the [`TOP_TERMS`] are left out.
fn claims(words: &[&str]) -> bool {
    let mut left = words.to_vec();
    for term in TOP_TERMS {
        let term: Vec<&str> = term.split(' ').collect();
        for at in 0..left.len() {
            if left[at..].starts_with(&term) {
                left[at..at + term.len()].fill("");
            }
        }
    }
    has_phrase(&left, CLAIMS)
}

/// A link or email: `@`, `.com`, a link word, or a domain, whole, split or spelled out
/// ([`domain`], L-2685).
fn link(shown: &str, lower: &str, words: &[&str]) -> bool {
    (["@", ".com", "(at)", "[at]"].iter()).any(|sign| lower.contains(sign))
        || has_phrase(words, LINK_WORDS)
        || domain(shown, words)
}

/// PICK-007, L-2678: a [`CONTACT`] phrase in `lower`, unless a [`FIGURES_OF_SPEECH`] entry follows
/// with only a space between.
fn contact_wording(lower: &str, words: &[&str]) -> bool {
    CONTACT.iter().any(|entry| {
        let phrase: Vec<&str> = entry.split(' ').collect();
        let figure = FIGURE_PHRASES.contains(entry);
        words.windows(phrase.len()).enumerate().any(|(at, w)| {
            let next = at + phrase.len();
            let ranked = RANKED.contains(entry)
                && words.get(next).is_some_and(|n| ["one", "uno"].contains(n));
            w == phrase.as_slice() && !ranked && !(figure && figurative(lower, words, next))
        })
    })
}

/// Whether the words from `at` are a [`FIGURES_OF_SPEECH`] entry after nothing but white space.
/// The words are slices of `lower`, so the text between two of them is read in place.
fn figurative(lower: &str, words: &[&str], at: usize) -> bool {
    let place = |n: usize| words[n].as_ptr() as usize - lower.as_ptr() as usize;
    let rest = words.get(at..).unwrap_or_default();
    let listed = FIGURES_OF_SPEECH.iter().any(|figure| {
        let figure: Vec<&str> = figure.split(' ').collect();
        rest.starts_with(&figure)
    });
    listed
        && lower[place(at - 1) + words[at - 1].len()..place(at)]
            .trim()
            .is_empty()
}

/// PICK-007, PICK-041, D-336: a phone number, link or channel direction in a public name or line.
/// `text` is the text as written and `lower` as [`as_read`] gives it.
fn contact_or_channel(text: &str, lower: &str) -> Option<AboutUsRefusal> {
    let words = words(lower);
    let typed = zeros(lower);
    let phone = digits_in_a_row(&typed) >= 7 || split_phone(&typed) || spoken_number(&typed);
    if phone || link(&unify_text(text), lower, &words) {
        return Some(AboutUsRefusal::Contact);
    }
    has_phrase(&words, CHANNELS).then_some(AboutUsRefusal::Channel)
}

/// LIC-011, BIZ-022, D-7653: whether a city license number is no license number but a way to reach
/// the business: an address or domain ([`link`]), or digits that alone read as a US phone number
/// ([`national`]). Real numbers hold 7 and more digits ("2024-00123"), so [`split_phone`] does not
/// apply.
pub(crate) fn contact_in_license_number(number: &str) -> bool {
    let lower = fold_text(number);
    let digits: String = lower.chars().filter(char::is_ascii_digit).collect();
    national(&digits) || link(&unify_text(number), &lower, &words(&lower))
}

/// BIZ-022, WORD-003, LIC-019: screens an About us line; `no_license` for a no-license card.
///
/// # Errors
/// The [`AboutUsRefusal`] to return with the line.
pub fn screen(line: &str, no_license: bool) -> Result<(), AboutUsRefusal> {
    let count = line.trim().chars().count();
    if count == 0 || line.chars().count() > ABOUT_US_MAX {
        return Err(AboutUsRefusal::Length);
    }
    let lower = as_read(line)?;
    if let Some(r) = contact_or_channel(line, &lower) {
        return Err(r);
    }
    let words = words(&lower);
    if contact_wording(&lower, &words) {
        return Err(AboutUsRefusal::Contact);
    }
    let restricted = restricted_match(&visible_text(line)).is_some();
    if lower.contains("#1") || claims(&words) || restricted {
        return Err(AboutUsRefusal::Claim);
    }
    if no_license && claims_license(&words) {
        return Err(AboutUsRefusal::Licensed);
    }
    Ok(())
}

/// D-7425: `text` as every check reads it, `core`'s [`fold_text`]; a bidi control is refused as
/// a hidden contact detail, since the words it draws are not in the order any check reads.
fn as_read(text: &str) -> Result<String, AboutUsRefusal> {
    if text.chars().any(is_bidi_control) {
        return Err(AboutUsRefusal::Contact);
    }
    Ok(fold_text(text))
}

/// LIC-019, D-7426: a [`LICENSED`] word, or a [`LICENSE_WORDS`] word before a number or a
/// [`NUMBER_NAMES`] word ("License #12345"; "license plate" is no claim).
fn claims_license(words: &[&str]) -> bool {
    let numbered = |w: &[&str]| {
        LICENSE_WORDS.contains(&w[0])
            && (w[1].starts_with(|c: char| c.is_ascii_digit()) || NUMBER_NAMES.contains(&w[1]))
    };
    has_phrase(words, LICENSED) || words.windows(2).any(numbered)
}

/// PICK-041, D-336: screens the public business name for a phone number, a link or a direction
/// to another channel, read as [`screen`] reads a line (D-7425).
///
/// # Errors
/// [`AboutUsRefusal::Contact`] or [`AboutUsRefusal::Channel`].
pub fn screen_public_name(name: &str) -> Result<(), AboutUsRefusal> {
    contact_or_channel(name, &as_read(name)?).map_or(Ok(()), Err)
}

/// BIZ-022: screens and stores the line (`None` clears it).
///
/// # Errors
/// [`SignupError::AboutUs`] with the reason, or [`SignupError::Businesses`].
pub async fn set_about_us(
    db: &mut PgConnection,
    business: Uuid,
    line: Option<&str>,
    no_license: bool,
) -> Result<(), SignupError> {
    if let Some(l) = line {
        screen(l, no_license).map_err(SignupError::AboutUs)?;
    }
    if models::set_about_us(db, business, line).await? {
        Ok(())
    } else {
        Err(models::BusinessesError::UnknownBusiness.into())
    }
}
