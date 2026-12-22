//! The final plain-code gate every job card passes last (CARD-008; CARD-005, PRIV-006, D-202).
//!
//! The text was already scrubbed (AI-002) or written by the AI from scrubbed words (AI-019); this
//! gate is the last, plain-code check before a business sees it. In each sentence, the first word
//! shaped like a contact removes that word and the rest of the sentence: a name after "ask for",
//! "talk to", "I'm", "this is" or a contact verb; a contact phrase ("text me", "my number"); an
//! email, link, domain or spelled email; a street number; three number words in a row; 7 or
//! more digits, however spaced; or a code cue ("gate code", "pin") with a run of 3 or more digits
//! within three words after it, however spaced ("Gate code is 4 4 1 2", D-2622). Lines stay
//! lines, so each card field is gated on its own line.
//! The gate repeats until nothing changes, so running it twice changes nothing (TD-CARD-11).
//!
//! Each pass then removes every phrase on `catalog`'s carrier-restricted list (whole words, any
//! case, read through `catalog::api`, CARD-010, D-492) and logs each removal with the list entry
//! that matched, never the text around it (D-485). The contact cut runs first, so a domain holding
//! a listed word ("joes.beer.biz") is cut whole before the list could split it. Words are matched
//! as a reader sees them, through `core`'s `visible_text` (D-7425); the text kept is as written.

use askhava_catalog::api::RESTRICTED_WORDS;
use askhava_core::api::{is_invisible, visible_text};

/// Cues that put a name or on-site contact next: fire unless an everyday word follows.
const NAME_CUES: &str = "ask for|talk to|speak to|speak with|meet|pregunte por";
/// Words skipped after a cue before the word that decides ("ask for the owner").
const ARTICLES: &str = "a an the some";
/// Words after a [`NAME_CUES`] cue (and any article) that are not a name ("ask for a quote").
const EVERYDAY: &str = "help quote quotes price prices estimate estimates bid bids it them details photos pictures someone somebody more";
/// Self-introductions: fire unless a [`COMMON`] word follows ("I'm worried", never "im pat").
const SELF_CUES: &str = "i'm|im|i am|this is";
/// Words after a [`SELF_CUES`] cue that are not a name.
const COMMON: &str = "a an the not so very really just also still too in at on by from with about for to of out up back home here there away my our your his her its this that what why how when because sure afraid worried unsure glad happy sorry ready busy free available flexible open ok okay fine new moving renting selling retired interested concerned hoping trying looking getting going having leaking broken urgent important bad old told always never only usually currently";
/// Cues that fire only before a capitalised word ("Mrs. Lee", never "it's broken").
const CAP_CUES: &str = "it's|mr|mrs|ms|dr|sr|sra";
/// Contact phrases: each fires wherever it appears.
const CONTACT_CUES: &str =
    "contact|my name|name is|phone number|cell number|whatsapp|me llamo|llame|llámame";
/// Contact verbs: fire before "me", "us", a role word or a capitalised word ("Text Pat").
const VERBS: &str = "call text email e-mail reach message dm ring";
const MINE: &str = "my our mi";
/// After "my" or "our": a contact detail (CARD-005); a [`ROLES`] word fires too.
const MY_THINGS: &str = "number cell phone email address numero número";
/// On-site people: after "my", "our" or a contact verb they are a contact (CARD-005).
const ROLES: &str =
    "owner manager tenant husband wife son daughter neighbor neighbour roommate landlord caretaker";
const STREET_WORDS: &str = "st street ave avenue dr drive rd road ln lane blvd way ct court pl place cir circle pkwy hwy highway trl trail ter loop box calle avenida camino";
const NUMBER_WORDS: &str = "zero oh o one two three four five six seven eight nine ten eleven twelve twenty thirty forty fifty sixty seventy eighty ninety hundred thousand double triple cero uno dos tres cuatro cinco seis siete ocho nueve diez";
/// Words that put a gate or door code next (CARD-008, D-2622).
const CODE_CUES: &str = "code codigo código gate pin clave portón";
/// Words after a [`CODE_CUES`] cue within which the code's digits may start.
const CODE_REACH: usize = 3;
/// Words after which a `.` never ends a sentence: titles, street directions ("1234 N. Lake"), "P.O.".
const NO_STOP: &str = "mr mrs ms dr sr sra n s e w ne nw se sw p.o";

/// Runs the CARD-008 gate on `text`, line by line and sentence by sentence (CARD-005, PRIV-006).
#[must_use]
pub fn final_gate(text: &str) -> String {
    let mut out = gate_once(text);
    // A pass that changes the text makes it shorter, so these passes always reach the fixed point.
    for _ in 0..=text.len() {
        let next = gate_once(&out);
        if next == out {
            break;
        }
        out = next;
    }
    out
}

/// One pass of the gate over every line: the contact cut per sentence, then the restricted
/// removal, so a domain holding a listed word is never split before it is cut (CARD-008, CARD-010).
fn gate_once(text: &str) -> String {
    let lines = text.lines().map(|line| {
        let kept: Vec<String> = sentences(line)
            .into_iter()
            .filter_map(gate_sentence)
            .collect();
        strip_restricted(&kept.join(" "))
    });
    lines
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Removes every carrier-restricted phrase from `line` as whole words, any case, logging each
/// removal with the list entry only (CARD-010, D-485). A line holding none comes back unchanged.
/// An invisible mark is read first as a break between words, then as nothing at all, so it hides
/// a listed word neither beside another word nor inside itself (D-7425, L-2951).
fn strip_restricted(line: &str) -> String {
    let split = strip_spans(line, &word_spans(line, false));
    strip_spans(&split, &word_spans(&split, true))
}

/// [`strip_restricted`] over the words at `spans`, each compared as `core`'s `visible_text`.
fn strip_spans(line: &str, spans: &[(usize, usize)]) -> String {
    let lower: Vec<String> = spans
        .iter()
        .map(|&(s, e)| visible_text(&line[s..e]).to_lowercase())
        .collect();
    let mut cut = vec![false; spans.len()];
    let mut entries = RESTRICTED_WORDS.to_vec();
    // Longest phrases first, so "neo nazi" is one removal, logged once, not also "nazi".
    entries.sort_by_key(|e| std::cmp::Reverse(e.split(' ').count()));
    for entry in &entries {
        let phrase: Vec<&str> = entry.split(' ').collect();
        for (i, window) in lower.windows(phrase.len()).enumerate() {
            let free = !cut[i..i + phrase.len()].contains(&true);
            if free && window.iter().zip(&phrase).all(|(w, p)| w == p) {
                cut[i..i + phrase.len()].fill(true);
                tracing::info!(entry = *entry, "restricted phrase removed from a job card");
            }
        }
    }
    if !cut.contains(&true) {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut from = 0;
    for (&(start, end), _) in spans.iter().zip(&cut).filter(|(_, c)| **c) {
        out.push_str(&line[from..start]);
        from = end;
    }
    out.push_str(&line[from..]);
    tidy(&out)
}

/// The byte ranges of the runs of letters and digits in `line`, the words the list matches; with
/// `joined`, an invisible mark or a combining accent does not end a run.
fn word_spans(line: &str, joined: bool) -> Vec<(usize, usize)> {
    let inside = |c: char| is_invisible(c) || matches!(c, '\u{0300}'..='\u{036F}');
    let mut spans = Vec::new();
    let mut start = None;
    for (i, c) in line.char_indices().chain([(line.len(), ' ')]) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) if !(joined && inside(c)) => {
                spans.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    spans
}

/// Drops the punctuation a removal left alone and a fragment ending in a hyphen ("e-" from
/// "e-cigarette"), keeping a sentence's last stop on the word before.
fn tidy(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        let fragment = token.trim_end_matches(['.', '!', '?']).ends_with('-');
        if !fragment && token.chars().any(char::is_alphanumeric) {
            kept.push(token.to_owned());
        } else if let (Some(stop), Some(last)) =
            (token.chars().rfind(|c| ".!?".contains(*c)), kept.last_mut())
            && !last.ends_with(|c: char| c.is_ascii_punctuation())
        {
            last.push(stop);
        }
    }
    kept.join(" ")
}

/// The words the gate counts for CARD-009: tokens holding a letter or digit.
#[must_use]
pub fn word_count(text: &str) -> usize {
    let words = text.split_whitespace();
    words
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Splits a line after `!`, `?` or a `.` followed by a space, except inside a number run or a
/// spelled email ([`mid_contact`], L-2957), and a `.` also after a digit, a single letter, a title
/// or a street direction.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    for (n, &(i, c)) in chars.iter().enumerate() {
        let spaced = chars
            .get(n + 1)
            .is_none_or(|(_, next)| next.is_whitespace());
        let stop = match c {
            '!' | '?' => !mid_contact(&line[start..i], &line[i + 1..]),
            '.' => {
                spaced
                    && !no_stop_before(&line[start..i])
                    && !mid_contact(&line[start..i], &line[i + 1..])
            }
            _ => false,
        };
        if stop {
            out.push(&line[start..=i]);
            start = i + 1;
        }
    }
    out.push(&line[start..]);
    out
}

fn no_stop_before(before: &str) -> bool {
    before.ends_with(|c: char| c.is_ascii_digit())
        || before.split_whitespace().last().is_some_and(|w| {
            let k = key(w);
            (k.chars().count() == 1 && k.chars().all(char::is_alphabetic)) || listed(NO_STOP, &k)
        })
}

/// Whether a stop between `before` and `after` stands inside a number run ("928! 555", "nine.
/// two") or right after a spelled email's "at" or "dot", so it never splits one into pieces each
/// too short to see (CARD-008, L-2957). A number that ends its sentence still ends it.
fn mid_contact(before: &str, after: &str) -> bool {
    let last = before.split_whitespace().last().map(key);
    let next = after.split_whitespace().next().map(key);
    let number = |k: &String| {
        listed(NUMBER_WORDS, k) || (!k.is_empty() && k.chars().all(|c| !c.is_alphabetic()))
    };
    last.as_ref()
        .is_some_and(|k| listed("at arroba dot punto", k))
        || (last.as_ref().is_some_and(number) && next.as_ref().is_some_and(number))
}

/// Whether `word` starts with a capital letter behind any quote mark or bracket (L-2959).
fn capitalised(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    word != "I" && word.starts_with(char::is_uppercase)
}

/// Keeps a sentence whole, or the words before its first contact-shaped word with a full stop.
fn gate_sentence(sentence: &str) -> Option<String> {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let keys: Vec<String> = words.iter().map(|w| key(w)).collect();
    let Some(cut) = (0..words.len()).find(|&i| hit(&words, &keys, i)) else {
        return Some(sentence.trim().to_owned()).filter(|s| !s.is_empty());
    };
    let kept = words[..cut].join(" ");
    let kept = kept.trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
    (word_count(kept) > 0).then(|| format!("{kept}."))
}

/// A word lower-cased, curly apostrophes made straight, outer punctuation off.
fn key(word: &str) -> String {
    let word = word.replace('\u{2019}', "'").to_lowercase();
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_owned()
}

/// Whether `word` is one of the space-separated words of `list`.
fn listed(list: &str, word: &str) -> bool {
    list.split(' ').any(|w| w == word)
}

/// The word count of the first `|`-separated phrase of `cues` that starts at word `i`.
fn cue_at(keys: &[String], i: usize, cues: &str) -> Option<usize> {
    let starts = |cue: &&str| {
        cue.split(' ')
            .enumerate()
            .all(|(n, w)| keys.get(i + n).is_some_and(|k| k == w))
    };
    cues.split('|')
        .find(starts)
        .map(|cue| cue.split(' ').count())
}

/// Whether a contact-shaped run starts at word `i` (CARD-008).
fn hit(words: &[&str], keys: &[String], i: usize) -> bool {
    let k = keys[i].as_str();
    let next = |len: usize| keys.get(i + len).map(String::as_str);
    let mine = listed(MINE, k) && next(1).is_some_and(|n| listed(MY_THINGS, n) || listed(ROLES, n));
    let web = words[i].contains('@') || ["http", "www"].iter().any(|p| k.starts_with(p));
    let spelled = next(1).is_some_and(|n| n == "at" || n == "arroba")
        && (next(2).is_some_and(domain)
            || (2..=4).any(|n| next(n).is_some_and(|d| d == "dot" || d == "punto")));
    named(words, keys, i)
        || cue_at(keys, i, CONTACT_CUES).is_some()
        || mine
        || web
        || domain(k)
        || spelled
        || street(words, keys, i)
        || word_first_street(keys, i)
        || number_run(keys, i)
        || code_run(keys, i)
}

/// A code cue at word `i` followed, within [`CODE_REACH`] words, by a run of digit-only words
/// holding 3 or more digits ("gate code 44 12"; "error code 41" and "code E4" stay) (CARD-008,
/// D-2622).
fn code_run(keys: &[String], i: usize) -> bool {
    let digits = |k: &String| {
        let numeric = !k.is_empty() && k.chars().all(|c| c.is_ascii_digit() || "-./#".contains(c));
        if numeric {
            k.chars().filter(char::is_ascii_digit).count()
        } else {
            0
        }
    };
    if !listed(CODE_CUES, &keys[i]) {
        return false;
    }
    let rest = &keys[i + 1..];
    let Some(first) = rest.iter().take(CODE_REACH).position(|k| digits(k) > 0) else {
        return false;
    };
    let run = rest[first..].iter().map(digits).take_while(|&d| d > 0);
    run.sum::<usize>() >= 3
}

/// A name after a name cue, a self-introduction, a title or a contact verb (CARD-005).
fn named(words: &[&str], keys: &[String], i: usize) -> bool {
    let after = |len: usize| {
        let rest = keys.get(i + len..).unwrap_or_default();
        let skip = rest.iter().take_while(|k| listed(ARTICLES, k)).count();
        keys.get(i + len + skip).map(String::as_str)
    };
    let capital = |len: usize| words.get(i + len).is_some_and(|w| capitalised(w));
    let cue = |cues: &str| cue_at(keys, i, cues);
    let asked = cue(NAME_CUES)
        .and_then(after)
        .is_some_and(|k| !listed(EVERYDAY, k));
    let intro =
        cue(SELF_CUES).is_some_and(|len| keys.get(i + len).is_some_and(|k| !listed(COMMON, k)));
    let titled = cue(CAP_CUES).is_some_and(capital);
    let verb = listed(VERBS, &keys[i])
        && (capital(1) || after(1).is_some_and(|n| n == "me" || n == "us" || listed(ROLES, n)));
    asked || intro || titled || verb
}

/// A street number: up to 6 digits before a street word, or 3 to 6 before a capitalised word.
fn street(words: &[&str], keys: &[String], i: usize) -> bool {
    let k = keys[i].as_str();
    let digits = !k.is_empty() && k.len() <= 6 && k.chars().all(|c| c.is_ascii_digit());
    let worded = (1..=4).any(|n| keys.get(i + n).is_some_and(|s| listed(STREET_WORDS, s)));
    let named = k.len() >= 3 && words.get(i + 1).is_some_and(|w| capitalised(w));
    digits && (worded || named)
}

/// Mail boxes, which put their number right after.
const MAIL_BOXES: &str = "po box|p.o box|p o box|post office box|apartado postal|apartado";
/// Spanish street words, which come before the street's name and number.
const LEADING_STREETS: &str = "calle avenida camino";
/// Words that end a street's name: what follows them is a count, not its number.
const NOT_A_STREET_NAME: &str = "con hay tiene tengo son hace que y";

/// An address written word first, from word `i`: a mail box and its number ("PO Box 4521"), or a
/// Spanish street word with a number of up to 6 digits within 4 words ("Calle de la Luna 45",
/// "Avenida Juarez 1200"); "breaker box 3" and "la calle con 3 metros" stay (CARD-008, L-2968).
fn word_first_street(keys: &[String], i: usize) -> bool {
    let number =
        |k: &String| !k.is_empty() && k.len() <= 6 && k.chars().all(|c| c.is_ascii_digit());
    let mail = cue_at(keys, i, MAIL_BOXES).is_some_and(|len| keys.get(i + len).is_some_and(number));
    let named = || {
        let mut rest = keys[i + 1..].iter().take(4);
        rest.find(|k| number(k) || listed(NOT_A_STREET_NAME, k))
            .is_some_and(number)
    };
    mail || (listed(LEADING_STREETS, &keys[i]) && named())
}

/// A domain-shaped word ("example.com", "pat.lee"): 2 or more letters or digits, a dot, then 2
/// or more letters; "a.m.", "e.g." and "3.5" are not domains (CARD-008).
fn domain(key: &str) -> bool {
    let host = key.split('/').next().unwrap_or_default();
    let parts: Vec<&str> = host.split('.').collect();
    parts.windows(2).any(|p| {
        p[0].chars().filter(|c| c.is_alphanumeric()).count() >= 2
            && p[1].chars().take(2).filter(|c| c.is_alphabetic()).count() == 2
    })
}

/// A digit, or the letter O typed for a zero ("555 O142").
fn digit_like(c: char) -> bool {
    c.is_ascii_digit() || c == 'o'
}

/// Three number words in a row, or 7 or more digits and number words, from word `i` (CARD-008).
/// A word is cut into number words at any punctuation, so "nine,two,eight" and "nine-two-eight"
/// are three (D-7426, Hermes L-2672).
fn number_run(keys: &[String], i: usize) -> bool {
    let (mut words, mut digits) = (0, 0);
    for k in &keys[i..] {
        let parts: Vec<&str> = k.split(|c: char| !c.is_alphanumeric()).collect();
        if parts.iter().all(|p| listed(NUMBER_WORDS, p)) {
            words += parts.len();
        } else if k.chars().any(|c| c.is_ascii_digit())
            && k.chars().all(|c| digit_like(c) || "()-+./#".contains(c))
        {
            digits += k.chars().filter(|&c| digit_like(c)).count();
        } else if k.chars().filter(char::is_ascii_digit).count() >= 7 {
            return true;
        } else if !k.is_empty() {
            break;
        }
        if words >= 3 || words + digits >= 7 {
            return true;
        }
    }
    false
}
