//! The keyword second opinion, the numbered trade question and its word answers (AI-011, INT-012,
//! INT-013, INT-015, CARD-001, INT-032; D-102 to D-105).
//!
//! Each request is read twice by the AI; [`keyword_reading`] is the independent second opinion on
//! trade and job type (AI-011). [`second_opinion`] settles the trade or builds a [`TradeQuestion`]
//! offering every distinct trade of the two readings and the keywords, up to three (D-104). Its
//! answers match numbers and whole words only ("repair" never matches heating/AC, and generic
//! label words such as "repair" name no option, D-103); a second unusable answer applies the
//! fallback (INT-015). The longest phrase wins, so "water heater" is plumbing (R-37) and "spa
//! heater" pool repair, never the furnace rule's "heater". After a trade is chosen, [`candidates`] keeps
//! that trade's keyword job types (D-102) and every license-boundary keyword job type (D-105), so
//! CARD-001's license check sees the job in the homeowner's own words; a licensed trade-only
//! phrase keeps the catalog's licensed-only job type it names ("water heater" is plumbing's "water
//! heater replacement", T183). Candidates spanning trades fall under
//! different licenses, so "Which fits best?" is asked and [`Candidates::fit_step`] reads its reply
//! (INT-014, D-1003). [`two_trades`] and [`starts_second`] are INT-032's two-job detection and its
//! ALSO / TAMBIÉN reply.
//!
//! The rules are this file's and then `trade_rules`'. A near rule's word counts only where one of
//! its near words stands within [`NEAR_WORDS`] words of it, and where it counts it is taken before
//! a plain rule's same word (D-7597).

use crate::reply_words;
use crate::rules::fold;
use crate::trade_rules::TRADE_RULES;

/// How many words away a near rule's near word may stand.
const NEAR_WORDS: usize = 4;

/// One keyword rule: a catalog category ID, the catalog job type it names (`None` for a word that
/// names only the trade), its whole-word phrases (folded), and whether the job type sits behind a
/// license (D-105: such job types stay candidates whatever trade is read or answered). A near
/// rule also lists the words one of which must stand near its phrase.
pub(crate) struct Rule {
    trade: &'static str,
    job_type: Option<&'static str>,
    words: &'static [&'static str],
    boundary: bool,
    near: &'static [&'static str],
}

pub(crate) const fn rule(
    trade: &'static str,
    job_type: Option<&'static str>,
    words: &'static [&'static str],
    boundary: bool,
) -> Rule {
    Rule {
        trade,
        job_type,
        words,
        boundary,
        near: &[],
    }
}

/// A rule whose phrases count only with one of `near` within [`NEAR_WORDS`] words.
pub(crate) const fn near_rule(
    trade: &'static str,
    job_type: Option<&'static str>,
    words: &'static [&'static str],
    near: &'static [&'static str],
    boundary: bool,
) -> Rule {
    Rule {
        near,
        ..rule(trade, job_type, words, boundary)
    }
}

const PLUMBING: &str = "plumbing_repair";
const HVAC: &str = "hvac_repair";
const ELECTRICAL: &str = "electrical";
const HANDYMAN: &str = "handyman";
const POOL: &str = "pool_repair";

/// Every keyword rule: [`RULES`], then [`TRADE_RULES`].
fn rules() -> impl Iterator<Item = &'static Rule> {
    RULES.iter().chain(TRADE_RULES)
}

/// The first keyword rules; job type names are the catalog's (`docs/catalog/categories.yaml`).
const RULES: &[Rule] = &[
    rule(PLUMBING, None, &["plumber", "plumbing"], false),
    rule(
        PLUMBING,
        Some("leak repair"),
        &[
            "leak",
            "leaks",
            "leaking",
            "pipe",
            "pipe burst",
            "tuberia rota",
        ],
        true,
    ),
    rule(
        PLUMBING,
        Some("toilet repair"),
        &["toilet", "toilet keeps running"],
        true,
    ),
    rule(
        PLUMBING,
        Some("drain clearing"),
        &["drain", "clog", "clogged", "drenaje tapado"],
        true,
    ),
    rule(PLUMBING, Some("faucet replacement"), &["faucet"], true),
    rule(HVAC, None, &["hvac", "ductos del aire rotos"], false),
    rule(
        HVAC,
        Some("AC not cooling"),
        &[
            "ac",
            "air conditioner",
            "warm air",
            "not cooling",
            "aire acondicionado no enfria",
        ],
        true,
    ),
    rule(HVAC, Some("thermostat"), &["thermostat"], true),
    rule(
        HVAC,
        Some("furnace repair"),
        &["furnace", "heater", "calefaccion no prende"],
        true,
    ),
    rule(PLUMBING, None, &["water heater"], true),
    rule(POOL, None, &["pool heater", "spa heater"], true),
    rule(
        HVAC,
        Some("evaporative (swamp) cooler repair"),
        &["swamp cooler", "evaporative cooler"],
        true,
    ),
    rule(
        ELECTRICAL,
        None,
        &["electrician", "electrical", "detector de humo cableado"],
        false,
    ),
    rule(ELECTRICAL, Some("outlet repair"), &["outlet"], true),
    rule(ELECTRICAL, Some("breaker trips"), &["breaker"], true),
    rule(ELECTRICAL, Some("light fixture"), &["light fixture"], true),
    rule(ELECTRICAL, Some("panel upgrade"), &["panel"], true),
    rule(
        ELECTRICAL,
        Some("new circuit"),
        &["circuit", "wiring"],
        true,
    ),
    rule(HANDYMAN, None, &["handyman", "small repair"], false),
    rule(
        HANDYMAN,
        Some("door repair"),
        &["door", "door wont latch"],
        false,
    ),
    rule(HANDYMAN, Some("drywall patch"), &["drywall"], false),
    rule(
        HANDYMAN,
        Some("shelves"),
        &["shelf", "shelves", "instalar repisas"],
        false,
    ),
    rule(HANDYMAN, Some("fence repair"), &["fence"], false),
    rule(
        "local_moving",
        Some("in-town move"),
        &[
            "movers",
            "moving help",
            "mudanza fuera",
            "necesito mudanza",
            "hacer una mudanza",
            "ayuda con mudanza",
        ],
        false,
    ),
    rule(
        "home_watch",
        Some("weekly house check"),
        &[
            "home watch",
            "house check",
            "house checks",
            "cuidar la casa",
        ],
        false,
    ),
    rule(
        "turnover_cleaning",
        Some("turnover clean"),
        &[
            "turnover clean",
            "turnover cleaning",
            "turnover cleaner",
            "airbnb cleaning",
            "vrbo cleaning",
        ],
        false,
    ),
    rule(
        POOL,
        None,
        &["filtro de alberca roto", "fuga en la alberca"],
        false,
    ),
    rule(
        "pool_cleaning",
        None,
        &[
            "pool guy every week",
            "weekly pool cleaning",
            "limpieza semanal de alberca",
            "mantenimiento de piscina semanal",
            "alberca verde",
        ],
        false,
    ),
    rule(
        "landscape_maintenance",
        None,
        &["podar los arbustos", "limpieza general del jardin"],
        false,
    ),
    rule(
        "house_cleaning",
        None,
        &[
            "maid service for home",
            "weekly house cleaning",
            "limpieza semanal de casa",
            "limpieza profunda de casa",
        ],
        false,
    ),
    rule(
        "pest_control",
        None,
        &[
            "exterminator for bugs",
            "plaga de cucarachas",
            "scorpions in the house",
            "alacranes en la casa",
        ],
        true,
    ),
    rule(
        "dog_waste_pickup",
        None,
        &[
            "dog poop in yard",
            "pooper scooper service",
            "weekly dog poop pickup",
        ],
        false,
    ),
    rule(
        "trash_can_cleaning",
        None,
        &["dirty garbage bins", "trash bin sanitizing"],
        false,
    ),
    rule(
        "car_detailing",
        None,
        &[
            "limpieza interior del carro",
            "exterior car detailing",
            "detallado exterior de auto",
            "full car detailing",
            "detallado completo de carro",
            "detallado de casa rodante",
        ],
        false,
    ),
    rule(
        "home_inspection",
        None,
        &[
            "inspeccion para refinanciar casa",
            "home inspection for refinancing",
        ],
        true,
    ),
    rule("insulation", None, &["blown in attic insulation"], true),
    rule("local_moving", None, &["mudanza dentro de arizona"], false),
];

/// Every rule's trade, job type and license flag, for the recognition tests.
#[cfg(test)]
pub(crate) fn rule_table() -> impl Iterator<Item = (&'static str, Option<&'static str>, bool)> {
    rules().map(|r| (r.trade, r.job_type, r.boundary))
}

/// [`rule_table`] for the first rules only, those in this file.
#[cfg(test)]
pub(crate) fn first_rule_table() -> impl Iterator<Item = (&'static str, Option<&'static str>, bool)>
{
    RULES.iter().map(|r| (r.trade, r.job_type, r.boundary))
}

/// What the rules say about a stored (trade, job type) pair, with the pair as the rules spell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    /// A licensed-only job type, kept whatever trade is read (D-1003).
    LicensedOnly((&'static str, &'static str)),
    /// A job type behind a license, kept whatever trade is read (D-105).
    Boundary((&'static str, &'static str)),
    /// A job type behind no license.
    Plain((&'static str, &'static str)),
    /// No rule names the pair.
    Unknown,
}

/// The kind of a stored pair, from the rule table rather than from reading its label as text,
/// which a shared label ("leak repair") would give to another trade (D-105, D-7597).
#[must_use]
pub fn pair_kind(trade: &str, job: &str) -> PairKind {
    if let Some(&pair) = LICENSED_ONLY.iter().find(|p| p.0 == trade && p.1 == job) {
        return PairKind::LicensedOnly(pair);
    }
    let mut found = PairKind::Unknown;
    for r in rules().filter(|r| r.trade == trade) {
        match r.job_type {
            Some(named) if named == job && r.boundary => {
                return PairKind::Boundary((r.trade, named));
            }
            Some(named) if named == job => found = PairKind::Plain((r.trade, named)),
            _ => {}
        }
    }
    found
}

/// Label words too generic to name one option ("just a small repair" must not pick appliance
/// repair or roof repair, D-103).
const GENERIC: &[&str] = &[
    "repair",
    "replacement",
    "cleaning",
    "maintenance",
    "pickup",
    "removal",
    "detailing",
    "washing",
    "systems",
    "other",
];

/// The trade as an option label reads (INT-013), whose words, less the [`GENERIC`] ones, also
/// answer the question (D-103).
#[must_use]
pub fn trade_label(trade: &str) -> String {
    match trade {
        PLUMBING => "plumbing".to_owned(),
        HVAC => "heating/AC".to_owned(),
        _ => trade.replace('_', " "),
    }
}

/// The catalog's licensed-only job types (a category's `refused` list in
/// `docs/catalog/categories.yaml`, covered only by the licenses `docs/catalog/license_map.yaml`
/// names) that a trade-only license-boundary phrase of the trade names: "water heater" and "pool
/// heater"/"spa heater" (D-105, D-1003). They are not in the category's `job_types`, so
/// [`job_types_of`] never lists them.
const LICENSED_ONLY: &[(&str, &str)] = &[
    (PLUMBING, "water heater replacement"),
    (POOL, "gas pool heater"),
];

/// The job types "Which fits best?" lists for `trade` (D-102): those of the first rules; for a
/// trade the first rules never name, those of `trade_rules`. A trade the first rules name keeps
/// the list it had, an empty one included: its card then goes with every catalog type (D-5876).
#[must_use]
pub fn job_types_of(trade: &str) -> Vec<&'static str> {
    let first = RULES.iter().any(|r| r.trade == trade);
    let table = if first { RULES } else { TRADE_RULES };
    let mut jobs = Vec::new();
    for job in table
        .iter()
        .filter(|r| r.trade == trade)
        .filter_map(|r| r.job_type)
    {
        push_new(&mut jobs, job);
    }
    jobs
}

/// Appends `item` unless the list holds it: several rules may name one job type.
fn push_new<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// The labels a stored `job_type.<trade>` row may name, read back by folding each the same way
/// (D-4618): [`job_types_of`] then the trade's licensed-only labels, so "water heater
/// replacement" and "gas pool heater" survive read-back and CARD-001's license check still sees
/// them (D-105, D-1003). Any other label a rule names is a catalog job type, read from the catalog.
#[must_use]
pub fn stored_job_types_of(trade: &str) -> Vec<&'static str> {
    let licensed = LICENSED_ONLY.iter().filter(|(t, _)| *t == trade);
    let mut labels = job_types_of(trade);
    labels.extend(licensed.map(|(_, j)| *j));
    labels
}

/// One AI reading of the request (AI-011): a catalog category ID and, where read, a job type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading<'a> {
    /// The catalog category ID, such as `hvac_repair`.
    pub trade: &'a str,
    /// The job type read, such as `AC not cooling`.
    pub job_type: Option<&'a str>,
}

/// What the keyword rules found, in the order the words appear in the message (AI-011).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeywordReading {
    /// The distinct trades matched, first-named first.
    pub trades: Vec<&'static str>,
    /// The (trade, job type) pairs matched, first-named first.
    pub job_types: Vec<(&'static str, &'static str)>,
    /// The job types among `job_types` that sit behind a license (D-105).
    pub boundary: Vec<(&'static str, &'static str)>,
    /// The licensed-only (trade, job type) pairs a trade-only licensed phrase names ("water
    /// heater" is plumbing's "water heater replacement"), kept as candidates whatever trade is
    /// read or answered (D-105, D-1003).
    pub licensed_only: Vec<(&'static str, &'static str)>,
}

impl KeywordReading {
    /// Every (trade, job type) pair the words name: `job_types`, then `licensed_only`.
    fn named_jobs(&self) -> impl Iterator<Item = &(&'static str, &'static str)> {
        self.job_types.iter().chain(&self.licensed_only)
    }
}

/// Where a phrase first appears in `padded` (folded, space-padded) as whole words.
fn first_at(padded: &str, words: &[&str]) -> Option<usize> {
    words
        .iter()
        .filter_map(|w| padded.find(&format!(" {w} ")))
        .min()
}

/// Each rule's first whole-word match, longest phrase first and a near rule before a plain one of
/// equal length: a matched phrase is blanked out, so a shorter phrase inside it ("heater" in
/// "water heater") never matches there.
fn rule_hits(words: &str) -> Vec<(usize, &'static Rule)> {
    let original = format!(" {} ", fold(words));
    let mut working = original.clone();
    let mut phrases: Vec<(&str, &'static Rule)> = rules()
        .flat_map(|r| r.words.iter().map(move |w| (*w, r)))
        .collect();
    phrases.sort_by_key(|(w, r)| (std::cmp::Reverse(w.len()), r.near.is_empty()));
    let mut hits: Vec<(usize, &'static Rule)> = Vec::new();
    for (w, r) in phrases {
        let Some(first) = take_phrase(&mut working, &original, w, r.near) else {
            continue;
        };
        match hits.iter_mut().find(|(_, h)| std::ptr::eq(*h, r)) {
            Some(hit) => hit.0 = hit.0.min(first),
            None => hits.push((first, r)),
        }
    }
    hits.sort_by_key(|(at, _)| *at);
    hits
}

/// Blanks in `working` every whole-word occurrence of `phrase` that counts, and returns where the
/// first one stands. With `near` words, an occurrence counts only beside one of them.
fn take_phrase(working: &mut String, original: &str, phrase: &str, near: &[&str]) -> Option<usize> {
    let needle = format!(" {phrase} ");
    let blank = " ".repeat(phrase.len());
    let (mut from, mut first) = (0, None);
    while let Some(found) = working[from..].find(&needle) {
        let at = from + found;
        if near.is_empty() || stands_near(original, at, near) {
            working.replace_range(at + 1..=at + phrase.len(), &blank);
            first = first.or(Some(at));
        } else {
            from = at + 1;
        }
    }
    first
}

/// Whether one of `near` stands as whole words in `original` within [`NEAR_WORDS`] words of the
/// space at byte `at`.
fn stands_near(original: &str, at: usize, near: &[&str]) -> bool {
    near.iter().any(|word| {
        let needle = format!(" {word} ");
        original.match_indices(' ').any(|(b, _)| {
            original[b..].starts_with(&needle)
                && original[at.min(b)..at.max(b)].matches(' ').count() <= NEAR_WORDS
        })
    })
}

/// The keyword second opinion on trade and job type (AI-011): whole words only, so "repair"
/// never matches "air" and "leaky" is not "leak"; the longest phrase wins ("water heater").
#[must_use]
pub fn keyword_reading(words: &str) -> KeywordReading {
    let hits = rule_hits(words);
    let mut out = KeywordReading::default();
    for (_, r) in hits {
        push_new(&mut out.trades, r.trade);
        if let Some(job) = r.job_type {
            push_new(&mut out.job_types, (r.trade, job));
            if r.boundary {
                push_new(&mut out.boundary, (r.trade, job));
            }
        } else if r.boundary
            && let Some(&pair) = LICENSED_ONLY.iter().find(|(t, _)| *t == r.trade)
        {
            push_new(&mut out.licensed_only, pair);
        }
    }
    out
}

/// The numbered trade question (INT-013, D-104) with its INT-015 fallback (D-103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeQuestion {
    /// The trades offered, option 1 first; a re-ask offers exactly these again (D-103).
    pub options: Vec<String>,
    /// The trade a second unusable answer applies: the keyword trade if exactly one trade matched,
    /// otherwise the first reading (INT-015).
    pub fallback: String,
}

/// The trade decision before any question (AI-011, INT-013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opinion {
    /// Both readings agree and the keywords name that trade or none: no question.
    Settled(String),
    /// The trade is in doubt: ask this question.
    Ask(TradeQuestion),
}

/// Compares the two readings with the keyword reading (AI-011, INT-013, D-104): the trade is in
/// doubt when the readings differ or the keywords name trades but not the readings' one; the
/// question then offers every distinct trade, readings first, up to three.
#[must_use]
pub fn second_opinion(readings: [Reading<'_>; 2], keywords: &KeywordReading) -> Opinion {
    let first = readings[0].trade;
    let agreed = readings[1].trade == first;
    if agreed && (keywords.trades.is_empty() || keywords.trades.contains(&first)) {
        return Opinion::Settled(first.to_owned());
    }
    let read = [first, readings[1].trade];
    Opinion::Ask(TradeQuestion::offering(&read, &keywords.trades))
}

/// How one reply to the trade question reads (INT-012, INT-015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeAnswer {
    /// One option, by its number or its whole words.
    Trade(String),
    /// "Not sure" (or "no sé", "don't know").
    NotSure,
    /// Neither: no option, or more than one.
    Unusable,
}

/// What intake does after a reply (INT-015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeStep {
    /// The homeowner chose this trade.
    Chosen(String),
    /// Ask once more, with these numbered options: the same ones, in the same order (D-103).
    AskAgain(Vec<String>),
    /// Apply the fallback trade and move on.
    Fallback(String),
}

/// Whether a reply that names no option says "Not sure" (INT-015), by the not-sure phrases every
/// answer reader shares (`reply_words::unsure`, D-7406).
fn not_sure(folded: &str) -> bool {
    reply_words::unsure(&folded.split(' ').collect::<Vec<_>>())
}

impl TradeQuestion {
    /// INT-013, INT-015, D-103, D-104: the question over the trades `read` (first reading first)
    /// and then the `keywords` trades, each once, up to three; its fallback is the keyword trade
    /// when exactly one was read, else the first reading.
    #[must_use]
    pub fn offering<T: AsRef<str>>(read: &[&str], keywords: &[T]) -> Self {
        let mut options: Vec<String> = Vec::with_capacity(3);
        let named = keywords.iter().map(AsRef::as_ref);
        for trade in read.iter().copied().chain(named) {
            if options.len() < 3 && !options.iter().any(|o| o == trade) {
                options.push(trade.to_owned());
            }
        }
        let fallback = match keywords {
            [only] => only.as_ref(),
            _ => read.first().copied().unwrap_or_default(),
        };
        Self {
            options,
            fallback: fallback.to_owned(),
        }
    }

    /// INT-013, INT-015, D-7614: the question when the AI is only fairly sure of `ai`: up to two
    /// `keywords` trades first, then `ai`, each once; its fallback is the first keyword trade.
    #[must_use]
    pub fn offering_unsure<T: AsRef<str>>(ai: &str, keywords: &[T]) -> Self {
        let mut read: Vec<&str> = keywords.iter().map(AsRef::as_ref).take(2).collect();
        read.push(ai);
        Self::offering::<&str>(&read, &[])
    }

    /// Reads a reply (INT-012, D-103): a lone option number, the whole words of exactly one option
    /// (its trade's keywords or its label's non-generic words), or, naming no option, "Not sure";
    /// anything else is unusable. An option she refuses ("not plumbing", "not 2") is not named, so
    /// the other one is never guessed from it (D-7602).
    #[must_use]
    pub fn read(&self, words: &str) -> TradeAnswer {
        let (said, refused) = with_refusals(words);
        let bare: Vec<&str> = said.iter().map(String::as_str).collect();
        let folded = bare.join(" ");
        if let Some(trade) = lone_number(&folded, &self.options) {
            return match digits_at(&bare) {
                Some(at) if refused[at] => TradeAnswer::Unusable,
                _ => TradeAnswer::Trade(trade.clone()),
            };
        }
        let named = |o: &&String| option_places(&bare, o).any(|at| !refused[at]);
        let hits: Vec<&String> = self.options.iter().filter(named).collect();
        match hits.as_slice() {
            [one] => TradeAnswer::Trade((*one).clone()),
            [] if not_sure(&folded) => TradeAnswer::NotSure,
            _ => TradeAnswer::Unusable,
        }
    }

    /// INT-012, INT-015, D-7609: the options this reply only refuses ("not plumbing", "not 2"), in
    /// offered order. One it also names plainly is not refused.
    #[must_use]
    pub fn refused(&self, words: &str) -> Vec<String> {
        let (said, refused) = with_refusals(words);
        let bare: Vec<&str> = said.iter().map(String::as_str).collect();
        let numbered = lone_number(&bare.join(" "), &self.options);
        let only_refused = |option: &&String| {
            let number = digits_at(&bare).filter(|_| numbered == Some(*option));
            let mut places = option_places(&bare, option).chain(number).peekable();
            places.peek().is_some() && places.all(|at| refused[at])
        };
        self.options.iter().filter(only_refused).cloned().collect()
    }

    /// INT-015, INT-012, D-7609: the trade a second unusable reply applies when she refused
    /// `refused`: the fallback, else the first option she did not refuse; the fallback again when
    /// none is left. `never` is a trade only the AI read and was not sure of: she may choose it, but
    /// it is never applied for her (D-7614).
    #[must_use]
    pub fn fallback_without(&self, refused: &[String], never: Option<&str>) -> String {
        std::iter::once(&self.fallback)
            .chain(&self.options)
            .find(|trade| !refused.contains(trade) && never != Some(trade.as_str()))
            .unwrap_or(&self.fallback)
            .clone()
    }

    /// The step after the `asked`-th asking (1 or 2) got `answer` (INT-015, D-103): "Not sure" or
    /// a second unusable reply applies the fallback, so the question is never asked a third time.
    #[must_use]
    pub fn step(&self, answer: TradeAnswer, asked: u8) -> TradeStep {
        match answer {
            TradeAnswer::Trade(trade) => TradeStep::Chosen(trade),
            TradeAnswer::Unusable if asked < 2 => TradeStep::AskAgain(self.options.clone()),
            TradeAnswer::NotSure | TradeAnswer::Unusable => {
                TradeStep::Fallback(self.fallback.clone())
            }
        }
    }
}

/// The reply's folded words without clause marks, and whether each is refused where it stands.
fn with_refusals(words: &str) -> (Vec<String>, Vec<bool>) {
    let said = reply_words::fold_words(words);
    let places: Vec<&str> = said.iter().map(String::as_str).collect();
    let refused = (0..places.len())
        .filter(|&i| places[i] != reply_words::CLAUSE)
        .map(|i| reply_words::trade_negated(&places, i))
        .collect();
    let bare = reply_words::bare(&places);
    (bare.into_iter().map(str::to_owned).collect(), refused)
}

/// Where the first word of digits alone stands.
fn digits_at(words: &[&str]) -> Option<usize> {
    let digits = |w: &&str| w.bytes().all(|b| b.is_ascii_digit());
    words.iter().position(digits)
}

/// The option a reply names by one number alone, counted from 1 (INT-012).
fn lone_number<'a, T>(folded: &str, options: &'a [T]) -> Option<&'a T> {
    let mut numbers: Vec<usize> = folded.split(' ').filter_map(|t| t.parse().ok()).collect();
    numbers.dedup();
    match numbers.as_slice() {
        [n] => n.checked_sub(1).and_then(|i| options.get(i)),
        _ => None,
    }
}

/// Where the folded reply `words` names `trade`, as word places: each non-generic word of its label,
/// and the first word of each keyword phrase of the trade (longest phrase first).
fn option_places(words: &[&str], trade: &str) -> impl Iterator<Item = usize> {
    let label = fold(&trade_label(trade));
    let text = words.join(" ");
    let padded = format!(" {text} ");
    let in_label = |w: &str| !GENERIC.contains(&w) && label.split(' ').any(|l| l == w);
    let mut places: Vec<usize> = (0..words.len()).filter(|&i| in_label(words[i])).collect();
    let hits = rule_hits(&text)
        .into_iter()
        .filter(|(_, r)| r.trade == trade);
    places.extend(hits.map(|(at, _)| padded[..at].matches(' ').count()));
    places.into_iter()
}

/// The candidate job types after the trade is known (D-102, D-105, CARD-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidates {
    /// (trade, job type) pairs; `<trade>_other` only when nothing names a job type of the trade.
    pub job_types: Vec<(String, String)>,
    /// The job types "Which fits best?" lists, when it is asked (INT-014): the trade's job types
    /// and any other trade's candidates when none of the trade was named, or the candidates when
    /// they span more than one trade, since no license class covers two of the keyword trades
    /// (`docs/catalog/license_map.yaml`, D-1003).
    pub which_fits: Option<Vec<String>>,
}

/// The candidates for `trade` (D-102, D-105): the readings' and the keywords' job types of that
/// trade, never replaced by `<trade>_other`, plus every license-boundary keyword job type and
/// every licensed-only job type a trade-only phrase names, whatever other job type of its trade is
/// named, so a card goes only to a license covering all of them (CARD-001, D-1003).
#[must_use]
pub fn candidates(trade: &str, readings: [Reading<'_>; 2], kw: &KeywordReading) -> Candidates {
    let mut jobs: Vec<(String, String)> = Vec::new();
    let read = readings.iter().filter_map(|r| Some((r.trade, r.job_type?)));
    let named_jobs = kw.named_jobs().map(|&(t, j)| (t, j));
    for (t, j) in read.chain(named_jobs) {
        if t == trade {
            add_once(&mut jobs, t, j);
        }
    }
    let named = !jobs.is_empty();
    if !named {
        add_once(&mut jobs, trade, &format!("{trade}_other"));
    }
    for (t, j) in kw.boundary.iter().chain(&kw.licensed_only) {
        add_once(&mut jobs, t, j);
    }
    let which_fits = which_fits(trade, named, &jobs);
    Candidates {
        job_types: jobs,
        which_fits,
    }
}

/// The "Which fits best?" options (INT-014, D-102, D-1003): with no job type of `trade` named,
/// its job types (or `<trade>_other` when the rules know none) and then the other trades'
/// candidates, asked only with two or more; with candidates across trades, all of them;
/// otherwise no question.
fn which_fits(trade: &str, named: bool, jobs: &[(String, String)]) -> Option<Vec<String>> {
    let others = jobs
        .iter()
        .filter(|(t, _)| t != trade)
        .map(|(_, j)| j.clone());
    if !named {
        let mut own: Vec<String> = job_types_of(trade).into_iter().map(str::to_owned).collect();
        if own.is_empty() {
            own.push(format!("{trade}_other"));
        }
        own.extend(others);
        (own.len() > 1).then_some(own)
    } else if jobs.iter().any(|(t, _)| t != trade) {
        Some(jobs.iter().map(|(_, j)| j.clone()).collect())
    } else {
        None
    }
}

/// What intake does after a reply to "Which fits best?" (INT-014, INT-015, D-103, D-105).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FitStep {
    /// The homeowner chose this job type: the candidates are that job type alone, under its trade.
    Chosen(Candidates),
    /// Ask once more, with the same numbered options in the same order (D-103).
    AskAgain(Vec<String>),
    /// "Not sure", a second unusable reply or no question: every candidate stays, so only a
    /// license covering all of them gets the card (CARD-001).
    KeepAll(Candidates),
}

impl Candidates {
    /// Reads the `asked`-th (1 or 2) reply to "Which fits best?" (INT-012, INT-014, INT-015): a
    /// lone option number or the whole words of exactly one option chooses it; otherwise the
    /// question is asked once more, then every candidate stays (D-103, D-105).
    #[must_use]
    pub fn fit_step(&self, words: &str, asked: u8) -> FitStep {
        let Some(options) = &self.which_fits else {
            return FitStep::KeepAll(self.clone());
        };
        let folded = fold(words);
        if let Some(job) = fit_choice(options, &folded) {
            return self
                .chosen(job)
                .map_or_else(|| FitStep::KeepAll(self.clone()), FitStep::Chosen);
        }
        if asked < 2 && !not_sure(&folded) {
            FitStep::AskAgain(options.clone())
        } else {
            FitStep::KeepAll(self.clone())
        }
    }

    /// The candidates once the homeowner chose `job`: that job type alone, under the trade it
    /// belongs to, so its licenses get the card (D-105, CARD-001). The trade is the one that offered
    /// the label, else the keyword rule's, else the `<trade>_other` prefix. `None` (every candidate
    /// stays) if none names it or two trades offered the same label ("leak repair" of a roof and of
    /// a sink, D-7597), so a choice never carries an empty or a guessed trade.
    fn chosen(&self, job: &str) -> Option<Candidates> {
        let trade = match self.offering(job).as_slice() {
            [one] => *one,
            [] => rules()
                .find(|r| r.job_type == Some(job))
                .map(|r| r.trade)
                .or_else(|| job.strip_suffix("_other"))?,
            _ => return None,
        };
        Some(Candidates {
            job_types: vec![(trade.to_owned(), job.to_owned())],
            which_fits: None,
        })
    }

    /// The trades whose options held `job`: each candidate of that name, and a trade with no job
    /// type named (`<trade>_other`), which offers its whole list.
    fn offering(&self, job: &str) -> Vec<&str> {
        let mut trades = Vec::new();
        for (t, j) in &self.job_types {
            let whole_list = j.strip_suffix("_other") == Some(t.as_str());
            if j == job || (whole_list && job_types_of(t).contains(&job)) {
                push_new(&mut trades, t.as_str());
            }
        }
        trades
    }
}

/// The one option a folded reply names (INT-012, D-103): by a lone number, or by the whole words
/// of exactly one option; a number and words naming a different option make the reply unusable.
fn fit_choice<'a>(options: &'a [String], folded: &str) -> Option<&'a String> {
    let by_words = options_named(options, folded);
    match lone_number(folded, options) {
        Some(job) if by_words.iter().all(|w| *w == job) => Some(job),
        Some(_) => None,
        None => match by_words.as_slice() {
            [one] => Some(one),
            _ => None,
        },
    }
}

/// The options a folded reply names by whole words: the option's own phrase, a keyword of it, or
/// for `<trade>_other` a phrase of that trade that names no job type of it.
fn options_named<'a>(options: &'a [String], folded: &str) -> Vec<&'a String> {
    let padded = format!(" {folded} ");
    let kw = keyword_reading(folded);
    let named = |option: &&String| match option.strip_suffix("_other") {
        Some(t) => kw.trades.contains(&t) && !kw.named_jobs().any(|(had, _)| *had == t),
        None => {
            first_at(&padded, &[fold(option).as_str()]).is_some()
                || kw.named_jobs().any(|(_, j)| j == option)
        }
    };
    options.iter().filter(named).collect()
}

/// Adds a (trade, job type) pair unless it is already there.
fn add_once(jobs: &mut Vec<(String, String)>, trade: &str, job: &str) {
    let pair = (trade.to_owned(), job.to_owned());
    if !jobs.contains(&pair) {
        jobs.push(pair);
    }
}

/// The first two trades a first message names, first-named first (INT-032): the job starts for
/// the first, and the "That's 2 jobs" reply offers ALSO for the second.
#[must_use]
pub fn two_trades(words: &str) -> Option<(&'static str, &'static str)> {
    match keyword_reading(words).trades.as_slice() {
        [first, second, ..] => Some((first, second)),
        _ => None,
    }
}

/// Whether a reply is ALSO or TAMBIÉN alone, which starts the second job (INT-032, D-493).
#[must_use]
pub fn starts_second(words: &str) -> bool {
    matches!(fold(words).as_str(), "also" | "tambien")
}
