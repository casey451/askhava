//! Builds the card shown with each quote: name, price, license lines, review links and facts.
//!
//! Each read covers every quote on the page at once, so more quotes cost no more statements.
//! Never break: a business with no public name shows [`CARD_FALLBACK_NAME`], never a name from
//! elsewhere. No business phone or address is read. A quote without stored facts keeps its number,
//! price and Pick button and shows no card. A city license the latest city list doesn't match is not
//! shown.
//! Requirements: PICK-002, PICK-010, PICK-040, PICK-041, LIC-024, LIC-026, LIC-034, LIC-038, LIC-047,
//! BIZ-052.

use std::collections::HashMap;

use laftly_businesses::api::{
    Insurance, business_names_of, businesses as businesses_of, handymen, public_names,
};
use laftly_jobs::api::job_facts;
use laftly_licensing::api::{
    Agency, CardFacts, CardLanguage, CardLine, CityRecord, HANDYMAN_CARD_LINE, Issuer,
    LicenseFacts, NoLicenseFacts, card_facts_of, licensed_lines, no_license_lines,
};
use laftly_quotes::api::{
    CardSource, Price, ShownCard, quoted_prices, shown_cards, stored_facts_of,
};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::quote_page::Numbered;

/// PICK-041: the name a card shows, English then Spanish, for a business with no usable
/// public name.
pub const CARD_FALLBACK_NAME: [&str; 2] =
    ["No business name given", "Este negocio no dio su nombre"];

/// LIC-047: the Arizona Department of Agriculture's license search.
const PEST_SEARCH_LINK: &str = "https://searchagriculture.az.gov/mastercontent/licsearch.aspx";

/// LIC-047's words, `{number}` and `{brand}` filled; English in both languages, as LIC-024's.
const PEST_LINE: &str = "This business told us it holds Arizona Department of Agriculture pest \
                         license #{number}. {brand} has not independently verified this. Check it \
                         yourself:";

/// Why the cards could not be built; carries no value (rust-production R5).
#[derive(Debug, thiserror::Error)]
#[error("a quote card read failed")]
pub(crate) struct CardsError;

/// Each carded quote's number with its card lines, in page order.
pub(crate) type Cards = Vec<(usize, Vec<CardLine>)>;

/// The number, type and amount of each shown quote that has no card, in page order.
pub(crate) type Prices = Vec<(usize, [String; 2])>;

fn read<E>(_: E) -> CardsError {
    CardsError
}

/// PICK-002, PICK-041: the cards of `quotes` of `job` in `language`, each with its price, and the
/// price in English of each shown quote that has no card.
///
/// # Errors
///
/// [`CardsError`] when a read fails.
pub(crate) async fn priced_cards(
    db: &mut PgConnection,
    job: Uuid,
    quotes: &[Numbered],
    language: CardLanguage,
) -> Result<(Cards, Prices), CardsError> {
    let cards = quote_cards(db, job, quotes, language).await?;
    let prices = bare_prices(db, job, quotes, &cards).await?;
    Ok((cards, prices))
}

/// PICK-041, PICK-040, BIZ-052: the cards of `quotes` of `job` in `language`.
///
/// # Errors
///
/// [`CardsError`] when a read fails.
async fn quote_cards(
    db: &mut PgConnection,
    job: Uuid,
    quotes: &[Numbered],
    language: CardLanguage,
) -> Result<Cards, CardsError> {
    let shown: Vec<&Numbered> = quotes
        .iter()
        .filter(|q| !q.quote.withdrawn && !q.quote.unavailable)
        .collect();
    if shown.is_empty() {
        return Ok(Vec::new());
    }
    let Some(category) = job_facts(db, job).await.map_err(read)?.map(|f| f.category) else {
        return Ok(Vec::new());
    };
    let ids: Vec<Uuid> = shown.iter().map(|q| q.quote.business).collect();
    let names = public_names(db, &ids).await.map_err(read)?;
    let mut facts = stored_facts_of(db, job, &ids).await.map_err(read)?;
    let carded: Vec<Uuid> = ids
        .into_iter()
        .filter(|id| facts.contains_key(id))
        .collect();
    let mut lines = license_lines(db, &carded, &category, language).await?;
    let sources = carded.into_iter().filter_map(|business| {
        let business_name = names.iter().find(|(id, _)| *id == business).map_or_else(
            || CARD_FALLBACK_NAME[usize::from(language == CardLanguage::Spanish)].to_owned(),
            |(_, name)| name.clone(),
        );
        let source = CardSource {
            business_name,
            license_lines: lines.remove(&business).unwrap_or_default(),
            facts: facts.remove(&business)?,
        };
        Some((business, source))
    });
    let cards = shown_cards(db, job, sources.collect()).await;
    let cards: HashMap<Uuid, ShownCard> = cards.map_err(read)?.into_iter().collect();
    let numbered = shown.into_iter().filter_map(|q| {
        let card = cards.get(&q.quote.business)?;
        Some((q.number, card.priced_lines(language)))
    });
    Ok(numbered.collect())
}

/// PICK-002: the type and amount lines, in English, of each shown quote of `job` that `cards`
/// left without a card. No read when every shown quote has a card.
async fn bare_prices(
    db: &mut PgConnection,
    job: Uuid,
    quotes: &[Numbered],
    cards: &Cards,
) -> Result<Prices, CardsError> {
    let mut bare = Vec::new();
    for q in quotes.iter().filter(|q| !q.quote.unavailable) {
        if !cards.iter().any(|(n, _)| *n == q.number) {
            bare.push((q.number, q.quote.business));
        }
    }
    if bare.is_empty() {
        return Ok(Vec::new());
    }
    let prices = quoted_prices(db, job).await.map_err(read)?;
    let priced = bare.into_iter().filter_map(|(number, business)| {
        let price = prices.iter().find(|p| p.business == business)?;
        Some((number, price.lines(false)?))
    });
    Ok(priced.collect())
}

/// PICK-002, PICK-017: the type and amount lines the pick review shows for `business`'s quote on
/// `job`, in Spanish when `es`. When the quote still has the chosen `package`, the amount is that
/// package's alone (PICK-053). None when the read fails or the quote is withdrawn.
pub(crate) async fn review_price(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    package: Option<(String, u64)>,
    es: bool,
) -> Option<[String; 2]> {
    let prices = quoted_prices(db, job).await.ok()?;
    let mut quoted = prices.into_iter().find(|p| p.business == business)?;
    if let (Some(Price::Tiers(tiers)), Some(package)) = (&mut quoted.price, package)
        && tiers.contains(&package)
    {
        *tiers = vec![package];
    }
    quoted.lines(es)
}

/// LIC-024, LIC-026, LIC-034, LIC-038, LIC-047: the license lines of each of `businesses` for a job
/// of `category`, by business; none for a category the catalog does not hold.
async fn license_lines(
    db: &mut PgConnection,
    businesses: &[Uuid],
    category: &str,
    language: CardLanguage,
) -> Result<HashMap<Uuid, Vec<CardLine>>, CardsError> {
    let mut own = business_names_of(db, businesses).await.map_err(read)?;
    let asked = businesses.iter().map(|id| {
        let city = own.remove(id).map(|n| CityRecord {
            business_name: n.business_name,
            trade_name: n.trade_name,
            owner_name: None,
            license_number: n.city_license_number,
        });
        (*id, city)
    });
    let asked: Vec<_> = asked.collect();
    let Some(found) = card_facts_of(db, category, &asked).await.map_err(read)? else {
        return Ok(HashMap::new());
    };
    let unlicensed: Vec<Uuid> = (found.iter())
        .filter(|(_, facts)| matches!(facts, CardFacts::NoLicense { .. }))
        .map(|(id, _)| *id)
        .collect();
    let handymen = handymen(db, &unlicensed).await.map_err(read)?;
    let records = businesses_of(db, &unlicensed).await.map_err(read)?;
    let mut lines = HashMap::with_capacity(found.len());
    for (id, facts) in found {
        let own = match facts {
            CardFacts::Licensed(list) => licensed(list, language)?,
            CardFacts::NoLicense {
                mut facts,
                city_listed,
            } => {
                facts.handyman = handymen.contains(&id);
                let insurance = records.get(&id).ok_or(CardsError)?.insurance;
                facts.insurance = insurance.map(|i| i == Insurance::Yes);
                unlicensed_lines(&facts, city_listed, language)?
            }
        };
        lines.insert(id, own);
    }
    Ok(lines)
}

/// LIC-024, LIC-038: a no-license card's lines, without the city-license line for a
/// business the latest city list does not match.
fn unlicensed_lines(
    facts: &NoLicenseFacts,
    city_listed: bool,
    language: CardLanguage,
) -> Result<Vec<CardLine>, CardsError> {
    let mut lines = no_license_lines(facts, language).map_err(read)?;
    if !city_listed {
        lines.remove(usize::from(facts.handyman));
    }
    Ok(lines)
}

/// LIC-026, LIC-034, LIC-037, LIC-047: each license's lines, a pest license led by its attested
/// line with the Department's search link.
fn licensed(list: Vec<LicenseFacts>, language: CardLanguage) -> Result<Vec<CardLine>, CardsError> {
    let mut lines = Vec::new();
    for mut facts in list {
        // LIC-026. The template already supplies the issuer. Keep the state's
        // full identifier for every lookup and strip ROC only before digits here.
        if facts.issuer == Issuer::Roc
            && let Some(digits) = facts.number.strip_prefix("ROC")
            && !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
        {
            facts.number = digits.to_owned();
        }
        if facts.issuer == Issuer::Agency(Agency::PestManagement) {
            lines.push(pest_line(&facts.number));
        }
        lines.extend(licensed_lines(&facts, language).map_err(read)?);
    }
    Ok(lines)
}

/// A11Y-004: whether `line` keeps its English words on a Spanish card (the
/// LIC-024 and LIC-047 lines), so the page marks it `lang="en"`.
pub(crate) fn english_line(line: &CardLine) -> bool {
    line.text == HANDYMAN_CARD_LINE || line.link.as_deref() == Some(PEST_SEARCH_LINK)
}

/// LIC-047: the self-attested pest line for license `number`, linked to the license search.
fn pest_line(number: &str) -> CardLine {
    let text = PEST_LINE
        .replace("{number}", number)
        .replace("{brand}", laftly_core::api::brand().display_name());
    CardLine {
        text,
        link: Some(PEST_SEARCH_LINK.to_owned()),
    }
}

/// LIC-026. ROC supplies the prefix on some records. Preserve leading zeroes
/// and leave identifiers from other issuers alone.
#[test]
fn roc_label_appears_once_on_both_cards() {
    let mut license = LicenseFacts {
        issuer: Issuer::Roc,
        number: "ROC012345".to_owned(),
        checked_on: jiff::civil::date(2026, 10, 28),
        since_year: None,
    };
    for language in [CardLanguage::English, CardLanguage::Spanish] {
        let lines = licensed(vec![license.clone()], language).expect("ROC line");
        assert!(lines[0].text.starts_with("ROC #012345 "));
    }
    license.issuer = Issuer::Agency(Agency::SeptageHauler);
    let lines = licensed(vec![license], CardLanguage::English).expect("agency line");
    assert!(lines[0].text.contains("#ROC012345 "));
}
