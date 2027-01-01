//! Sets up what work a business can do: job types, largest job and recurring work.
//!
//! [`holder_offer`] builds the checklist from everything the business holds, through the same
//! `licensing` rule that matching uses, so the two can't disagree. What its license covers comes
//! ticked. A licensed job type it doesn't cover can never be saved.
//!
//! [`save_capability`] stores the answers at sign-up, in one transaction. [`save_job_types`]
//! changes the ticks later, against an offer built again under a lock. Both lift the pause of a
//! business that had no covered job type. [`reapply_license`] runs when a license's classes change.
//!
//! Used only by tests: [`checklist_offer`], an older version that knows state license classes only.
//! Requirements: BIZ-004, BIZ-007, BIZ-010, BIZ-049, CARD-001, LIC-043.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use laftly_catalog::api::{Catalog, enabled_categories};
use laftly_core::api::{Cents, NewTask, brand, dollars, enqueue};
use laftly_licensing::api::{
    CityListStanding, ClassMap, Eligibility, HolderParts, Job, JobRequest, LicenseKind,
    eligibility_for_request,
};
use laftly_ops::api::{Actor, AuditEntry, Change, audit, audit_once};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::emergency_switch::{EMERGENCY_YES_LIFE, SwitchError, set_after_hours};
use crate::holding::{Known, holding};
use crate::license_reapply::{lift_no_cover, shipped};
use crate::models::{self, BusinessesError, db};
use crate::rules::JobTypeChoice;
use crate::service::{coverage_keys, pause_for_rule, report_edit, set_job_types, set_towns};
use crate::status::{AccountStatus, PauseReason};

/// The largest typed amount accepted, in cents ($10,000,000); a larger one does not parse
/// ([`LargestJob::parse`] gives `None`, the form's error), so "no limit" must be chosen.
pub const LARGEST_JOB_MAX_CENTS: u64 = 1_000_000_000;

/// BIZ-049: the largest job a business will quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LargestJob {
    /// No limit.
    NoLimit,
    /// At most this many cents.
    Cents(u64),
}

impl LargestJob {
    /// BIZ-049: reads the form's choice (`none`, `1500`, `5000` or `typed`) and, for `typed`, a
    /// dollar amount such as "2,500" or "$2,500.00". `None` for a missing choice or a typed amount
    /// that is empty, zero, not money or over [`LARGEST_JOB_MAX_CENTS`].
    #[must_use]
    pub fn parse(choice: &str, typed: &str) -> Option<Self> {
        match choice {
            "none" => Some(Self::NoLimit),
            "1500" => Some(Self::Cents(150_000)),
            "5000" => Some(Self::Cents(500_000)),
            "typed" => laftly_core::api::parse_dollar_cents(typed)
                .filter(|c| (1..=LARGEST_JOB_MAX_CENTS).contains(c))
                .map(Self::Cents),
            _ => None,
        }
    }

    /// The limit in cents; `None` is no limit.
    #[must_use]
    pub const fn cents(self) -> Option<u64> {
        match self {
            Self::NoLimit => None,
            Self::Cents(c) => Some(c),
        }
    }

    /// CARD-001, BIZ-049: true when an amount of `cents` is above the limit, so a size or budget
    /// band whose floor is `cents` lies entirely above it (a floor equal to the limit is not).
    #[must_use]
    pub const fn below(self, cents: u64) -> bool {
        match self {
            Self::NoLimit => false,
            Self::Cents(limit) => cents > limit,
        }
    }

    /// How the answer reads back: "No limit" or "$1,500".
    #[must_use]
    pub fn line(self) -> String {
        self.cents()
            .map_or_else(|| "No limit".to_owned(), whole_dollars)
    }
}

/// "$1,500" for 150000 cents (cents dropped only when zero).
#[must_use]
pub fn whole_dollars(cents: u64) -> String {
    dollars(cents, Cents::IfAny)
}

/// BIZ-049: a malformed limit must never change which cards arrive.
#[test]
fn typed_job_limits_require_exact_money() {
    let typed = |s| LargestJob::parse("typed", s);
    assert_eq!(typed("$2,500.07"), Some(LargestJob::Cents(250_007)));
    assert_eq!(typed("0.01"), Some(LargestJob::Cents(1)));
    let maximum = LargestJob::Cents(LARGEST_JOB_MAX_CENTS);
    assert_eq!(typed("$10,000,000.00"), Some(maximum));
    for bad in ["1,2", "$$12", "0", "10,000,000.01", "2,500.0"] {
        assert_eq!(typed(bad), None, "{bad}");
    }
}

/// The two capability answers matching reads (BIZ-049, CARD-001).
///
/// `quotes` reads these answers and skips a card the business said it
/// doesn't want: a job over its largest, or recurring work it doesn't
/// take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability {
    /// The largest job the business will quote.
    pub largest: LargestJob,
    /// Whether it takes recurring work.
    pub recurring: bool,
}

/// One checklist row (BIZ-049).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferRow {
    /// The category and job type.
    pub choice: JobTypeChoice,
    /// The license covers it, so it starts ticked; false is a no-license extra, unticked.
    pub licensed: bool,
    /// A recurring job type, dropped by a recurring-work "no".
    pub recurring: bool,
}

/// One trade's rows, in catalog order (BIZ-049).
///
/// The checklist shows what the license covers first, already ticked, and
/// then every job type that needs no license, not ticked. A trade that is
/// switched off is left out. Answering no to recurring work drops the job
/// types that only make sense as recurring work, before anything is
/// stored.
///
/// The after-hours answer is stored only when someone covers the business
/// at night. If nobody does, it is held back and the page says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeOffer {
    /// The category code.
    pub category: String,
    /// The category's display name.
    pub name: String,
    /// Its rows.
    pub rows: Vec<OfferRow>,
}

/// REC-002, BIZ-049: a recurring category's job type that is not one of its one-time jobs.
fn recurring_in((recurring, one_time): (bool, &[String]), job_type: &str) -> bool {
    recurring && !one_time.iter().any(|t| t == job_type)
}

/// BIZ-049, CARD-001: whether `job_type` in `category` is recurring work.
#[must_use]
pub fn is_recurring(catalog: &Catalog, category: &str, job_type: &str) -> bool {
    catalog
        .categories
        .iter()
        .any(|c| c.id == category && recurring_in((c.recurring, &c.one_time_job_types), job_type))
}

/// Used only by tests. The checklist (BIZ-049, BIZ-004, LIC-043) for a holder of `classes`: the
/// enabled categories' job types the license map gives the classes, then the enabled no-license
/// categories' job types as extras; a trade with neither is left out.
#[must_use]
pub fn checklist_offer(map: &ClassMap, catalog: &Catalog, classes: &[&str]) -> Vec<TradeOffer> {
    let covered = map.job_types(classes);
    let on: BTreeSet<&str> = catalog
        .categories
        .iter()
        .filter(|c| c.enabled)
        .map(|c| c.id.as_str())
        .collect();
    build_offer(
        catalog,
        |id| on.contains(id),
        |def, t| {
            let licensed = covered.contains(&(def.id.to_owned(), t.to_owned()));
            (licensed || def.kind == "none").then_some(licensed)
        },
    )
}

/// BIZ-049, BIZ-004, BIZ-021, LIC-002, LIC-003, LIC-012, LIC-014, LIC-015, LIC-016, LIC-019,
/// LIC-021, LIC-022, LIC-027, LIC-047: the checklist for everything `parts`
/// holds (ROC classes, agency licenses, pest attestation, handyman and city-list standing), over
/// the categories in the stored switch's `enabled` set. A job type of a licensed category (kind
/// not `none`) is pre-ticked exactly when `licensing::api::eligibility` gives a `Card`; any job
/// type is an unticked extra when it gives a `HandymanCard` and the job type is not gas,
/// smoke-alarm, sprinkler or permit work; a no-license job type is an unticked extra unless it is
/// refused or needs a handyman the business is not (`NotHandyman`), read as if the city list had
/// matched, so a pending match neither hides nor adds a trade. Licensed trades come first.
#[must_use]
pub fn holder_offer(
    map: &ClassMap,
    catalog: &Catalog,
    parts: &HolderParts,
    enabled: &BTreeSet<String>,
) -> Vec<TradeOffer> {
    let on = |id: &str| enabled.contains(id);
    build_offer(catalog, on, |def, t| holder_row(map, parts, def, t))
}

/// One row of [`holder_offer`]: `Some(true)` pre-ticked, `Some(false)` an unticked extra, `None`
/// left out (an unknown license kind is left out too).
fn holder_row(map: &ClassMap, parts: &HolderParts, def: &Trade<'_>, t: &str) -> Option<bool> {
    let license = LicenseKind::parse(def.kind).ok()?;
    let job = Job {
        category: def.id.to_owned(),
        job_type: t.to_owned(),
        license,
        handyman_allowed: def.handyman_allowed,
        listed: true,
    };
    let mut holder = parts.for_job(map, def.id, t);
    let no_license = license == LicenseKind::None;
    if no_license {
        holder.city_list = CityListStanding::Matched;
    }
    let own: &[String] = &[];
    let request = JobRequest {
        text: "",
        candidates: own,
    };
    match eligibility_for_request(&job, &holder, &request) {
        Eligibility::Card => Some(!no_license),
        Eligibility::HandymanCard => Some(false),
        Eligibility::NoCard(_) => None,
    }
}

/// LIC-002, LIC-003: the codes of the categories switched on in the stored catalog; a
/// category with no stored row is off (the rule intake's `catalog::api::is_enabled` follows).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn stored_enabled(conn: &mut PgConnection) -> Result<BTreeSet<String>, BusinessesError> {
    let codes = enabled_categories(conn).await;
    Ok(codes
        .map_err(|_| BusinessesError::Database)?
        .into_iter()
        .collect())
}

/// BIZ-049, BIZ-004, LIC-027: [`holder_offer`] for business `id`, its holder read once
/// through [`holding`] (with what the caller `known`s) and the categories through
/// [`stored_enabled`]; what the served sign-up and the portal show.
///
/// # Errors
///
/// [`BusinessesError::UnknownBusiness`] or [`BusinessesError::Database`].
pub async fn offer_for(
    conn: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
    (map, catalog): (&ClassMap, &Catalog),
) -> Result<Vec<TradeOffer>, BusinessesError> {
    let parts = holding(conn, id, known).await?;
    let enabled = stored_enabled(conn).await?;
    Ok(holder_offer(map, catalog, &parts, &enabled))
}

/// What a checklist row needs of its category: the code, the license kind and the handyman flag.
struct Trade<'a> {
    id: &'a str,
    kind: &'a str,
    handyman_allowed: bool,
}

/// The trades of a checklist: per category `on` says is switched on, the job types `row` offers
/// (`Some(licensed)`), a trade with none left out, licensed trades first (BIZ-049).
fn build_offer(
    catalog: &Catalog,
    on: impl Fn(&str) -> bool,
    row: impl Fn(&Trade<'_>, &str) -> Option<bool>,
) -> Vec<TradeOffer> {
    let mut offer = Vec::new();
    for def in catalog.categories.iter().filter(|c| on(&c.id)) {
        let rule = (def.recurring, def.one_time_job_types.as_slice());
        let trade = Trade {
            id: &def.id,
            kind: &def.license.kind,
            handyman_allowed: def.handyman_allowed,
        };
        let rows: Vec<OfferRow> = def
            .job_types
            .iter()
            .filter_map(|t| {
                row(&trade, t).map(|licensed| OfferRow {
                    choice: JobTypeChoice::new(&def.id, t),
                    licensed,
                    recurring: recurring_in(rule, t),
                })
            })
            .collect();
        if !rows.is_empty() {
            offer.push(TradeOffer {
                category: def.id.clone(),
                name: def.name.clone(),
                rows,
            });
        }
    }
    offer.sort_by_key(|t| !t.rows.iter().any(|r| r.licensed));
    offer
}

/// BIZ-049: the rows that start ticked, every job type the license covers.
#[must_use]
pub fn pre_ticked(offer: &[TradeOffer]) -> Vec<JobTypeChoice> {
    let rows = offer.iter().flat_map(|t| &t.rows);
    rows.filter(|r| r.licensed)
        .map(|r| r.choice.clone())
        .collect()
}

/// Every answer of the capability step (BIZ-049).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityAnswers {
    /// The ticked job types.
    pub ticked: Vec<JobTypeChoice>,
    /// The town codes served (BIZ-010).
    pub towns: Vec<String>,
    /// The largest job and recurring work.
    pub capability: Capability,
    /// Takes after-hours emergencies (BIZ-007).
    pub after_hours: bool,
}

/// What [`save_capability`] stored (BIZ-049, BIZ-007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilitySaved {
    /// The stored ticks ([`kept_ticks`]).
    pub ticks: Vec<JobTypeChoice>,
    /// BIZ-007: the after-hours "yes" was held back, not ticked, since nobody covers yet;
    /// the page links the owner to the emergency-switch page to turn on "Emergency emails at any
    /// hour" and answer the test email.
    pub after_hours_held: bool,
}

/// BIZ-049: the ticks to store: a recurring-work "no" drops the offer's recurring rows.
#[must_use]
pub fn kept_ticks(offer: &[TradeOffer], answers: &CapabilityAnswers) -> Vec<JobTypeChoice> {
    let recurring: BTreeSet<&JobTypeChoice> = offer
        .iter()
        .flat_map(|t| &t.rows)
        .filter(|r| r.recurring)
        .map(|r| &r.choice)
        .collect();
    let keep = |c: &&JobTypeChoice| answers.capability.recurring || !recurring.contains(c);
    answers.ticked.iter().filter(keep).cloned().collect()
}

/// BIZ-049, BIZ-004, BIZ-007, BIZ-010, LIC-043: stores the step's answers for business `id` in
/// one transaction with their audit rows: the ticks ([`kept_ticks`]) allowed only from the offer
/// rebuilt under the business lock as in [`save_job_types`] (with what the caller `known`s; never
/// the one the page showed), the towns, the after-hours answer through `set_after_hours`
/// at `now` with [`EMERGENCY_YES_LIFE`] (a "yes" ticks only while `covered`, else it is held back
/// and the tick left as stored), then the largest job and recurring answer. Last, a
/// `no_covered_job_type` pause is lifted as in [`save_job_types`].
///
/// # Errors
///
/// [`BusinessesError::NotCovered`] for a tick outside the rebuilt offer (nothing is stored),
/// `BadCode`, `UnknownBusiness`, `MovedOn`, `Refused`, `Database` or `Audit`.
pub async fn save_capability(
    conn: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
    answers: &CapabilityAnswers,
    (actor, now): (Actor, Timestamp),
) -> Result<CapabilitySaved, BusinessesError> {
    let towns: Vec<&str> = answers.towns.iter().map(String::as_str).collect();
    let mut tx = db(conn.begin().await)?;
    lock(&mut tx, id).await?;
    let (offer, parts) = rebuilt(&mut tx, id, known, shipped()?).await?;
    let kept = kept_ticks(&offer, answers);
    set_job_types(&mut tx, id, &kept, &choices(&offer), actor).await?;
    set_towns(&mut tx, id, &towns, actor).await?;
    let after_hours_held = store_after_hours(&mut tx, id, answers.after_hours, now).await?;
    store(&mut tx, id, answers.capability, now).await?;
    let entry = AuditEntry {
        actor,
        action: "businesses.field_changed",
        subject_kind: "businesses.business",
        subject_id: id,
        change: Change::Field("capability"),
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| BusinessesError::Audit)?;
    lift_no_cover(&mut tx, id, (&offer, &parts), now).await?;
    db(tx.commit().await)?;
    Ok(CapabilitySaved {
        ticks: kept,
        after_hours_held,
    })
}

/// BIZ-049, BIZ-050, LIC-043: stores business `id`'s job-type ticks
/// after sign-up, in one transaction: locks the business row, rebuilds the offer from
/// [`holding`] (with what the caller `known`s) and the stored category switch, stores `ticks`
/// only when that offer allows every one (never the caller's offer), then lifts a
/// `no_covered_job_type` pause when a stored tick is a job type the license covers and no other
/// pause rule holds (`license_reapply::lift_no_cover`). Returns the business's status after.
///
/// # Errors
///
/// [`BusinessesError::NotCovered`] for a tick outside the rebuilt offer (nothing stored, nothing
/// lifted), `BadCode`, `UnknownBusiness`, `MovedOn`, `Refused`, `Database` or `Audit`.
pub async fn save_job_types(
    conn: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
    maps: (&ClassMap, &Catalog),
    ticks: &[JobTypeChoice],
    (actor, now): (Actor, Timestamp),
) -> Result<AccountStatus, BusinessesError> {
    let mut tx = db(conn.begin().await)?;
    lock(&mut tx, id).await?;
    let (offer, parts) = rebuilt(&mut tx, id, known, maps).await?;
    set_job_types(&mut tx, id, ticks, &choices(&offer), actor).await?;
    lift_no_cover(&mut tx, id, (&offer, &parts), now).await?;
    let status = models::read(&mut tx, id).await?.status;
    db(tx.commit().await)?;
    Ok(status)
}

/// Locks business `id`'s row for the transaction (BIZ-009).
async fn lock(tx: &mut PgConnection, id: Uuid) -> Result<(), BusinessesError> {
    let lock = sqlx::query!(
        "SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE",
        id
    );
    db(lock.fetch_optional(&mut *tx).await)?.ok_or(BusinessesError::UnknownBusiness)?;
    Ok(())
}

/// LIC-043: every job type `offer` allows.
fn choices(offer: &[TradeOffer]) -> BTreeSet<JobTypeChoice> {
    let rows = offer.iter().flat_map(|t| &t.rows);
    rows.map(|r| r.choice.clone()).collect()
}

/// The offer rebuilt server-side from what business `id` holds and the stored switch,
/// with the holder it was built from.
async fn rebuilt(
    tx: &mut PgConnection,
    id: Uuid,
    known: Known<'_>,
    (map, catalog): (&ClassMap, &Catalog),
) -> Result<(Vec<TradeOffer>, HolderParts), BusinessesError> {
    let parts = holding(tx, id, known).await?;
    let enabled = stored_enabled(tx).await?;
    Ok((holder_offer(map, catalog, &parts, &enabled), parts))
}

/// BIZ-007: the after-hours answer through the switch rule; true when a "yes" was held
/// back because nobody covers at `now`.
async fn store_after_hours(
    tx: &mut PgConnection,
    id: Uuid,
    on: bool,
    now: Timestamp,
) -> Result<bool, BusinessesError> {
    match set_after_hours(tx, id, on, (now, EMERGENCY_YES_LIFE)).await {
        Ok(()) => Ok(false),
        Err(SwitchError::NoCover) => Ok(true),
        Err(_) => Err(BusinessesError::Database),
    }
}

/// Writes or replaces the business's capability row.
async fn store(
    tx: &mut PgConnection,
    id: Uuid,
    cap: Capability,
    now: Timestamp,
) -> Result<(), BusinessesError> {
    let cents = cap.largest.cents().and_then(|c| i64::try_from(c).ok());
    let q = sqlx::query!(
        "INSERT INTO businesses.capability (business_id, largest_job_cents, recurring, changed_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (business_id) DO UPDATE SET \
         largest_job_cents = EXCLUDED.largest_job_cents, recurring = EXCLUDED.recurring, \
         changed_at = EXCLUDED.changed_at",
        id,
        cents,
        cap.recurring,
        now.to_sqlx() as _
    );
    db(q.execute(tx).await).map(|_| ())
}

/// BIZ-049, CARD-001: the stored answers of each of `ids` that answered; a business with no row
/// is left out (matching then skips it for neither answer).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn capabilities(
    conn: &mut PgConnection,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, Capability>, BusinessesError> {
    let q = sqlx::query!(
        "SELECT business_id, largest_job_cents, recurring FROM businesses.capability \
         WHERE business_id = ANY($1)",
        ids
    );
    let rows = db(q.fetch_all(conn).await)?;
    let read = |c: Option<i64>| match c.map(u64::try_from) {
        None => Some(LargestJob::NoLimit),
        Some(Ok(c)) => Some(LargestJob::Cents(c)),
        Some(Err(_)) => None,
    };
    rows.into_iter()
        .map(|r| {
            let largest = read(r.largest_job_cents).ok_or(BusinessesError::Database)?;
            let cap = Capability {
                largest,
                recurring: r.recurring,
            };
            Ok((r.business_id, cap))
        })
        .collect()
}

/// BIZ-050: the email task queued when a daily license list changes a business's job types; its
/// payload holds `business`, `removed` and `offered` (each `[category, job type]` pairs),
/// `dropped_classes` (the reason) and `paused`. The sender renders [`license_change_words`].
pub const LICENSE_CHANGE_KIND: &str = "businesses.license_change";

/// BIZ-050: what re-applying the license map changed for one business.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reapplied {
    /// Ticked job types the old classes covered and the new classes no longer cover, removed.
    pub removed: Vec<JobTypeChoice>,
    /// Job types of a switched-on category only the new classes cover, offered, never ticked.
    pub offered: Vec<JobTypeChoice>,
    /// The removal left no job type ticked, so the business was paused.
    pub paused: bool,
}

mod license_changes;
pub use license_changes::{license_change, license_change_words, reapply_license};
