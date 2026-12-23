//! Cuts phone-shaped numbers, emails, handles, links, domains and gate codes.
//!
//! Requirements: AI-002, AI-020.

use super::Token;
use super::words::{
    AT_WORDS, CODE_CUES, CODE_REACH, CONNECTORS, DOT_WORDS, KEYCAP_MARKS, MULTIPLIERS,
    NUMBER_WORDS, PHONE_LENGTHS, SPOKEN_SEPARATORS, TLDS,
};

/// Emails, @handles, links, bare domains and any token holding 7 or more digits (AI-002, AI-020).
pub(super) fn mark_contacts(tokens: &[Token], cut: &mut [bool]) {
    for (i, t) in tokens.iter().enumerate() {
        let k = t.key.as_str();
        let email = k.find('@').is_some_and(|at| at > 0 || k.len() > 1);
        let digits = k.chars().filter(char::is_ascii_digit).count();
        if email || is_link(k) || digits >= 7 {
            cut[i] = true;
        }
    }
}

fn is_link(key: &str) -> bool {
    key.contains("://") || key.starts_with("www.") || is_domain(key)
}

/// A bare domain such as `example.com/x`: dotted labels ending in a known top-level domain.
fn is_domain(key: &str) -> bool {
    let host = key.split('/').next().unwrap_or_default();
    let labels: Vec<&str> = host.split('.').collect();
    let well_formed = labels
        .iter()
        .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'));
    labels.len() >= 2
        && well_formed
        && labels[0].chars().any(char::is_alphabetic)
        && labels.last().is_some_and(|tld| TLDS.contains(tld))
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
/// top-level domain is a dot only in a run with an at ("steve at gmail . com", D-4765). A guarded
/// age word is never marked ("I'm 12. At example.com" keeps "I'm 12.", INT-038, D-6166).
pub(super) fn mark_spelled_emails(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let key = |i: usize| tokens.get(i).map_or("", |t| t.key.as_str());
    let mut mark = |range: std::ops::RangeInclusive<usize>| {
        for k in range.filter(|&k| !guard[k]) {
            cut[k] = true;
        }
    };
    for i in 0..tokens.len() {
        if i > 0
            && tokens[i].text == "."
            && TLDS.contains(&key(i + 1))
            && let Some(start) = at_run_start(tokens, i - 1)
        {
            mark(start..=i + 1);
        }
        let dotted = DOT_WORDS.contains(&key(i)) && TLDS.contains(&key(i + 1)) && i > 0;
        if dotted {
            mark(i - 1..=i + 1);
            let mut j = i - 1;
            while j >= 2 && (DOT_WORDS.contains(&key(j - 1)) || AT_WORDS.contains(&key(j - 1))) {
                mark(j - 2..=j - 1);
                j -= 2;
            }
        }
        if AT_WORDS.contains(&key(i)) && i > 0 && is_domain(key(i + 1)) {
            mark(i - 1..=i + 1);
        }
        let spaced_at = key(i) == "@" || key(i).strip_prefix('@').is_some_and(is_domain);
        if spaced_at && i > 0 {
            mark(i - 1..=(i + 1).min(tokens.len() - 1));
        }
    }
}

/// Where the spelled address ending at the label `end` starts, walking back over labels joined by
/// "at", "arroba", `@`, "dot", "punto" or a lone "."; `None` when no at or `@` is in the run, since
/// the top-level domains hold everyday words ("the AC died . me and my husband"; AI-020, D-4765).
fn at_run_start(tokens: &[Token], end: usize) -> Option<usize> {
    let at = |t: &Token| AT_WORDS.contains(&t.key.as_str()) || t.key == "@";
    let dot = |t: &Token| DOT_WORDS.contains(&t.key.as_str()) || t.text == ".";
    let (mut start, mut seen) = (end, tokens[end].key.contains('@'));
    while start >= 2 && (at(&tokens[start - 1]) || dot(&tokens[start - 1])) {
        seen |= at(&tokens[start - 1]);
        start -= 2;
    }
    seen.then_some(start)
}

/// The number after "gate code", "code", "pin", "código" or "clave": the first digit-spelling
/// token within three words and every one right after it, when the run holds 3 or more digits
/// ("Gate code is 4 4 1 2", "gate code 44 12"; "error code 41" stays) (AI-002, D-2622). Its reach
/// crosses sentence ends ("Gate code? Yes. 4821", D-6102), but a guarded age word ends it ("Gate
/// code? I'm 12, 13 next month" keeps every word; INT-038, D-6090).
pub(super) fn mark_codes(tokens: &[Token], guard: &[bool], cut: &mut [bool]) {
    let digits_of = |j: usize| digit_form(&tokens[j].key).map_or(0, |d| d.len());
    for (c, t) in tokens.iter().enumerate() {
        if !CODE_CUES.contains(&t.key.as_str()) {
            continue;
        }
        let near = c + 1..tokens.len().min(c + 1 + CODE_REACH);
        let Some(first) = near
            .into_iter()
            .take_while(|&j| !guard[j])
            .find(|&j| digits_of(j) > 0)
        else {
            continue;
        };
        let end = (first..tokens.len())
            .find(|&j| digits_of(j) == 0 || guard[j])
            .unwrap_or(tokens.len());
        if (first..end).map(digits_of).sum::<usize>() >= 3 {
            cut[first..end].fill(true);
        }
    }
}
