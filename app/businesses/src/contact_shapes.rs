//! Phone numbers and domains written so a plain reading misses them (BIZ-022, PICK-007, PICK-041;
//! D-7653).
//!
//! `about_us` screens the line and the public name with these: a phone number split by any mark
//! ("928/555/0142"), a domain split by spaces or spelled out ("acme . com", "acme dot com") and an
//! email in words ("pat at acme dot com"). They follow the quote gate (`quotes::gate`, D-7641),
//! which `businesses` cannot call. Every reader takes text already folded (`core`'s `fold_text`)
//! and passes over it once.

/// Endings that make a word a domain ("example.us"); "1998.Usually" is not one. The quote gate's
/// fixed list (D-3021, D-7641), which leaves out everyday words (me, app, shop, site, pro).
const DOMAIN_ENDS: &[&str] = &[
    "com", "net", "org", "biz", "us", "co", "info", "io", "edu", "gov", "xyz", "dev", "ai", "tv",
    "cc", "ly", "gg", "mx", "ca", "uk",
];
/// Endings hardly any sentence starts with, so they spell a domain even after a full stop.
const HOST_ENDS: &[&str] = &["com", "org", "biz", "io", "edu", "xyz", "dev", "ly", "gg"];
/// Endings that are also words a sentence starts with; after a full stop they need a small letter
/// or the end of the sentence ("Work is done right. Us locals know it" stays).
const WORD_ENDS: &[&str] = &["net", "us"];
/// Words before a license number ("ROC 312345, 15 years").
const LICENSE_CUES: &[&str] = &["roc", "license", "licence", "licencia", "lic"];
/// Marks drawn like a full stop: inside a word they are one before a [`HOST_ENDS`] ending
/// ("acme\u{B7}com"); between words they are bullets ("Paint \u{2022} TV mounting").
const DOTS: [char; 6] = [
    '\u{B7}', '\u{2022}', '\u{2219}', '\u{22C5}', '\u{2027}', '\u{30FB}',
];

/// `lower` with the letter O typed for a zero read as one: "555 o142" is "555 0142".
pub(crate) fn zeros(lower: &str) -> String {
    let mut out = String::with_capacity(lower.len());
    let mut before = None;
    let mut chars = lower.chars().peekable();
    while let Some(c) = chars.next() {
        let number = |c: char| c.is_ascii_digit() || c == 'o';
        let ends = |c: Option<char>| c.is_none_or(|c| !c.is_alphabetic() || c == 'o');
        let next = chars.peek().copied();
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let zero = number(c)
            && ((digit(before) && ends(next))
                || (digit(next) && before.is_none_or(|b| !char::is_alphabetic(b))));
        let read = if zero && c == 'o' { '0' } else { c };
        out.push(read);
        before = Some(read);
    }
    out
}

/// One run of digits in a text and what stands around it.
struct Group<'a> {
    digits: &'a str,
    /// The text between the group before and this one.
    gap: &'a str,
    /// The character after it.
    after: Option<char>,
    /// It is a price, an amount, a time, a date or a license number, never part of a phone number.
    out: bool,
}

impl Group<'_> {
    fn len(&self) -> usize {
        self.digits.len()
    }

    /// A year as a business writes it: "Since 1998".
    fn is_year(&self) -> bool {
        self.len() == 4 && (self.digits.starts_with("19") || self.digits.starts_with("20"))
    }

    /// Whether a letter stands between this group and the one before, which ends a number.
    fn starts_anew(&self) -> bool {
        self.gap.contains(char::is_alphabetic)
    }
}

/// The digit groups of `text`, with the ones no phone number holds marked `out`.
fn groups(text: &str) -> Vec<Group<'_>> {
    let mut all: Vec<Group<'_>> = Vec::new();
    let (mut start, mut end) = (None, 0);
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_ascii_digit(), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                let gap = &text[end..from];
                all.push(Group {
                    digits: &text[from..at],
                    gap,
                    after: text[at..].chars().next(),
                    out: priced(gap),
                });
                (start, end) = (None, at);
            }
            _ => {}
        }
    }
    mark_licenses(&mut all);
    mark_amounts(&mut all);
    mark_times_and_dates(&mut all);
    all
}

/// "$" right before a number, unless digits run into it ("928$555").
fn priced(gap: &str) -> bool {
    gap.strip_suffix('$')
        .is_some_and(|rest| rest.is_empty() || rest.ends_with([' ', '(', '-']))
}

/// Whether the words right before a number say it is a license number ("ROC #", "lic. no. ").
fn licensed(gap: &str) -> bool {
    let mut words = gap
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .rev();
    let mut last = words.next();
    if last.is_some_and(|w| ["number", "numero", "num", "no"].contains(&w)) {
        last = words.next();
    }
    last.is_some_and(|w| LICENSE_CUES.contains(&w))
}

/// Marks license numbers `out`, but not one that 4 more digits run on from ("ROC 928555/0142").
fn mark_licenses(all: &mut [Group<'_>]) {
    for i in 0..all.len() {
        let runs_on = all
            .get(i + 1)
            .is_some_and(|g| g.len() == 4 && !g.is_year() && !g.gap.contains(char::is_whitespace));
        all[i].out |= licensed(all[i].gap) && !runs_on;
    }
}

/// Marks a percentage and an amount with thousands commas ("1,200", "1,000,000") `out`. "928,555"
/// with 4 digits after it is a phone number, as the quote gate reads it (D-7641).
fn mark_amounts(all: &mut [Group<'_>]) {
    for i in 0..all.len() {
        all[i].out |= all[i].after == Some('%');
        let comma = |n: usize| all.get(n).is_some_and(|g| g.gap == "," && g.len() == 3);
        let first = i == 0 || all[i].gap != ",";
        if !first || all[i].len() > 3 || !comma(i + 1) {
            continue;
        }
        let longer = all.get(i + 2).is_some_and(|g| g.gap == ",");
        let millions = longer && all[i + 2].digits == "000";
        let phone = all[i].len() == 3
            && all[i].digits.starts_with(|c| ('2'..='9').contains(&c))
            && all
                .get(i + 2)
                .is_some_and(|g| g.len() == 4 && !g.starts_anew());
        if (millions || !longer) && !phone {
            let last = if millions { i + 2 } else { i + 1 };
            all[i..=last].iter_mut().for_each(|g| g.out = true);
        }
    }
}

/// Marks clock times ("8:00-5:00"), "24/7" and dates with a year ("1/15/2004") `out`.
fn mark_times_and_dates(all: &mut [Group<'_>]) {
    for i in 1..all.len() {
        let (before, this) = (&all[i - 1], &all[i]);
        let value = |g: &Group<'_>| g.digits.parse::<u32>().unwrap_or(u32::MAX);
        let time = this.gap == ":" && this.len() == 2 && value(before) <= 24 && value(this) < 60;
        let always = this.gap == "/" && before.digits == "24" && this.digits == "7";
        if time || always {
            (all[i - 1].out, all[i].out) = (true, true);
            continue;
        }
        let day = |g: &Group<'_>| g.len() <= 2 && value(g) <= 31;
        let slash = |g: &Group<'_>| ["/", "-", "."].contains(&g.gap);
        if i >= 2
            && this.is_year()
            && slash(this)
            && slash(before)
            && day(before)
            && day(&all[i - 2])
        {
            all[i - 2..=i].iter_mut().for_each(|g| g.out = true);
        }
    }
}

/// PICK-007, L-2670: whether 7, 10 or 11 digits stand together, split by any marks but letters, as
/// a phone number does. A list no one dials is none ([`listed`]), nor is one that starts with a
/// year ("1998, 500 homes"). Each start is read over at most 11 digits.
pub(crate) fn split_phone(typed: &str) -> bool {
    let all = groups(typed);
    (0..all.len()).any(|start| {
        if all[start].is_year() {
            return false;
        }
        let mut digits = 0;
        for (n, group) in all[start..].iter().enumerate() {
            if group.out || (n > 0 && group.starts_anew()) {
                return false;
            }
            digits += group.len();
            let whole =
                digits == 7 || digits == 10 || (digits == 11 && all[start].digits.starts_with('1'));
            if whole && !listed(&all[start..=start + n]) {
                return true;
            }
            if digits >= 11 {
                return false;
            }
        }
        false
    })
}

/// Whether `run` is a list of sizes, counts or Arizona ZIP codes, not one number in pieces: ZIPs;
/// round hundreds ("500, 1000 gallon"); or, when not grouped as phones are, numbers that never go
/// down ("5, 10, 15, 20") or all end in 0 ("30, 20, 10, 5" is no such list).
fn listed(run: &[Group<'_>]) -> bool {
    let all = |test: &dyn Fn(&str) -> bool| run.len() > 1 && run.iter().all(|g| test(g.digits));
    let size = |d: &str| !d.starts_with('0');
    if all(&|d| d.len() == 5 && (d.starts_with("85") || d.starts_with("86")))
        || all(&|d| size(d) && d.ends_with("00"))
    {
        return true;
    }
    let lengths: Vec<usize> = run.iter().map(Group::len).collect();
    let area = |g: &Group<'_>| !g.digits.starts_with(['0', '1']);
    let grouped = match lengths[..] {
        [3, 4] => area(&run[0]),
        [3, 3, 4] => area(&run[0]) && area(&run[1]),
        [1, 3, 3, 4] => area(&run[1]) && area(&run[2]),
        _ => false,
    };
    let value = |g: &Group<'_>| g.digits.parse::<u64>().unwrap_or(0);
    let climbs = run.windows(2).all(|w| value(&w[0]) <= value(&w[1]));
    let small = all(&|d| size(d) && d.len() <= 4);
    !grouped && small && (climbs || all(&|d| d.ends_with('0')))
}

/// `token` without its outer marks and any path, in small letters, when it is one of `ends`.
fn ending(token: &str, ends: &[&str]) -> bool {
    let host = token.split('/').next().unwrap_or_default();
    let host = host.trim_matches(|c: char| !c.is_alphanumeric());
    ends.contains(&host.to_lowercase().as_str())
}

/// A link: a word ending in a domain ending after a part that holds a letter or digit
/// ("example.us", "acme[.]us", not "1998.Usually" or "(.us)", Hermes L-2684), a domain split by
/// spaces ([`spaced`]) or one spelled out ([`spelled`]). `shown` is the line with its capitals.
pub(crate) fn domain(shown: &str, words: &[&str]) -> bool {
    let glued = |token: &str, ends: &[&str]| {
        let parts: Vec<&str> = token.split('.').collect();
        parts
            .windows(2)
            .any(|p| p[0].contains(char::is_alphanumeric) && ending(p[1], ends))
    };
    let tokens: Vec<&str> = shown.split_whitespace().collect();
    tokens
        .iter()
        .any(|t| glued(t, DOMAIN_ENDS) || glued(&t.replace(DOTS, "."), HOST_ENDS))
        || (1..tokens.len()).any(|i| spaced(&tokens, i))
        || spelled(words)
}

/// Whether token `i` completes a domain split by spaces: a dot of its own or before the ending
/// ("acme . us", "acme .us"), or an ending after the host's dot ("acme. com"). There a word that
/// may start a sentence counts only in small letters or as the last word of its own
/// ("We work in Havasu. Us locals know it" stays; D-7641's rule).
fn spaced(tokens: &[&str], i: usize) -> bool {
    let (before, this) = (tokens[i - 1], tokens[i]);
    let next = tokens.get(i + 1).copied();
    if !before.contains(char::is_alphanumeric) {
        return false;
    }
    let bare = !this.contains(char::is_alphanumeric) && this.matches('.').count() == 1;
    if bare {
        return next.is_some_and(|n| ending(n, DOMAIN_ENDS));
    }
    if let Some(rest) = this.strip_prefix('.') {
        return rest.starts_with(char::is_alphanumeric) && ending(rest, DOMAIN_ENDS);
    }
    let host = before
        .strip_suffix('.')
        .is_some_and(|h| h.ends_with(char::is_alphanumeric));
    let small = !this.starts_with(char::is_uppercase);
    let last = next.is_none() || this.ends_with(['.', '!', '?']);
    host && (ending(this, HOST_ENDS) || (ending(this, WORD_ENDS) && (small || last)))
}

/// Whether `words` spell a domain or an email: "acme dot com", "acme dotcom", "pat arroba acme",
/// or "at" with a name of 1 or 2 words, "dot" or "punto" and a word ("at 8 on the dot" stays).
fn spelled(words: &[&str]) -> bool {
    let dot = |w: &str| w == "dot" || w == "punto";
    words.iter().enumerate().any(|(i, &word)| {
        let after = &words[i + 1..];
        let joined = ["dotcom", "puntocom"]
            .iter()
            .any(|end| word.ends_with(end) && (i > 0 || word.len() > end.len()));
        let ends = after.first().is_some_and(|w| DOMAIN_ENDS.contains(w))
            || after.starts_with(&["c", "o", "m"]);
        let email = word == "at"
            && (1..=2).any(|n| after.get(n).is_some_and(|w| dot(w)) && after.len() > n + 1);
        joined || (i > 0 && (word == "arroba" || (dot(word) && ends) || email))
    })
}
