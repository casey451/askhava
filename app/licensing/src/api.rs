//! The public face of `laftly-licensing`: everything other crates may call.
//!
//! Whether a business may receive a job's card on its licenses alone, the limits on handymen, the
//! daily state and city lists, the live lookup, the class map that says which license covers which
//! job, a business's own records at sign-up, and the license lines on a quote card. `quotes` adds
//! towns and ticked job types when it chooses who gets a card. Nothing here decides that.
//! Requirements: AI-012, BIZ-002, BIZ-016, BIZ-050, CARD-001, CARD-015, FEE-045, LIC-006, LIC-007,
//! LIC-008, LIC-009, LIC-010, LIC-011, LIC-012, LIC-013, LIC-014, LIC-015, LIC-016, LIC-019,
//! LIC-020, LIC-021, LIC-022, LIC-023, LIC-024, LIC-025, LIC-026, LIC-027, LIC-028, LIC-029,
//! LIC-030, LIC-031, LIC-032, LIC-034, LIC-035, LIC-036, LIC-037, LIC-038, LIC-039, LIC-043,
//! LIC-044, LIC-045, LIC-046, LIC-047, LIC-048.

pub use crate::card_facts::{CardFacts, CardFactsError, card_facts, card_facts_of};
pub use crate::class_changes::{
    ClassChange, RocList, bound_businesses, class_changes, latest_check_active, latest_roc_list,
    roc_lists,
};
pub use crate::class_map::{
    ClassMap, ClassMapError, JobTypeKey, Opening, ProjectLimitRefusal, RequestIntake,
    STRUCTURAL_JOB_TYPES, SignUpOutcome, request_intake,
};
pub use crate::daily_lists::{
    ACTIVE_CHECK_KIND, ActiveLicenses, DAILY_LISTS_KIND, DailyList, DailyListSettings,
    LIST_HOUR_KEY, LIST_RETRY_KEY, LOOKUP_BATCH_KEY, ListRun, RocStanding, lock_checks, next_slot,
    recheck_paused, roc_standing, run_daily_list, schedule_daily_lists, unknown_since,
};
pub use crate::handlers::{
    FailureLimits, LIST_FAILING_ALERT, LIST_STILL_FAILING_ALERT, ListFailureAlert, LookupOutcome,
    UnknownStanding, alert_list_failure, arizona_day, end_date_pauses, list_failure_alerts,
    lookup_at_pick, lookup_while_list_fails, unknown_standing,
};
pub use crate::handyman::{
    HANDYMAN_CARD_LINE, HANDYMAN_LIMIT_CENTS, JobRequest, NeverHandyman, QuotePrice, QuoteRefusal,
    QuoteSubmission, check_quote, never_handyman,
};
pub use crate::holder::{
    HolderError, HolderInputs, HolderParts, holder_for, record_agency_license,
    record_pest_attestation, record_typed_agency_number, same_typed_licenses,
};
pub use crate::imports::{
    CITY_HEADER, CityRow, ImportError, ParsedList, ROC_HEADER, RocRow, RocStatus,
    normalise_license_number, parse_city_list, parse_roc_list,
};
pub use crate::lines::{
    CardLanguage, CardLine, Issuer, LicenseFacts, LinesError, NoLicenseFacts, licensed_lines,
    no_license_lines,
};
pub use crate::models::{
    Agency, CityListStanding, CityRecord, Eligibility, Holder, InspectionFee, Job, LicenseKind,
    LicensingError, NoCardReason, PestAttestation, PestRecordCategory, SaleAnswer,
};
pub use crate::own_record::{
    OwnRecord, RECORD_HEADER, RECORD_UNREADABLE_ALERT, RecordList, RecordRead, bound_roc_number,
    bound_roc_numbers, city_match_number, names_agree, read_own_record, read_own_record_pooled,
};
pub use crate::pest_report::{
    PEST_LICENSE_REPORTED_ALERT, PestReplacement, PestReport, replace_pest_number,
    report_pest_license_wrong,
};
pub use crate::rules::{city_list_standing, eligibility, eligibility_for_request, inspection_fee};
pub use crate::service::{
    DailyCheck, Freshness, ImportSummary, ReadBack, check_license, check_license_at, city_standing,
    import_city_list, import_roc_list, latest_check_allows_card, read_back, roc_check_allows_card,
};
