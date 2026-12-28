//! The limits on what a handyman may quote or be sent.
//!
//! No construction work of $1,000 or more, judged on the top of a price range, and never gas, smoke
//! alarms, sprinklers, work that needs a permit, or garage doors, whatever the AI read. Each job is
//! judged by its own price only: nothing here checks for one job split into two. A refusal is a
//! [`QuoteRefusal`]; the words a business reads are the portal's.
//! Requirements: AI-012, LIC-005, LIC-019, LIC-020, LIC-021, LIC-022, LIC-023, LIC-024, LIC-025,
//! LIC-036.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::garage_door;
use crate::models::LicenseKind;

/// The handyman limit in cents: a quote must be under $1,000.00 (LIC-019).
pub const HANDYMAN_LIMIT_CENTS: u64 = 100_000;

/// The line every handyman quote card shows, word for word from LIC-024.
pub const HANDYMAN_CARD_LINE: &str =
    "Not a licensed contractor. Only for jobs under $1,000 total with no permit.";

/// Work that is never handyman work at any price: hardwired smoke alarms and fire sprinklers
/// (LIC-021), matched as words inside the request text or a candidate job type ("fire" is
/// required, so a lawn sprinkler passes).
const NEVER_AT_ANY_PRICE: [(&str, NeverHandyman); 6] = [
    ("smoke alarm", NeverHandyman::SmokeAlarm),
    ("smoke alarms", NeverHandyman::SmokeAlarm),
    ("smoke detector", NeverHandyman::SmokeAlarm),
    ("smoke detectors", NeverHandyman::SmokeAlarm),
    ("fire sprinkler", NeverHandyman::Sprinkler),
    ("fire sprinklers", NeverHandyman::Sprinkler),
];

/// Permit-type job types (LIC-022): the catalog's water heater replacement, panel upgrade, new
/// circuit and re-roof, and the handyman category's refused wall removal.
const PERMIT_TYPE: [&str; 6] = [
    "water heater replacement",
    "panel upgrade",
    "panel",
    "new circuit",
    "re-roof",
    "wall removal",
];

/// Permit-type phrases matched as words inside the request text (LIC-022); the
/// bare "panel" stays a candidate-only match, so a fence panel in the text passes. A wall removal
/// in other wordings is [`WALL_REMOVAL_VERBS`]'s.
const PERMIT_PHRASES: [&str; 9] = [
    "wall removal",
    "walls removal",
    "remove the wall",
    "remove a wall",
    "panel upgrade",
    "new circuit",
    "re-roof",
    "reroof",
    "new roof",
];

/// Wall-removal verbs, English and Spanish, any of which before a [`WALLS`] word with only
/// [`WALL_FILLERS`] between is a wall removal (LIC-022): "knock down the wall", "removing
/// a wall", "take out the load bearing wall", "quitar la pared".
const WALL_REMOVAL_VERBS: [&str; 27] = [
    "remove",
    "removing",
    "removed",
    "take out",
    "taking out",
    "took out",
    "take down",
    "taking down",
    "knock down",
    "knocking down",
    "knocked down",
    "knock out",
    "knocking out",
    "tear down",
    "tearing down",
    "tore down",
    "tear out",
    "tearing out",
    "demo",
    "demolish",
    "demolishing",
    "quitar",
    "tumbar",
    "derribar",
    "demoler",
    "tirar",
    "eliminar",
];

/// The words naming a wall (LIC-022).
const WALLS: [&str; 6] = ["wall", "walls", "pared", "paredes", "muro", "muros"];

/// The words that may stand between a wall-removal verb and the wall, at most
/// [`MAX_WALL_FILLERS`] of them: articles, pointers, owners and the kind of wall.
const WALL_FILLERS: [&str; 22] = [
    "the",
    "a",
    "an",
    "that",
    "this",
    "my",
    "our",
    "one",
    "interior",
    "load",
    "bearing",
    "non",
    "partition",
    "half",
    "kitchen",
    "la",
    "el",
    "una",
    "un",
    "esa",
    "esta",
    "mi",
];

/// How many [`WALL_FILLERS`] words may stand between the verb and the wall.
const MAX_WALL_FILLERS: usize = 3;

/// Things on a wall: a wall word right before one is that thing, not the wall ("take down the wall
/// shelf", "remove the wall tile"), so the verb reading does not count it.
const WALL_THINGS: [&str; 30] = [
    "tile", "tiles", "paper", "mount", "mounted", "anchor", "anchors", "shelf", "shelves", "clock",
    "heater", "unit", "art", "hanging", "hangings", "decor", "sconce", "sconces", "light",
    "lights", "fan", "tv", "mirror", "mirrors", "cabinet", "cabinets", "hook", "hooks", "plate",
    "plates",
];

/// The words after a wall that say it was or will be removed ("the wall was removed").
const WALL_REMOVED: [&str; 6] = [
    "removed",
    "removal",
    "demolished",
    "demoed",
    "taken",
    "torn",
];

/// The compiled-in gas keyword list (AI-012).
const GAS_FILE: &str = include_str!("../../../docs/catalog/gas_keywords.yaml");

/// The gas keyword file's shape: its decision and the English and Spanish words.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GasFile {
    /// The decision that set the list.
    #[serde(rename = "decision")]
    _decision: String,
    en: Vec<String>,
    es: Vec<String>,
}

/// Each gas phrase as words; `None` when the file does not parse, which blocks every handyman job.
static GAS_PHRASES: LazyLock<Option<Vec<Vec<String>>>> = LazyLock::new(|| parse_gas(GAS_FILE));

/// AI-012, LIC-022: fold fixed lists once, keeping the exclusion order and
/// the distinction between exact job types and phrases in a request.
static EXCLUSIONS: LazyLock<[(Vec<String>, NeverHandyman); NEVER_AT_ANY_PRICE.len()]> =
    LazyLock::new(|| NEVER_AT_ANY_PRICE.map(|(phrase, reason)| (words(phrase), reason)));
static PERMIT_JOBS: LazyLock<[Vec<String>; PERMIT_TYPE.len()]> =
    LazyLock::new(|| PERMIT_TYPE.map(words));
static PERMIT_WORDS: LazyLock<[Vec<String>; PERMIT_PHRASES.len()]> =
    LazyLock::new(|| PERMIT_PHRASES.map(words));

/// Reads a gas keyword file into phrases of words; `None` when it is malformed or empty (AI-012).
pub(crate) fn parse_gas(text: &str) -> Option<Vec<Vec<String>>> {
    let file: GasFile = serde_saphyr::from_str(text).ok()?;
    let phrases: Vec<Vec<String>> = file
        .en
        .iter()
        .chain(&file.es)
        .map(|phrase| words(phrase))
        .filter(|phrase| !phrase.is_empty())
        .collect();
    (!phrases.is_empty()).then_some(phrases)
}

/// Why a job never reaches a handyman, whatever the AI says (AI-012, LIC-021, LIC-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeverHandyman {
    /// A gas keyword in the request or a candidate job type (AI-012, LIC-021).
    Gas,
    /// A hardwired smoke alarm (LIC-021).
    SmokeAlarm,
    /// Fire sprinklers (LIC-021).
    Sprinkler,
    /// A permit-type job (LIC-022).
    PermitType,
    /// Garage door work: springs, cables, tracks, openers or the door (LIC-005).
    GarageDoor,
}

/// What intake knows of a request: the homeowner's scrubbed words and the candidate job types.
#[derive(Debug, Clone, Copy)]
pub struct JobRequest<'a> {
    /// The scrubbed request text and answers (AI-004).
    pub text: &'a str,
    /// Every candidate job type, from the AI and the keyword rules alike (AI-011).
    pub candidates: &'a [String],
}

/// AI-012, LIC-005, LIC-021, LIC-022: whether a request is work no handyman may take, read from
/// the request text and every candidate job type, never from the AI's handyman reading. Gas comes
/// first; when the gas list cannot be read every request counts as gas (fail closed). Smoke
/// alarms, fire sprinklers and permit phrases are read in the text as well as the candidates.
/// Garage door work comes last (`garage_door`).
#[must_use]
pub fn never_handyman(request: &JobRequest<'_>) -> Option<NeverHandyman> {
    let mut texts: Vec<_> = readings(request.text).collect();
    let request_len = texts.len();
    texts.extend(request.candidates.iter().flat_map(|c| readings(c)));
    let Some(gas) = GAS_PHRASES.as_ref() else {
        return Some(NeverHandyman::Gas);
    };
    if texts
        .iter()
        .any(|text| gas.iter().any(|p| contains(text, p)))
    {
        return Some(NeverHandyman::Gas);
    }
    let at_any_price = EXCLUSIONS
        .iter()
        .find(|(phrase, _)| texts.iter().any(|text| contains(text, phrase)));
    if let Some((_, reason)) = at_any_price {
        return Some(*reason);
    }
    let in_text = texts[..request_len].iter().any(|text| {
        PERMIT_WORDS.iter().any(|p| contains(text, p))
            || wall_removal(text)
            || water_heater_replacement(text)
    });
    let permit = in_text
        || texts[request_len..]
            .iter()
            .any(|candidate| PERMIT_JOBS.contains(candidate));
    if !permit && is_garage_door(&texts[..request_len], &texts[request_len..]) {
        return Some(NeverHandyman::GarageDoor);
    }
    permit.then_some(NeverHandyman::PermitType)
}

/// LIC-005: whether any reading of the request or of a candidate is garage door work.
fn is_garage_door(request: &[Vec<String>], candidates: &[Vec<String>]) -> bool {
    request.iter().any(|text| garage_door::in_request(text))
        || candidates.iter().any(|c| garage_door::in_candidate(c))
}

/// A quote's price as the business entered it, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotePrice {
    /// One price for the whole job.
    Fixed(u64),
    /// A range; judged by its top (LIC-019).
    Range {
        /// The low end.
        low: u64,
        /// The high end.
        high: u64,
    },
    /// A diagnostic-visit quote: no full-job price to test, the certification covers it.
    TripFee,
}

impl QuotePrice {
    /// The amount the limits judge: the price, or the top of a range (LIC-019); none for a trip fee.
    #[must_use]
    pub fn top(self) -> Option<u64> {
        match self {
            Self::Fixed(amount) => Some(amount),
            Self::Range { low, high } => Some(low.max(high)),
            Self::TripFee => None,
        }
    }
}

/// A quote as submitted on the portal quote form (LIC-025, LIC-036).
#[derive(Debug, Clone, Copy)]
pub struct QuoteSubmission {
    /// The category's `construction_type` flag (LIC-019, LIC-020).
    pub construction_type: bool,
    /// The category's license rule.
    pub license: LicenseKind,
    /// Whether the quoting business works under the handyman exemption.
    pub handyman: bool,
    /// The price entered.
    pub price: QuotePrice,
    /// Whether the certification box on the price screen was ticked (LIC-025, LIC-036).
    pub certified: bool,
}

/// Why a submitted quote is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteRefusal {
    /// A handyman quote without the certification box ticked (LIC-025, LIC-036).
    NotCertified,
    /// $1,000.00 or more, top of any range, for construction work under the exemption: the portal
    /// explains Arizona's handyman limit (LIC-019).
    OverHandymanLimit,
}

/// LIC-019, LIC-020, LIC-024, LIC-025, LIC-036: a handyman quote needs the
/// certification box ticked; a construction-type quote from a handyman, or from any business in a
/// no-license construction-type category, is refused at $1,000.00 or more, top of any range. A
/// non-construction category has no limit (a $1,200 car detail, W29).
///
/// # Errors
///
/// [`QuoteRefusal::NotCertified`] or [`QuoteRefusal::OverHandymanLimit`].
pub fn check_quote(quote: &QuoteSubmission) -> Result<(), QuoteRefusal> {
    if quote.handyman && !quote.certified {
        return Err(QuoteRefusal::NotCertified);
    }
    let limited = quote.construction_type && (quote.handyman || quote.license == LicenseKind::None);
    match quote.price.top() {
        Some(top) if limited && top >= HANDYMAN_LIMIT_CENTS => Err(QuoteRefusal::OverHandymanLimit),
        Some(_) | None => Ok(()),
    }
}

/// A soft hyphen or invisible space may be inside a word
/// or between words. Keep the folded and separated readings independent.
fn readings(text: &str) -> impl Iterator<Item = Vec<String>> {
    use laftly_core::api::is_invisible;
    let separated = text
        .contains(is_invisible)
        .then(|| words(&text.replace(is_invisible, " ")));
    std::iter::once(words(text)).chain(separated)
}

/// Fold before splitting so composed and decomposed accents agree. Keep internal apostrophes.
/// A hyphen or any other dash separates words, so "gas-fired" is "gas fired" and "re-roof" is
/// "re roof", in the request, the candidates and every list alike (AI-012).
fn words(text: &str) -> Vec<String> {
    laftly_core::api::fold_text(text)
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// LIC-022: a replacement or installation can be in the request alone. Read the
/// action next to the unit in either order, never across a repair or another job.
fn water_heater_replacement(text: &[String]) -> bool {
    text.iter().enumerate().any(|(i, word)| {
        let rest = &text[i + 1..];
        let after = match (word.as_str(), rest) {
            ("water", [unit, tail @ ..]) if matches!(unit.as_str(), "heater" | "heaters") => tail,
            ("calentador" | "calentadores", [de, agua, tail @ ..])
                if de == "de" && agua == "agua" =>
            {
                tail
            }
            _ => return false,
        };
        heater_action(&text[..i], after)
    })
}

/// A part after "water heater" or "water heater replacement" names a part job (LIC-022).
const HEATER_PARTS: &[&str] = &[
    "element",
    "elements",
    "heating",
    "thermostat",
    "valve",
    "anode",
    "pan",
    "hose",
    "part",
    "parts",
    "filter",
    "resistencia",
    "termostato",
    "valvula",
];
/// Articles and modifiers between a replacement verb and the unit (LIC-022).
const HEATER_MODIFIERS: &[&str] = &[
    "a", "an", "the", "my", "our", "old", "broken", "leaking", "hot", "electric", "tankless", "el",
    "un", "mi", "de", "del",
];
/// English and Spanish actions before the unit (LIC-022).
const HEATER_ACTIONS: &[&str] = &[
    "replace",
    "replacing",
    "install",
    "installing",
    "replacement",
    "reemplazar",
    "cambiar",
    "instalar",
    "reemplazo",
    "cambio",
];

/// Linking words between the unit and a requested action (LIC-022).
const HEATER_LINKS: &[&str] = &[
    "needs",
    "need",
    "to",
    "be",
    "must",
    "electrico",
    "necesita",
    "necesitan",
    "un",
];

/// Whole-unit replacement or installation after the unit name (LIC-022).
const HEATER_OUTCOMES: &[&str] = &[
    "replaced",
    "replacing",
    "replacement",
    "installed",
    "installation",
    "reemplazo",
    "cambio",
];

/// LIC-022: "replace my water heater" and "water heater needs replacing" name the unit.
/// "Replace my water heater thermostat" and "water heater replacement parts" do not.
fn heater_action(before: &[String], after: &[String]) -> bool {
    if after
        .first()
        .is_some_and(|w| HEATER_PARTS.contains(&w.as_str()))
    {
        return false;
    }
    let mut prior = before
        .iter()
        .rev()
        .take(6)
        .map(String::as_str)
        .filter(|w| !HEATER_MODIFIERS.contains(w));
    // "Inspect my new water heater" describes its age, not an installation.
    let first = prior.next();
    let new_unit = matches!(first, Some("new" | "nuevo"));
    let lead = if new_unit { prior.next() } else { first };
    if lead.is_some_and(|w| HEATER_ACTIONS.contains(&w)) {
        return true;
    }
    let mut tail = after
        .iter()
        .take(6)
        .map(String::as_str)
        .skip_while(|w| HEATER_LINKS.contains(w));
    let next = tail.next();
    let following = tail.next();
    // A past installation can describe the appliance that needs a repair today.
    if matches!(next, Some("installed" | "replaced"))
        && (matches!(
            lead,
            Some("repair" | "inspect" | "flush" | "fix" | "service")
        ) || matches!(following, Some("last" | "yesterday" | "previously"))
            || after.iter().take(6).any(|w| w == "ago"))
    {
        return false;
    }
    let wants_new = matches!(lead, None | Some("need" | "want" | "necesito" | "quiero"))
        && (new_unit || matches!(next, Some("nuevo" | "nuevos")))
        && !matches!(next, Some("repair" | "inspection" | "flush"));
    (wants_new || next.is_some_and(|w| HEATER_OUTCOMES.contains(&w)))
        && !following.is_some_and(|w| HEATER_PARTS.contains(&w))
}

/// Whether request words `text` remove a wall (LIC-022): a [`WALL_REMOVAL_VERBS`] verb,
/// then at most [`MAX_WALL_FILLERS`] [`WALL_FILLERS`] words, then a [`WALLS`] word that is not
/// the name of a [`WALL_THINGS`] thing ("the wall shelf"); or a wall
/// word, at most two words, then a [`WALL_REMOVED`] word ("the wall was removed"). "Patch a hole
/// in the wall" and "remove the picture from the wall" are no removal.
fn wall_removal(text: &[String]) -> bool {
    let is_wall = |w: &String| WALLS.contains(&w.as_str());
    let verb_before = WALL_REMOVAL_VERBS.iter().any(|verb| {
        let verb = words(verb);
        (0..text.len()).any(|i| {
            text[i..].starts_with(&verb) && {
                let rest = &text[i + verb.len()..];
                let fillers = rest
                    .iter()
                    .take_while(|w| WALL_FILLERS.contains(&w.as_str()))
                    .count();
                let thing = rest
                    .get(fillers + 1)
                    .is_some_and(|w| WALL_THINGS.contains(&w.as_str()));
                fillers <= MAX_WALL_FILLERS && rest.get(fillers).is_some_and(is_wall) && !thing
            }
        })
    });
    let removed_after = (0..text.len()).any(|i| {
        is_wall(&text[i])
            && text[i + 1..]
                .iter()
                .take(3)
                .any(|w| WALL_REMOVED.contains(&w.as_str()))
    });
    verb_before || removed_after
}

/// Whether `phrase` appears in `text` as consecutive whole words.
fn contains(text: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty() && text.windows(phrase.len()).any(|window| window == phrase)
}
