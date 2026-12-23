//! The "About us" line and the public business name screen (BIZ-022, PICK-007, PICK-041,
//! WORD-003; D-190, D-288, D-336, D-491).
//!
//! `businesses` cannot call `quotes`, so the PICK-007 contact rule and the channel rule are
//! applied here: no phone number (seven or more digits, three number words in a row, or seven
//! digits and number words mixed), no link or email, no "call me"-style contact wording, no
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
use laftly_core::api::{brand, fold_text, is_bidi_control, visible_text};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models;
use crate::signup::SignupError;

/// The longest About us line (BIZ-022).
pub const ABOUT_US_MAX: usize = 140;

/// Contact wording, folded: "e-mail me" reads "e mail me", "llámame" reads "llamame" (D-7425).
pub(crate) const CONTACT: &[&str] = &[
    "call me",
    "text me",
    "email me",
    "e mail me",
    "mail me",
    "message me",
    "dm me",
    "contact me",
    "my number",
    "my cell",
    "whatsapp",
    "llamame",
    "mi numero",
];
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
/// Link words matched as whole words; `@` and `.com` are also caught anywhere in the text.
const LINK_WORDS: &[&str] = &["http", "https", "www"];
/// Endings that make a word a domain ("example.us"); "1998.Usually" is not one.
const DOMAIN_ENDS: &[&str] = &["com", "net", "org", "biz", "us"];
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
/// The number words of a Spanish range such as "uno o dos pisos", where "o" is "or".
const SPANISH_NUMBERS: &[&str] = &[
    "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez",
];
/// Spoken digits (D-1025's list in `quotes::gate`, copied since `businesses` cannot call it).
pub(crate) const NUMBER_WORDS: &[&str] = &[
    "zero", "oh", "o", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    "ten", "eleven", "twelve", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty",
    "ninety", "hundred", "thousand", "double", "triple", "cero", "uno", "dos", "tres", "cuatro",
    "cinco", "seis", "siete", "ocho", "nueve", "diez",
];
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
/// Words are cut at any punctuation but `-`, so "nine,two,eight" is three words (D-7426).
fn spoken_number(lower: &str) -> bool {
    let (mut said, mut digits) = (0, 0);
    let keys = lower.split(|c: char| !(c.is_alphanumeric() || c == '-'));
    let keys = keys.map(|k| k.trim_matches('-')).filter(|k| !k.is_empty());
    let keys: Vec<&str> = keys.collect();
    for (i, key) in keys.iter().enumerate() {
        let parts: Vec<&str> = key.split('-').collect();
        if spanish_or(&keys, i) {
            (said, digits) = (0, 0);
        } else if parts.iter().all(|p| NUMBER_WORDS.contains(p)) {
            said += parts.len();
        } else if key.chars().all(|c| c.is_ascii_digit() || c == '-') {
            digits += key.chars().filter(char::is_ascii_digit).count();
        } else {
            (said, digits) = (0, 0);
        }
        if said >= 3 || (said >= 1 && said + digits >= 7) {
            return true;
        }
    }
    false
}

/// Whether word `i` is the Spanish "or" of a range that ends there ("uno o dos pisos"), not a spoken
/// zero: a Spanish number on each side and none after the second (Hermes L-2673).
fn spanish_or(keys: &[&str], i: usize) -> bool {
    let number = |at: Option<usize>| at.and_then(|at| keys.get(at));
    let spanish = |at| number(at).is_some_and(|k| SPANISH_NUMBERS.contains(k));
    let counts = |k: &&str| {
        k.starts_with(|c: char| c.is_ascii_digit())
            || k.split('-').any(|p| NUMBER_WORDS.contains(&p))
    };
    keys[i] == "o"
        && spanish(i.checked_sub(1))
        && spanish(Some(i + 1))
        && !number(Some(i + 2)).is_some_and(counts)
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

/// A link or email: `@`, `.com`, a link word, or a word ending in a domain ending after a part
/// that holds a letter or digit ("example.us", not "1998.Usually" or "(.us)", Hermes L-2684).
fn link(lower: &str, words: &[&str]) -> bool {
    let domain = |token: &str| {
        let parts: Vec<&str> = token.split('.').collect();
        parts.windows(2).any(|p| {
            let end = p[1].trim_end_matches(|c: char| !c.is_alphanumeric());
            p[0].contains(char::is_alphanumeric) && DOMAIN_ENDS.contains(&end)
        })
    };
    lower.contains('@')
        || lower.contains(".com")
        || has_phrase(words, LINK_WORDS)
        || lower.split_whitespace().any(domain)
}

/// PICK-007, PICK-041, D-336: a phone number, link or channel direction in a public name or line.
fn contact_or_channel(lower: &str) -> Option<AboutUsRefusal> {
    let words = words(lower);
    if digits_in_a_row(lower) >= 7 || spoken_number(lower) || link(lower, &words) {
        return Some(AboutUsRefusal::Contact);
    }
    has_phrase(&words, CHANNELS).then_some(AboutUsRefusal::Channel)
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
    if let Some(r) = contact_or_channel(&lower) {
        return Err(r);
    }
    let words = words(&lower);
    if has_phrase(&words, CONTACT) {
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
    contact_or_channel(&as_read(name)?).map_or(Ok(()), Err)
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
