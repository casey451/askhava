//! Decides who may receive a card on licenses alone.
//!
//! Work that an agency licenses goes only to its license holders, work that needs no license only
//! to businesses on the city list, and the job types in between are split. There is no database
//! here. A handyman's card carries the condition that `handyman::check_quote` enforces on each
//! quote. [`eligibility_for_request`] keeps dangerous requests from a handyman whatever the AI
//! read.
//! Requirements: AI-012, CARD-001, LIC-005, LIC-011, LIC-012, LIC-013, LIC-014, LIC-015, LIC-016,
//! LIC-019, LIC-020, LIC-021, LIC-022, LIC-023, LIC-024, LIC-025, LIC-028, LIC-029, LIC-030,
//! LIC-031, LIC-047.

use unicode_normalization::UnicodeNormalization;

use crate::city_list::names_of;
use crate::handyman::{JobRequest, never_handyman};
use crate::models::{
    Agency, CityListStanding, CityRecord, Eligibility, Holder, InspectionFee, Job, LicenseKind,
    NoCardReason, PestRecordCategory, SaleAnswer,
};

/// The catalog code of the only category LIC-015's fee-free rule applies to.
const HOME_INSPECTION: &str = "home_inspection";

/// Whether `holder` may receive `job`'s card on its licenses (LIC-011 to LIC-016, LIC-028 to
/// LIC-031, LIC-047).
///
/// - No license: only a business matched on the city list, and only for a listed job type
///   (dryer-vent cleaning, plug-in lights, weekly pool cleaning; LIC-011, LIC-028, LIC-029,
///   LIC-031); the handyman category's jobs, a vent reroute among them, are handyman cards (LIC-028).
/// - ROC: a business whose classes cover the job type, or a handyman on the city list for a listed
///   job type of a handyman-allowed category (cameras, appliances, pool repair; LIC-014, LIC-030,
///   LIC-031). Refused job types (gas pool heater, gas or line work) go to licensed businesses only.
/// - Agency: only that agency's licensees (LIC-012, LIC-015, LIC-016); alarms need the Board
///   certificate and an ROC low-voltage class (LIC-013). A pest category job goes through the
///   attestation alone whatever its license kind says (LIC-012).
///
/// This does not apply the AI-012, LIC-005, LIC-021, LIC-022 handyman block (gas, smoke-alarm,
/// sprinkler, permit-type and garage door requests); code that chooses recipients must call [`eligibility_for_request`].
#[must_use]
pub fn eligibility(job: &Job, holder: &Holder) -> Eligibility {
    if Agency::for_category(&job.category) == Some(Agency::PestManagement) {
        return pest(job, holder);
    }
    match job.license {
        LicenseKind::None => no_license(job, holder),
        LicenseKind::Roc if holder.roc_covers => Eligibility::Card,
        LicenseKind::Roc => handyman(job, holder),
        LicenseKind::StateAgency => agency_only(job, holder),
        LicenseKind::RocAndStateAgency => roc_and_agency(job, holder),
    }
}

/// AI-012, LIC-005, LIC-021, LIC-022: [`eligibility`] for one job type of a request, except that a
/// handyman card is withheld (`RefusedJobType`) when the request text or any candidate job type, or
/// this job type itself, is gas, smoke-alarm, sprinkler, permit-type or garage door work. The AI's handyman reading
/// is never an input.
#[must_use]
pub fn eligibility_for_request(
    job: &Job,
    holder: &Holder,
    request: &JobRequest<'_>,
) -> Eligibility {
    let outcome = eligibility(job, holder);
    if outcome != Eligibility::HandymanCard {
        return outcome;
    }
    let own = [job.job_type.clone()];
    let blocked = never_handyman(request).is_some()
        || never_handyman(&JobRequest {
            text: "",
            candidates: &own,
        })
        .is_some();
    if blocked {
        Eligibility::NoCard(NoCardReason::RefusedJobType)
    } else {
        outcome
    }
}

/// LIC-011, LIC-028, LIC-029, LIC-031: a no-license job needs a city-list match; a job type the
/// category refuses (a new outlet for holiday lights, a vent reroute for vent cleaning) is not
/// no-license work; the handyman category's jobs go only to a business signed up as a handyman.
fn no_license(job: &Job, holder: &Holder) -> Eligibility {
    if !job.listed {
        return Eligibility::NoCard(NoCardReason::RefusedJobType);
    }
    match holder.city_list {
        CityListStanding::Pending => Eligibility::NoCard(NoCardReason::CityListPending),
        CityListStanding::Matched if job.handyman_allowed && holder.handyman => {
            Eligibility::HandymanCard
        }
        CityListStanding::Matched if job.handyman_allowed => {
            Eligibility::NoCard(NoCardReason::NotHandyman)
        }
        CityListStanding::Matched => Eligibility::Card,
    }
}

/// LIC-014, LIC-030, LIC-031: a handyman takes a listed job type of a handyman-allowed ROC category,
/// under $1,000 with no permit, once it is on the city list (LIC-011).
fn handyman(job: &Job, holder: &Holder) -> Eligibility {
    if !job.listed {
        return Eligibility::NoCard(NoCardReason::RefusedJobType);
    }
    if !(job.handyman_allowed && holder.handyman) {
        return Eligibility::NoCard(NoCardReason::RocNotCovered);
    }
    match holder.city_list {
        CityListStanding::Matched => Eligibility::HandymanCard,
        CityListStanding::Pending => Eligibility::NoCard(NoCardReason::CityListPending),
    }
}

/// LIC-015, LIC-016: only the category's agency licensees (pest never reaches here, LIC-012).
fn agency_only(job: &Job, holder: &Holder) -> Eligibility {
    match Agency::for_category(&job.category) {
        Some(agency) if holder.agencies.contains(&agency) => Eligibility::Card,
        Some(agency) => Eligibility::NoCard(NoCardReason::AgencyMissing(agency)),
        None => Eligibility::NoCard(NoCardReason::AgencyUnmapped),
    }
}

/// LIC-012, LIC-047: a pest job goes only to a business that attested a Department license and is
/// not paused by a homeowner's report; termite and pre-emergent job types also need the attested
/// record category. An ROC class or `agencies` entry never opens pest work.
fn pest(job: &Job, holder: &Holder) -> Eligibility {
    let Some(attestation) = &holder.pest else {
        return Eligibility::NoCard(NoCardReason::AgencyMissing(Agency::PestManagement));
    };
    if attestation.is_paused() {
        return Eligibility::NoCard(NoCardReason::PestPaused);
    }
    match PestRecordCategory::needed_for(&job.job_type) {
        Some(needed) if !attestation.holds(needed) => {
            Eligibility::NoCard(NoCardReason::PestCategoryMissing(needed))
        }
        Some(_) | None => Eligibility::Card,
    }
}

/// LIC-013: an alarm job needs the Board alarm certificate and an ROC class covering it (R-67,
/// CR-67 or broader, as the license map says).
fn roc_and_agency(job: &Job, holder: &Holder) -> Eligibility {
    let Some(agency) = Agency::for_category(&job.category) else {
        return Eligibility::NoCard(NoCardReason::AgencyUnmapped);
    };
    if !holder.agencies.contains(&agency) {
        return Eligibility::NoCard(NoCardReason::AgencyMissing(agency));
    }
    if holder.roc_covers {
        Eligibility::Card
    } else {
        Eligibility::NoCard(NoCardReason::RocNotCovered)
    }
}

/// LIC-015, FEE-045: a home-inspection job is fee-free when intake's sale question was answered yes
/// or the request names a fee-free job type (buyer, pre-listing or refinance inspection: the
/// catalog's `fee_free_job_types`); a general condition inspection, and any job outside the
/// `home_inspection` category, keeps the normal introduction fee by job size here (pest control's
/// fee-free termite report for a sale or loan is read from the catalog).
#[must_use]
pub fn inspection_fee(job: &Job, answer: SaleAnswer, job_type_fee_free: bool) -> InspectionFee {
    if job.category != HOME_INSPECTION {
        return InspectionFee::Normal;
    }
    match answer {
        SaleAnswer::Yes => InspectionFee::FeeFree,
        SaleAnswer::No | SaleAnswer::NotAnswered if job_type_fee_free => InspectionFee::FeeFree,
        SaleAnswer::No | SaleAnswer::NotAnswered => InspectionFee::Normal,
    }
}

/// LIC-011: a no-license business is `Matched` when one row of today's city list shares a
/// name with it (business name, trade name or owner name, compared without case, spacing or
/// punctuation) and no city license number on both sides disagrees; otherwise it stays `Pending`,
/// to be read again against the next daily list. Activation with the identity code, keeping the
/// join date, is `businesses`'.
#[must_use]
pub fn city_list_standing(business: &CityRecord, list: &[CityRecord]) -> CityListStanding {
    standing_for(business, list)
}

/// Compare a business with candidate rows without copying the list.
pub(crate) fn standing_for<'a>(
    business: &CityRecord,
    list: impl IntoIterator<Item = &'a CityRecord>,
) -> CityListStanding {
    let own = CityMatch::new(business);
    let matched = list
        .into_iter()
        .any(|row| own.matches(&CityMatch::new(row)));
    if matched {
        CityListStanding::Matched
    } else {
        CityListStanding::Pending
    }
}

#[cfg(test)]
thread_local! {
    /// Requests for a record's comparison names on this test thread.
    pub(crate) static NAME_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Compared names and number for one business or city entry. A page keeps
/// these only for the current list, so the next import is visible immediately.
pub(crate) struct CityMatch {
    names: Vec<String>,
    number: Option<String>,
}

impl CityMatch {
    /// Discard empty names, but keep a supplied punctuation-only number
    /// distinct from a missing number.
    pub(crate) fn new(record: &CityRecord) -> Self {
        #[cfg(test)]
        NAME_READS.set(NAME_READS.get() + 1);
        Self {
            names: names_of(record)
                .map(compared)
                .filter(|name| !name.is_empty())
                .collect(),
            number: record.license_number.as_deref().map(compared),
        }
    }

    /// LIC-011. Any shared name counts unless both sides give conflicting numbers.
    pub(crate) fn matches(&self, other: &Self) -> bool {
        if let (Some(own), Some(listed)) = (&self.number, &other.number)
            && (own.is_empty() || own != listed)
        {
            return false;
        }
        self.names.iter().any(|name| other.names.contains(name))
    }
}

/// LIC-011's comparison: lower case, letters and digits only, words joined by one space ("LLC"
/// and "Inc" are kept, so such a difference goes to review); `own_record` uses it too. An accent
/// counts, and is the same letter however it is encoded (NFC).
pub(crate) fn compared(text: &str) -> String {
    text.nfc()
        .collect::<String>()
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// LIC-011: punctuation alone cannot identify a city record.
pub(crate) fn city_number_key(number: &str) -> Option<String> {
    let key = compared(number);
    (!key.is_empty()).then_some(key)
}
