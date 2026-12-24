//! The card pool: everything matching needs to send one job's cards, read at send time (T251;
//! CARD-001, CARD-002, CARD-004, CARD-016, BIZ-049, CON-020, LIC-043; D-1013, D-1014, D-1715,
//! D-1760, D-2708, D-2712, D-2943).
//!
//! [`card_pool`] builds the [`CardJob`] (the job's own town only, D-1014; the stored candidates,
//! each with its category's license rule from the stored catalog; the scrubbed description) and
//! the business pool for it: the businesses serving the town (`businesses::api::businesses_in_towns`)
//! whose status `receives_cards` and for which `may_get_cards` holds now, each with its towns,
//! ticked job types, overflow switch and licensing holder (`businesses::api::holding`, with a
//! no-license business's stored names as `Known.city_names`, so a city-list match can stand;
//! never an owner name), filtered through [`capable_pool`] by the job's band floor and recurring
//! flag; and the owner pauses (`ops::api::is_paused`: the "all" switch and the category's trade
//! switch). It never names another module's table.
//!
//! T249 (CARD-024, D-1519, D-1521): with the job's ZIP, [`card_pool`] also fills the [`Reach`]:
//! the job's centroid (`catalog::api::zip_location`) and, for every other business with a service
//! area, whatever town it serves, its base ZIP centroid and radius, all read in one statement
//! (`businesses::api::service_areas`, T601, D-4196); a business whose radius reaches the job
//! joins the pool by the same reads and skips, so a send scans `businesses.service_area` once,
//! whatever the number of businesses with one. A job with no
//! ZIP or no centroid, or a business with no service area or a base with no centroid, is towns only.
//!
//! T654 (CARD-015, LIC-008, D-4310, D-5117): a business keeps its ROC classes only while its
//! latest daily check overall is Active (`licensing::api::latest_check_allows_card`).
//! [`card_pool_at`], the card senders' entry, also needs that check under LIC-008's 72 hours old
//! at the caller's `now`; plain [`card_pool`] (coverage counts and display names) has no clock
//! and does not test the age. Neither reads the wall clock or the database's.
//!
//! T716 (D-4777, D-5333): [`pair_coverage`] counts a request's coverage from its stored (trade,
//! job type) pairs, each candidate under its own trade's license rule, as INT-017 tells it, and
//! [`pair_pool_at`] sends to the same pairs (D-5606); each pair's trade pause applies (CARD-016).

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    AccountStatus, BusinessesError, Known, active_in_category, business, business_names,
    businesses_in_towns, capabilities, holding, job_types, may_get_cards, service_areas, towns,
};
use laftly_catalog::api::{Category, Centroid, category, service_area_towns, zip_location};
use laftly_licensing::api::{
    CityRecord, ClassMap, FailureLimits, Freshness, Job, LicenseKind, RequestIntake, arizona_day,
    latest_check_allows_card, request_intake,
};
use laftly_ops::api::{Switch, is_paused};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::capability_match::{JobFit, capable_pool};
use crate::job_text::CardFacts;
use crate::models::{
    BusinessReach, CardBusiness, CardJob, Coverage, OfferTown, OwnerPauses, Pool, Pooled,
    QuotesError, Reach,
};
use crate::rules::coverage_in_reach;
use crate::service::MIN_ACTIVE_BUSINESSES;

/// What one job's card send needs (CARD-001, CARD-016, CARD-020).
#[derive(Debug, Clone)]
pub struct CardPool {
    /// The shipped license map matching reads (LIC-043).
    pub map: &'static ClassMap,
    /// The job as matching reads it.
    pub job: CardJob,
    /// The businesses that may get the card, after the capability skips.
    pub businesses: Vec<Pooled>,
    /// The owner pauses in force.
    pub pauses: OwnerPauses,
    /// The job's location and the reach of each business in another town (CARD-024).
    pub reach: Reach,
    /// The category's display name, for the card notice's subject.
    pub category_name: String,
    /// The town's display name, for the card notice's subject.
    pub town_name: String,
    /// Every candidate job type is fee-free (FEE-045), for the card's fee line.
    pub fee_free: bool,
}

fn biz<T>(result: Result<T, BusinessesError>) -> Result<T, QuotesError> {
    result.map_err(|_| QuotesError::Business)
}

/// CARD-001, CARD-002, CARD-016, CARD-024, BIZ-049, D-2708: the pool for a job in `town` at `zip`
/// (none: towns only) with the stored card's `facts`, scrubbed `text` and the homeowner's band
/// floor (`None` when unanswered).
///
/// # Errors
/// [`QuotesError::Database`] when the catalog, the town or a pause cannot be read (an unknown
/// category or town is one too), [`QuotesError::LicenseMap`] when the shipped map does not load,
/// [`QuotesError::Business`] when a business cannot be read.
pub async fn card_pool(
    conn: &mut PgConnection,
    job: ((&str, Option<&str>), &CardFacts),
    text: String,
    band_floor_cents: Option<u64>,
) -> Result<CardPool, QuotesError> {
    pool_for(conn, job, (text, band_floor_cents), any_age().into()).await
}

/// CARD-015, LIC-008, D-4310, D-5117: [`card_pool`] for a card send at the caller's `now` (the
/// worker clock): a business keeps its ROC classes only when its latest daily check is Active
/// and was made after `now` less LIC-008's 72 hours (`FailureLimits::default()`, D-5123) against
/// a list dated on or after that instant's Arizona day, so ROC cards stop at the check's
/// `checked_at` plus 72 hours exactly.
///
/// # Errors
/// As [`card_pool`].
pub async fn card_pool_at(
    conn: &mut PgConnection,
    job: ((&str, Option<&str>), &CardFacts),
    text: String,
    band_floor_cents: Option<u64>,
    now: Timestamp,
) -> Result<CardPool, QuotesError> {
    pool_for(conn, job, (text, band_floor_cents), fresh_at(now).into()).await
}

/// CARD-018, D-5077: [`card_pool_at`] with no ZIP and no band floor for business `id` alone, so a
/// late card reads one business, not every one in the town (L-3063).
///
/// # Errors
/// As [`card_pool`].
pub(crate) async fn late_pool_at(
    conn: &mut PgConnection,
    (town, facts): (&str, &CardFacts),
    text: String,
    id: Uuid,
    now: Timestamp,
) -> Result<CardPool, QuotesError> {
    let read = Read {
        only: Some(id),
        ..fresh_at(now).into()
    };
    pool_for(conn, ((town, None), facts), (text, None), read).await
}

/// CARD-001, CARD-016, LIC-043, D-5606: [`card_pool_at`] whose candidates are the job's stored
/// (trade, job type) `pairs`, matched as [`pair_coverage`] counts them ([`pair_jobs`]), so the
/// send reaches exactly the businesses the coverage line counted; each pair's own trade decides
/// its license and its owner pause (a paused electrical trade stops a handyman job's electrical
/// pair). The category name, fee and recurring rules stay the stored category's.
///
/// # Errors
/// As [`card_pool`].
pub async fn pair_pool_at(
    conn: &mut PgConnection,
    job: ((&str, Option<&str>), &CardFacts),
    (text, band_floor_cents): (String, Option<u64>),
    pairs: &[(String, String)],
    now: Timestamp,
) -> Result<CardPool, QuotesError> {
    let read = Read {
        pairs: Some(pairs),
        ..fresh_at(now).into()
    };
    pool_for(conn, job, (text, band_floor_cents), read).await
}

/// LIC-008: any latest Active check, however old.
fn any_age() -> Freshness {
    Freshness {
        checked_since: Timestamp::UNIX_EPOCH,
        listed_since: arizona_day(Timestamp::UNIX_EPOCH),
    }
}

/// LIC-008, D-5117: the freshness a send at `now` asks of a business's ROC check (72 hours).
fn fresh_at(now: Timestamp) -> Freshness {
    let pause_after = FailureLimits::default().pause_after;
    let since = now.saturating_sub(pause_after).unwrap_or(now);
    Freshness {
        checked_since: since + SignedDuration::from_micros(1),
        listed_since: arizona_day(since),
    }
}

/// CARD-001, LIC-043, INT-017, D-4777, D-5333: the request coverage of a job whose candidates
/// are the stored (trade, job type) `pairs`, each matched under its own trade's license rule (so
/// "breaker trips" under a handyman request needs the electrical license, D-105), counted as
/// `service::request_coverage` counts: not covered unless the job's category opens
/// ([`MIN_ACTIVE_BUSINESSES`]), else the in-reach count of [`card_pool`]'s pool. Pairs, not job
/// type names, since one name can belong to two trades ("leak repair").
///
/// # Errors
/// As [`card_pool`]; [`QuotesError::Business`] when the active count cannot be read.
pub async fn pair_coverage(
    conn: &mut PgConnection,
    ((town, zip), facts): ((&str, Option<&str>), &CardFacts),
    pairs: &[(String, String)],
) -> Result<Coverage, QuotesError> {
    let map = ClassMap::shipped().map_err(|_| QuotesError::LicenseMap)?;
    let active = biz(active_in_category(conn, &facts.category).await)?;
    let opening = map.opening(&facts.category);
    if request_intake(opening, active, MIN_ACTIVE_BUSINESSES) != RequestIntake::Open {
        return Ok(Coverage::NotCovered);
    }
    let job = ((town, zip), facts);
    let read = Read {
        pairs: Some(pairs),
        ..any_age().into()
    };
    let pool = pool_for(conn, job, (String::new(), None), read).await?;
    let chosen = Pool {
        businesses: &pool.businesses,
        pauses: &pool.pauses,
    };
    Ok(coverage_in_reach(map, &pool.job, &chosen, &pool.reach))
}

/// What [`pool_for`] reads: every business the job reaches, unless it is told otherwise.
struct Read<'a> {
    /// How new a business's latest Active daily check must be for it to keep its ROC classes.
    fresh: Freshness,
    /// The candidates, each under its own trade's rule ([`pair_jobs`]) and trade pause.
    pairs: Option<&'a [(String, String)]>,
    /// The one business to read, whatever town it serves (matching still asks for the town).
    only: Option<Uuid>,
}

impl From<Freshness> for Read<'_> {
    fn from(fresh: Freshness) -> Self {
        Self {
            fresh,
            pairs: None,
            only: None,
        }
    }
}

/// The shared body of [`card_pool`], [`card_pool_at`], [`late_pool_at`], [`pair_pool_at`] and
/// [`pair_coverage`].
async fn pool_for(
    conn: &mut PgConnection,
    ((town, zip), facts): ((&str, Option<&str>), &CardFacts),
    (text, band_floor_cents): (String, Option<u64>),
    read: Read<'_>,
) -> Result<CardPool, QuotesError> {
    let stored = category(conn, &facts.category)
        .await
        .map_err(|_| QuotesError::Database)?
        .ok_or(QuotesError::Database)?;
    let place = service_area_towns()
        .map_err(|_| QuotesError::Database)?
        .into_iter()
        .find(|t| t.code == town)
        .ok_or(QuotesError::Database)?;
    let fit = JobFit {
        band_floor_cents,
        recurring: facts.candidates.iter().any(|t| recurring(&stored, t)),
    };
    let (candidates, trades) = match read.pairs {
        Some(pairs) => pair_jobs(conn, &stored, pairs).await?,
        None => (
            candidate_jobs(&stored, &facts.candidates)?,
            vec![stored.clone()],
        ),
    };
    let job_at = match zip {
        Some(z) => zip_location(z).map_err(|_| QuotesError::Database)?,
        None => None,
    };
    let (ids, reach) = match read.only {
        Some(id) => (vec![id], Reach::default()),
        None => reached(conn, &place.code, job_at).await?,
    };
    let businesses = pooled(conn, &ids, fit, read.fresh).await?;
    let pauses = owner_pauses(conn, &trades).await?;
    let fee_free = facts.candidates.iter().all(|t| fee_free(&stored, t));
    Ok(CardPool {
        map: ClassMap::shipped().map_err(|_| QuotesError::LicenseMap)?,
        job: CardJob {
            towns: vec![OfferTown {
                code: place.code,
                state: place.state,
            }],
            candidates,
            text,
        },
        businesses,
        pauses,
        reach,
        category_name: stored.name,
        town_name: place.name,
        fee_free,
    })
}

/// REC-002, BIZ-049: recurring work, as `businesses::api::is_recurring` reads the catalog file,
/// read here from the stored category: a recurring category's job type that is not one-time.
fn recurring(stored: &Category, job_type: &str) -> bool {
    stored.recurring
        && !stored
            .job_types
            .iter()
            .any(|t| t.name == job_type && t.one_time)
}

/// FEE-045: the stored job type is fee-free.
fn fee_free(stored: &Category, job_type: &str) -> bool {
    stored
        .job_types
        .iter()
        .any(|t| t.name == job_type && t.fee_free)
}

/// LIC-043: each candidate job type with its category's license rule.
fn candidate_jobs(stored: &Category, job_types: &[String]) -> Result<Vec<Job>, QuotesError> {
    let license = LicenseKind::parse(&stored.license_kind).map_err(|_| QuotesError::Database)?;
    Ok(job_types
        .iter()
        .map(|t| Job {
            category: stored.code.clone(),
            job_type: t.clone(),
            license,
            handyman_allowed: stored.handyman_allowed,
            listed: stored.job_types.iter().any(|s| &s.name == t),
        })
        .collect())
}

/// LIC-043, CARD-001, D-4777, D-5606: each stored (trade, job type) pair with its own trade's
/// license rule, read from the stored catalog (the job's own category is `stored`, already read),
/// with every category the pairs name (`stored` first), whose owner pauses then apply.
async fn pair_jobs(
    conn: &mut PgConnection,
    stored: &Category,
    pairs: &[(String, String)],
) -> Result<(Vec<Job>, Vec<Category>), QuotesError> {
    let mut jobs = Vec::new();
    let mut trades = vec![stored.clone()];
    for (trade, job_type) in pairs {
        if !trades.iter().any(|c| c.code == *trade) {
            let own = category(conn, trade)
                .await
                .map_err(|_| QuotesError::Database)?
                .ok_or(QuotesError::Database)?;
            trades.push(own);
        }
        let own = trades.iter().find(|c| c.code == *trade);
        let own = own.ok_or(QuotesError::Database)?;
        jobs.extend(candidate_jobs(own, std::slice::from_ref(job_type))?);
    }
    Ok((jobs, trades))
}

/// CARD-016, OPS-003, D-5606: the "all" switch and the trade switch of each of `trades` (scoped
/// by the stored category's record ID). No town switch is read: no town has a record ID to scope
/// one (D-3181).
async fn owner_pauses(
    conn: &mut PgConnection,
    trades: &[Category],
) -> Result<OwnerPauses, QuotesError> {
    let on = |r: Result<bool, _>| r.map_err(|_| QuotesError::Database);
    let all = on(is_paused(conn, Switch::All).await)?;
    let mut paused = BTreeSet::new();
    for stored in trades {
        if on(is_paused(conn, Switch::Trade(stored.id)).await)? {
            paused.insert(stored.code.clone());
        }
    }
    Ok(OwnerPauses {
        all,
        towns: BTreeSet::new(),
        trades: paused,
    })
}

/// CARD-001, CARD-024, D-1519, D-4196: the businesses serving `town`, then, for a job at
/// `job_at`, every other business with a service area whose radius reaches it, whatever town it
/// serves, with its reach; every service area comes from one read.
async fn reached(
    conn: &mut PgConnection,
    town: &str,
    job_at: Option<Centroid>,
) -> Result<(Vec<Uuid>, Reach), QuotesError> {
    let mut ids = biz(businesses_in_towns(conn, &[town.to_owned()]).await)?;
    let in_town: BTreeSet<Uuid> = ids.iter().copied().collect();
    let mut reach = Reach {
        job: job_at,
        ..Reach::default()
    };
    if job_at.is_none() {
        return Ok((ids, reach));
    }
    for (id, area) in biz(service_areas(conn).await)? {
        if in_town.contains(&id) {
            continue;
        }
        let Some(base) = area.location else {
            continue;
        };
        let radius_miles = area.area.radius_miles();
        reach
            .businesses
            .insert(id, BusinessReach { base, radius_miles });
        if reach.reaches(id) {
            ids.push(id);
        }
    }
    Ok((ids, reach))
}

/// CARD-001, CON-020, BIZ-049: the businesses `ids` that may get cards now, less the capability
/// skips.
async fn pooled(
    conn: &mut PgConnection,
    ids: &[Uuid],
    fit: JobFit,
    fresh: Freshness,
) -> Result<Vec<Pooled>, QuotesError> {
    let mut pool = Vec::new();
    for &id in ids {
        if let Some(one) = one_business(conn, id, fresh).await? {
            pool.push(one);
        }
    }
    let ids: Vec<Uuid> = pool.iter().map(|p| p.card.id).collect();
    let answers = biz(capabilities(conn, &ids).await)?;
    Ok(capable_pool(&pool, fit, &answers))
}

/// One business as matching reads it, or `None` when it may not get cards now (CARD-016,
/// CON-020, D-1715). An active business has passed its identity check; its license standing is
/// the holder's (D-3181), except that its ROC classes are kept only when its latest daily check
/// overall is Active and within `fresh` (CARD-015, LIC-008, LIC-007, PICK-020, D-4310): otherwise
/// `classes` is empty, so an ROC category gives no card, while agency, pest, handyman and
/// no-license standing are unchanged.
async fn one_business(
    conn: &mut PgConnection,
    id: Uuid,
    fresh: Freshness,
) -> Result<Option<Pooled>, QuotesError> {
    let record = biz(business(conn, id).await)?;
    let consented = may_get_cards(conn, id)
        .await
        .map_err(|_| QuotesError::Business)?;
    if !record.status.receives_cards() || !consented {
        return Ok(None);
    }
    Ok(Some(Pooled {
        card: card_business(conn, (id, record.status), fresh).await?,
        overflow_on: record.overflow_on,
    }))
}

/// CARD-004, D-1018: each of `holders` as matching reads it, whatever its status, consent or
/// capability answers, since a holder's checklist keeps overflow off even while it is paused. A
/// paused business gets no daily check, so its latest Active check counts at any age; an ID that
/// is no business is left out (L-3073).
///
/// # Errors
/// [`QuotesError::Business`] or [`QuotesError::Database`].
pub(crate) async fn holder_cards(
    conn: &mut PgConnection,
    holders: &[Uuid],
) -> Result<Vec<CardBusiness>, QuotesError> {
    let mut cards = Vec::with_capacity(holders.len());
    for &id in holders {
        let record = match business(conn, id).await {
            Err(BusinessesError::UnknownBusiness) => continue,
            read => biz(read)?,
        };
        cards.push(card_business(conn, (id, record.status), any_age()).await?);
    }
    Ok(cards)
}

/// The business `id` as matching reads it; its ROC classes only under a check within `fresh`
/// ([`one_business`]).
async fn card_business(
    conn: &mut PgConnection,
    (id, status): (Uuid, AccountStatus),
    fresh: Freshness,
) -> Result<CardBusiness, QuotesError> {
    let names = biz(business_names(conn, id).await)?.map(|n| CityRecord {
        business_name: n.business_name,
        trade_name: n.trade_name,
        owner_name: None,
        license_number: n.city_license_number,
    });
    let known = Known {
        roc_license: None,
        city_names: names.as_ref(),
    };
    let parts = biz(holding(conn, id, known).await)?;
    let checked = latest_check_allows_card(conn, id, fresh).await;
    let classes = match checked.map_err(|_| QuotesError::Database)? {
        true => parts.classes,
        false => Vec::new(),
    };
    let ticked = biz(job_types(conn, id).await)?
        .into_iter()
        .map(|c| (c.category, c.job_type))
        .collect();
    Ok(CardBusiness {
        id,
        status,
        verified: true,
        towns: biz(towns(conn, id).await)?.into_iter().collect(),
        ticked,
        classes,
        licenses: parts.holder,
    })
}
