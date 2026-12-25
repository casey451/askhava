//! The final plain-code gate every job card passes last (CARD-008; CARD-005, PRIV-006, D-202).
//!
//! The text was already scrubbed (AI-002) or written by the AI from scrubbed words (AI-019); this
//! gate is the last, plain-code check before a business sees it. In each sentence, the first word
//! shaped like a contact removes that word and the rest of the sentence: a name after "ask for",
//! "talk to", "I'm", "this is" or a contact verb; a contact phrase ("text me", "my number"); an
//! email, link, domain or spelled email; a street number; three number words in a row; 7 or
//! more digits, however spaced, a Spanish teen or ten counting two (D-7653); or a code cue ("gate code", "pin") with a run of 3 or more digits
//! within three words after it, however spaced ("Gate code is 4 4 1 2", D-2622). Lines stay
//! lines, so each card field is gated on its own line.
//! The gate repeats until nothing changes, so running it twice changes nothing (TD-CARD-11).
//!
//! Each pass then removes every phrase on `catalog`'s carrier-restricted list (whole words, any
//! case, read through `catalog::api`, CARD-010, D-492) and logs each removal with the list entry
//! that matched, never the text around it (D-485). The contact cut runs first, so a domain holding
//! a listed word ("joes.beer.biz") is cut whole before the list could split it. Words are matched
//! as a reader sees them, through `core`'s `visible_text` (D-7425); the text kept is as written.

use laftly_catalog::api::{RESTRICTED_WORDS, same_phrase};
use laftly_core::api::{fold_text, is_invisible, spoken_digits, visible_text};

use crate::split_domain::{ADDED_WORD_ENDINGS, WORD_ENDINGS};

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
const CODE_CUES: &str = "code codigo código gate pin clave portón porton";
/// The cues that also name the thing itself: "New gate 1,500 plus tax" (D-7641).
const GATES: &str = "gate portón porton";
/// Words after a [`CODE_CUES`] cue within which the code's digits may start.
const CODE_REACH: usize = 3;
/// Words that may stand between a cue and a code with a comma ("clave del portón 4,412"); so
/// may a lone sign ("gate code # 4,412"); after any other word it is an amount (D-7641).
const CODE_LINKS: &str =
    "is es number número numero no the to for del de la el door puerta be now will";
/// Domain endings hardly any sentence starts with, so after a full stop they still spell a domain
/// (D-3021, D-7641).
pub(crate) const HOST_ENDINGS: [&str; 9] =
    ["com", "org", "biz", "io", "edu", "xyz", "dev", "ly", "gg"];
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
            let place = &spans[i..i + phrase.len()];
            let free = !cut[i..i + phrase.len()].contains(&true)
                && place.windows(2).all(|p| same_phrase(&line[p[0].1..p[1].0]));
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
    let mut places = Vec::new();
    for (&(start, end), _) in spans.iter().zip(&cut).filter(|(_, c)| **c) {
        out.push_str(&line[from..start]);
        places.push(out.len());
        from = end;
    }
    out.push_str(&line[from..]);
    tidy_places(&out, &places)
}

/// `line` with only the stretch around each removal in `places` tidied ([`tidy`]): from the word
/// before it to the word after it; all other text stays as written (CARD-010, L-2952).
fn tidy_places(line: &str, places: &[usize]) -> String {
    let tokens = token_spans(line);
    let word = |t: &&(usize, usize)| line[t.0..t.1].contains(char::is_alphanumeric);
    let mut stretches: Vec<(usize, usize)> = Vec::new();
    for &place in places {
        let before = &tokens[..tokens.partition_point(|t| t.0 < place)];
        let after = &tokens[tokens.partition_point(|t| t.1 <= place)..];
        let whole = |t: &&(usize, usize)| word(t) && !fragment(&line[t.0..t.1]);
        let start = before.iter().rev().find(whole).map_or(0, |t| t.0);
        let end = after.iter().find(word).map_or(line.len(), |t| t.1);
        match stretches.last_mut().filter(|last| start <= last.1) {
            Some(last) => last.1 = end,
            None => stretches.push((start, end)),
        }
    }
    let mut out = String::new();
    let mut from = 0;
    for (start, end) in stretches {
        out.push_str(&line[from..start]);
        out.push_str(&tidy(&line[start..end]));
        from = end;
    }
    out.push_str(&line[from..]);
    out.trim().to_owned()
}

/// The byte ranges of the tokens of `line`, cut at white space.
fn token_spans(line: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    for piece in line.split_inclusive(char::is_whitespace) {
        let token = piece.trim_end();
        if !token.is_empty() {
            spans.push((at, at + token.len()));
        }
        at += piece.len();
    }
    spans
}

/// Whether a removal left only the front of `token` ("e-" from "e-cigarette").
fn fragment(token: &str) -> bool {
    token.trim_end_matches(['.', '!', '?']).ends_with('-')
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
        if !fragment(token) && token.chars().any(char::is_alphanumeric) {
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
        listed(NUMBER_WORDS, k)
            || (!k.is_empty() && k.chars().all(|c| !c.is_alphabetic()))
            || spanish_pair(std::slice::from_ref(k), 0).is_some()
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
pub(crate) fn key(word: &str) -> String {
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
        || word_first_street(words, keys, i)
        || number_run(words, keys, i)
        || code_run(words, keys, i)
}

/// A code cue at word `i` followed, within [`CODE_REACH`] words, by a run of code words
/// ([`code_digits`]) holding 3 or more digits ("gate code 44 12"; "error code 41" and "code E4"
/// stay). One number word and one 2-digit word are a count and a size ("two 10 foot panels")
/// (CARD-008, D-2622, D-7641). A word with a comma is an amount and ends the run after a bare
/// gate, after "to code" (building rules, [`rules_cue`]) and after any word that is no
/// [`CODE_LINKS`] ("Code upgrade 1,200"). A number of up to 3 digits before a measure ends it
/// after a bare gate ("Porton corredizo 600 kg"); 4 digits are a code's size, and so is a number
/// that goes on from other digits ("gate 44 12 ft") or stands before one of [`TIMES`].
fn code_run(words: &[&str], keys: &[String], i: usize) -> bool {
    let cue = |n: usize| keys.get(n).is_some_and(|k| listed(CODE_CUES, k));
    let bare = listed(GATES, &keys[i]) && !cue(i + 1);
    let commas = !bare && !rules_cue(words, keys, i);
    let link = |n: usize| keys[n].is_empty() || cue(n) || listed(CODE_LINKS, &keys[n]);
    let amount =
        |start: usize, n: usize| keys[n].contains(',') && !(commas && (i + 1..start).all(link));
    let measured = |n: usize| {
        bare && keys[n].chars().filter(char::is_ascii_digit).count() < 4
            && !words[n].ends_with(['.', ',', ';', ':'])
            && !keys[n - 1].starts_with(|c: char| c.is_ascii_digit())
            && keys
                .get(n + 1)
                .is_some_and(|next| listed(MEASURES, next) && !listed(TIMES, next))
    };
    cue(i)
        && (i + 1..=i + CODE_REACH).any(|start| {
            let run: Vec<usize> = (start..keys.len())
                .take_while(|&n| !amount(start, n) && !measured(n))
                .map_while(|n| code_digits(words, keys, n))
                .collect();
            let counted = run.len() == 2 && run[1] == 2 && listed(NUMBER_WORDS, &keys[start]);
            run.first() > Some(&0) && run.iter().sum::<usize>() >= 3 && !counted
        })
}

/// Whether the "code" at word `i` is the building rules: "to code", "per code", "según código".
/// "A code" is a gate's, but "a código" is "to code". So is any "code" that ends its clause with a
/// comma ("to city code, 1,500 extra"), unless a gate or a door comes right before it
/// (D-7641, L-2958).
fn rules_cue(words: &[&str], keys: &[String], i: usize) -> bool {
    let before = match keys[i].as_str() {
        "code" => "to per",
        "codigo" | "código" => "a según segun",
        _ => return false,
    };
    let last = i.checked_sub(1).map(|n| keys[n].as_str());
    let door = last.is_some_and(|k| listed(CODE_CUES, k) || listed("door puerta", k));
    last.is_some_and(|k| listed(before, k)) || (words[i].ends_with(',') && !door)
}

/// The [`MEASURES`] of time: "gate 412 hours 8 to 5" is a code and its hours (D-7641).
const TIMES: &str = "hour hours hr hrs min minutes day days week weeks month months year years hora horas día días dia dias semana semanas mes meses";

/// Words that make the number before them a measure, not a code or a house number.
const MEASURES: &str = "ft feet foot sq square yd yds yard yards inch inches mile miles lb lbs kg gal gallon gallons hour hours hr hrs min minutes day days week weeks month months year years amp amps volt volts watt watts vatio vatios btu psi pie pies pulgada pulgadas metro metros yarda yardas libra libras galón galones milla millas hora horas día días dia dias semana semanas mes meses total dollars dólares";

/// The digits word `n` adds to a code: digits joined by `-./#,`, a number word counting one, or
/// none for any other word, which ends the code (D-3316, D-7641, L-2958). An amount with a
/// comma is no code after a "$" or before a measure ("$1,200", "code 4,000 sq ft"). "o", also
/// Spanish for "or", adds nothing and is passed over only between single digits, so "4 o 1 2" is
/// a code and "41 o 42" is not.
fn code_digits(words: &[&str], keys: &[String], n: usize) -> Option<usize> {
    let k = keys.get(n).filter(|k| !k.is_empty())?;
    if k == "o" {
        let single = |m: usize| {
            keys.get(m)
                .is_some_and(|k| k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()))
        };
        return (single(n - 1) && single(n + 1)).then_some(0);
    }
    let measured = || keys.get(n + 1).is_some_and(|next| listed(MEASURES, next));
    if k.contains(',') && (words[n].contains('$') || measured()) {
        return None;
    }
    let parts = k.split(|c| "-./#,".contains(c)).filter(|p| !p.is_empty());
    parts
        .map(|p| match p.chars().all(|c| c.is_ascii_digit()) {
            true => Some(p.len()),
            false => listed(NUMBER_WORDS, p).then_some(1),
        })
        .sum()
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

/// Words after an ROC license number that are its class or say what the license is; a class with
/// a digit ("K-11", "CR-37") needs no entry (D-7641).
const LICENSE_WORDS: &str = "a b class clase licensed bonded insured";

/// A street number: up to 6 digits before a street word, or 3 to 6 before a capitalised word. A
/// price with "$" that ends its clause is none before a capitalised word ("$150. City
/// inspection"), but before a street word it is one ("$4521 Test Street"). A license number right
/// after "ROC" is none before its class ("ROC #312345 K-11") (D-7641).
fn street(words: &[&str], keys: &[String], i: usize) -> bool {
    let k = keys[i].as_str();
    let digits = !k.is_empty() && k.len() <= 6 && k.chars().all(|c| c.is_ascii_digit());
    let worded = (1..=4).any(|n| keys.get(i + n).is_some_and(|s| listed(STREET_WORDS, s)));
    let dollars = words[i].contains('$');
    let priced = dollars && words[i].ends_with(['.', ',', ';']);
    let class = |n: &String| n.contains(|c: char| c.is_ascii_digit()) || listed(LICENSE_WORDS, n);
    let license = i > 0 && keys[i - 1] == "roc" && keys.get(i + 1).is_some_and(class);
    let named =
        !priced && !license && k.len() >= 3 && words.get(i + 1).is_some_and(|w| capitalised(w));
    (digits && (worded || named)) || (!dollars && odd_street(words, keys, i))
}

/// Street words that are also everyday words ("a 200A service in place").
const LOOSE_STREETS: &str = "drive way place court circle loop";

/// Letters that make a number a measure: volts, watts, kelvins, pounds, gallons and the like.
const UNIT_LETTERS: &str = "vwkglpfmhsx";

/// A house number with a unit letter ("4521a", "4521-b"), as the number and the letter.
fn lettered(k: &str) -> Option<(&str, char)> {
    let letter = k.chars().last().filter(char::is_ascii_lowercase)?;
    let number = k.strip_suffix(letter)?;
    let number = number.strip_suffix('-').unwrap_or(number);
    ((1..=6).contains(&number.len()) && number.chars().all(|c| c.is_ascii_digit()))
        .then_some((number, letter))
}

/// Whether a lettered number is a house number even before a street in small letters: 4 digits,
/// or 3 that are no round size ("452b"), and never with a unit's letter ("208v", "200a").
fn surely_house((number, letter): (&str, char)) -> bool {
    let sized = UNIT_LETTERS.contains(letter) || (letter == 'a' && number.len() < 4);
    !sized && (number.len() >= 4 || (number.len() == 3 && !number.ends_with(['0', '5'])))
}

/// A house number with a unit letter ("4521A Test St") or written as a range ("120-122 Test St")
/// from word `i`, with a named street within 4 words. Amps, days and prices have these shapes too
/// ("a 208V feed from the street", "2-3 days"), so those need their street in capitals, and
/// none goes before a measure or a "box" (CARD-005, D-7641, L-2962).
fn odd_street(words: &[&str], keys: &[String], i: usize) -> bool {
    let k = keys[i].as_str();
    let digits = |p: &str| (1..=6).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit());
    let range = k
        .split_once('-')
        .filter(|(low, high)| digits(low) && digits(high) && low.len().min(high.len()) >= 2);
    if lettered(k).is_none() && range.is_none() {
        return false;
    }
    let capital = |n: usize| words.get(i + n).is_some_and(|w| capitalised(w));
    let plain = |n: usize, street: &str| match range {
        Some((low, high)) => {
            n <= 2 && low.len().min(high.len()) >= 3 && !listed(LOOSE_STREETS, street)
        }
        None => lettered(k).is_some_and(|house| {
            surely_house(house)
                && (!listed(LOOSE_STREETS, street) || (house.0.len() >= 4 && n == 2))
        }),
    };
    (1..=4)
        .take_while(|&n| n == 1 || keys.get(i + n - 1).is_some_and(|k| !listed(MEASURES, k)))
        .any(|n| {
            keys.get(i + n).is_some_and(|s| {
                (n > 1 || listed(LEADING_STREETS, s))
                    && s != "box"
                    && listed(STREET_WORDS, s)
                    && ((capital(1) && capital(n)) || plain(n, s))
            })
        })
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
/// A number with a unit's letter needs the street and its name in capitals ("Calle Luna 4521K",
/// never "en la calle luces 3000K", D-7641).
fn word_first_street(words: &[&str], keys: &[String], i: usize) -> bool {
    let number = |n: usize| {
        let k = keys[n].as_str();
        let capital = capitalised(words[i]) && capitalised(words[n - 1]);
        (!k.is_empty() && k.len() <= 6 && k.chars().all(|c| c.is_ascii_digit()))
            || lettered(k).is_some_and(|house| {
                surely_house(house) || (n > i + 1 && capital && house.0.len() >= 3)
            })
    };
    let mail =
        cue_at(keys, i, MAIL_BOXES).is_some_and(|len| i + len < keys.len() && number(i + len));
    let named = || {
        (i + 1..keys.len().min(i + 5))
            .find(|&n| number(n) || listed(NOT_A_STREET_NAME, &keys[n]))
            .is_some_and(number)
    };
    mail || (listed(LEADING_STREETS, &keys[i]) && named())
}

/// A domain-shaped word ("x.com", "example.com", "pat.lee"): 1 or more letters or digits, a dot,
/// then 2 or more letters; "a.m.", "e.g." and "3.5" are not domains (CARD-008, D-1025, D-7641).
/// One character before the dot is a host only as the word's first letter ("a.m.to" and "A.C.unit"
/// are abbreviations, "p.ej." is Spanish for "e.g.", "1.Remove" a step) or before one of
/// [`HOST_ENDINGS`] (L-2963). Every part between slashes is read, but after a slash only a listed ending counts ("photos/example.com",
/// never "3/4in.PVC", L-2967).
fn domain(key: &str) -> bool {
    key.split('/')
        .enumerate()
        .any(|(at, host)| host_shaped(host, at == 0))
}

/// [`domain`] for one part of a word between slashes, `leads` for the first.
fn host_shaped(host: &str, leads: bool) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    labels.windows(2).enumerate().any(|(n, p)| {
        let ending: String = p[1].chars().take_while(|c| c.is_alphabetic()).collect();
        let first_letter =
            leads && n == 0 && p[0].chars().all(char::is_alphabetic) && p != ["p", "ej"];
        let host = match p[0].chars().filter(|c| c.is_alphanumeric()).count() {
            0 => false,
            1 => first_letter || HOST_ENDINGS.contains(&ending.as_str()),
            _ => true,
        };
        let listed = || {
            let lists = [&HOST_ENDINGS[..], &WORD_ENDINGS, &ADDED_WORD_ENDINGS];
            lists.iter().any(|list| list.contains(&ending.as_str()))
        };
        host && ending.chars().count() >= 2 && (leads || listed())
    })
}

/// A digit, or the letter O typed for a zero ("555 O142").
fn digit_like(c: char) -> bool {
    c.is_ascii_digit() || c == 'o'
}

/// Three number words in a row, or 7 or more digits and number words, from word `i` (CARD-008).
/// A word is read part by part ([`number_parts`]), so "nine,two,eight" is three words and
/// "five-5-five-0142" seven digits (D-7426, Hermes L-2672, L-2961). Spanish teens and tens add
/// their digits and no word ([`spanish_pair`]); beside one, "o" is "or" and ends the run when no number follows the range
/// ([`range_ends`]), and so does a "%" after it ("treinta o cuarenta", "veinte %, treinta %", D-7653).
fn number_run(raw: &[&str], keys: &[String], i: usize) -> bool {
    // A lone sign starts no run: the run of the next word is the same one (L-2964).
    if keys[i].is_empty() {
        return false;
    }
    let (mut words, mut digits) = (0, 0);
    for (n, k) in keys.iter().enumerate().skip(i) {
        if k.chars().filter(char::is_ascii_digit).count() >= 7 {
            return true;
        }
        // Read from word `i` on, so the "dos" of "y dos tres" starts a run as it always has.
        let pair = |n: usize| spanish_pair(&keys[i..], n - i);
        let beside = || pair(n + 1).is_some() || (n > i && pair(n - 1).is_some());
        if k == "o" && beside() && range_ends(raw, keys, n + 1) {
            break;
        }
        let spanish = pair(n);
        match spanish.or_else(|| number_parts(k, keys.get(n + 1))) {
            Some((said, typed)) => (words, digits) = (words + said, digits + typed),
            None if k.is_empty() => {}
            None => break,
        }
        if words >= 3 || words + digits >= 7 {
            return true;
        }
        let percent = |n: usize| raw.get(n).is_some_and(|w| w.contains('%'));
        let alone = |n: usize| keys.get(n).is_some_and(String::is_empty);
        if spanish.is_some() && (percent(n) || (percent(n + 1) && alone(n + 1))) {
            break;
        }
    }
    false
}

/// Whether the number at word `at` ends its clause or no number follows it ("treinta o cuarenta y
/// cinco minutos"): a range stops there, while "cinco o catorce dos" goes on spelling a phone number with "o" for zero
/// (D-7653).
fn range_ends(raw: &[&str], keys: &[String], at: usize) -> bool {
    if raw.get(at).is_some_and(|w| w.ends_with([',', ';', '.'])) {
        return true;
    }
    let counts = |n: usize| {
        let typed = |k: &String| {
            k != "o" && number_parts(k, keys.get(n + 1)).is_some_and(|sum| sum != (0, 0))
        };
        spanish_pair(keys, n).is_some() || keys.get(n).is_some_and(typed)
    };
    let joined = keys.get(at + 1).is_some_and(|k| k == "y") && counts(at + 2);
    !counts(if joined { at + 3 } else { at + 1 })
}

/// What Spanish number word `n` adds to a run, as words and digits, where [`NUMBER_WORDS`] alone
/// would miss it (PICK-007, D-7653, amends D-7641): the two digits `core`'s `spoken_digits` gives
/// a teen or a ten ("doce", "treinta"), nothing for the "y" and the unit of "treinta y cinco", and
/// a second digit for "diez". Words joined by a mark ("noventa-y-dos") are read together. `None`
/// for any other word.
pub(crate) fn spanish_pair(keys: &[String], n: usize) -> Option<(usize, usize)> {
    let key = keys.get(n).filter(|k| k.chars().all(|c| !c.is_numeric()))?;
    if key.chars().all(char::is_alphabetic) {
        let near = &keys[n.saturating_sub(2)..keys.len().min(n + 2)];
        let near: Vec<String> = near.iter().map(|k| fold_text(k)).collect();
        let words: Vec<&str> = near.iter().map(String::as_str).collect();
        return pair_at(&words, n.min(2)).filter(|&added| added != (1, 0));
    }
    let joined = fold_text(key);
    let parts = joined.split(|c: char| !c.is_alphanumeric());
    let parts: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let added: Option<Vec<_>> = (0..parts.len()).map(|i| pair_at(&parts, i)).collect();
    let added = added.filter(|all| all.iter().any(|&one| one != (1, 0)))?;
    let sum = |sum: (usize, usize), one: &(usize, usize)| (sum.0 + one.0, sum.1 + one.1);
    Some(added.iter().fold((0, 0), sum))
}

/// [`spanish_pair`] for word `i` of folded `words`; `(1, 0)` for a word [`NUMBER_WORDS`] counts.
/// The English teens stay out, as before.
fn pair_at(words: &[&str], i: usize) -> Option<(usize, usize)> {
    let word = *words.get(i)?;
    match spoken_digits(words, i)? {
        0 => Some((0, 0)),
        _ if word == "diez" => Some((1, 1)),
        _ if listed(NUMBER_WORDS, word) => Some((1, 0)),
        digits => (!word.ends_with("teen")).then_some((0, digits)),
    }
}

/// Signs that make a word a price, a share or a measure, never part of a phone number.
const MEASURE_SIGNS: &str = "$%'\"\u{201d}\u{2032}\u{2033}\u{d7}\u{b0}=";

/// The number words and the digits in `k`, cut at any punctuation, or none when a part is neither
/// or `k` is an amount or a time ([`amount_or_time`]). `next` is the word after it: "555,123" is
/// a thousands amount until 4 digits follow ("555,123 4567") (D-1025, D-7641, L-2966).
fn number_parts(k: &str, next: Option<&String>) -> Option<(usize, usize)> {
    let typed = k.chars().any(|c| c.is_ascii_digit());
    let phone = || {
        let area = k.starts_with(|c: char| ('2'..='9').contains(&c));
        let grouped = k.len() == 7 && k.find(',') == Some(3) && !k.ends_with("000");
        let last = |n: &String| n.len() == 4 && n.chars().all(|c| c.is_ascii_digit());
        area && grouped && next.is_some_and(last)
    };
    if typed && (k.contains(|c| MEASURE_SIGNS.contains(c)) || (amount_or_time(k) && !phone())) {
        return None;
    }
    let mut counts = None;
    for part in k.split(|c: char| !c.is_alphanumeric()) {
        let (words, digits) = counts.unwrap_or((0, 0));
        counts = match part {
            "" => continue,
            p if typed && p.chars().all(digit_like) => Some((words, digits + p.len())),
            p if listed(NUMBER_WORDS, p) => Some((words + 1, digits)),
            _ => return None,
        };
    }
    counts
}

/// Whether `k` holds an amount with a thousands comma ("1,200", "900-1,200.50") or a clock time
/// ("8:30-4:30").
fn amount_or_time(k: &str) -> bool {
    let number = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let amount = |p: &str| {
        let mut groups = p.split('.').next().unwrap_or_default().split(',');
        let first = groups.next().is_some_and(|g| number(g) && g.len() <= 3);
        let mut rest = groups.peekable();
        first && rest.peek().is_some() && rest.all(|g| number(g) && g.len() == 3)
    };
    let time = |p: &str| {
        p.split_once(':').is_some_and(|(hour, rest)| {
            number(hour)
                && hour.parse().is_ok_and(|h: u8| h <= 24)
                && rest
                    .split(':')
                    .all(|m| number(m) && m.len() == 2 && m < "60")
        })
    };
    k.split(|c| "-\u{2013}\u{2014}+/()#".contains(c))
        .any(|p| amount(p) || time(p))
}
