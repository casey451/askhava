//! Reads address and numbered replies from the homeowner's words.
//! Requirements: INT-002, INT-007, INT-008, INT-015, INT-027, INT-043, JOB-019, JOB-020, JOB-021, JOB-023.

use super::*;

/// Whether the words after the house number make a street (INT-027), a closed rule:
/// they hold a [`STREET_TYPE`] word in any case ("12 test st.", "55 Calle Ejemplo"), or the house
/// number has 3 or more digits and the next word is alphabetic and not on [`NOT_STREET`]
/// ("2150 Example"). Anything else ("55 Example", "5 Sharp", "2 Bathrooms") is asked again
/// (INT-015); a 3-digit non-street word ("100 Dollars") is the accepted residual, shown on the card
/// before SEND (INT-043).
pub(super) fn has_street(number: &str, rest: &[&str]) -> bool {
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

/// Whole clauses that show cancel intent once filler words are trimmed (JOB-019),
/// folded. They never match inside a longer clause, so "the plumber had to cancel the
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
/// "I no longer need ..." clauses (JOB-019): the phrase, and whether it may end the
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
/// never "el aire ya no funciona" (JOB-019).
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

/// Reads `words` for closing (JOB-019 to JOB-023). `asked` holds the open request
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
/// JOB-021).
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

/// Whether the message shows cancel intent (JOB-019): the whole message trims to one of
/// [`INTENT_WHOLE`], or one of its clauses (split at , . ; : ! ? and new lines) trims to an
/// intent clause, a need phrase with an allowed ending, or a polite bare cancel word.
fn shows_intent(words: &str) -> bool {
    let (whole, polite) = trimmed(words);
    // "Cancel, please" is one polite command. Never borrow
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
pub(super) fn trimmed(words: &str) -> (String, bool) {
    let folded = fold_intent(words);
    let tokens: Vec<_> = folded.split_whitespace().collect();
    let (mut t, mut polite) = (tokens.as_slice(), false);
    while let [first, rest @ ..] = t
        && LEAD_FILLER.contains(first)
    {
        polite |= POLITE.contains(first);
        t = rest;
    }
    // JOB-019: keep polite commands ("please cancel all") as intent. A quantity
    // after a need phrase may instead narrow the work still requested.
    let command = t
        .first()
        .is_some_and(|word| CANCEL_ALONE.contains(word) || matches!(*word, "close" | "cerrar"));
    while let [rest @ .., last] = t {
        // Only the pair "after all" is ordinary filler.
        if let Some(core) = t.strip_suffix(&["after", "all"]) {
            t = core;
        } else if TAIL_FILLER.contains(last) || (command && *last == "all") {
            polite |= POLITE.contains(last);
            t = rest;
        } else {
            break;
        }
    }
    (t.join(" "), polite)
}

/// Whether a trimmed clause is a [`NEED_PHRASES`] phrase with nothing after it (where allowed)
/// or one of [`NEED_OBJECTS`].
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
/// the job the homeowner meant.
#[must_use]
pub fn number_named(words: &str, open: &[i64]) -> Option<i64> {
    fold(words)
        .split(' ')
        .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|t| t.parse::<i64>().ok())
        .find(|n| open.contains(n))
}

/// JOB-019: translate the affirmative sí to an existing filler before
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

/// INT-007, INT-008: only a complete repair phrase overrides the short
/// cancellation heuristic. Keep separate commands such as "STOP. The leak"
/// separate even though folding drops sentence punctuation.
pub(super) fn repair_stop(words: &str, tokens: &[&str]) -> bool {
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
