//! The public face of `laftly-licensing`: everything other crates may call (D-481).
//!
//! [`eligibility`] says whether a business may receive a job's card on its licenses alone
//! (LIC-011 to LIC-016, LIC-028 to LIC-031, LIC-047); [`city_list_standing`] matches a no-license
//! business on the city list (LIC-011, D-177); [`inspection_fee`] says whether an inspection is a
//! fee-free job type (LIC-015, FEE-045). The handyman limits (T035): [`eligibility_for_request`]
//! withholds a handyman card from gas, smoke-alarm, sprinkler and permit-type requests (AI-012,
//! LIC-021, LIC-022); [`check_quote`] refuses an uncertified handyman quote or one at $1,000 or
//! more (LIC-019, LIC-020, LIC-025, LIC-036), each job judged only by its own price, with no
//! split-job check (LIC-023, D-2407); [`HANDYMAN_CARD_LINE`] is the LIC-024 line. `quotes` combines these with towns and ticked job types
//! (CARD-001) when it chooses recipients.
//!
//! The daily lists (T036): [`import_roc_list`] and [`import_city_list`] record the day's lists,
//! skipping and counting malformed rows and refusing an empty or mostly malformed list;
//! [`check_license`] records a business's daily check and [`roc_check_allows_card`] lets an
//! ROC-licensed card go only after a fresh Active check of the covering license (CARD-015, LIC-007);
//! [`read_back`] gives the sign-up read-back of the classes on the state record (LIC-006, LIC-027);
//! [`city_standing`] matches a business on the latest city list (LIC-010, LIC-011).
//!
//! The card lines (T037): [`licensed_lines`] gives a licensed card's record-check line with its link
//! and its "license since" line; [`no_license_lines`] gives a no-license card's city-license line and
//! business-reported insurance after the handyman line (LIC-026, LIC-034, LIC-037, LIC-038, LIC-032).
//!
//! The live lookup (T180): [`lookup_at_pick`] makes the one lookup at a pick, a failed one is
//! `Unknown` and can't Confirm; [`unknown_standing`] keeps, warns and pauses (LIC-008);
//! [`end_date_pauses`] applies LIC-009; [`list_failure_alerts`], [`alert_list_failure`] and
//! [`lookup_while_list_fails`] cover a failing list (LIC-039).
//!
//! The class map (T153): [`ClassMap`] loads `docs/catalog/license_map.yaml`; [`ClassMap::covers`]
//! fills `Holder::roc_covers` (LIC-043, LIC-035), [`ClassMap::sign_up`] stops a commercial-only
//! record (LIC-044), [`ClassMap::check_project_limit`] applies the R-61 and R-62 limits (LIC-045),
//! [`ClassMap::opening`] and [`request_intake`] honor `launch_open` (LIC-046).
//!
//! The holder (T374, D-2712): [`record_pest_attestation`] and [`record_agency_license`] store a
//! business's other-agency licenses (LIC-047, LIC-015, LIC-016), and
//! [`record_typed_agency_number`] a BTR number typed at sign-up, unchecked (D-4310); [`holder_for`]
//! reads them with its ROC classes and city-list standing into [`HolderParts`] (LIC-006, LIC-011).
//!
//! The pest report (T389, D-3055): [`report_pest_license_wrong`] pauses a pest business's pest
//! jobs on a homeowner's wrong-license report and raises [`PEST_LICENSE_REPORTED_ALERT`];
//! [`replace_pest_number`] stores the number found on the Department's search and clears the
//! pause (LIC-047).
//!
//! The own record (T385, D-2954): [`read_own_record`] reads a business's own ROC or city record
//! once at sign-up into [`OwnRecord`], nothing kept (BIZ-002, LIC-008, LIC-010); [`names_agree`]
//! is BIZ-016's name check; [`city_match_number`] and [`bound_roc_number`] give the number it is
//! read under (LIC-011, LIC-048).
//!
//! The class changes (T372, D-2705): [`roc_lists`] and [`class_changes`] give each license
//! number whose Active classes on a recorded ROC list differ from those on the last earlier list
//! it had any on (D-3355; a missing or lapsed number is no change); [`bound_businesses`] and
//! [`latest_check_active`] read the daily checks (BIZ-050, LIC-043, CARD-015).
//!
//! The daily run (T371, D-2704): [`run_daily_list`] is the [`DAILY_LISTS_KIND`] handler that
//! fetches and records one [`DailyList`] and, while it fails, raises the LIC-039 alerts once and
//! runs a capped batch of throttled lookups for the [`ActiveLicenses`] the composition gives;
//! [`schedule_daily_lists`] seeds it, [`DailyListSettings`] holds its settings.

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
