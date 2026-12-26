//! Whether a reply says everyone is safe, which ends the SAFE hold of a 911 text.
//! Requirements: INT-005, INT-025. Decisions: D-128, D-419, D-7406, D-7635.
//!
//! It fails closed: a reply is the safe reply only when every word of it is known here and the words
//! say so. No list of dangers can be complete ("my son's insde", "wife upstairs"), so there is none:
//! an unknown word, a typo, an odd mark, a question or a negation keeps the hold, which costs her one
//! more text; a hold ended by mistake sends cards before she is safe.
//!
//! [`Reader`] walks the words once, left to right, as a row of small parts: a courtesy ("yes",
//! "thanks for your help"), a statement ("we're all out and safe", "ya salimos"), a family one ("my
//! kids and I are safe") or a loose word ("now", "safe").

use crate::reply_words::{self, CLAUSE};

/// Yes and ok, harmless anywhere and never the safe reply by themselves: they may only mean "got it",
/// so she is asked again (D-7635 amends D-128 and D-419).
const YES: &[&[&str]] = &[&["yes"], &["si"], &["yep"], &["yeah"]];
const OKAY: &[&[&str]] = &[&["ok"], &["okay"]];
/// Thanks, harmless anywhere.
const THANKS: &[&[&str]] = &[
    &["thanks", "for", "your", "help"],
    &["thank", "you", "for", "your", "help"],
    &["thanks"],
    &["thank", "you"],
    &["thx"],
    &["gracias", "por", "su", "ayuda"],
    &["gracias"],
];
/// The only phrases with a negation that a safe reply may hold; they say nothing of safety by
/// themselves (D-7635 narrows D-7406's negation test by these).
const FIXED: &[&[&str]] = &[
    &["nobody", "is", "hurt"],
    &["nobodys", "hurt"],
    &["no", "one", "is", "hurt"],
    &["no", "ones", "hurt"],
    &["no", "hay", "nadie", "herido"],
    &["dont", "worry"],
    &["no", "se", "preocupe"],
    &["no", "se", "preocupen"],
];
/// A new clause, or a last word of [`THANKS`] or [`FIXED`]: after one, "were" is "we're".
const ENDS: &[&str] = &[CLAUSE, "thanks", "thx", "you", "help", "worry", "hurt"];
/// The safe words of INT-025, which say it alone (D-128).
const SAFE: &[&str] = &["safe", "seguro", "segura", "seguros", "seguras"];
/// The words that say it only right after a verb ("we're ok", "everyone is fine", D-419).
const OK: &[&str] = &["ok", "okay", "fine", "bien"];
/// Out of the house: a safe phrase after "we're", "I'm" or "everyone is" (D-7635), else harmless.
const OUT: &[&str] = &["out", "outside", "afuera"];
const HERE: &[&str] = &["here", "aqui"];
const NOW: &[&str] = &["now", "ya"];
const EVERYONE: &[&str] = &["everyone", "everybody", "all", "todos"];
const AND: &[&str] = &["and", "y"];
/// "All good" and "everyone fine" in Spanish, the two that need no verb.
const ALL_GOOD: &[&[&str]] = &[&["all", "good"], &["todos", "bien"]];
/// "We're out already", a safe phrase in Spanish (D-7635).
const WE_LEFT: &[&str] = &["ya", "salimos"];
/// The same as [`OUT`] in one phrase only: "fuera" is also "away".
const WE_ARE_OUT: &[&str] = &["estamos", "fuera"];
/// "I am" and "we are" in full, which make a "yes" the safe reply ("yes we are").
const WE_ARE: &[&[&str]] = &[&["i", "am"], &["we", "are"], &["we", "r"]];
/// Who and is, in one, for a subject that includes her ("we're" folds to "were", which
/// [`Reader::past`] tells from the past tense).
const SAID: &[&[&str]] = &[
    &["im"],
    &["were"],
    &["everyones"],
    &["everyone", "is"],
    &["everyone", "are"],
    &["everybodys"],
    &["everybody", "is"],
    &["everybody", "are"],
    &["all", "is"],
    &["all", "are"],
    &["all", "of", "us", "are"],
    &["yo", "estoy"],
    &["nosotros", "estamos"],
    &["nosotras", "estamos"],
    &["estoy"],
    &["estamos"],
    &["todos", "estan"],
];
/// Family, harmless only as the subject of its own safe statement, and a safe phrase only with herself
/// in it: "my kids and I are safe" is one, "my kids are safe" says nothing of her (D-7635).
#[rustfmt::skip]
pub(super) const FAMILY: &[&str] = &[
    "family", "husband", "wife", "spouse", "partner", "kid", "kids", "child", "children", "son", "sons",
    "daughter", "daughters", "baby", "babies", "mom", "mother", "dad", "father", "parents", "brother",
    "brothers", "sister", "sisters", "grandma", "grandmother", "grandpa", "grandfather", "grandkids",
    "familia", "esposo", "esposa", "marido", "mujer", "hijo", "hijos", "hija", "hijas", "nino", "ninos",
    "nina", "ninas", "bebe", "mama", "madre", "papa", "padre", "papas", "padres", "hermano", "hermanos",
    "hermana", "hermanas", "abuela", "abuelo", "abuelos", "nieto", "nietos", "nieta", "nietas",
];
const MY: &[&str] = &["my", "mi", "mis"];
const HERSELF: &[&str] = &["i", "me", "yo"];
/// The verbs of one family member and of several; "my son and I'm safe" is neither.
const ONE_IS: &[&str] = &["is", "are", "esta", "estan"];
const MANY_ARE: &[&str] = &["are", "estan", "estamos"];
/// Marks that say nothing. Any other mark may ("safe 🆘", "safe :("), so it keeps the hold.
#[rustfmt::skip]
const QUIET: &[char] = &[
    '.', ',', '!', ';', ':', '-', '\'', '"', '\u{a1}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}',
    '\u{2013}', '\u{2014}', '\u{2026}',
    // Thumbs up, OK hand and thanks, with their skin tones and the emoji style mark.
    '\u{1f44d}', '\u{1f44c}', '\u{1f64f}', '\u{1f3fb}', '\u{1f3fc}', '\u{1f3fd}', '\u{1f3fe}',
    '\u{1f3ff}', '\u{fe0f}',
];

/// Whether a reply is the safe reply (INT-025, D-128, D-7406, D-7635): a safe phrase with only
/// harmless words beside it, as the module comment says ("SAFE", "we're all fine, thanks", "todos
/// bien, ya salimos", "my kids and I are safe", "yes we are"). A bare "ok" or "yes", "I'm ok but my son
/// isn't", "wife upstairs, I'm safe", "almost safe" and "safe?" are not, nor is any word it does not
/// know.
#[must_use]
pub fn is_safe_reply(words: &str) -> bool {
    let quiet = |c: char| c.is_alphanumeric() || c.is_whitespace() || QUIET.contains(&c);
    let folded = reply_words::fold_words(words);
    let all: Vec<&str> = folded.iter().map(String::as_str).collect();
    // "Here" beside "everyone" may leave out someone who is elsewhere ("everyone here is ok").
    let some_here = all.split(|w| *w == CLAUSE).any(|clause| {
        let has = |list: &[&str]| clause.iter().any(|w| list.contains(w));
        has(EVERYONE) && has(HERE)
    });
    if reply_words::asks(words, &all) || !words.chars().all(quiet) || some_here {
        return false;
    }
    if Reader::new(&reply_words::bare(&all)).agrees() {
        return true;
    }
    let mut reader = Reader::new(&all);
    while reader.at < all.len() {
        if !reader.part() {
            return false;
        }
    }
    reader.safe
}

/// Whether a reply is only a yes or an ok, with or without thanks: no safe reply, but likely an answer
/// to the question before it (INT-025, D-7635).
pub(crate) fn is_bare_yes(words: &str) -> bool {
    let folded = reply_words::fold_words(words);
    let all: Vec<&str> = folded.iter().map(String::as_str).collect();
    let bare = reply_words::bare(&all);
    let mut reader = Reader::new(&bare);
    let mut yes = false;
    while reader.at < bare.len() {
        let found = reader.phrase(YES) || reader.phrase(OKAY);
        yes |= found;
        if !found && !reader.phrase(THANKS) {
            return false;
        }
    }
    yes
}

/// What a statement says after its verb.
#[derive(Clone, Copy, Default)]
struct States {
    /// Safe, ok or fine.
    well: bool,
    /// Out of the house.
    out: bool,
}

/// Where the reading is, and whether a safe phrase was read yet.
struct Reader<'a> {
    words: &'a [&'a str],
    at: usize,
    safe: bool,
}

impl<'a> Reader<'a> {
    fn new(words: &'a [&'a str]) -> Self {
        Self {
            words,
            at: 0,
            safe: false,
        }
    }

    /// The word `n` places on; empty past the end.
    fn peek(&self, n: usize) -> &str {
        self.words.get(self.at + n).copied().unwrap_or_default()
    }

    /// Steps over the next word when it is on `list`.
    fn take(&mut self, list: &[&str]) -> bool {
        let found = list.contains(&self.peek(0));
        self.at += usize::from(found);
        found
    }

    /// Steps over the first phrase of `list` that comes next.
    fn phrase(&mut self, list: &[&[&str]]) -> bool {
        let next = |p: &&&[&str]| p.iter().enumerate().all(|(n, w)| self.peek(n) == *w);
        let found = list.iter().find(next).map(|p| p.len());
        self.at += found.unwrap_or_default();
        found.is_some()
    }

    /// Steps over "now" and "ya", but not the "ya" of [`WE_LEFT`].
    fn now(&mut self) -> bool {
        let start = self.at;
        while !(self.peek(0) == "ya" && self.peek(1) == "salimos") && self.take(NOW) {}
        self.at > start
    }

    /// Whether the whole reply is "yes we are" or "yes I am", followed at most by thanks; with any other
    /// word ("yes we are here") it says too little.
    fn agrees(mut self) -> bool {
        let said = self.phrase(YES) && self.phrase(WE_ARE);
        while self.phrase(THANKS) {}
        said && self.at == self.words.len()
    }

    /// Reads one part of the reply; `false` when the next word starts none, so the hold stays.
    fn part(&mut self) -> bool {
        if self.take(&[CLAUSE])
            || [YES, OKAY, THANKS, FIXED]
                .iter()
                .any(|list| self.phrase(list))
        {
            return true;
        }
        if self.take(AND) {
            // "And" joins two parts: one before it, and one right after it.
            return self.at > 1 && !matches!(self.peek(0), "" | CLAUSE | "and" | "y");
        }
        if MY.contains(&self.peek(0))
            || (self.peek(0) == "the" && FAMILY.contains(&self.peek(1)))
            || (self.peek(0) == "me" && AND.contains(&self.peek(1)))
        {
            return self.family();
        }
        if self.past() {
            return false;
        }
        if self.phrase(&[WE_ARE_OUT]) {
            self.safe = true;
            return true;
        }
        let ours = self.peek(0) == "were" || self.peek(0) == "we";
        if self.phrase(WE_ARE) || self.phrase(SAID) {
            // "Both" is the two of them only after "we're": "both kids are safe" leaves her out.
            let _both = ours && self.take(&["both"]);
            let said = self.states();
            self.safe |= said.is_some_and(|s| s.well || s.out);
            return said.is_some();
        }
        if EVERYONE.contains(&self.peek(0)) {
            return self.everyone();
        }
        self.loose()
    }

    /// "Were" right after its own subject is the past tense: "we were safe", "everyone were ok". After
    /// anything but a courtesy or a new clause it is unclear, so it reads as the past too.
    fn past(&self) -> bool {
        let before = self.words[..self.at].iter().rev().find(|w| **w != CLAUSE);
        let subject = before.is_some_and(|w| EVERYONE.contains(w) || matches!(*w, "we" | "i"));
        let joined = self.at.checked_sub(1).map(|i| self.words[i]);
        let starts = |w: &str| {
            ENDS.contains(&w)
                || AND.contains(&w)
                || [YES, OKAY].iter().any(|list| list.contains(&&[w][..]))
        };
        self.peek(0) == "were" && (subject || !joined.is_none_or(starts))
    }

    /// "Everyone" or "all" with no verb: "all safe", "all good", "todos bien", "todos estamos bien".
    /// A place right after it must end there: "all out, we're safe", never "everyone outside is ok".
    fn everyone(&mut self) -> bool {
        if self.phrase(ALL_GOOD) {
            self.safe = true;
            return true;
        }
        self.take(EVERYONE);
        self.now();
        if !self.take(OUT) {
            return true;
        }
        self.now();
        matches!(self.peek(0), "" | CLAUSE) || AND.contains(&self.peek(0))
    }

    /// A word that needs no subject: "safe", "a salvo", "ya salimos", "now", "outside", "too", "we".
    fn loose(&mut self) -> bool {
        if self.take(SAFE) || self.phrase(&[&["a", "salvo"], WE_LEFT]) {
            self.safe = true;
            return true;
        }
        // A lone "I" or "we" that ends the reply was cut off: "we're ok I".
        let more = self.words[self.at..].iter().skip(1).any(|w| *w != CLAUSE);
        self.now()
            || self.take(OUT)
            || self.take(HERE)
            || self.take(&["too"])
            || (more && self.take(&["i", "we", "yo"]))
    }

    /// What follows a verb, up to the end of its clause; `None` when nothing does. Ok, fine and bien
    /// count only right after the verb or an "and" ("we're here, ok" is no safe phrase), and "good"
    /// only after "all", "we're" or "I'm".
    fn states(&mut self) -> Option<States> {
        let ours = matches!(
            self.words[..self.at],
            [.., "were" | "im"] | [.., "we" | "i", _]
        );
        let (mut any, mut fresh, mut said) = (false, true, States::default());
        loop {
            if self.take(SAFE)
                || self.phrase(&[&["a", "salvo"]])
                || self.phrase(ALL_GOOD)
                || (fresh && (self.take(OK) || (ours && self.take(&["good"]))))
            {
                said.well = true;
                fresh = false;
            } else if self.take(OUT) {
                said.out = true;
                fresh = false;
            } else if self.take(HERE) {
                fresh = false;
            } else if self.now() || self.take(EVERYONE) {
                continue;
            } else if any && AND.contains(&self.peek(0)) && self.state_at(1) {
                self.at += 1;
                fresh = true;
                continue;
            } else {
                return any.then_some(said);
            }
            any = true;
        }
    }

    /// Whether the word `n` places on goes on with the same statement ("out AND SAFE").
    fn state_at(&self, n: usize) -> bool {
        let word = self.peek(n);
        [SAFE, OK, OUT, HERE]
            .iter()
            .any(|list| list.contains(&word))
            || (word == "a" && self.peek(n + 1) == "salvo")
    }

    /// Family as the subject of its own safe statement, in one clause: "my wife and I are ok". Any
    /// other mention, "my son is here" too, leaves that person in doubt and keeps the hold. "The" stands
    /// for "my" only with herself in it: "the kids and I are safe", never "the kids are safe".
    fn family(&mut self) -> bool {
        let (mut many, mut hers, mut the) = (false, false, false);
        loop {
            let the_next = self.take(&["the"]);
            the |= the_next;
            if !the_next && self.take(HERSELF) {
                hers = true;
            } else if !((the_next || self.take(MY) || many) && self.take(FAMILY)) {
                return false;
            }
            if !self.take(AND) {
                break;
            }
            many = true;
        }
        let said = self.take(if many { MANY_ARE } else { ONE_IS });
        let safe = said && self.states().is_some_and(|s| s.well || (hers && s.out));
        self.safe |= safe && hers;
        safe && (hers || !the)
    }
}
