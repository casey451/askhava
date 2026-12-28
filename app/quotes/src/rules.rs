//! Decides who receives a job card. No database.
//!
//! A business must be active, serve the town or reach it by its radius, tick one of the possible
//! job types, and hold a license for all of them. There is no cap. The owner's pauses skip a trade,
//! a town or everything. When nobody fits, the card goes to licensed businesses that asked for
//! "jobs nobody else covers" ([`match_job`]). [`match_job_held`] is the same for a second run. A
//! function ending in `_in_reach` also matches by radius; the one without it goes by town only.
//! [`coverage`] counts the same match, so the number a homeowner is told is the number that get the
//! card.
//!
//! Requirements: BIZ-049, CARD-001, CARD-002, CARD-003, CARD-004, CARD-016, CARD-024, INT-017,
//! INT-032, LIC-035, LIC-043.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use laftly_businesses::api::AccountStatus;
use laftly_licensing::api::{
    ClassMap, Eligibility, Job, JobRequest, eligibility, eligibility_for_request,
};
use sqlx::types::Uuid;

use crate::models::{
    CardBusiness, CardDecision, CardJob, Coverage, OwnerPauses, Pool, Reach, Recipient, Skip,
};

/// One selection, including any holder and overflow checks. A split trade
/// gets its own selection because its candidate list differs.
struct Selection<'a> {
    job: &'a CardJob,
    candidates: OnceCell<Vec<String>>,
    handyman: OnceCell<Eligibility>,
}

impl<'a> Selection<'a> {
    /// Wait until a business reaches the license check before copying job types.
    fn new(job: &'a CardJob) -> Self {
        Self {
            job,
            candidates: OnceCell::new(),
            handyman: OnceCell::new(),
        }
    }
}

/// CARD-001, CARD-002, LIC-035, LIC-043: whether `business` receives `job`'s card, and as a
/// handyman when any candidate is a handyman card. Checks run in the order of [`Skip`].
#[must_use]
pub fn card_for(map: &ClassMap, job: &CardJob, business: &CardBusiness) -> CardDecision {
    card_for_in_reach(map, job, business, &Reach::default())
}

/// CARD-024, CARD-001, CARD-002: [`card_for`] where `reach` may also put the business in reach of
/// the job by its radius.
#[must_use]
pub fn card_for_in_reach(
    map: &ClassMap,
    job: &CardJob,
    business: &CardBusiness,
    reach: &Reach,
) -> CardDecision {
    gate(map, &Selection::new(job), business, true, reach)
}

/// CARD-016, CARD-001, CARD-004: [`card_for`] under the owner pauses; with `overflow` the ticks
/// are not asked, as for a "jobs nobody else covers" card (every other check still applies).
#[must_use]
pub fn card_under(
    map: &ClassMap,
    job: &CardJob,
    pauses: &OwnerPauses,
    (business, overflow): (&CardBusiness, bool),
) -> CardDecision {
    under_in_reach(
        map,
        &Selection::new(job),
        pauses,
        (business, overflow),
        &Reach::default(),
    )
}

/// CARD-016, CARD-024: [`card_under`] with the radius side of the town test.
fn under_in_reach(
    map: &ClassMap,
    selection: &Selection<'_>,
    pauses: &OwnerPauses,
    (business, overflow): (&CardBusiness, bool),
    reach: &Reach,
) -> CardDecision {
    if owner_paused(pauses, selection.job, business) {
        return CardDecision::Skip(Skip::OwnerPaused);
    }
    gate(map, selection, business, !overflow, reach)
}

/// CARD-001, CARD-003, CARD-004, CARD-016: every business that receives the card: the checklist
/// match under the owner pauses, or, when that reaches nobody, every licensed business with
/// "jobs nobody else covers" on. No cap. The first send of a job; a rerun uses
/// [`match_job_held`].
#[must_use]
pub fn match_job(map: &ClassMap, job: &CardJob, pool: &Pool<'_>) -> Vec<Recipient> {
    match_job_held(map, job, pool, &[])
}

/// CARD-004, CARD-018, TD-LIC-03: [`match_job`] for a job whose cards `held` (business
/// IDs) already went out. Overflow also stays off when a holder's checklist covers the job, even
/// if that holder is now paused or inactive: one business ticked it, so overflow doesn't apply.
#[must_use]
pub fn match_job_held(
    map: &ClassMap,
    job: &CardJob,
    pool: &Pool<'_>,
    held: &[Uuid],
) -> Vec<Recipient> {
    match_job_held_in_reach(map, job, pool, held, &Reach::default())
}

/// CARD-024, CARD-004: [`match_job_held`] where `reach` may also put a business
/// in reach of the job by its radius, for the checklist match, overflow and the holder check.
#[must_use]
pub fn match_job_held_in_reach(
    map: &ClassMap,
    job: &CardJob,
    pool: &Pool<'_>,
    held: &[Uuid],
    reach: &Reach,
) -> Vec<Recipient> {
    let holders: Vec<CardBusiness> = pool
        .businesses
        .iter()
        .filter(|p| held.contains(&p.card.id))
        .map(|p| p.card.clone())
        .collect();
    match_job_covered(map, job, pool, &holders, reach)
}

/// CARD-004: [`match_job_held_in_reach`] with the job's card holders given apart from the
/// pool, so a holder the pool leaves out (paused, say) still keeps overflow off.
pub(crate) fn match_job_covered(
    map: &ClassMap,
    job: &CardJob,
    pool: &Pool<'_>,
    holders: &[CardBusiness],
    reach: &Reach,
) -> Vec<Recipient> {
    match_selection(map, &Selection::new(job), pool, holders, reach)
}

/// Share the request analysis across the checklist, holders and overflow pass.
fn match_selection(
    map: &ClassMap,
    selection: &Selection<'_>,
    pool: &Pool<'_>,
    holders: &[CardBusiness],
    reach: &Reach,
) -> Vec<Recipient> {
    let under = |overflow: bool| {
        pool.businesses
            .iter()
            .filter(move |p| !overflow || p.overflow_on)
            .filter_map(move |p| {
                chosen(
                    &p.card,
                    under_in_reach(map, selection, pool.pauses, (&p.card, overflow), reach),
                )
            })
            .collect::<Vec<_>>()
    };
    let checklist = under(false);
    let covered_by_holder = || {
        let mut holders = holders.iter();
        holders.any(|card| checklist_covers(map, selection, card, reach))
    };
    if checklist.is_empty() && !covered_by_holder() {
        under(true)
    } else {
        checklist
    }
}

/// CARD-004: the business's checklist covers the job whatever its status or the owner
/// pauses: verified, serving an offer town, licensed and ticking a candidate.
fn checklist_covers(
    map: &ClassMap,
    selection: &Selection<'_>,
    business: &CardBusiness,
    reach: &Reach,
) -> bool {
    let active = CardBusiness {
        status: AccountStatus::Active,
        ..business.clone()
    };
    chosen(business, gate(map, selection, &active, true, reach)).is_some()
}

/// INT-017, INT-032: how many businesses [`match_job`] reaches; when none, SPLIT only if
/// no active, verified business serving an offer town is licensed for every candidate job type
/// (ticks, overflow switch and owner pauses aside), the candidates span two or more trades and one
/// trade's part alone reaches a business; otherwise not covered.
#[must_use]
pub fn coverage(map: &ClassMap, job: &CardJob, pool: &Pool<'_>) -> Coverage {
    coverage_in_reach(map, job, pool, &Reach::default())
}

/// CARD-024, INT-017, INT-032: [`coverage`] counted by the same in-reach test as
/// [`match_job_held_in_reach`], so the count equals the recipients of a first send.
#[must_use]
pub fn coverage_in_reach(
    map: &ClassMap,
    job: &CardJob,
    pool: &Pool<'_>,
    reach: &Reach,
) -> Coverage {
    let selection = Selection::new(job);
    let n = match_selection(map, &selection, pool, &[], reach).len();
    if n > 0 {
        return Coverage::Send(n);
    }
    let one_license_covers_all = pool
        .businesses
        .iter()
        .any(|p| chosen(&p.card, gate(map, &selection, &p.card, false, reach)).is_some());
    if one_license_covers_all {
        return Coverage::NotCovered;
    }
    let trades: BTreeSet<&str> = job.candidates.iter().map(|c| c.category.as_str()).collect();
    let part_reaches = |trade: &&str| {
        let part = CardJob {
            candidates: job
                .candidates
                .iter()
                .filter(|c| c.category == *trade)
                .cloned()
                .collect(),
            ..job.clone()
        };
        !match_job_covered(map, &part, pool, &[], reach).is_empty()
    };
    if trades.len() > 1 && trades.iter().any(part_reaches) {
        Coverage::Split
    } else {
        Coverage::NotCovered
    }
}

/// CARD-016, OPS-003: the "all" switch, a candidate's trade switch, the switch of the
/// job's own town (the first offer town: a paused town takes no new jobs), or the switch of every
/// Arizona offer town the business serves is on.
fn owner_paused(pauses: &OwnerPauses, job: &CardJob, business: &CardBusiness) -> bool {
    let own_town_paused = job
        .towns
        .first()
        .is_some_and(|t| pauses.towns.contains(&t.code));
    let mut served = job
        .towns
        .iter()
        .filter(|t| t.state.trim().eq_ignore_ascii_case("AZ") && business.towns.contains(&t.code))
        .peekable();
    let towns_paused = served.peek().is_some() && served.all(|t| pauses.towns.contains(&t.code));
    pauses.all
        || own_town_paused
        || towns_paused
        || job
            .candidates
            .iter()
            .any(|c| pauses.trades.contains(&c.category))
}

/// The checks of CARD-001 in the order of [`Skip`]; `checklist` false leaves out the ticks.
fn gate(
    map: &ClassMap,
    selection: &Selection<'_>,
    business: &CardBusiness,
    checklist: bool,
    reach: &Reach,
) -> CardDecision {
    let job = selection.job;
    if !business.status.receives_cards() {
        return CardDecision::Skip(Skip::NotActive);
    }
    if !business.verified {
        return CardDecision::Skip(Skip::NotVerified);
    }
    if !in_reach(job, business, reach) {
        return CardDecision::Skip(Skip::OutOfTown);
    }
    if job.candidates.is_empty() {
        return CardDecision::Skip(Skip::NoCandidates);
    }
    if checklist && !job.candidates.iter().any(|c| ticked(business, c)) {
        return CardDecision::Skip(Skip::NothingTicked);
    }
    covered(map, selection, business)
}

/// CARD-001, CARD-003: every business that receives the card, in the order given; no cap.
#[must_use]
pub fn recipients(map: &ClassMap, job: &CardJob, businesses: &[CardBusiness]) -> Vec<Recipient> {
    let selection = Selection::new(job);
    let reach = Reach::default();
    businesses
        .iter()
        .filter_map(|b| chosen(b, gate(map, &selection, b, true, &reach)))
        .collect()
}

/// The recipient a decision makes, if any.
fn chosen(business: &CardBusiness, decision: CardDecision) -> Option<Recipient> {
    let handyman = match decision {
        CardDecision::Card => false,
        CardDecision::HandymanCard => true,
        CardDecision::Skip(_) => return None,
    };
    Some(Recipient {
        business: business.id,
        handyman,
    })
}

/// CARD-001, CARD-002, INT-022: the business serves one of the job's offer towns that is in
/// Arizona; a town outside Arizona is never offered.
fn serves(job: &CardJob, business: &CardBusiness) -> bool {
    job.towns
        .iter()
        .any(|t| arizona(&t.state) && business.towns.contains(&t.code))
}

/// CARD-024, CARD-002, INT-022: the business serves an offered Arizona town, or the job's
/// own town is in Arizona and its location is within the business's radius (inclusive).
fn in_reach(job: &CardJob, business: &CardBusiness, reach: &Reach) -> bool {
    serves(job, business)
        || (job.towns.first().is_some_and(|t| arizona(&t.state)) && reach.reaches(business.id))
}

/// INT-022: the state is Arizona.
fn arizona(state: &str) -> bool {
    state.trim().eq_ignore_ascii_case("AZ")
}

/// CARD-001, BIZ-004: the business ticked this job type in this category.
fn ticked(business: &CardBusiness, job: &Job) -> bool {
    business
        .ticked
        .contains(&(job.category.clone(), job.job_type.clone()))
}

#[cfg(test)]
thread_local! {
    /// Counts request analyses on the current matching test's thread.
    pub(crate) static HANDYMAN_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// CARD-001, LIC-035, LIC-043: every candidate must be a card; one handyman card makes the whole
/// card a handyman card, and the first uncovered candidate's reason is the skip.
fn covered(map: &ClassMap, selection: &Selection<'_>, business: &CardBusiness) -> CardDecision {
    let job = selection.job;
    let request = JobRequest {
        text: &job.text,
        candidates: selection
            .candidates
            .get_or_init(|| job.candidates.iter().map(|c| c.job_type.clone()).collect()),
    };
    let classes: Vec<&str> = business.classes.iter().map(String::as_str).collect();
    let mut handyman = false;
    for candidate in &job.candidates {
        let mut holder = business.licenses.clone();
        holder.roc_covers = map.covers(&classes, &candidate.category, &candidate.job_type);
        // Check each holder and class first. Only a handyman card needs the
        // request exclusions. Every candidate, including this one, is in the request.
        let outcome = match eligibility(candidate, &holder) {
            Eligibility::HandymanCard => *selection.handyman.get_or_init(|| {
                #[cfg(test)]
                HANDYMAN_CHECKS.set(HANDYMAN_CHECKS.get() + 1);
                eligibility_for_request(candidate, &holder, &request)
            }),
            other => other,
        };
        match outcome {
            Eligibility::Card => {}
            Eligibility::HandymanCard => handyman = true,
            Eligibility::NoCard(reason) => return CardDecision::Skip(Skip::NotCovered(reason)),
        }
    }
    if handyman {
        CardDecision::HandymanCard
    } else {
        CardDecision::Card
    }
}
