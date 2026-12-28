//! The records and queries behind cards and quotes.
//!
//! Nothing here holds a homeowner's detail: a job is its towns, its possible job types and its
//! scrubbed text; a business is IDs, codes and ticks. [`Reach`] adds the distances used for
//! matching by radius.
//!
//! Requirements: CARD-001, CARD-002, CARD-003, CARD-004, CARD-016, CARD-018, CARD-019, CARD-023,
//! CARD-024, LIC-035, PICK-001, PICK-002, PICK-003, PICK-040, PICK-051, PRIV-001, TXT-031, TXT-042.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::AccountStatus;
use laftly_catalog::api::{Centroid, miles_between};
use laftly_core::api::Guarded;
use laftly_core::api::database_failure;
use laftly_jobs::api::rules::Windows;
use laftly_licensing::api::{Holder, Job, NoCardReason};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::intake::{DayPart, Format, Period, Price, Quote};

/// Why a quotes call failed. No variant carries a value.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum QuotesError {
    /// A database call failed.
    #[error("quotes database call failed")]
    Database,
    /// The shipped license map did not load (LIC-043).
    #[error("the license map did not load")]
    LicenseMap,
    /// The job could not be read through `jobs::api` (CARD-018).
    #[error("the job could not be read")]
    Job,
    /// The business could not be read through `businesses::api` (PICK-044).
    #[error("the business could not be read")]
    Business,
    /// A homeowner text could not be built from its templates (TXT-016, TXT-031, TXT-032).
    #[error("the text could not be built")]
    Text,
}

/// A town a job is offered in: the job's own town first, then any neighbouring towns (CARD-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferTown {
    /// The catalog town code, as `businesses.town` stores it.
    pub code: String,
    /// Its two-letter state; only `AZ` towns are ever offered (INT-022).
    pub state: String,
}

/// What a card says beyond its stored text when it is sent to one business (CARD-012, CARD-019,
/// FEE-045). The caller fills it; nothing here caps or filters who gets the card (CARD-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardLines {
    /// The N of "Sent to <N> businesses.": the count of businesses whose card notice the
    /// provider accepted, which the card-notice sender passes (CARD-019).
    pub sent_to: u32,
    /// The homeowner prefers Spanish; shown only to a business that ticked "We speak Spanish"
    /// (CARD-012). It is never a matching input, so no business can skip a job by language.
    pub prefers_spanish: bool,
    /// The job type is one of the catalog's `fee_free_job_types`, read from
    /// `catalog::api::JobType::fee_free` (FEE-045).
    pub fee_free: bool,
}

/// What matching knows of one job (CARD-001, CARD-002).
#[derive(Debug, Clone)]
pub struct CardJob {
    /// The towns the job is offered in.
    pub towns: Vec<OfferTown>,
    /// Every remaining candidate job type, each with its category's license rule (LIC-043).
    pub candidates: Vec<Job>,
    /// The scrubbed request text, read only for the handyman block (AI-012, LIC-021).
    pub text: String,
}

/// What matching knows of one business (CARD-001).
#[derive(Debug, Clone)]
pub struct CardBusiness {
    /// The business ID.
    pub id: Uuid,
    /// Its account status; only `Active` receives cards (CARD-016).
    pub status: AccountStatus,
    /// Whether its identity and license or city-list checks stand verified (BIZ-016, CARD-015).
    pub verified: bool,
    /// The town codes it serves (BIZ-010).
    pub towns: BTreeSet<String>,
    /// The (category, job type) pairs it ticked (BIZ-004).
    pub ticked: BTreeSet<(String, String)>,
    /// The ROC classes and subclassifications on its state record, as named there (LIC-035).
    pub classes: Vec<String>,
    /// Its other licenses; `roc_covers` is ignored and filled per job type from `classes`.
    pub licenses: Holder,
}

/// Whether one business receives the card (CARD-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardDecision {
    /// It receives the card.
    Card,
    /// It receives the card as a handyman: under $1,000 with no permit (LIC-014, LIC-019).
    HandymanCard,
    /// It does not.
    Skip(Skip),
}

/// Why a business does not receive a card, first failing check first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// An owner pause switch covers everything, a candidate's trade or every offer town it
    /// serves (CARD-016, OPS-003); checked only by [`crate::rules::card_under`].
    OwnerPaused,
    /// Its status is not `Active` (CARD-001, CARD-016).
    NotActive,
    /// It is not verified (CARD-001).
    NotVerified,
    /// It serves none of the job's Arizona offer towns and its radius does not reach the job
    /// (CARD-001, CARD-002, CARD-024).
    OutOfTown,
    /// The job has no candidate job type left.
    NoCandidates,
    /// It ticked none of the candidate job types (CARD-001).
    NothingTicked,
    /// Its licenses do not cover one candidate job type (CARD-001, LIC-035, LIC-043).
    NotCovered(NoCardReason),
}

/// One business as full matching sees it: its matching record and its "also send me jobs nobody
/// else covers" switch (BIZ-005, CARD-004).
#[derive(Debug, Clone)]
pub struct Pooled {
    /// What the checklist match reads (CARD-001).
    pub card: CardBusiness,
    /// "Also send me jobs nobody else covers" is on (CARD-004).
    pub overflow_on: bool,
}

/// The owner pause switches that are on (OPS-003), as codes: the caller reads them through
/// `ops::api::is_paused` and maps each town or trade switch's record to its code (CARD-016).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerPauses {
    /// The "all" switch is on.
    pub all: bool,
    /// Town codes whose switch is on.
    pub towns: BTreeSet<String>,
    /// Category codes whose switch is on.
    pub trades: BTreeSet<String>,
}

/// Every business that may receive a job's card, and the owner pauses in force (CARD-004,
/// CARD-016).
#[derive(Debug, Clone, Copy)]
pub struct Pool<'a> {
    /// The businesses, in any order.
    pub businesses: &'a [Pooled],
    /// The owner pause switches that are on.
    pub pauses: &'a OwnerPauses,
}

/// How far one business travels for a job: its base ZIP's centroid and its radius in whole miles
/// (BIZ-058, INT-048). A business whose base ZIP has no centroid has no `BusinessReach`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusinessReach {
    /// The base ZIP's centroid, from `catalog::api::zip_location`.
    pub base: Centroid,
    /// The service radius in miles, 1 to 100 (BIZ-058).
    pub radius_miles: u8,
}

/// The radius side of matching (CARD-024): the job's location and each business's reach,
/// filled by the caller. The empty `Reach` (no job location, no business reach) is the towns rule
/// alone, which is what every function without `_in_reach` uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reach {
    /// The job's ZIP centroid, or none when the job has no known location.
    pub job: Option<Centroid>,
    /// Each business's reach by business ID; a business missing here matches by towns only.
    pub businesses: BTreeMap<Uuid, BusinessReach>,
}

impl Reach {
    /// CARD-024: the job's location is within `business`'s radius of its base (inclusive).
    #[must_use]
    pub fn reaches(&self, business: Uuid) -> bool {
        match (self.job, self.businesses.get(&business)) {
            (Some(job), Some(r)) => within_radius(miles_between(r.base, job), r.radius_miles),
            _ => false,
        }
    }
}

/// CARD-024, BIZ-058: a distance in miles is at most the radius; the boundary is inclusive.
#[must_use]
pub fn within_radius(miles: f64, radius_miles: u8) -> bool {
    miles <= f64::from(radius_miles)
}

/// What the homeowner is told once the trade is known (INT-017, INT-032), counted as CARD-001
/// and CARD-004 would send the card then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// This many businesses would receive the card (at least 1).
    Send(usize),
    /// Nobody is licensed for every candidate, but the job spans two or more trades and one
    /// trade's part alone would reach a business: offer SPLIT (INT-032).
    Split,
    /// No active business in the town covers it (INT-017).
    NotCovered,
}

/// One business chosen to receive the card (CARD-001, CARD-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipient {
    /// The business ID.
    pub business: Uuid,
    /// Whether the card carries the handyman condition (LIC-014, LIC-019).
    pub handyman: bool,
}

/// Records one card per recipient; a card already sent for this job and business is kept, so a
/// second run adds nothing (JOB-006). Returns how many rows were added.
pub(crate) async fn insert_cards(
    db: &mut PgConnection,
    job: Uuid,
    recipients: &[Recipient],
    now: Timestamp,
) -> Result<u64, QuotesError> {
    let businesses: Vec<Uuid> = recipients.iter().map(|r| r.business).collect();
    let handyman: Vec<bool> = recipients.iter().map(|r| r.handyman).collect();
    let done = sqlx::query!(
        "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) \
         SELECT $1, b, h, $4 FROM unnest($2::uuid[], $3::bool[]) AS t(b, h) \
         ON CONFLICT (job_id, business_id) DO NOTHING",
        job,
        &businesses,
        &handyman,
        now.to_sqlx()
    )
    .execute(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(done.rows_affected())
}

/// The businesses holding a card for this job, sorted by ID.
pub(crate) async fn card_holders(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<Uuid>, QuotesError> {
    sqlx::query_scalar!(
        "SELECT business_id FROM quotes.job_card WHERE job_id = $1 ORDER BY business_id",
        job
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))
}

/// When the business's card for this job was sent, or none when it holds no card (PICK-001).
pub(crate) async fn card_sent_at(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<Option<Timestamp>, QuotesError> {
    let row = sqlx::query_scalar!(
        "SELECT sent_at FROM quotes.job_card WHERE job_id = $1 AND business_id = $2",
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(row.map(jiff_sqlx::Timestamp::to_jiff))
}

/// The `quotes.quote` columns one checked quote fills (PICK-002, FEE-043, FEE-044).
#[derive(Default)]
struct Columns {
    amount: Option<i64>,
    low: Option<i64>,
    high: Option<i64>,
    tier_names: Option<Vec<String>>,
    tier_cents: Option<Vec<i64>>,
    period: Option<&'static str>,
    setup: Option<i64>,
    rate: Option<i64>,
    hours: (Option<i32>, Option<i32>),
    on_site: bool,
}

/// Cents as the database stores them; [`crate::intake::parse_quote`] already capped every amount.
fn cents(v: u64) -> Option<i64> {
    i64::try_from(v).ok()
}

/// Spreads `quote`'s price over the columns.
fn columns(quote: &Quote) -> Columns {
    let (low, high) = quote
        .range()
        .map_or((None, None), |(l, h)| (cents(l), cents(h)));
    let mut c = Columns {
        low,
        high,
        ..Columns::default()
    };
    match &quote.price {
        Price::Firm(v) | Price::VisitFee(v) => c.amount = cents(*v),
        Price::Range { on_site, .. } => c.on_site = *on_site,
        Price::Monthly {
            cents: v,
            period,
            setup,
        } => {
            (c.amount, c.setup) = (cents(*v), setup.and_then(cents));
            c.period = Some(period.code());
        }
        Price::Tiers(t) => {
            c.tier_names = Some(t.iter().map(|(n, _)| n.clone()).collect());
            c.tier_cents = Some(t.iter().filter_map(|(_, v)| cents(*v)).collect());
        }
        Price::Hourly { rate, hours } => {
            c.rate = cents(*rate);
            let (lo, hi) = hours.map_or((None, None), |(l, h)| (Some(l), Some(h)));
            c.hours = (
                lo.and_then(|v| i32::try_from(v).ok()),
                hi.and_then(|v| i32::try_from(v).ok()),
            );
        }
    }
    c
}

/// PICK-002, PICK-051: stores the quote; a second quote from the same business replaces the first
/// as an edit (`edited_at`), and one after a withdrawal clears `withdrawn_at`. A form
/// quote is confirmed as sent; an AI-read one waits for the business's confirm on the read-back
/// screen, after every edit too (PICK-006). The caller refuses an edit after a pick.
/// PICK-008: a confirmed quote with no shown number gets the job's highest plus one in
/// this statement (the caller holds the job's row lock); a number once given is kept, through an
/// AI-read edit waiting for its confirm too (migration 0202).
pub(crate) async fn upsert_quote(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    quote: &Quote,
    now: Timestamp,
) -> Result<(), QuotesError> {
    let c = columns(quote);
    let form = &quote.form;
    let (visit, part) = form
        .earliest_visit
        .map_or((None, None), |(d, p)| (Some(d), Some(p.code())));
    sqlx::query!(
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, low_cents, \
         high_cents, tier_names, tier_cents, period, setup_cents, hourly_rate_cents, hours_low, \
         hours_high, confirm_on_site, notes, original, ai_read, confirmed, earliest_visit, \
         visit_part, received_at, shown_number) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
         $11, $12, $13, $14, $15, $16, $17, NOT $17, $18, $19, $20, CASE WHEN NOT $17 THEN \
         (SELECT coalesce(max(shown_number), 0) + 1 FROM quotes.quote WHERE job_id = $1) END) \
         ON CONFLICT (job_id, business_id) DO UPDATE SET format = EXCLUDED.format, \
         amount_cents = EXCLUDED.amount_cents, low_cents = EXCLUDED.low_cents, \
         high_cents = EXCLUDED.high_cents, tier_names = EXCLUDED.tier_names, \
         tier_cents = EXCLUDED.tier_cents, period = EXCLUDED.period, \
         setup_cents = EXCLUDED.setup_cents, hourly_rate_cents = EXCLUDED.hourly_rate_cents, \
         hours_low = EXCLUDED.hours_low, hours_high = EXCLUDED.hours_high, \
         confirm_on_site = EXCLUDED.confirm_on_site, notes = EXCLUDED.notes, \
         original = EXCLUDED.original, ai_read = EXCLUDED.ai_read, \
         confirmed = EXCLUDED.confirmed, earliest_visit = EXCLUDED.earliest_visit, \
         visit_part = EXCLUDED.visit_part, edited_at = EXCLUDED.received_at, \
         withdrawn_at = NULL, shown_number = coalesce(quote.shown_number, EXCLUDED.shown_number)",
        job,
        business,
        quote.format.code(),
        c.amount,
        c.low,
        c.high,
        c.tier_names.as_deref(),
        c.tier_cents.as_deref(),
        c.period,
        c.setup,
        c.rate,
        c.hours.0,
        c.hours.1,
        c.on_site,
        form.notes,
        form.original,
        form.ai_read,
        visit.map(|d| d.to_sqlx()) as _,
        part,
        now.to_sqlx()
    )
    .execute(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(())
}

/// PICK-051, JOB-025: whether `business` already has a quote on `job` (a new one is then an
/// edit), and whether any quote on the job is marked unavailable by a failed pick.
pub(crate) async fn edit_facts(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<(bool, bool), QuotesError> {
    let row = sqlx::query!(
        "SELECT EXISTS (SELECT 1 FROM quotes.quote WHERE job_id = $1 AND business_id = $2) \
         AS \"own!\", EXISTS (SELECT 1 FROM quotes.quote WHERE job_id = $1 \
         AND unavailable_at IS NOT NULL) AS \"picked!\"",
        job,
        business
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok((row.own, row.picked))
}

/// JOB-025: marks the business's quote on the job unavailable at `at`, once (a failed pick).
pub(crate) async fn mark_unavailable(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
    at: Timestamp,
) -> Result<Guarded<()>, QuotesError> {
    let row = sqlx::query_scalar!(
        "UPDATE quotes.quote SET unavailable_at = $3 \
         WHERE job_id = $1 AND business_id = $2 AND unavailable_at IS NULL RETURNING true",
        job,
        business,
        at.to_sqlx()
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(Guarded::from_returning(row.map(|_| ())))
}

/// PICK-006: marks the business's quote on the job confirmed, unless it is withdrawn. PICK-008:
/// one shown for the first time gets the job's highest shown number plus one, in this
/// statement (the caller holds the job's row lock); one already numbered keeps its number.
pub(crate) async fn confirm_quote(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<Guarded<()>, QuotesError> {
    let row = sqlx::query_scalar!(
        "UPDATE quotes.quote SET confirmed = true, shown_number = coalesce(shown_number, \
         (SELECT coalesce(max(q.shown_number), 0) + 1 FROM quotes.quote q WHERE q.job_id = $1)) \
         WHERE job_id = $1 AND business_id = $2 AND withdrawn_at IS NULL RETURNING true",
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    Ok(Guarded::from_returning(row.map(|_| ())))
}

/// PICK-008: `job`'s shown numbers as `(number, business)`, lowest first. Every
/// quote ever shown keeps its number (migration 0202): a withdrawn or unavailable quote and an
/// AI-read edit waiting for its confirm are listed too; a quote never shown has none. Callers that
/// pick filter by availability themselves.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn shown_numbers(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<(u32, Uuid)>, QuotesError> {
    let rows = sqlx::query!(
        "SELECT shown_number AS \"number!\", business_id FROM quotes.quote \
         WHERE job_id = $1 AND shown_number IS NOT NULL ORDER BY shown_number",
        job
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    rows.into_iter()
        .map(|r| {
            u32::try_from(r.number)
                .map(|n| (n, r.business_id))
                .map_err(|_| QuotesError::Database)
        })
        .collect()
}

/// TD-PICK-02: the businesses whose quote the homeowner's page may show: confirmed by the
/// business and not withdrawn, sorted by ID (PICK-002, PICK-006, PICK-051).
pub(crate) async fn shown_quotes(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<Uuid>, QuotesError> {
    sqlx::query_scalar!(
        "SELECT business_id FROM quotes.quote \
         WHERE job_id = $1 AND confirmed AND withdrawn_at IS NULL ORDER BY business_id",
        job
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))
}

/// A job's cards and quotes when its windows are judged (PICK-001, TXT-042, JOB-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WindowState {
    /// When the last card was sent; none when no card was.
    pub last_sent: Option<Timestamp>,
    /// The counts `jobs::api::all_windows_ended` takes.
    pub windows: Windows,
}

/// Counts the job's cards (`sent`), its confirmed quotes (`quoted`) and those neither withdrawn
/// nor marked unavailable by a failed pick (`choosable`, JOB-025).
pub(crate) async fn window_state(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<WindowState, QuotesError> {
    let row = sqlx::query!(
        "SELECT max(c.sent_at) AS last_sent, count(*) AS \"sent!\", \
         (SELECT count(*) FROM quotes.quote q WHERE q.job_id = $1 AND q.confirmed) AS \"quoted!\", \
         (SELECT count(*) FROM quotes.quote q WHERE q.job_id = $1 AND q.confirmed \
          AND q.withdrawn_at IS NULL AND q.unavailable_at IS NULL) AS \"choosable!\" \
         FROM quotes.job_card c WHERE c.job_id = $1",
        job
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let count = |v: i64| u32::try_from(v).unwrap_or(u32::MAX);
    Ok(WindowState {
        last_sent: row.last_sent.map(jiff_sqlx::Timestamp::to_jiff),
        windows: Windows {
            quoted: count(row.quoted),
            sent: count(row.sent),
            choosable: count(row.choosable),
        },
    })
}

/// What a quote card reads of one shown quote: its format and price, the business's original
/// wording and the earliest visit (PICK-002, PICK-003, PICK-040). No AI output is stored with a quote (PICK-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredCard {
    pub format: Format,
    /// None for a stored price that does not read back; the card then says nothing about it.
    pub price: Option<Price>,
    pub original: String,
    pub earliest_visit: Option<(jiff::civil::Date, DayPart)>,
    /// When the business last edited the quote (PICK-051); none if never edited.
    pub edited_at: Option<Timestamp>,
}

/// PICK-003: the stored card of each of `businesses`' confirmed, unwithdrawn quotes on `job`, by
/// business; one without such a quote is absent (PICK-002, PICK-006).
pub(crate) async fn stored_cards(
    db: &mut PgConnection,
    job: Uuid,
    businesses: &[Uuid],
) -> Result<HashMap<Uuid, StoredCard>, QuotesError> {
    let rows = sqlx::query!(
        "SELECT business_id, format, amount_cents, low_cents, high_cents, tier_names, tier_cents, \
         period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site, \
         original, earliest_visit AS \"visit?: jiff_sqlx::Date\", visit_part, edited_at FROM quotes.quote \
         WHERE job_id = $1 AND business_id = ANY($2) AND confirmed AND withdrawn_at IS NULL",
        job,
        businesses
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let cards = rows.into_iter().map(|row| {
        let part = row.visit_part.as_deref().and_then(DayPart::from_code);
        let date = row.visit.map(jiff_sqlx::Date::to_jiff);
        let format = Format::from_code(&row.format).ok_or(QuotesError::Database)?;
        let price = price_of(PriceColumns {
            format,
            amount: row.amount_cents,
            range: (row.low_cents, row.high_cents),
            tiers: (row.tier_names, row.tier_cents),
            period: row.period,
            setup: row.setup_cents,
            rate: row.hourly_rate_cents,
            hours: (row.hours_low, row.hours_high),
            on_site: row.confirm_on_site,
        });
        let card = StoredCard {
            format,
            price,
            original: row.original,
            earliest_visit: date.zip(part),
            edited_at: row.edited_at.map(jiff_sqlx::Timestamp::to_jiff),
        };
        Ok::<_, QuotesError>((row.business_id, card))
    });
    cards.collect()
}

/// One pickable quote the LIST text states: who made it, the price exactly as stored and the
/// earliest visit (TXT-031, PICK-002, WORD-011).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pickable {
    pub business: Uuid,
    pub price: Price,
    pub earliest_visit: Option<(jiff::civil::Date, DayPart)>,
}

/// One confirmed quote of the LIST, listed with its shown number (TXT-031, PICK-051).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListRow {
    /// It can be picked.
    Pickable(Pickable),
    /// `picks` marked it after a failed pick: left out, its number skipped.
    Unavailable,
    /// Its business withdrew it: its line says so.
    Withdrawn,
}

/// The columns [`list_rows`] reads of one confirmed quote.
struct ListColumns {
    shown_number: i32,
    business_id: Uuid,
    withdrawn: bool,
    unavailable: bool,
    format: String,
    amount_cents: Option<i64>,
    low_cents: Option<i64>,
    high_cents: Option<i64>,
    tier_names: Option<Vec<String>>,
    tier_cents: Option<Vec<i64>>,
    period: Option<String>,
    setup_cents: Option<i64>,
    hourly_rate_cents: Option<i64>,
    hours_low: Option<i32>,
    hours_high: Option<i32>,
    confirm_on_site: bool,
    visit: Option<jiff_sqlx::Date>,
    visit_part: Option<String>,
}

impl ListColumns {
    /// PICK-051: a withdrawn quote is `Withdrawn` (even when also marked unavailable), a
    /// marked one `Unavailable`; only a pickable one's price is read back.
    fn row(self) -> Result<(u32, ListRow), QuotesError> {
        let number = u32::try_from(self.shown_number).map_err(|_| QuotesError::Database)?;
        if self.withdrawn {
            return Ok((number, ListRow::Withdrawn));
        }
        if self.unavailable {
            return Ok((number, ListRow::Unavailable));
        }
        let format = Format::from_code(&self.format).ok_or(QuotesError::Database)?;
        let price = price_of(PriceColumns {
            format,
            amount: self.amount_cents,
            range: (self.low_cents, self.high_cents),
            tiers: (self.tier_names, self.tier_cents),
            period: self.period,
            setup: self.setup_cents,
            rate: self.hourly_rate_cents,
            hours: (self.hours_low, self.hours_high),
            on_site: self.confirm_on_site,
        })
        .ok_or(QuotesError::Database)?;
        let part = self.visit_part.as_deref().and_then(DayPart::from_code);
        let date = self.visit.map(jiff_sqlx::Date::to_jiff);
        let pickable = Pickable {
            business: self.business_id,
            price,
            earliest_visit: date.zip(part),
        };
        Ok((number, ListRow::Pickable(pickable)))
    }
}

/// The period a stored `period` code names.
fn period_of(code: &str) -> Option<Period> {
    [
        Period::Visit,
        Period::Week,
        Period::Month,
        Period::Quarter,
        Period::Year,
    ]
    .into_iter()
    .find(|p| p.code() == code)
}

/// The columns of one stored quote that make up its price.
struct PriceColumns {
    format: Format,
    amount: Option<i64>,
    range: (Option<i64>, Option<i64>),
    tiers: (Option<Vec<String>>, Option<Vec<i64>>),
    period: Option<String>,
    setup: Option<i64>,
    rate: Option<i64>,
    hours: (Option<i32>, Option<i32>),
    on_site: bool,
}

/// Puts a stored quote's price back together exactly as the business entered it (PICK-002).
fn price_of(c: PriceColumns) -> Option<Price> {
    let cents = |v: Option<i64>| v.and_then(|v| u64::try_from(v).ok());
    if let Some(rate) = cents(c.rate) {
        let hours = c.hours.0.zip(c.hours.1);
        let hours = hours.and_then(|(l, h)| Some((u32::try_from(l).ok()?, u32::try_from(h).ok()?)));
        return Some(Price::Hourly { rate, hours });
    }
    match c.format {
        Format::Firm => cents(c.amount).map(Price::Firm),
        Format::DiagnosticVisit => cents(c.amount).map(Price::VisitFee),
        Format::Range => Some(Price::Range {
            low: cents(c.range.0)?,
            high: cents(c.range.1)?,
            on_site: c.on_site,
        }),
        Format::Monthly => Some(Price::Monthly {
            cents: cents(c.amount)?,
            period: period_of(c.period.as_deref()?)?,
            setup: cents(c.setup),
        }),
        Format::Tiers => {
            let (names, prices) = (c.tiers.0?, c.tiers.1?);
            let prices = prices.into_iter().map(|v| u64::try_from(v).ok());
            let tiers: Option<Vec<(String, u64)>> = names
                .into_iter()
                .zip(prices)
                .map(|(n, p)| Some((n, p?)))
                .collect();
            tiers.map(Price::Tiers)
        }
    }
}

/// TXT-031, PICK-002, PICK-051, PICK-008: the job's confirmed quotes as
/// `(shown number, row)`, lowest number first (the number "<n> YES" picks), withdrawn and
/// unavailable ones kept with their number. A confirmed row always has its number (migration 0202).
pub(crate) async fn list_rows(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<(u32, ListRow)>, QuotesError> {
    let rows = sqlx::query_as!(
        ListColumns,
        "SELECT shown_number AS \"shown_number!\", business_id, withdrawn_at IS NOT NULL AS \"withdrawn!\", \
         unavailable_at IS NOT NULL AS \"unavailable!\", format, amount_cents, low_cents, \
         high_cents, tier_names, tier_cents, period, setup_cents, hourly_rate_cents, hours_low, \
         hours_high, confirm_on_site, earliest_visit AS \"visit?: jiff_sqlx::Date\", visit_part FROM quotes.quote \
         WHERE job_id = $1 AND confirmed ORDER BY shown_number",
        job
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    rows.into_iter().map(ListColumns::row).collect()
}

/// CARD-023, CARD-019: what the business job page counts for `job`, and whether `business` holds a
/// card for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageCounts {
    /// `business` holds a `quotes.job_card` row for the job, so the page may open.
    pub holds_card: bool,
    /// The businesses the card went to (one `quotes.job_card` row each).
    pub sent: u32,
    /// The quotes shown so far: confirmed and not withdrawn (PICK-002, PICK-006), the
    /// homeowner's quote page's own rule (`shown_quotes`). On purpose not [`window_state`]'s
    /// `quoted`, which counts a withdrawn quote too, since TXT-042's "X of N businesses quoted"
    /// says who quoted, not what she can still see.
    pub quoted: u32,
}

/// CARD-023, CARD-019: [`PageCounts`] in one statement, so the counts agree with each other.
pub(crate) async fn page_counts(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<PageCounts, QuotesError> {
    let row = sqlx::query!(
        "SELECT EXISTS (SELECT 1 FROM quotes.job_card WHERE job_id = $1 AND business_id = $2) \
         AS \"holds!\", \
         (SELECT count(*) FROM quotes.job_card WHERE job_id = $1) AS \"sent!\", \
         (SELECT count(*) FROM quotes.quote WHERE job_id = $1 AND confirmed \
         AND withdrawn_at IS NULL) AS \"quoted!\"",
        job,
        business
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(QuotesError::Database))?;
    let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
    Ok(PageCounts {
        holds_card: row.holds,
        sent: count(row.sent),
        quoted: count(row.quoted),
    })
}
