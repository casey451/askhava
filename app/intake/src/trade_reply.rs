//! How her reply to the numbered trade question reads: the option it names, or the ones it refuses.
//! Requirements: INT-012, INT-013, INT-015. Decisions: D-103, D-7602, D-7609.
//!
//! An option is named by its number, unless the words name only another one, or by a non-generic word
//! of its label or a keyword phrase of its trade. Three ways of refusing one are read, each inside
//! its own clause: a negation right before it ("not plumbing", "no es plomeria"), a denial ("I don't
//! think it's plumbing", any naming), and a wish ("I don't want a plumber", "no quiero plomero"). A
//! wish counts only against a trade's own name: "I don't want a leak" still tells of a leak. "I don't
//! know, plumbing I guess" refuses nothing.
//! "Which fits best?" (`matching::Candidates::fit_step`) reads its replies without any of this.

use crate::matching::{TradeAnswer, lone_number, names_trade, not_sure, rule_hits};
use crate::reply_words::{self, CLAUSE, NEGATIONS, trade_negated};

/// Words that may stand between a denial or a wish and the option it refuses.
const FILLERS: &[&str] = &[
    "a", "an", "the", "any", "some", "my", "your", "just", "really", "actually", "un", "una", "el",
    "la", "los", "las", "de", "del", "mi", "ningun", "ninguna",
];
/// How many [`FILLERS`] may stand there.
const FILLER_REACH: usize = 3;
/// Words that may stand between a negation and its verb ("I don't really want").
const ADVERBS: &[&str] = &["really", "actually", "just", "even", "realmente"];

/// Verbs of a denial after an English negation ("don't", "not"), longest first.
const DENIES: &[&str] = &[
    "think that it is",
    "think that its",
    "think it is",
    "think this is",
    "think that is",
    "think its",
    "think thats",
    "think",
    "believe it is",
    "believe its",
    "believe",
];
/// The same after a Spanish one, which may be a bare "no".
const DENIES_ES: &[&str] = &[
    "creo que sea",
    "creo que es",
    "creemos que sea",
    "pienso que sea",
];
/// Wishes after an English negation, longest first.
const WISHES: &[&str] = &[
    "think i want",
    "think i need",
    "think we need",
    "want to call",
    "want to hire",
    "need to call",
    "need to hire",
    "looking for",
    "asking for",
    "ask for",
    "want",
    "need",
];
/// The same after a Spanish one, and "no need for", where a bare "no" refuses too. In English "no" is
/// often only a start: "no need a plumber" may well ask for one.
const WISHES_NO: &[&str] = &[
    "need for",
    "quiero",
    "queremos",
    "necesito",
    "necesitamos",
    "ocupo",
    "ocupamos",
    "busco",
    "buscamos",
];

/// Spanish and other names of a trade that refuse it here but do not choose it: the option labels
/// are English until T825 (`matching::names_trade`), and "techo" is a ceiling too.
const REFUSED_NAMES: &[(&str, &[&str])] = &[
    (
        "plumbing_repair",
        &["plomero", "plomeros", "plomeria", "fontanero", "fontaneria"],
    ),
    (
        "roof_repair",
        &["roofing", "techo", "techos", "techero", "tejado"],
    ),
];

/// How one word of the reply stands.
struct Said {
    /// The folded word.
    word: String,
    /// Negated or denied here, whatever it names.
    denied: bool,
    /// Not wanted here, which refuses a trade's own name only.
    unwanted: bool,
}

/// One place where the reply names an option.
#[derive(Clone, Copy)]
struct Naming {
    /// Its first word's place.
    at: usize,
    /// It is the trade's own name or number, not a problem or a thing ("leak").
    own_name: bool,
}

/// The reply's words without clause marks, each with how it stands.
fn said(words: &str) -> Vec<Said> {
    let folded = reply_words::fold_words(words);
    let all: Vec<&str> = folded.iter().map(String::as_str).collect();
    let word_places = (0..all.len()).filter(|&i| all[i] != CLAUSE);
    word_places
        .map(|i| Said {
            word: all[i].to_owned(),
            denied: trade_negated(&all, i) || turned_down(&all[..i], DENIES, DENIES_ES),
            unwanted: turned_down(&all[..i], WISHES, WISHES_NO),
        })
        .collect()
}

/// Whether `before` ends, less a few [`FILLERS`], in a negated verb: one of `verbs` after a
/// [`NEGATIONS`] word, or one of `after_no`, which a bare "no" negates too.
fn turned_down(before: &[&str], verbs: &[&str], after_no: &[&str]) -> bool {
    let fillers = before.iter().rev().take(FILLER_REACH);
    let skipped = fillers.take_while(|w| FILLERS.contains(w)).count();
    let head = &before[..before.len() - skipped];
    let negated = |list: &[&str], no: bool| {
        list.iter()
            .filter_map(|verb| before_verb(head, verb).map(|word| (*verb, word)))
            .filter(|(verb, word)| !amazed(verb, word))
            .any(|(_, word)| NEGATIONS.contains(&word) || (no && word == "no"))
    };
    negated(verbs, false) || negated(after_no, true)
}

/// "I can't believe it's the plumbing" is surprise, not a denial.
fn amazed(verb: &str, word: &str) -> bool {
    verb.starts_with("believe") && matches!(word, "cant" | "cannot")
}

/// The word before `verb` when `head` ends in it, less [`ADVERBS`] between.
fn before_verb<'a>(head: &[&'a str], verb: &str) -> Option<&'a str> {
    let (rest, tail) = head.split_at(head.len().checked_sub(verb.split(' ').count())?);
    let ends = tail.iter().copied().eq(verb.split(' '));
    let word = rest.iter().rev().find(|w| !ADVERBS.contains(w)).copied();
    word.filter(|_| ends)
}

/// Whether the reply refuses the option it names at `naming`.
fn refuses(said: &[Said], naming: Naming) -> bool {
    let word = &said[naming.at];
    word.denied || (naming.own_name && word.unwanted)
}

/// Whether a wish at `naming` is about what happens to it ("I don't want the roof to get worse"): it
/// chooses nothing and refuses nothing.
fn about_what_happens(said: &[Said], naming: Naming) -> bool {
    let next = said.get(naming.at + 1);
    !said[naming.at].denied && next.is_some_and(|w| w.word == "to")
}

/// Where the reply names `trade`: each non-generic word of its label, and the first word of each
/// keyword phrase of the trade (longest phrase first). A trade's own name counts at every place
/// ("I don't need a plumber tomorrow, I need a plumber today").
fn namings(words: &[&str], trade: &str) -> Vec<Naming> {
    let text = words.join(" ");
    let padded = format!(" {text} ");
    let mut found = at_words(words, |w| names_trade(w, trade));
    let hits = rule_hits(&text).into_iter();
    for (at, r) in hits.filter(|(_, r)| r.trade == trade) {
        found.push(Naming {
            at: padded[..at].matches(' ').count(),
            own_name: r.job_type.is_none(),
        });
        if r.job_type.is_none() {
            found.extend(at_words(words, |w| r.words.contains(&w)));
        }
    }
    found
}

/// A trade's own name at every word that `is_name`.
fn at_words(words: &[&str], is_name: impl Fn(&str) -> bool) -> Vec<Naming> {
    (0..words.len())
        .filter(|&at| is_name(words[at]))
        .map(|at| Naming { at, own_name: true })
        .collect()
}

/// Where the reply's first number stands.
fn number(words: &[&str]) -> Option<Naming> {
    at_words(words, |w| w.bytes().all(|b| b.is_ascii_digit()))
        .first()
        .copied()
}

/// INT-012, INT-015, D-103: see `matching::TradeQuestion::read`.
pub(crate) fn read(options: &[String], reply: &str) -> TradeAnswer {
    let said = said(reply);
    let words: Vec<&str> = said.iter().map(|s| s.word.as_str()).collect();
    let folded = words.join(" ");
    let named = |o: &&String| namings(&words, o).iter().any(|n| !refuses(&said, *n));
    let hits: Vec<&String> = options.iter().filter(named).collect();
    if let Some(trade) = lone_number(&folded, options) {
        // "2 plumbing", where 2 is another option, chooses neither (L-1748, D-7632).
        let other = !hits.is_empty() && !hits.contains(&trade);
        return match number(&words) {
            Some(naming) if refuses(&said, naming) => TradeAnswer::Unusable,
            _ if other => TradeAnswer::Unusable,
            _ => TradeAnswer::Trade(trade.clone()),
        };
    }
    match hits.as_slice() {
        [one] => TradeAnswer::Trade((*one).clone()),
        [] if not_sure(&folded) => TradeAnswer::NotSure,
        _ => TradeAnswer::Unusable,
    }
}

/// INT-012, INT-015, D-7609: see `matching::TradeQuestion::refused`.
pub(crate) fn refused(options: &[String], reply: &str) -> Vec<String> {
    let said = said(reply);
    let words: Vec<&str> = said.iter().map(|s| s.word.as_str()).collect();
    let numbered = lone_number(&words.join(" "), options);
    let only_refused = |option: &&String| {
        let mut found = namings(&words, option);
        found.extend(number(&words).filter(|_| numbered == Some(*option)));
        let others = REFUSED_NAMES.iter().filter(|(t, _)| t == option);
        for (_, names) in others {
            found.extend(at_words(&words, |w| names.contains(&w)));
        }
        let refusal = |n: &Naming| refuses(&said, *n) && !about_what_happens(&said, *n);
        !found.is_empty() && found.iter().all(refusal)
    };
    options.iter().filter(only_refused).cloned().collect()
}
