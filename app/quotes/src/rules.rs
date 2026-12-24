//! Who receives a job card (CARD-001 to CARD-003, LIC-035, LIC-043). Pure functions, no database.
//!
//! A business receives the card when it is active and verified, serves one of the job's Arizona
//! offer towns (its own town or a neighbouring one, by the same rules, CARD-002), ticked at least
//! one candidate job type, and its licenses cover every candidate job type: ROC cover comes only
//! from the license map (`licensing::api::ClassMap`, so a subclassification gets only its own
//! scope, LIC-035) and every other license rule from `licensing::api::eligibility_for_request`.
//! There is no cap on recipients (CARD-003). The largest-job and recurring-work skips of CARD-001
//! (BIZ-049) are T155's (D-492).
//!
//! T184 added [`match_job`]: an owner pause for everything, a candidate's trade, the job's own
//! town or every offer town a business serves skips it (CARD-016); when no business's checklist
//! gets the card, it goes to the licensed businesses with "jobs nobody else covers" on, ticks
//! aside (CARD-004, D-1018); and [`coverage`] counts the same match for the INT-017 line or
//! offers INT-032's SPLIT (D-1019). [`match_job_held`] is the rerun: a card holder whose checklist
//! covers the job keeps overflow off.
//!
//! T249 added radius matching (CARD-024, D-1519): each `_in_reach` twin takes a [`Reach`], and a
//! business passes the town test when it serves an offered Arizona town or, for a job whose own
//! town is in Arizona, the job's ZIP centroid is within its radius of its base ZIP centroid
//! (inclusive). Every other check is unchanged, so a radius only adds reach. The functions without
//! the suffix are their twin with the empty `Reach`: towns only.

use std::collections::BTreeSet;

use laftly_businesses::api::AccountStatus;
use laftly_licensing::api::{ClassMap, Eligibility, Job, JobRequest, eligibility_for_request};
use sqlx::types::Uuid;

use crate::models::{
    CardBusiness, CardDecision, CardJob, Coverage, OwnerPauses, Pool, Reach, Recipient, Skip,
};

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
    gate(map, job, business, true, reach)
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
    under_in_reach(map, job, pauses, (business, overflow), &Reach::default())
}

/// CARD-016, CARD-024: [`card_under`] with the radius side of the town test.
fn under_in_reach(
    map: &ClassMap,
    job: &CardJob,
    pauses: &OwnerPauses,
    (business, overflow): (&CardBusiness, bool),
    reach: &Reach,
) -> CardDecision {
    if owner_paused(pauses, job, business) {
        return CardDecision::Skip(Skip::OwnerPaused);
    }
    gate(map, job, business, !overflow, reach)
}

/// CARD-001, CARD-003, CARD-004, CARD-016: every business that receives the card: the checklist
/// match under the owner pauses, or, when that reaches nobody, every licensed business with
/// "jobs nobody else covers" on (D-1018). No cap. The first send of a job; a rerun uses
/// [`match_job_held`].
#[must_use]
pub fn match_job(map: &ClassMap, job: &CardJob, pool: &Pool<'_>) -> Vec<Recipient> {
    match_job_held(map, job, pool, &[])
}

/// CARD-004, CARD-018, TD-LIC-03, D-1018: [`match_job`] for a job whose cards `held` (business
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

/// CARD-024, CARD-004, D-1018, D-1519: [`match_job_held`] where `reach` may also put a business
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

/// CARD-004, D-1018: [`match_job_held_in_reach`] with the job's card holders given apart from the
/// pool, so a holder the pool leaves out (paused, say) still keeps overflow off (L-3073).
pub(crate) fn match_job_covered(
    map: &ClassMap,
    job: &CardJob,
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
                    under_in_reach(map, job, pool.pauses, (&p.card, overflow), reach),
                )
            })
            .collect::<Vec<_>>()
    };
    let checklist = under(false);
    let covered_by_holder = || {
        let mut holders = holders.iter();
        holders.any(|card| checklist_covers(map, job, card, reach))
    };
    if checklist.is_empty() && !covered_by_holder() {
        under(true)
    } else {
        checklist
    }
}

/// CARD-004, D-1018: the business's checklist covers the job whatever its status or the owner
/// pauses: verified, serving an offer town, licensed and ticking a candidate.
fn checklist_covers(map: &ClassMap, job: &CardJob, business: &CardBusiness, reach: &Reach) -> bool {
    let active = CardBusiness {
        status: AccountStatus::Active,
        ..business.clone()
    };
    chosen(business, gate(map, job, &active, true, reach)).is_some()
}

/// INT-017, INT-032, D-1019: how many businesses [`match_job`] reaches; when none, SPLIT only if
/// no active, verified business serving an offer town is licensed for every candidate job type
/// (ticks, overflow switch and owner pauses aside), the candidates span two or more trades and one
/// trade's part alone reaches a business; otherwise not covered.
#[must_use]
pub fn coverage(map: &ClassMap, job: &CardJob, pool: &Pool<'_>) -> Coverage {
    coverage_in_reach(map, job, pool, &Reach::default())
}

/// CARD-024, INT-017, INT-032, D-1519: [`coverage`] counted by the same in-reach test as
/// [`match_job_held_in_reach`], so the count equals the recipients of a first send.
#[must_use]
pub fn coverage_in_reach(
    map: &ClassMap,
    job: &CardJob,
    pool: &Pool<'_>,
    reach: &Reach,
) -> Coverage {
    let reached = |j: &CardJob| match_job_held_in_reach(map, j, pool, &[], reach);
    let n = reached(job).len();
    if n > 0 {
        return Coverage::Send(n);
    }
    let one_license_covers_all = pool
        .businesses
        .iter()
        .any(|p| chosen(&p.card, gate(map, job, &p.card, false, reach)).is_some());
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
        !reached(&part).is_empty()
    };
    if trades.len() > 1 && trades.iter().any(part_reaches) {
        Coverage::Split
    } else {
        Coverage::NotCovered
    }
}

/// CARD-016, OPS-003, D-1018: the "all" switch, a candidate's trade switch, the switch of the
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
    job: &CardJob,
    business: &CardBusiness,
    checklist: bool,
    reach: &Reach,
) -> CardDecision {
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
    covered(map, job, business)
}

/// CARD-001, CARD-003: every business that receives the card, in the order given; no cap.
#[must_use]
pub fn recipients(map: &ClassMap, job: &CardJob, businesses: &[CardBusiness]) -> Vec<Recipient> {
    businesses
        .iter()
        .filter_map(|b| chosen(b, card_for(map, job, b)))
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

/// CARD-024, CARD-002, INT-022, D-1519: the business serves an offered Arizona town, or the job's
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

/// CARD-001, LIC-035, LIC-043: every candidate must be a card; one handyman card makes the whole
/// card a handyman card, and the first uncovered candidate's reason is the skip.
fn covered(map: &ClassMap, job: &CardJob, business: &CardBusiness) -> CardDecision {
    let candidates: Vec<String> = job.candidates.iter().map(|c| c.job_type.clone()).collect();
    let request = JobRequest {
        text: &job.text,
        candidates: &candidates,
    };
    let classes: Vec<&str> = business.classes.iter().map(String::as_str).collect();
    let mut handyman = false;
    for candidate in &job.candidates {
        let mut holder = business.licenses.clone();
        holder.roc_covers = map.covers(&classes, &candidate.category, &candidate.job_type);
        match eligibility_for_request(candidate, &holder, &request) {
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
