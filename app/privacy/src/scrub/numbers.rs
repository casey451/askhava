//! Cuts phone-shaped numbers, emails, handles, links, domains and gate codes.
//!
//! Requirements: AI-002, AI-020.

use std::ops::Range;

use super::Token;
use super::words::{
    AT_ENDINGS, AT_WORDS, BARE_CUES, CODE_CUES, CODE_LINKS, CODE_REACH, CONNECTORS, DOT_MARKS,
    DOT_WORDS, EVERYDAY_ENDINGS, KEYCAP_MARKS, LOCAL_JOINERS, MEASURES, MULTIPLIERS, NOT_A_CODE,
    NUMBER_WORDS, PHONE_LENGTHS, PLAIN_ENDINGS, PLURAL_CUES, SPOKEN_SEPARATORS, TLDS, WORD_ENDINGS,
};

/// Emails, @handles, links, bare domains and any token holding 7 or more digits (AI-002, AI-020).
pub(super) fn mark_contacts(tokens: &[Token], cut: &mut [bool]) {
    for (i, t) in tokens.iter().enumerate() {
        let k = t.key.as_str();
        let email = k.find('@').is_some_and(|at| at > 0 || k.len() > 1);
        let digits = k.chars().filter(char::is_ascii_digit).count();
        if email || is_link(t) || digits >= 7 {
            cut[i] = true;
        }
    }
}

fn is_link(t: &Token) -> bool {
    t.key.contains("://") || t.key.starts_with("www.") || typed_domain(t)
}

/// Whether the typed word holds a bare domain ([`domain_with`]). A [`WORD_ENDINGS`] ending counts
/// only in small letters ("example(dot)shop" too) or in a word all in capitals, so a sentence typed with no space after its
/// full stop ("in the garage.Shop vac", "the plug sparks.TV is dead") keeps its words (L-0891).
fn typed_domain(t: &Token) -> bool {
    let cased = || {
        let mut words = t.text.split(|c: char| !c.is_alphanumeric()).skip(1);
        !t.text.contains(char::is_lowercase) || words.any(|w| WORD_ENDINGS.contains(&w))
    };
    domain_with(&t.key, &[TLDS, PLAIN_ENDINGS]) || (domain_with(&t.key, &[WORD_ENDINGS]) && cased())
}

/// A bare domain such as `example.com/x`, `example.com:8080` or `web=example.com`, whatever the
/// case: the reading after an "at" or `@`, where no sentence ends, so "yahoo.es" is one too.
fn is_domain(key: &str) -> bool {
    domain_with(key, &[TLDS, PLAIN_ENDINGS, WORD_ENDINGS, AT_ENDINGS])
}

/// Whether a part of `key`, cut at the marks that end a host in a link or a list, is dotted labels
/// ending in one of `endings` (L-0893). An [`EVERYDAY_ENDINGS`] word ends none after a mark that
/// also stands between two words, nor before a hyphen ("example.com-call" is one, "broke.us-made"
/// is not).
fn domain_with(key: &str, endings: &[&[&str]]) -> bool {
    let marks = |c: char| "/?#:=,;&()[]'\"!".contains(c);
    let label = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-');
    let mut between = false;
    key.split_inclusive(marks).any(|part| {
        let host = part.trim_end_matches(marks).trim_matches('.');
        let ends = host.rsplit_once('.').is_some_and(|(_, last)| {
            let (ending, hyphen) = last
                .split_once('-')
                .map_or((last, false), |(e, _)| (e, true));
            endings.iter().any(|list| list.contains(&ending))
                && !((between || hyphen) && EVERYDAY_ENDINGS.contains(&ending))
                && !(hyphen && WORD_ENDINGS.contains(&ending))
        });
        between = part.ends_with(|c: char| "/',:;!?".contains(c));
        let first = host.split('.').next().unwrap_or_default();
        ends && first.contains(char::is_alphabetic) && host.split('.').all(label)
    })
}

/// The digits a token spells, mixing digits, separators, keycap marks, number words ("9two8",
/// "twenty-eight") and, beside a digit, "o" for zero and "l" for one ("555-O1l2"), if it spells nothing else (AI-020).
pub(super) fn digit_form(key: &str) -> Option<String> {
    let lookalikes = key.len() == 1 || key.contains(|c: char| c.is_ascii_digit());
    let (mut rest, mut out, mut tens) = (key, String::new(), false);
    while let Some(c) = rest.chars().next() {
        if let Some((word, digits)) = number_word(rest) {
            if tens && digits.len() == 1 {
                out.pop();
            }
            out.push_str(digits);
            tens = digits.len() == 2 && digits.ends_with('0') && digits != "10";
            rest = &rest[word.len()..];
            continue;
        }
        let digit = match c {
            '0'..='9' => Some(c),
            'o' if lookalikes => Some('0'),
            'l' if lookalikes => Some('1'),
            _ if ".-()/+#".contains(c) || KEYCAP_MARKS.contains(&c) => None,
            _ => return None,
        };
        if let Some(d) = digit {
            out.push(d);
            tens = false;
        }
        rest = &rest[c.len_utf8()..];
    }
    (!out.is_empty()).then_some(out)
}

/// The longest number word `rest` starts with ("seventeen" before "seven").
fn number_word(rest: &str) -> Option<(&'static str, &'static str)> {
    NUMBER_WORDS
        .iter()
        .filter(|(w, _)| rest.starts_with(w))
        .max_by_key(|(w, _)| w.len())
        .copied()
}

/// One run of number-spelling tokens: `start..=last`, holding `digits` digits.
struct DigitRun {
    start: usize,
    last: usize,
    digits: usize,
}

/// Runs of number-spelling tokens (separator-only tokens, a spoken "dash", "guion" or "space" and
/// "double"/"triple" between them allowed) that together hold 7 or more digits: a phone number in
/// any spelling (AI-002, AI-020, D-2622). Runs a connector word joins ("928 and 555 and 0142",
/// "nueve dos ocho y cinco cinco cinco y ...") go together when their digits total a phone
/// length, exactly 7, 10 or 11, so "2 and 3 bedrooms" and "the 1200 and 1300 block" keep every
/// word (PRIV-005, D-4765). A guarded age number is never in a run; the rest is judged alone
/// ("I'm 12 928 555 0134" keeps "12", D-6102), and a number that only reaches seven digits with
/// the run after it is not guarded ([`yields`], D-6176).
pub(super) fn mark_digit_runs(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let (mut runs, mut start) = (Vec::new(), 0);
    while start < tokens.len() {
        let (run, end) = digit_run(tokens, guard, start);
        runs.extend(run);
        start = end.max(start + 1);
    }
    for (n, run) in runs.iter().enumerate() {
        if run.digits >= 7 {
            cut[run.start..=run.last].fill(true);
        }
        let mut total = run.digits;
        for (before, after) in runs[n..].iter().zip(&runs[n + 1..]) {
            if total >= 11 || !connected(tokens, before.last, after.start) {
                break;
            }
            total += after.digits;
            if PHONE_LENGTHS.contains(&total) {
                cut[run.start..=after.last].fill(true);
            }
        }
    }
}

/// The digit run that starts at `start`, if one does, and the index of the first token after it.
fn digit_run(tokens: &[Token], guard: &[bool], start: usize) -> (Option<DigitRun>, usize) {
    let (mut end, mut digits, mut last, mut times) = (start, 0, None, 1);
    while end < tokens.len() && !guard[end] {
        let key = tokens[end].key.as_str();
        let repeat = MULTIPLIERS.iter().find(|(w, _)| *w == key);
        match (repeat, digit_form(key)) {
            (Some(&(_, n)), _) => times = n,
            (None, Some(d)) => (digits, last, times) = (digits + d.len() * times, Some(end), 1),
            (None, None) if spoken_gap(key) && last.is_some() => {}
            (None, None) => break,
        }
        end += 1;
    }
    let run = last.map(|last| DigitRun {
        start,
        last,
        digits,
    });
    (run, end)
}

/// A token that may sit inside a digit run: separators only, or a spoken separator (D-2622).
pub(super) fn spoken_gap(key: &str) -> bool {
    key.is_empty() || SPOKEN_SEPARATORS.contains(&key)
}

/// Whether only connector words and separators, with at least one connector, lie between the
/// digit run ending at `last` and the one starting at `next`: digits on both sides (D-4765).
fn connected(tokens: &[Token], last: usize, next: usize) -> bool {
    let between = &tokens[last + 1..next];
    let connector = |t: &Token| CONNECTORS.contains(&t.key.as_str());
    between.iter().any(connector) && between.iter().all(|t| connector(t) || spoken_gap(&t.key))
}

/// "steve at gmail dot com", "steve at gmail.com", "gmail dot com", and a spaced `@` with both
/// its sides ("steve @ gmail.com", "steve @gmail.com") (AI-020, D-2622). A lone "." before a
/// top-level domain is a dot only in a run with an at ("steve at gmail . com", D-4765). Every form
/// is cut from the first label before its at, however the dots there are typed ([`Joins`],
/// L-0896). A guarded age word is never marked ("I'm 12. At example.com" keeps "I'm 12.", INT-038,
/// D-6166).
pub(super) fn mark_spelled_emails(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let joins = Joins::read(tokens);
    // How far the longest run that starts at each token reaches, so a chain is walked once.
    let mut reach = vec![0; tokens.len()];
    for i in 1..tokens.len() {
        if let Some((start, last)) = joins.address(tokens, i) {
            reach[start] = reach[start].max(last + 1).min(tokens.len());
        }
    }
    let mut end = 0;
    for (k, &to) in reach.iter().enumerate() {
        end = end.max(to);
        cut[k] |= k < end && !guard[k];
    }
}

/// Where the run of joined labels ending at each token starts, read once for the whole text.
struct Joins {
    /// Joined by spelled dots alone ("pat dot test").
    dots: Vec<usize>,
    /// Joined by spelled dots, a lone "." ("pat . test"), which also ends a sentence, or a spelled
    /// underscore or dash ("pat underscore test").
    lone: Vec<usize>,
    /// Joined by any dot, "at", "arroba" or `@`.
    any: Vec<usize>,
    /// Whether an at or `@` is one of the joins of `any`.
    at: Vec<bool>,
}

impl Joins {
    fn read(tokens: &[Token]) -> Self {
        let mut joins = Self {
            dots: Vec::with_capacity(tokens.len()),
            lone: Vec::with_capacity(tokens.len()),
            any: Vec::with_capacity(tokens.len()),
            at: Vec::with_capacity(tokens.len()),
        };
        for k in 0..tokens.len() {
            let key = |back: usize| k.checked_sub(back).map_or("", |j| tokens[j].key.as_str());
            // "guion bajo", Spanish for an underscore, is two words.
            let low = k >= 3 && key(1) == "bajo" && LOCAL_JOINERS.contains(&key(2));
            let back = if low { 3 } else { 2 };
            let joint = (k >= back).then(|| &tokens[k - 1]);
            let dot = joint.is_some_and(dot_word);
            let local = low || (k >= 2 && LOCAL_JOINERS.contains(&key(1)));
            let lone = dot || local || joint.is_some_and(|t| t.text == ".");
            let at = joint.is_some_and(|t| AT_WORDS.contains(&t.key.as_str()) || t.key == "@");
            let from = |joined: bool, starts: &[usize]| if joined { starts[k - back] } else { k };
            let (dots, lones, any) = (
                from(dot, &joins.dots),
                from(lone, &joins.lone),
                from(lone || at, &joins.any),
            );
            let seen = at || (lone && joins.at[k - back]);
            joins.dots.push(dots);
            joins.lone.push(lones);
            joins.any.push(any);
            joins.at.push(seen);
        }
        joins
    }

    /// The first and last token of the address whose at or last dot is token `i`, or whose part
    /// around the `@` is ("pat dot test@example.com").
    fn address(&self, tokens: &[Token], i: usize) -> Option<(usize, usize)> {
        let next = tokens.get(i + 1).map_or("", |t| t.key.as_str());
        let key = tokens[i].key.as_str();
        if let Some(start) = self.spelled_domain(tokens, i, next) {
            return Some((start, i + 1));
        }
        if AT_WORDS.contains(&key) {
            // "photos at https://example.com" is a link, not an address.
            let address = is_domain(next) && !next.contains("://");
            return address.then(|| (self.lone[i - 1], i + 1));
        }
        let Some(host) = key.strip_prefix('@') else {
            return key.contains('@').then(|| (self.dots[i], i));
        };
        if is_domain(host) || (host.is_empty() && is_domain(next)) {
            return Some((self.lone[i - 1], i + 1));
        }
        host.is_empty().then(|| (self.dots[i - 1], i + 1))
    }

    /// The first token of the address whose last dot is token `i`, spelled ("gmail dot com") or a
    /// lone "." in a run with an at, since the top-level domains hold everyday words ("the AC died
    /// . me and my husband"; D-4765). Only a run with an at may end in the newer endings ("pat at
    /// example dot shop"); "the red dot store" is a shop (L-0891).
    fn spelled_domain(&self, tokens: &[Token], i: usize, ending: &str) -> Option<usize> {
        let known = TLDS.contains(&ending);
        let plain = known || PLAIN_ENDINGS.contains(&ending);
        let spelled = dot_word(&tokens[i]);
        let at = self.at[i - 1] || tokens[i - 1].key.contains('@');
        let ends =
            plain || (spelled && (WORD_ENDINGS.contains(&ending) || AT_ENDINGS.contains(&ending)));
        if (spelled || tokens[i].text == ".") && at && ends {
            return Some(self.any[i - 1]);
        }
        (spelled && known).then(|| self.dots[i - 1])
    }
}

/// Whether `t` spells a dot: "dot", "punto", "(dot)" or "[dot]" (AI-020, D-2622).
fn dot_word(t: &Token) -> bool {
    DOT_WORDS.contains(&t.key.as_str())
        || (t.key.is_empty() && DOT_MARKS.iter().any(|m| t.text.eq_ignore_ascii_case(m)))
}

/// The number after "gate code", "code", "pin", "código" or "clave": the first digit-spelling
/// token within three words and every one right after it, when the run holds 3 or more digits
/// ("Gate code is 4 4 1 2", "gate code 44 12"; "error code 41" stays) (AI-002, D-2622). A cue joined
/// to its digits or to the word before it is read too ("code:4412", "gate-code 4412"; [`joined_cue`],
/// L-0895), save a size: 3 digits before a measure, or any after a gate or a pin alone ("drive-gate
/// 1200 lb"). A joined gate or pin takes the very next word alone ([`near_code`]). The reach of the
/// others crosses sentence ends ("Gate code? Yes. 4821", D-6102), but a guarded age word ends it
/// ("Gate code? I'm 12, 13 next month" keeps every word; INT-038, D-6090).
pub(super) fn mark_codes(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let digits_of = |j: usize| spelled_digits(&tokens[j].key);
    for (c, t) in tokens.iter().enumerate() {
        let (held, run) = match joined_cue(&t.key) {
            Cue::None => continue,
            Cue::Whole(held) => (held, c + 1..c + 1),
            Cue::Near(held) => (held, near_code(tokens, guard, c)),
            Cue::Open(held) => {
                let reach = if held > 0 { 1 } else { CODE_REACH };
                let first = (c + 1..tokens.len().min(c + 1 + reach))
                    .take_while(|&j| !guard[j])
                    .find(|&j| digits_of(j) > 0)
                    .unwrap_or(c + 1);
                let end = (first..tokens.len())
                    .find(|&j| digits_of(j) == 0 || guard[j])
                    .unwrap_or(tokens.len());
                (held, first..end)
            }
        };
        let digits = held + run.clone().map(digits_of).sum::<usize>();
        let measure = |t: &Token| t.key == "v" || MEASURES.contains(&t.key.as_str());
        let size = (digits == 3 || !t.key.contains("cod"))
            && !CODE_CUES.contains(&t.key.as_str())
            && tokens.get(run.end).is_some_and(measure);
        if digits >= 3 && !size {
            cut[run].fill(true);
            cut[c] |= held > 0;
        }
    }
}

/// The one token after cue `c` that may hold its digits when the cue is a gate or a pin joined to
/// other words, or "porton" typed without its accent ("front-gate 4412", "el porton es 4412"), else
/// none: "fence/gate for $1500", "door/gate model 4400" and "hinge-pin 5/16" are honest, as is
/// a price after the clause ("reparar porton, 350 total"; D-7651).
fn near_code(tokens: &[Token], guard: &[bool], c: usize) -> Range<usize> {
    let verb = tokens[c].key == "porton" && tokens.get(c + 1).is_some_and(|t| t.key == "es");
    let next = c + 1 + usize::from(verb);
    let holds =
        |t: &Token| spelled_digits(&t.key) > 0 && !t.text.contains('$') && !t.key.contains('/');
    let clause = tokens[c].text.ends_with([',', ';', '.', '!']);
    let taken = !clause && tokens.get(next).is_some_and(holds) && !guard[next];
    if taken { next..next + 1 } else { c + 1..c + 1 }
}

/// How many digits `key` spells, alone or behind a [`CODE_LINKS`] word ("is:4412").
fn spelled_digits(key: &str) -> usize {
    let linked = || {
        let (link, rest) = key.split_once([':', '='])?;
        CODE_LINKS.contains(&link).then(|| digit_form(rest))?
    };
    digit_form(key).or_else(linked).map_or(0, |d| d.len())
}

/// What one word says about a code (L-0895).
enum Cue {
    /// Nothing.
    None,
    /// It ends in a cue, or in a cue and this many digits, which the next words may go on with
    /// ("code", "gate-code", "code:44" before "12").
    Open(usize),
    /// As `Open`, for a gate or a pin that is the joined word's only cue: the next word alone.
    Near(usize),
    /// It holds a cue and this many digits, 3 or more, and ends in another word ("code:4412,left").
    Whole(usize),
}

/// Reads `key` part by part, cut at every mark. After a cue the parts that spell digits add up
/// ("PIN=44-12"); a price ("gate:$150"), a clock time ("gate:4:30") or any other word ends them.
/// 4 or more typed digits may also stand right behind the cue ("pin4412"). A cue joined to a
/// number or a [`NOT_A_CODE`] word before it is none ("4-pin", "up-to-code"), and a plural is one
/// only with its digits in the word ("códigos:4412"). One pass, however long the word.
fn joined_cue(key: &str) -> Cue {
    if CODE_CUES.contains(&key) {
        return Cue::Open(0);
    }
    let (mut whole, mut digits, mut mark, mut before) = (0, None, String::new(), "");
    let (mut cues, mut near) = (0, false);
    for part in key.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let word = part.trim_end_matches(|c: char| !c.is_alphanumeric());
        if !word.is_empty() {
            digits = if is_cue(word) {
                cues += 1;
                near = cues == 1 && BARE_CUES.contains(&word);
                let plain = NOT_A_CODE.contains(&before) || digit_form(before).is_some();
                (!plain).then_some(0)
            } else {
                glued(word).or_else(|| more_digits(digits?, near, &mark, word))
            };
            whole = whole.max(digits.unwrap_or(0));
            before = word;
            mark.clear();
        }
        mark.push_str(&part[word.len()..]);
    }
    match digits {
        _ if whole >= 3 && digits != Some(whole) => Cue::Whole(whole),
        Some(0) if PLURAL_CUES.contains(&before) => Cue::None,
        Some(n) if near => Cue::Near(n),
        Some(n) => Cue::Open(n),
        None => Cue::None,
    }
}

/// Whether one part of a joined word is a code cue.
fn is_cue(word: &str) -> bool {
    CODE_CUES.contains(&word) || BARE_CUES.contains(&word) || PLURAL_CUES.contains(&word)
}

/// `digits` read after a cue and those `word` spells behind `mark`; `None` when the word spells none
/// or the mark makes it a price or a time, or, after a gate or a pin (`near`), an amount or a
/// fraction ("gate:1,500", "pin-5/16"). A [`CODE_LINKS`] word right after the cue is passed over
/// ("code:is 4412"), and a code's 4 or more digits may end in a letter that is no unit's
/// ("code:4412A").
fn more_digits(digits: usize, near: bool, mark: &str, word: &str) -> Option<usize> {
    let ends = match (digits, near) {
        (0, _) => "$",
        (_, true) => "$:;,/",
        (_, false) => "$:;",
    };
    if mark.contains(|c: char| ends.contains(c)) {
        return None;
    }
    if digits == 0 && CODE_LINKS.contains(&word) {
        return Some(0);
    }
    let lettered = || {
        let typed =
            word.strip_suffix(|c: char| c.is_ascii_lowercase() && !"vwkglpfmhsx".contains(c))?;
        let code = typed.len() >= 4 && typed.bytes().all(|b| b.is_ascii_digit());
        (!near && code).then(|| typed.to_owned())
    };
    digit_form(word).or_else(lettered).map(|d| digits + d.len())
}

/// How many digits stand right behind a cue in `word`, if 4 or more do and nothing else follows
/// ("pin4412"); a bare gate's are a model's name ("gate4400 opener").
fn glued(word: &str) -> Option<usize> {
    CODE_CUES
        .iter()
        .filter(|cue| !["gate", "portón"].contains(cue))
        .filter_map(|cue| word.strip_prefix(cue))
        .find(|d| d.len() >= 4 && d.bytes().all(|b| b.is_ascii_digit()))
        .map(str::len)
}
