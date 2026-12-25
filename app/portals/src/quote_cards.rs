//! The quote cards on the served quote page (T393, IC-71; PICK-041, PICK-040, PICK-010, LIC-024,
//! LIC-026, LIC-034, LIC-038, LIC-047, BIZ-052; D-2206, D-3080, D-3134, D-3642 to D-3645).
//!
//! [`quote_cards`] builds the card of each shown quote (not withdrawn, not unavailable): one read
//! of the public names (`businesses::api::public_names`), the license facts of the job's category
//! (`licensing::api::card_facts_of`) turned into lines in the page's language, with a no-license
//! card's handyman tick and insurance answer read here from `businesses::api` (licensing never
//! calls `businesses`), the quote's PICK-040 facts (`quotes::api::stored_facts_of`) and
//! `quotes::api::shown_cards`, which adds the Google and Yelp links, the after-hours line and the
//! "Updated <time>" line. A business `public_names` leaves out shows [`CARD_FALLBACK_NAME`] (D-3642),
//! never a name from anywhere else. Every read covers all the shown quotes at
//! once, so their number adds no statement (L-0511, D-7660). A quote with no stored facts, or a job with no stored
//! category, gets no card and keeps the page's number and Pick button (D-3134, D-3643). A pest
//! card leads with the LIC-047 attested line (D-3644). A no-license card the latest city list
//! does not match drops the city-license line (D-3646). No homeowner detail and no business phone
//! or address is read here (PICK-010).

use std::collections::HashMap;

use laftly_businesses::api::{
    Insurance, business_names_of, businesses as businesses_of, handymen, public_names,
};
use laftly_jobs::api::job_facts;
use laftly_licensing::api::{
    Agency, CardFacts, CardLanguage, CardLine, CityRecord, HANDYMAN_CARD_LINE, Issuer,
    LicenseFacts, NoLicenseFacts, card_facts_of, licensed_lines, no_license_lines,
};
use laftly_quotes::api::{CardSource, ShownCard, shown_cards, stored_facts_of};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::quote_page::Numbered;

/// PICK-041, D-3642: the name a card shows, English then Spanish, for a business with no usable
/// public name.
pub const CARD_FALLBACK_NAME: [&str; 2] =
    ["No business name given", "Este negocio no dio su nombre"];

/// LIC-047, D-3644: the Arizona Department of Agriculture's license search.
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

fn read<E>(_: E) -> CardsError {
    CardsError
}

/// PICK-041, PICK-040, BIZ-052, D-3134: the cards of `quotes` of `job` in `language`.
///
/// # Errors
///
/// [`CardsError`] when a read fails.
pub(crate) async fn quote_cards(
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
        Some((q.number, card.lines(language)))
    });
    Ok(numbered.collect())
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
            CardFacts::Licensed(list) => licensed(&list, language)?,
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

/// LIC-024, LIC-038, D-3646: a no-license card's lines, without the city-license line for a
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
fn licensed(list: &[LicenseFacts], language: CardLanguage) -> Result<Vec<CardLine>, CardsError> {
    let mut lines = Vec::new();
    for facts in list {
        if facts.issuer == Issuer::Agency(Agency::PestManagement) {
            lines.push(pest_line(&facts.number));
        }
        lines.extend(licensed_lines(facts, language).map_err(read)?);
    }
    Ok(lines)
}

/// A11Y-004, D-3644, D-3646: whether `line` keeps its English words on a Spanish card (the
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
