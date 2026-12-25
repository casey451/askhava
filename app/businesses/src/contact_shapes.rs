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
/// Endings that only ever name a domain, so "dot" before one spells it out. The rest of
/// [`DOMAIN_ENDS`] are words and abbreviations ("Red Dot Co", "Blue Dot TV Mounting") and need an
/// "at" or "arroba" before.
const SPELLED_ENDS: &[&str] = &[
    "com", "net", "org", "biz", "io", "edu", "gov", "xyz", "dev", "ly", "gg", "mx", "uk", "app",
];
/// Everyday words that also end domains: refused only as written in a domain ("acme.app"), not
/// with a capital after a missing space ("Done right.Me and my crew").
const PLAIN_ENDS: &[&str] = &["app", "shop", "me"];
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
    /// It is a price, an amount, a time or a date, never part of a phone number.
    out: bool,
}

impl Group<'_> {
    fn len(&self) -> usize {
        self.digits.len()
    }

    fn value(&self) -> u32 {
        self.digits.parse().unwrap_or(u32::MAX)
    }

    /// Whether a letter stands between this group and the one before, which ends a number; an "x"
    /// alone may split one ("928x555x0142").
    fn starts_anew(&self) -> bool {
        self.gap.trim() != "x" && self.gap.contains(char::is_alphabetic)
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
                let (digits, gap) = (&text[from..at], &text[end..from]);
                let out = priced(gap) && !digits.starts_with('0');
                all.push(Group { digits, gap, out });
                (start, end) = (None, at);
            }
            _ => {}
        }
    }
    mark_amounts(&mut all);
    mark_times_and_dates(&mut all);
    all
}

/// "$" right before a number, unless other marks tie it to the digits before ("555/ $1234").
fn priced(gap: &str) -> bool {
    gap.strip_suffix('$').is_some_and(|rest| {
        let tied = rest.trim_end().chars().last();
        (rest.is_empty() || rest.ends_with([' ', '(', '-']))
            && tied.is_none_or(|c| c.is_alphabetic() || ",;.!?(-".contains(c))
    })
}

/// Marks an amount with thousands commas ("1,200", "1,000,000") `out`. "928,555" with 4 digits
/// after it is a phone number, as the quote gate reads it (D-7641).
fn mark_amounts(all: &mut [Group<'_>]) {
    for i in 0..all.len() {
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

/// Marks clock times ("8:00-5:00") and dates with a year ("1/15/2004") `out`. "5:55" between 3 and
/// 4 more digits is the middle of a phone number ("928 5:55 0142").
fn mark_times_and_dates(all: &mut [Group<'_>]) {
    for i in 1..all.len() {
        let (before, this) = (&all[i - 1], &all[i]);
        let time = this.gap == ":" && this.len() == 2 && before.value() <= 24 && this.value() < 60;
        let inside = i >= 2
            && all[i - 2].len() == 3
            && !before.starts_anew()
            && all
                .get(i + 1)
                .is_some_and(|g| g.len() == 4 && !g.starts_anew());
        if time && !inside {
            (all[i - 1].out, all[i].out) = (true, true);
            continue;
        }
        let day = |g: &Group<'_>| g.len() <= 2 && g.value() <= 31;
        let tied = |g: &Group<'_>| ["/", "-", "."].contains(&g.gap);
        let year = this.len() == 4 && ["19", "20"].iter().any(|c| this.digits.starts_with(c));
        if i >= 2 && year && tied(this) && tied(before) && day(before) && day(&all[i - 2]) {
            all[i - 2..=i].iter_mut().for_each(|g| g.out = true);
        }
    }
}

/// Whether `digits` are a US phone number: 10, or 11 starting with 1, the area code and the
/// exchange each starting 2 to 9.
pub(crate) fn national(digits: &str) -> bool {
    let digits = match digits.len() {
        11 => digits.strip_prefix('1').unwrap_or_default(),
        10 => digits,
        _ => "",
    };
    let opens = |at: usize| matches!(digits.as_bytes().get(at), Some(b'2'..=b'9'));
    opens(0) && opens(3)
}

/// PICK-007, L-2670: whether digit groups that stand together, split by any marks but letters,
/// read as a phone number ([`dialable`]). Each start is read over at most 11 digits.
pub(crate) fn split_phone(typed: &str) -> bool {
    let all = groups(typed);
    (0..all.len()).any(|start| {
        let mut digits = String::new();
        for (n, group) in all[start..].iter().enumerate() {
            if group.out || (n > 0 && group.starts_anew()) || digits.len() + group.len() > 11 {
                return false;
            }
            digits.push_str(group.digits);
            if dialable(&digits, &all[start..=start + n]) {
                return true;
            }
        }
        false
    })
}

/// Whether `run`, whose digits are `digits`, is a phone number in pieces: a possible number (7
/// digits, or [`national`]) grouped as people write one (3-4, 3-3-4, 1-3-3-4, or its middle split
/// as a time), digit by digit with one mark in each group, or with a piece no count or size starts
/// with ("92,85,55,01,42"). Digits that only add up are a list: sizes, prices, hours, roads. So
/// are round hundreds ("500, 1000 gallon") and digits that only climb ("2, 3, 4, 5, 6, 7, 8").
fn dialable(digits: &str, run: &[Group<'_>]) -> bool {
    let local = digits.len() == 7 && digits.starts_with(|c| ('2'..='9').contains(&c));
    if !(local || national(digits))
        || run
            .iter()
            .all(|g| g.digits.ends_with("00") && !g.digits.starts_with('0'))
    {
        return false;
    }
    let lengths: Vec<usize> = run.iter().map(Group::len).collect();
    let grouped = matches!(
        lengths[..],
        [3, 4] | [3, 3, 4] | [1, 3, 3, 4] | [3, 1, 2, 4]
    );
    let climbs = run.windows(2).all(|w| w[0].value() <= w[1].value());
    // The marks between single digits: one throughout, or another where a full number is grouped
    // ("9 2 8, 5 5 5, 0 1 4 2", never "2x4, 2x6, 4x4, 6x6, 8x8").
    let lead = digits.len().saturating_sub(10);
    let apart = |k: usize| national(digits) && [lead, lead + 3, lead + 6].contains(&k);
    let gaps: Vec<_> = (1..run.len()).filter(|&k| !apart(k)).collect();
    let even = gaps.windows(2).all(|w| run[w[0]].gap == run[w[1]].gap);
    let single = lengths.iter().all(|&len| len == 1) && even && !climbs;
    let padded = run.len() > 1 && run.iter().any(|g| g.len() > 1 && g.digits.starts_with('0'));
    grouped || single || padded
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
    // "acme.Me" may be a sentence that lost its space; "acme.me" and "ACME.ME" are domains.
    let titled = |token: &str| {
        let end = token.rsplit('.').next().unwrap_or_default();
        end.starts_with(char::is_uppercase) && end.contains(char::is_lowercase)
    };
    let tokens: Vec<&str> = shown.split_whitespace().collect();
    tokens.iter().any(|t| {
        glued(t, DOMAIN_ENDS)
            || (glued(t, PLAIN_ENDS) && !titled(t))
            || glued(&t.replace(DOTS, "."), HOST_ENDS)
    }) || (1..tokens.len()).any(|i| spaced(&tokens, i))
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

/// Whether `words` spell a domain or an email: "acme dot com" ([`SPELLED_ENDS`]), "acme dotcom", "pat arroba acme",
/// or "at" with a name of 1 or 2 words, "dot" or "punto" and a word ("at 8 on the dot" stays).
fn spelled(words: &[&str]) -> bool {
    let dot = |w: &str| w == "dot" || w == "punto";
    words.iter().enumerate().any(|(i, &word)| {
        let after = &words[i + 1..];
        let joined = ["dotcom", "puntocom"]
            .iter()
            .any(|end| word.ends_with(end) && (i > 0 || word.len() > end.len()));
        let ends = after.first().is_some_and(|w| SPELLED_ENDS.contains(w))
            || after.starts_with(&["c", "o", "m"]);
        let email = word == "at"
            && (1..=2).any(|n| after.get(n).is_some_and(|w| dot(w)) && after.len() > n + 1);
        joined || (i > 0 && (word == "arroba" || (dot(word) && ends) || email))
    })
}
