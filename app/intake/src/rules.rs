//! Pure rules for the first reply to a request (CON-001 to CON-004, CON-026, CON-027, CON-031).
//!
//! [`plan`] decides, from whether this request already had its consent text and what the new
//! message is, which texts go now and what the conversation does next. The consent text is the
//! first message of every request (after the 911 text on a 911-list match, INT-004, D-008), it asks
//! for no reply (D-419), carries no fee line (CON-003, the template's words), and it goes at most
//! once per request. A text that is only an opt-out word
//! or HELP, INFO or AYUDA was already answered by `messaging` and never gets the consent text
//! (D-131). Every later reply is a conversation step, never a wait for consent (CON-027).
//!
//! The conversation rules (T040) are pure too: what opens a job ([`opens_job`], INT-007, INT-008),
//! the INT-010 join window ([`joins_open_job`]) and, after it, the same-trade word-share rule
//! ([`follow_up_joins`], T042), exact answers ([`pick_option`], INT-011, INT-012),
//! the under-18 check ([`age_stop`], INT-038) and the name-and-address split (INT-027).

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::Language;

use crate::emergency::STREET_SUFFIXES;
use crate::reply_words;
use crate::safety_text::safety_language;

/// The CON-031 consent text's template ID (`messaging` templates).
pub const CONSENT_TEMPLATE: &str = "consent";
/// The consent text with CALL-022's recorded-call sentence, used only while the safety voice call
/// is on (CALL-019, CALL-022, D-384).
pub const CONSENT_CALL_TEMPLATE: &str = "consent_safety_call";
/// The INT-004 911 text's template ID, sent before the consent text on a 911-list match (D-436).
pub const SAFETY_TEMPLATE: &str = "emergency_911";
/// The CON-027 line for "who is this?" or "is this a real person?", put before the next question.
pub const DISCLOSURE_TEMPLATE: &str = "who_is_this";

/// What `messaging` and the reader found in one inbound text (flags and scrubbed words only).
#[derive(Debug, Clone, Copy)]
pub struct Inbound<'a> {
    /// The scrubbed words (`privacy::api::read_inbound`), never the raw text.
    pub words: &'a str,
    /// The text is an opt-out (CON-008, CON-010), already handled by `messaging`.
    pub opt_out: bool,
    /// The text is only HELP, INFO or AYUDA (CON-018), already answered by `messaging`.
    pub help: bool,
    /// The reader matched the 911 list (INT-002, INT-004).
    pub emergency: bool,
    /// The AI reading's language, where the AI may run (AI-008); `None` when it did not.
    pub ai_spanish: Option<bool>,
}

/// The owner settings the first reply reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct Settings {
    /// "Spanish conversations" (TXT-039), off by default.
    pub spanish_conversations_on: bool,
    /// "Safety voice call" (CALL-019), off by default and only on once CALL-022 is met.
    pub safety_call_on: bool,
}

/// A text to queue now, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Send {
    /// The INT-004 911 text, in the language the message reads as (its Spanish stays on).
    Safety(Language),
    /// The consent text from `template`, in `language` (CON-026, CON-031).
    Consent {
        /// [`CONSENT_TEMPLATE`] or [`CONSENT_CALL_TEMPLATE`].
        template: &'static str,
        /// English unless the message reads as Spanish and Spanish conversations are on.
        language: Language,
    },
}

/// What the conversation does after the texts of a [`Plan`] (CON-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Nothing here: `messaging` already answered (opt-out or HELP).
    Nothing,
    /// A new request: the first intake question follows at once as its own text (CON-031).
    FirstQuestion,
    /// A reply in the conversation: an intake answer, or the question asked again (T040).
    IntakeReply,
    /// The [`DISCLOSURE_TEMPLATE`] line, then the next question, in one text (CON-027).
    DiscloseThenAsk,
}

/// The decision for one inbound text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The texts to queue now, in this order.
    pub texts: Vec<Send>,
    /// What follows.
    pub then: Then,
}

/// The first reply rule (CON-001, CON-004, CON-026, CON-027, D-008, D-131, D-419): `consent_sent`
/// says whether the open request already had its consent text. A new request gets the 911 text
/// first on a 911-list match, then the consent text; nothing ever waits for a reply.
#[must_use]
pub fn plan(consent_sent: bool, msg: &Inbound<'_>, settings: Settings) -> Plan {
    if msg.opt_out || msg.help {
        return Plan {
            texts: Vec::new(),
            then: Then::Nothing,
        };
    }
    if consent_sent {
        let then = if asks_who(msg.words) {
            Then::DiscloseThenAsk
        } else {
            Then::IntakeReply
        };
        return Plan {
            texts: Vec::new(),
            then,
        };
    }
    let wanted = wanted_language(msg.words, msg.ai_spanish);
    let mut texts = Vec::with_capacity(2);
    if msg.emergency {
        texts.push(Send::Safety(safety_language(
            msg.words,
            msg.ai_spanish,
            None,
        )));
    }
    texts.push(Send::Consent {
        template: consent_template(settings.safety_call_on),
        language: consent_language(wanted, settings.spanish_conversations_on),
    });
    Plan {
        texts,
        then: Then::FirstQuestion,
    }
}

/// The consent template: CALL-022's sentence only while the safety voice call is on (D-384).
#[must_use]
pub fn consent_template(safety_call_on: bool) -> &'static str {
    if safety_call_on {
        CONSENT_CALL_TEMPLATE
    } else {
        CONSENT_TEMPLATE
    }
}

/// The consent text's language (CON-026, TXT-039, D-065, D-427): Spanish only when the first
/// message reads as Spanish and Spanish conversations are on.
#[must_use]
pub fn consent_language(wanted: Language, spanish_conversations_on: bool) -> Language {
    if spanish_conversations_on {
        wanted
    } else {
        Language::En
    }
}

/// The language a message reads as (D-065): Spanish when the keyword rules find it or the AI
/// reading says so where the AI may run.
#[must_use]
pub fn wanted_language(words: &str, ai_spanish: Option<bool>) -> Language {
    if reads_spanish(words) || ai_spanish == Some(true) {
        Language::Es
    } else {
        Language::En
    }
}

/// Common Spanish words that are not English words, folded (no accents, lower case).
const SPANISH_WORDS: &[&str] = &[
    "hola",
    "buenos",
    "buenas",
    "mis",
    "necesito",
    "tengo",
    "tiene",
    "por",
    "favor",
    "gracias",
    "el",
    "los",
    "las",
    "del",
    "una",
    "que",
    "con",
    "para",
    "esta",
    "gotea",
    "fuga",
    "agua",
    "casa",
    "bano",
    "cocina",
    "funciona",
    "puede",
    "rompio",
    "aire",
    "calentador",
    "lavabo",
    "techo",
    "puerta",
    "luz",
    "estufa",
    "huele",
];

/// [`SPANISH_WORDS`] that English street names use as well ("El Dorado Ave", "Del Sol Dr").
const STREET_ARTICLES: &[&str] = &["el", "los", "las", "del"];
/// How many words around an article are read for a street address.
const ADDRESS_REACH: usize = 3;

/// Whether the word at `at` is an article of a street address, not a sign of Spanish (L-1877): at
/// most [`ADDRESS_REACH`] words after a house number, or before an English street suffix.
fn street_article(words: &[&str], at: usize) -> bool {
    let house = |w: &&str| (3..=5).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_digit());
    let before = &words[at.saturating_sub(ADDRESS_REACH)..at];
    let after = &words[at + 1..words.len().min(at + 1 + ADDRESS_REACH)];
    STREET_ARTICLES.contains(&words[at])
        && (before.iter().any(house) || after.iter().any(|w| STREET_SUFFIXES.contains(w)))
}

/// The keyword rule of D-065: two different Spanish words, or a letter only Spanish uses here. An
/// article in a street address is not counted (L-1877).
#[must_use]
pub fn reads_spanish(words: &str) -> bool {
    if words.chars().any(|c| matches!(c, 'ñ' | 'Ñ' | '¿' | '¡')) {
        return true;
    }
    let folded = fold(words);
    let all: Vec<&str> = folded.split(' ').collect();
    let mut found: Vec<&str> = (0..all.len())
        .filter(|&at| SPANISH_WORDS.contains(&all[at]) && !street_article(&all, at))
        .map(|at| all[at])
        .collect();
    found.sort_unstable();
    found.dedup();
    found.len() >= 2
}

/// Questions about who is texting (CON-027), folded, matched as whole words in order.
const WHO_PHRASES: &[&str] = &[
    "who is this",
    "whos this",
    "who are you",
    "is this a person",
    "is this a real person",
    "is this a bot",
    "is this a robot",
    "is this real",
    "is this automated",
    "are you a person",
    "are you real",
    "are you a bot",
    "are you human",
    "is this a human",
    "quien es",
    "quien habla",
    "es una persona",
    "eres una persona",
    "es un robot",
];

/// The [`WHO_PHRASES`] that may go on about something else ("is this real estate covered", L-1878).
const OPEN_PHRASES: &[&str] = &[
    "who is this",
    "whos this",
    "who are you",
    "is this real",
    "are you real",
    "quien es",
    "quien habla",
    "es una persona",
];
/// The next words that keep an [`OPEN_PHRASES`] question about who is texting (L-1878, D-7632).
#[rustfmt::skip]
const WHO_TAILS: &[&str] = &[
    "please", "and", "or", "again", "really", "exactly", "texting", "messaging", "contacting",
    "from", "with", "guys", "people", "company", "number", "i", "im", "my", "usted", "ustedes",
    "este", "esta", "esto", "ud", "uds", "ahi", "por", "y", "o", "real", "de", "que", "el que", "me",
    "person", "human", "bot", "on", "what", "how", "why", "sending me", "calling", "lol", "now",
    "then",
];

/// Whether a reply asks who this is or whether it is a person (CON-027). An [`OPEN_PHRASES`] phrase
/// counts only at the end of its clause or before one of [`WHO_TAILS`] (L-1878, D-7632).
#[must_use]
pub fn asks_who(words: &str) -> bool {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let about_us = |p: &str, at: usize| {
        let rest = &all[at + p.split(' ').count()..];
        let tail = |t: &&str| reply_words::starts_of(rest, t).next() == Some(0);
        !OPEN_PHRASES.contains(&p)
            || rest.first().is_none_or(|w| *w == reply_words::CLAUSE)
            || WHO_TAILS.iter().any(tail)
    };
    WHO_PHRASES
        .iter()
        .any(|p| reply_words::starts_of(&all, p).any(|at| about_us(p, at)))
}

/// Lower case, Spanish accents folded, apostrophes dropped, every other non-letter a space, and
/// runs of spaces made one.
pub(crate) fn fold(words: &str) -> String {
    let mapped: String = words
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The stored code of a language (`intake.conversation.language`).
#[must_use]
pub fn language_code(language: Language) -> &'static str {
    match language {
        Language::En => "en",
        Language::Es => "es",
    }
}

/// The language of a stored code; anything but `es` is English.
#[must_use]
pub fn language_from_code(code: &str) -> Language {
    if code == "es" {
        Language::Es
    } else {
        Language::En
    }
}

/// The INT-010 window after the open job's last homeowner message in which a follow-up joins it
/// (a setting, default 2 hours; the caller passes the setting's value).
pub const JOIN_WINDOW: SignedDuration = SignedDuration::from_hours(2);
/// The INT-038 reply's template ID (English, and Spanish that stays on).
pub const UNDER_18_TEMPLATE: &str = "under_18";
/// The INT-027 name-and-address question's template ID.
pub const NAME_ADDRESS_TEMPLATE: &str = "name_address";

/// Words that, as the first word, make a message cancel-like (INT-008), folded.
const CANCEL_WORDS: &[&str] = &[
    "cancel",
    "cancelar",
    "cancela",
    "stop",
    "quit",
    "unsubscribe",
    "nevermind",
    "nvm",
    "parar",
];
/// Phrases that make a message cancel-like anywhere in it, folded; [`forget_it`] reads one more.
const CANCEL_PHRASES: &[&str] = &["never mind", "olvidalo", "no quiero nada"];
/// The longest message that is cancel-like by holding a cancel word anywhere in it.
const CANCEL_SHORT: usize = 4;

/// Whether the message says "forget it" and not "don't forget it" (INT-008, L-1874, D-7632), a
/// negation in the clause before never reaching it ("if you don't, forget it").
fn forget_it(words: &str) -> bool {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let reminder = |i: usize| all[..i].ends_with(&["dont"]) || all[..i].ends_with(&["do", "not"]);
    reply_words::starts_of(&all, "forget it").any(|i| !reminder(i))
}

/// INT-008: cancellation phrases, leading cancel words and short messages with a cancel word.
/// Keep a clear request to stop a physical problem eligible for a job (L-1875), and one that says
/// "don't forget it" (L-1874, D-7632).
#[must_use]
pub fn cancel_like(words: &str) -> bool {
    let folded = fold(words);
    let tokens: Vec<&str> = folded.split(' ').filter(|t| !t.is_empty()).collect();
    let short = tokens.len() <= CANCEL_SHORT && tokens.iter().any(|t| CANCEL_WORDS.contains(t));
    let first = tokens.first().is_some_and(|t| CANCEL_WORDS.contains(t));
    let padded = format!(" {folded} ");
    let phrase = CANCEL_PHRASES
        .iter()
        .any(|p| padded.contains(&format!(" {p} ")));
    phrase || forget_it(words) || ((first || short) && !repair_stop(words, &tokens))
}

/// Whether a message opens a new job (INT-007, INT-008, D-138): more than two words, or any length
/// with an emergency keyword, and never a cancel-like message. "ME", "86403" and "ok sure" open
/// nothing.
#[must_use]
pub fn opens_job(words: &str, emergency: bool) -> bool {
    !cancel_like(words) && (emergency || words.split_whitespace().count() > 2)
}

/// Whether a second message at `now` joins the open job whose last homeowner message was at
/// `last`, even if it reads as another trade (INT-010): strictly inside `window`, so 1:59:59 joins
/// and 2:00:00 does not; from then on [`follow_up_joins`] decides.
#[must_use]
pub fn joins_open_job(last: Timestamp, now: Timestamp, window: SignedDuration) -> bool {
    let since = now.duration_since(last);
    !since.is_negative() && since < window
}

/// The INT-010 share of a message's words that must appear in the job's scrubbed description for
/// a same-trade message after the window to join (a setting, default 50%; the caller passes it).
pub const JOIN_SHARE_PERCENT: u8 = 50;
/// Common words left out of the INT-010 word share, folded (English and Spanish).
const COMMON_WORDS: &[&str] = &[
    "the", "a", "an", "my", "is", "it", "its", "and", "or", "of", "to", "in", "on", "at", "for",
    "i", "im", "me", "we", "our", "this", "that", "with", "be", "are", "was", "el", "la", "los",
    "las", "un", "una", "mi", "es", "y", "de", "en", "que",
];

/// Whether at least `share_percent` of the message's distinct words, common words left out, also
/// appear in the job's scrubbed `description` (INT-010, D-485): 5 of 10 joins at 50%, 49 of 100
/// does not; a message of only common words never joins.
#[must_use]
pub fn shares_words(message: &str, description: &str, share_percent: u8) -> bool {
    let folded_description = fold(description);
    let known: Vec<&str> = folded_description.split(' ').collect();
    let folded = fold(message);
    let mut words: Vec<&str> = folded
        .split(' ')
        .filter(|w| !w.is_empty() && !COMMON_WORDS.contains(w))
        .collect();
    words.sort_unstable();
    words.dedup();
    let found = words.iter().filter(|w| known.contains(w)).count();
    !words.is_empty() && found * 100 >= words.len() * usize::from(share_percent)
}

/// Whether a follow-up joins the open job (INT-010, D-485): strictly inside `window` it joins
/// whatever its trade ([`joins_open_job`]); from the window on (2:00:00 included) it joins only
/// when it reads as the job's trade and [`shares_words`] holds; otherwise it opens a new job.
#[must_use]
pub fn follow_up_joins(
    last: Timestamp,
    now: Timestamp,
    window: SignedDuration,
    same_trade: bool,
    message: &str,
    description: &str,
    share_percent: u8,
) -> bool {
    joins_open_job(last, now, window)
        || (!now.duration_since(last).is_negative()
            && same_trade
            && shares_words(message, description, share_percent))
}

/// The first of `options` (code, phrase) whose phrase appears in `words` as whole words, in the
/// order they appear in the message (INT-011, INT-012): "ok" is not in "broke", and "the AC one"
/// picks the option whose phrase is "ac".
#[must_use]
pub fn pick_option<'a>(words: &str, options: &[(&'a str, &str)]) -> Option<&'a str> {
    let padded = format!(" {} ", fold(words));
    options
        .iter()
        .filter_map(|(code, phrase)| {
            let at = padded.find(&format!(" {} ", fold(phrase)))?;
            Some((at, *code))
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, code)| code)
}

/// Whether a word answer is accepted for a free-answer question (INT-012): "the AC one", "Yes!",
/// a first name or "my email is ..." all count; only an empty message does not.
#[must_use]
pub fn accepts_word_answer(words: &str) -> bool {
    !fold(words).is_empty()
}

pub use crate::age::{AgeStop, age_stop};

/// Splits the raw name-and-address answer (INT-027, D-5400, D-6800, D-6818): the house number is the
/// first word of 1 to 6 ASCII digits (punctuation trimmed), the name the digit-free words before it,
/// and a street must follow ([`has_street`]); otherwise, or for a phone-shaped run (PICK-023, PRIV-020,
/// D-6194 V03), `None` and the question is asked again. The caller keeps both in the vault only (D-146).
#[must_use]
pub fn split_name_address(raw: &str) -> Option<(String, String)> {
    if laftly_privacy::api::phone_shaped(raw) {
        return None;
    }
    let words: Vec<&str> = raw.split_whitespace().collect();
    let number = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let at = words.iter().position(|word| {
        let number = number(word);
        (1..=6).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
    })?;
    if at == 0
        || words[..at].iter().any(|w| w.chars().any(char::is_numeric))
        || !has_street(&number(words[at]), &words[at + 1..])
    {
        return None;
    }
    Some((words[..at].join(" "), words[at..].join(" ")))
}

/// Folded words that never name a street (INT-027, D-6800, D-6818 (frozen)): times, durations, weekdays,
/// connectors, polite filler and state names, English and Spanish, so "Zelda 5 y media",
/// "Zelda 3 hrs", "Zelda 5 In the afternoon" or "Zelda 12 AZ 86403" is no address.
const NOT_STREET: &[&str] = &[
    "ago",
    "away",
    "in",
    "kid",
    "kids",
    "later",
    "old",
    "pico",
    "thx",
    "ty",
    "about",
    "after",
    "al",
    "am",
    "and",
    "ano",
    "anos",
    "antes",
    "approx",
    "around",
    "at",
    "before",
    "between",
    "by",
    "como",
    "de",
    "del",
    "despues",
    "dia",
    "dias",
    "el",
    "en",
    "esta",
    "este",
    "from",
    "hora",
    "horas",
    "hour",
    "hours",
    "hoy",
    "hr",
    "hrs",
    "ish",
    "la",
    "las",
    "like",
    "lo",
    "los",
    "madrugada",
    "manana",
    "mas",
    "maybe",
    "media",
    "mediodia",
    "medianoche",
    "menos",
    "mes",
    "meses",
    "midnight",
    "min",
    "mins",
    "minute",
    "minutes",
    "minuto",
    "minutos",
    "month",
    "months",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noche",
    "noon",
    "oclock",
    "on",
    "or",
    "para",
    "pm",
    "por",
    "proxima",
    "proximo",
    "punto",
    "que",
    "cuarto",
    "sec",
    "secs",
    "second",
    "seconds",
    "semana",
    "semanas",
    "so",
    "tarde",
    "than",
    "the",
    "this",
    "next",
    "till",
    "to",
    "today",
    "tomorrow",
    "tonight",
    "until",
    "viene",
    "week",
    "weeks",
    "wk",
    "wks",
    "year",
    "years",
    "yr",
    "yrs",
    "day",
    "days",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "mon",
    "tue",
    "tues",
    "wed",
    "thu",
    "thur",
    "thurs",
    "fri",
    "sat",
    "sun",
    "lunes",
    "martes",
    "miercoles",
    "jueves",
    "viernes",
    "sabado",
    "domingo",
    "az",
    "arizona",
    "ca",
    "california",
    "nv",
    "nevada",
    "ut",
    "utah",
    "us",
    "usa",
    "call",
    "text",
    "me",
    "please",
    "pls",
    "thanks",
    "ok",
    "okay",
    "yes",
    "no",
    "si",
    "gracias",
    "favor",
    "just",
    "only",
    "more",
    "less",
];

/// Folded street-type words, English and Spanish (INT-027, D-6818, D-6802): D-6818's list (St, Ave,
/// Blvd, Dr, Rd, Ln, Way, Ct, Pl, Cir, Pkwy, Hwy, Calle, Camino, Avenida) with their full forms and
/// common Arizona types, so "12 sample st" and "12 Test Street" are streets in any case.
const STREET_TYPE: &[&str] = &[
    "av",
    "ave",
    "avenida",
    "avenue",
    "blvd",
    "boulevard",
    "calle",
    "camino",
    "cir",
    "circle",
    "court",
    "ct",
    "dr",
    "drive",
    "hwy",
    "highway",
    "lane",
    "ln",
    "loop",
    "parkway",
    "paseo",
    "pkwy",
    "pl",
    "place",
    "rd",
    "road",
    "st",
    "street",
    "ter",
    "terrace",
    "trail",
    "trl",
    "via",
    "way",
];

/// Whether the words after the house number make a street (INT-027, D-6818, D-6802), a closed rule:
/// they hold a [`STREET_TYPE`] word in any case ("12 test st.", "55 Calle Ejemplo"), or the house
/// number has 3 or more digits and the next word is alphabetic and not on [`NOT_STREET`]
/// ("2150 Example"). Anything else ("55 Example", "5 Sharp", "2 Bathrooms") is asked again
/// (INT-015); a 3-digit non-street word ("100 Dollars") is the accepted residual, shown on the card
/// before SEND (INT-043).
fn has_street(number: &str, rest: &[&str]) -> bool {
    let folded = fold(&rest.join(" "));
    if folded.split(' ').any(|w| STREET_TYPE.contains(&w)) {
        return true;
    }
    let next = rest
        .first()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .unwrap_or_default();
    number.len() >= 3
        && !next.is_empty()
        && next.chars().all(char::is_alphabetic)
        && !NOT_STREET.contains(&fold(next).as_str())
}

/// The name-and-address split without the phone check (INT-002, INT-027): only for deciding that a
/// reply is her answer rather than a message to screen (`reads_as_address`); never stored.
pub(crate) fn split_address_for_screen(raw: &str) -> Option<(String, String)> {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let at = words
        .iter()
        .position(|w| w.chars().any(|c| c.is_ascii_digit()))?;
    let name = words[..at].join(" ");
    let address = words[at..].join(" ");
    (!name.is_empty()).then_some((name, address))
}

/// Which jobs a CLOSE text names (JOB-019, JOB-021).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTarget {
    /// One request number: "CLOSE 1042", or "1042" alone in answer to "Close which?".
    Number(i64),
    /// Every open job: "CLOSE ALL", "CERRAR TODAS", or "all" alone in answer to "Close which?".
    All,
}

/// How a message reads for closing (JOB-019 to JOB-023).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReading {
    /// CLOSE or CERRAR with a number or ALL, or the answer to "Close which?".
    Close(CloseTarget),
    /// A cancel-intent message ("please cancel my request", "never mind", "ya no"), or CLOSE alone.
    Intent,
    /// Mentions cancel without cancel intent ("I had to cancel the plumber", "cancel" alone).
    Mention,
    /// Nothing about closing.
    Other,
}

/// Whole clauses that show cancel intent once filler words are trimmed (JOB-019, D-1200,
/// D-1203), folded. They never match inside a longer clause, so "the plumber had to cancel the
/// job" and "never mind the heater" are not intent.
const INTENT_CLAUSES: &[&str] = &[
    "never mind",
    "nevermind",
    "nvm",
    "forget it",
    "forget about it",
    "no longer needed",
    "cancel it",
    "cancel this",
    "cancel that",
    "cancel my request",
    "cancel the request",
    "cancel this request",
    "cancel my job",
    "cancel the job",
    "cancel this job",
    "close my request",
    "close the request",
    "close this request",
    "close my job",
    "close it",
    "olvidalo",
    "olvidelo",
    "no quiero nada",
    "ya no hace falta",
    "no hace falta",
    "cancelalo",
    "cancelala",
    "cancelelo",
    "cancela mi solicitud",
    "cancele mi solicitud",
    "cancelar mi solicitud",
    "cancelar la solicitud",
    "cerrar mi solicitud",
    "cierre mi solicitud",
    "cierra mi solicitud",
];
/// "I no longer need ..." clauses (JOB-019, D-1203): the phrase, and whether it may end the
/// clause with no object. Anything after it but a word from [`NEED_OBJECTS`] ("today", "esperar")
/// makes it a request: "I don't need it today", "ya no quiero esperar".
const NEED_PHRASES: &[(&str, bool)] = &[
    ("no longer need", false),
    ("dont need", false),
    ("do not need", false),
    ("ya no necesito", true),
    ("ya no lo necesito", true),
    ("ya no la necesito", true),
    ("ya no los necesito", true),
    ("no lo necesito", true),
    ("no la necesito", true),
    ("ya no quiero", true),
];
/// The objects that may end a [`NEED_PHRASES`] clause, folded.
const NEED_OBJECTS: &[&str] = &[
    "it",
    "this",
    "that",
    "them",
    "help",
    "the help",
    "your help",
    "quotes",
    "the quotes",
    "anything",
    "anyone",
    "the service",
    "nada",
    "ayuda",
    "la ayuda",
    "el servicio",
];
/// Words trimmed from the start of a clause before it is matched ("ok never mind", "we no longer
/// need this", "can you cancel my request").
const LEAD_FILLER: &[&str] = &[
    "please", "pls", "plz", "ok", "okay", "actually", "sorry", "oh", "hi", "hey", "hello", "so",
    "well", "yeah", "yes", "i", "we", "can", "could", "would", "you", "id", "like", "to", "want",
    "just", "bueno", "pues", "hola", "por", "favor", "porfa", "oye",
];
/// Words trimmed from the end of a clause before it is matched ("never mind thank you",
/// "I don't need it anymore"). "now" and "today" are not here: "I don't need it now" is a request.
const TAIL_FILLER: &[&str] = &[
    "please", "pls", "plz", "thanks", "thank", "you", "thx", "ty", "gracias", "anymore", "mas",
    "ya", "por", "favor", "porfa",
];
/// The trimmed words that make a bare cancel word intent: "please cancel", "cancelar por favor".
const POLITE: &[&str] = &["please", "pls", "plz", "por", "favor", "porfa"];
/// Bare cancel words that are intent only with a polite word ("cancel" alone is an opt-out word).
const CANCEL_ALONE: &[&str] = &["cancel", "cancelar", "cancela", "cancele"];
/// Messages that show cancel intent only as the whole message, after trimming: "ya no" alone,
/// never "el aire ya no funciona" (JOB-019, D-1200).
const INTENT_WHOLE: &[&str] = &["ya no", "close", "cerrar"];
/// Words that mention cancelling (JOB-023), folded.
const CANCEL_MENTIONS: &[&str] = &[
    "cancel",
    "canceled",
    "cancelled",
    "canceling",
    "cancelling",
    "cancellation",
    "cancelar",
    "cancela",
    "cancele",
    "cancelo",
    "cancelacion",
];
/// The words for "all" in a CLOSE text or a "Close which?" answer, folded.
const ALL_WORDS: &[&str] = &["all", "todo", "todos", "todas", "both", "ambos", "ambas"];

/// Reads `words` for closing (JOB-019 to JOB-023, D-1200, D-1203). `asked` holds the open request
/// numbers while the request's "Close which?" waits for an answer (empty otherwise): a lone
/// number answers it only when it is one of them, and "all" only while it waits; anything else
/// is left to the normal intake. "cancel" alone, and a message that only mentions cancelling, is
/// [`CloseReading::Mention`] and never closes (JOB-020).
#[must_use]
pub fn close_reading(words: &str, asked: &[i64]) -> CloseReading {
    let folded = fold(words);
    let tokens: Vec<&str> = folded.split(' ').filter(|t| !t.is_empty()).collect();
    if let Some(target) = close_target(&tokens, asked) {
        CloseReading::Close(target)
    } else if shows_intent(words) {
        CloseReading::Intent
    } else if tokens.iter().any(|t| CANCEL_MENTIONS.contains(t)) {
        CloseReading::Mention
    } else {
        CloseReading::Other
    }
}

/// "CLOSE <number>" or "CLOSE ALL", or a lone answer to a waiting "Close which?" (JOB-019,
/// JOB-021, D-1203).
fn close_target(tokens: &[&str], asked: &[i64]) -> Option<CloseTarget> {
    let target = |t: &str| match t.parse::<i64>() {
        Ok(n) if t.bytes().all(|b| b.is_ascii_digit()) => Some(CloseTarget::Number(n)),
        _ => ALL_WORDS.contains(&t).then_some(CloseTarget::All),
    };
    match tokens {
        ["close" | "cerrar", t] => target(t),
        [t] => match target(t)? {
            CloseTarget::Number(n) if asked.contains(&n) => Some(CloseTarget::Number(n)),
            CloseTarget::All if !asked.is_empty() => Some(CloseTarget::All),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the message shows cancel intent (JOB-019, D-1203): the whole message trims to one of
/// [`INTENT_WHOLE`], or one of its clauses (split at , . ; : ! ? and new lines) trims to an
/// intent clause, a need phrase with an allowed ending, or a polite bare cancel word.
fn shows_intent(words: &str) -> bool {
    let (whole, polite) = trimmed(words);
    // L-1881: "Cancel, please" is one polite command. Never borrow
    // politeness from a different sentence or a clause with other content.
    let sentence = words.trim_matches(|c: char| !c.is_alphanumeric());
    INTENT_WHOLE.contains(&whole.as_str())
        || (polite
            && CANCEL_ALONE.contains(&whole.as_str())
            && sentence.contains(',')
            && !sentence.contains(['.', ';', ':', '!', '?', '\n', '\r']))
        || words
            .split([',', '.', ';', ':', '!', '?', '\n'])
            .any(|clause| {
                let (core, polite) = trimmed(clause);
                INTENT_CLAUSES.contains(&core.as_str())
                    || ends_in_need(&core)
                    || (polite && CANCEL_ALONE.contains(&core.as_str()))
            })
}

/// `words` folded with [`LEAD_FILLER`] and [`TAIL_FILLER`] trimmed, and whether a trimmed word
/// was a polite one.
fn trimmed(words: &str) -> (String, bool) {
    let folded = fold_intent(words);
    let mut t: Vec<&str> = folded.split(' ').filter(|w| !w.is_empty()).collect();
    let mut polite = false;
    while let Some(first) = t.first().copied()
        && LEAD_FILLER.contains(&first)
    {
        polite |= POLITE.contains(&first);
        t.remove(0);
    }
    // JOB-019: keep polite commands ("please cancel all") as intent. A quantity
    // after a need phrase may instead narrow the work still requested.
    let command = t
        .first()
        .is_some_and(|word| CANCEL_ALONE.contains(word) || matches!(*word, "close" | "cerrar"));
    while let Some(last) = t.last().copied() {
        // D-1203: only the pair "after all" is ordinary filler.
        if t.ends_with(&["after", "all"]) {
            t.truncate(t.len() - 2);
        } else if TAIL_FILLER.contains(&last) || (command && last == "all") {
            polite |= POLITE.contains(&last);
            t.pop();
        } else {
            break;
        }
    }
    (t.join(" "), polite)
}

/// Whether a trimmed clause is a [`NEED_PHRASES`] phrase with nothing after it (where allowed)
/// or one of [`NEED_OBJECTS`] (D-1203).
fn ends_in_need(core: &str) -> bool {
    NEED_PHRASES.iter().any(|(need, alone)| {
        core.strip_prefix(need)
            .is_some_and(|rest| match rest.strip_prefix(' ') {
                Some(object) => NEED_OBJECTS.contains(&object),
                None => rest.is_empty() && *alone,
            })
    })
}

/// The first open request number written in `words` ("cancel 1042"), so the JOB-023 line names
/// the job the homeowner meant (D-1203).
#[must_use]
pub fn number_named(words: &str, open: &[i64]) -> Option<i64> {
    fold(words)
        .split(' ')
        .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|t| t.parse::<i64>().ok())
        .find(|n| open.contains(n))
}

/// JOB-019, L-1883: translate the affirmative sí to an existing filler before
/// accent folding. A conditional si stays part of the clause, even after hola.
fn fold_intent(words: &str) -> String {
    if !words.contains(['í', 'Í', '\u{301}']) {
        return fold(words);
    }
    let lower = words.to_lowercase().replace("i\u{301}", "í");
    let tokens: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’'))
        .map(|word| if word == "sí" { "yes" } else { word })
        .collect();
    fold(&tokens.join(" "))
}

/// INT-007, INT-008, L-1875: only a complete repair phrase overrides the short
/// cancellation heuristic. Keep separate commands such as "STOP. The leak"
/// separate even though folding drops sentence punctuation.
fn repair_stop(words: &str, tokens: &[&str]) -> bool {
    let sentence = words.trim_matches(|c: char| !c.is_alphanumeric());
    if sentence.contains([',', '.', ';', ':', '!', '?', '\n', '\r']) {
        return false;
    }
    let tokens = tokens.strip_prefix(&["please"]).unwrap_or(tokens);
    let tokens = tokens.strip_suffix(&["please"]).unwrap_or(tokens);
    match tokens {
        ["stop", rest @ ..] => matches!(
            rest,
            ["leak" | "leaking" | "dripping" | "flooding"]
                | [
                    "the" | "a" | "my" | "this" | "water" | "gas",
                    "leak" | "leaking" | "dripping" | "flooding"
                ]
                | ["the" | "a" | "my" | "this", "water" | "gas", "leak"]
                | ["sign", "is", "down"]
        ),
        ["parar", "la" | "una", "fuga" | "gotera"] => true,
        [subject, "wont" | "doesnt", "stop"]
        | [subject, "will" | "does", "not", "stop"]
        | [
            subject,
            "wont" | "doesnt",
            "stop",
            "running" | "dripping" | "leaking",
        ]
        | [
            "the" | "my" | "a" | "this",
            subject,
            "wont" | "doesnt",
            "stop",
        ] => matches!(
            *subject,
            "leak"
                | "drip"
                | "dripping"
                | "leaking"
                | "flooding"
                | "water"
                | "toilet"
                | "faucet"
                | "shower"
                | "pump"
                | "alarm"
                | "fan"
        ),
        _ => false,
    }
}
