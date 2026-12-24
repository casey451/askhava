import os,re
os.chdir('/home/claude/askhava-plan')
def sub(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:200]); s=s.replace(a,b)
    open(p,'w').write(s)
def cut(p,a,b,new):
    s=open(p).read(); i=s.index(a); j=s.index(b,i); open(p,'w').write(s[:i]+new+s[j:])

# ---------------- core: "diez y seis", "veinte y dos"
sub('app/core/src/spoken_numbers.rs',[
('''/// The tens that take "y" and a unit: "treinta y cinco" is one number of two digits.
const SPANISH_TENS: &[&str] = &[
''','''/// The tens that take "y" and a unit: "treinta y cinco" is one number of two digits, and so are
/// the older spellings "diez y seis" and "veinte y dos".
const SPANISH_TENS: &[&str] = &[
    "diez",
    "veinte",
'''),
('''    "ninety",
    "diez",
    "doce",''','''    "ninety",
    "doce",'''),
('''    "diecinueve",
    "veinte",
''','''    "diecinueve",
'''),
('''        assert_eq!(read("once cuatro"), [Some(2), Some(1)]);
''','''        assert_eq!(read("diez y seis"), [Some(2), Some(0), Some(0)]);
        assert_eq!(read("veinte y treinta"), [Some(2), None, Some(2)]);
        assert_eq!(read("once cuatro"), [Some(2), Some(1)]);
'''),
])

# ---------------- quotes gate
sub('app/quotes/src/gate.rs',[
('use laftly_core::api::{is_invisible, visible_text};','use laftly_core::api::{fold_text, is_invisible, spoken_digits, visible_text};'),
('''        listed(NUMBER_WORDS, k) || (!k.is_empty() && k.chars().all(|c| !c.is_alphabetic()))
''','''        listed(NUMBER_WORDS, k)
            || (!k.is_empty() && k.chars().all(|c| !c.is_alphabetic()))
            || spanish_pair(std::slice::from_ref(k), 0).is_some()
'''),
('        || number_run(keys, i)\n','        || number_run(words, keys, i)\n'),
('''/// "five-5-five-0142" seven digits (D-7426, Hermes L-2672, L-2961).
fn number_run(keys: &[String], i: usize) -> bool {
''','''/// "five-5-five-0142" seven digits (D-7426, Hermes L-2672, L-2961). Spanish teens and tens add
/// their digits and no word ([`spanish_pair`]); beside one, "o" is "or" and ends the run, and so
/// does a "%" after it ("treinta o cuarenta", "veinte %, treinta %", D-7653).
fn number_run(raw: &[&str], keys: &[String], i: usize) -> bool {
'''),
('''        match number_parts(k, keys.get(n + 1)) {
''','''        // Read from word `i` on, so the "dos" of "y dos tres" starts a run as it always has.
        let pair = |n: usize| spanish_pair(&keys[i..], n - i);
        if k == "o" && (pair(n + 1).is_some() || (n > i && pair(n - 1).is_some())) {
            break;
        }
        let spanish = pair(n);
        match spanish.or_else(|| number_parts(k, keys.get(n + 1))) {
'''),
('''        if words >= 3 || words + digits >= 7 {
            return true;
        }
    }
    false
}
''','''        if words >= 3 || words + digits >= 7 {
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
'''),
("fn key(word: &str) -> String {","pub(crate) fn key(word: &str) -> String {"),
('''//! more digits, however spaced; or a code cue''','''//! more digits, however spaced, a Spanish teen or ten counting two (D-7653); or a code cue'''),
])
sub('app/quotes/src/intake.rs',[('''    let counts: Vec<Option<Count>> = pieces.iter().map(|&(p, _)| count(p)).collect();
''','''    let keys: Vec<String> = pieces.iter().map(|&(p, _)| key(p)).collect();
    // A Spanish teen or ten counts the digits the gate gives it (D-7653).
    let spelled = |i: usize| match spanish_pair(&keys, i) {
        Some((0, digits)) => Some(Count::Digits(digits)),
        _ => None,
    };
    let counts: Vec<Option<Count>> = (pieces.iter().enumerate())
        .map(|(i, &(p, _))| spelled(i).or_else(|| count(p)))
        .collect();
''')])
s=open('app/quotes/src/intake.rs').read()
s,n=re.subn(r'use crate::gate::final_gate;','use crate::gate::{final_gate, key, spanish_pair};',s); assert n==1; open('app/quotes/src/intake.rs','w').write(s)

# ---------------- city license number
sub('app/businesses/src/about_us.rs',[
('''/// BIZ-022, WORD-003, LIC-019: screens an About us line;''','''/// LIC-011, BIZ-022, D-7653: whether a city license number is no license number but a way to reach
/// the business: an address or domain ([`link`]), or digits that alone read as a US phone number
/// ([`national`]). Real numbers hold 7 and more digits ("2024-00123"), so [`split_phone`] does not
/// apply.
pub(crate) fn contact_in_license_number(number: &str) -> bool {
    let lower = fold_text(number);
    let digits: String = lower.chars().filter(char::is_ascii_digit).collect();
    national(&digits) || link(&unify_text(number), &lower, &words(&lower))
}

/// BIZ-022, WORD-003, LIC-019: screens an About us line;'''),
("use crate::contact_shapes::{domain, split_phone, zeros};","use crate::contact_shapes::{domain, national, split_phone, zeros};"),
])
sub('app/businesses/src/links.rs',[
('''//! nothing is stored ([`screen_public_name`]); the city license number goes through the same
//! screen (D-3037).''','''//! nothing is stored ([`screen_public_name`]); the city license number has its own screen
//! ([`screen_city_license`], D-7653).'''),
("use laftly_core::api::unify_text;","use laftly_core::api::{is_invisible, unify_text};"),
("use crate::about_us::{AboutUsRefusal, screen_public_name};","use crate::about_us::{AboutUsRefusal, contact_in_license_number, screen_public_name};"),
('''    /// The city license number holds a phone number, a link or a direction to another channel
    /// (D-3037).
    CityLicenseScreened(AboutUsRefusal),
''','''    /// The city license number is a phone number, an address or a domain (D-7653).
    CityLicenseScreened(AboutUsRefusal),
    /// The city license number holds a character no license number has (D-7653).
    CityLicenseCharacters,
'''),
('''                "Keep the city license number to 64 characters or fewer.".to_owned()
            }
''','''                "Keep the city license number to 64 characters or fewer.".to_owned()
            }
            Self::CityLicenseCharacters => {
                "Use only letters, numbers, spaces and - / . # in the city license number."
                    .to_owned()
            }
'''),
('''/// BIZ-022, PICK-041, D-336, D-2943, D-2954, D-3037: checks the names and the city license
/// number (length, then the same phone, link and channel screen); the trimmed values on success.
''','''/// LIC-011, BIZ-022, D-7653: the city license number's own screen: at most [`CITY_LICENSE_MAX`]
/// characters, no phone number, address or domain, and only letters, digits, spaces and `-/.#`.
/// The public-name screen refused real license numbers, so it does not apply.
fn screen_city_license(number: &str) -> Result<(), NameRefusal> {
    if number.chars().count() > CITY_LICENSE_MAX {
        return Err(NameRefusal::CityLicense);
    }
    if contact_in_license_number(number) {
        return Err(NameRefusal::CityLicenseScreened(AboutUsRefusal::Contact));
    }
    let known = |c: char| {
        (c.is_alphabetic() && !is_invisible(c)) || c.is_ascii_digit() || " -/.#".contains(c)
    };
    if number.chars().all(known) {
        Ok(())
    } else {
        Err(NameRefusal::CityLicenseCharacters)
    }
}

/// BIZ-022, LIC-011, PICK-041, D-336, D-2943, D-2954: checks the names (length, then the phone,
/// link and channel screen) and the city license number ([`screen_city_license`]); the trimmed
/// values on success.
'''),
('''        if c.chars().count() > CITY_LICENSE_MAX {
            return Err(NameRefusal::CityLicense);
        }
        screen_public_name(c).map_err(NameRefusal::CityLicenseScreened)?;
''','''        screen_city_license(c)?;
'''),
])
sub('app/server/src/business_signup.rs',[('''        NameRefusal::CityLicense | NameRefusal::CityLicenseScreened(_) => "city_license_number",
''','''        NameRefusal::CityLicense
        | NameRefusal::CityLicenseScreened(_)
        | NameRefusal::CityLicenseCharacters => "city_license_number",
''')])

# ---------------- about us wording
A='app/businesses/src/about_us.rs'
cut(A,'/// Words after a [`CONTACT`] phrase that make it','pub(crate) const CHANNELS','''/// The [`CONTACT`] phrases a [`FIGURES_OF_SPEECH`] word may turn into a figure of speech.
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
''')
cut(A,'/// PICK-007, L-2678: a [`CONTACT`] phrase that','/// PICK-007, PICK-041, D-336: a phone number, link or channel','''/// PICK-007, L-2678: a [`CONTACT`] phrase in `lower`, unless a [`FIGURES_OF_SPEECH`] entry follows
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
    listed && lower[place(at - 1) + words[at - 1].len()..place(at)].trim().is_empty()
}

''')
sub(A,[("    if contact_wording(&words) {","    if contact_wording(&lower, &words) {")])

# ---------------- contact shapes
C='app/businesses/src/contact_shapes.rs'
cut(C,'/// Words before a license number','/// Marks drawn like a full stop','''/// Endings that only ever name a domain, so "dot" before one spells it out. The rest of
/// [`DOMAIN_ENDS`] are words and abbreviations ("Red Dot Co", "Blue Dot TV Mounting") and need an
/// "at" or "arroba" before.
const SPELLED_ENDS: &[&str] = &[
    "com", "net", "org", "biz", "io", "edu", "gov", "xyz", "dev", "ly", "gg", "mx", "uk", "app",
];
/// Everyday words that also end domains: refused only as written in a domain ("acme.app"), not
/// with a capital after a missing space ("Done right.Me and my crew").
const PLAIN_ENDS: &[&str] = &["app", "shop", "me"];
''')
cut(C,'/// One run of digits in a text','/// `token` without its outer marks','''/// One run of digits in a text and what stands around it.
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
        let time =
            this.gap == ":" && this.len() == 2 && before.value() <= 24 && this.value() < 60;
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
/// as a time), digit by digit with one mark throughout, or with a piece no count or size starts
/// with ("92,85,55,01,42"). Digits that only add up are a list: sizes, prices, hours, roads. So
/// are round hundreds ("500, 1000 gallon") and digits that only climb ("2, 3, 4, 5, 6, 7, 8").
fn dialable(digits: &str, run: &[Group<'_>]) -> bool {
    let local = digits.len() == 7 && digits.starts_with(|c| ('2'..='9').contains(&c));
    if !(local || national(digits)) || run.iter().all(|g| g.digits.ends_with("00") && !g.digits.starts_with('0')) {
        return false;
    }
    let lengths: Vec<usize> = run.iter().map(Group::len).collect();
    let grouped = matches!(
        lengths[..],
        [3, 4] | [3, 3, 4] | [1, 3, 3, 4] | [3, 1, 2, 4]
    );
    let climbs = run.windows(2).all(|w| w[0].value() <= w[1].value());
    let even = run[1..].windows(2).all(|w| w[0].gap == w[1].gap);
    let single = lengths.iter().all(|&len| len == 1) && even && !climbs;
    let padded = run.len() > 1 && run.iter().any(|g| g.len() > 1 && g.digits.starts_with('0'));
    grouped || single || padded
}

''')
sub(C,[
('''    let tokens: Vec<&str> = shown.split_whitespace().collect();
    tokens
        .iter()
        .any(|t| glued(t, DOMAIN_ENDS) || glued(&t.replace(DOTS, "."), HOST_ENDS))
''','''    // "acme.Me" may be a sentence that lost its space; "acme.me" and "ACME.ME" are domains.
    let titled = |token: &str| {
        let end = token.rsplit('.').next().unwrap_or_default();
        end.starts_with(char::is_uppercase) && end.contains(char::is_lowercase)
    };
    let tokens: Vec<&str> = shown.split_whitespace().collect();
    tokens.iter().any(|t| {
        glued(t, DOMAIN_ENDS)
            || (glued(t, PLAIN_ENDS) && !titled(t))
            || glued(&t.replace(DOTS, "."), HOST_ENDS)
    })
'''),
('''/// Whether `words` spell a domain or an email: "acme dot com", "acme dotcom", "pat arroba acme",
''','''/// Whether `words` spell a domain or an email: "acme dot com" ([`SPELLED_ENDS`]), "acme dotcom", "pat arroba acme",
'''),
("w| DOMAIN_ENDS.contains(w))","w| SPELLED_ENDS.contains(w))"),
])
s=open(C).read()
if 'fn ending(token: &str, ends' not in s: raise SystemExit('ending')

# ---------------- calls
sub('app/calls/src/models.rs',[
('''/// A failed contact read as this crate's: a database fault stays [`CallsError::Database`] (the
/// webhook's 500), an audit row or alert that could not be written is `Ops`, and anything else is
''','''/// A failed contact read as this crate's: a database fault, a failed write of the read's audit row
/// among them, is [`CallsError::Database`] (the webhook's 500), and anything else is
'''),
('''        VaultError::Database => CallsError::Database,
        VaultError::Audit => CallsError::Ops,
''','''        VaultError::Database | VaultError::Audit => CallsError::Database,
'''),
])
