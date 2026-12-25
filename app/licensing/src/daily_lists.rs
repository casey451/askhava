//! The daily ROC and city license lists, run by the worker (T371, D-2704; LIC-006, LIC-007,
//! LIC-008, LIC-010, LIC-039, CARD-015, D-230, D-942).
//!
//! [`DAILY_LISTS_KIND`] is one task chain per list ([`DailyList`]), seeded by
//! [`schedule_daily_lists`] only when the list has no task due or running. A new run fetches its
//! list through `LicenseSource` and records it with `import_roc_list` or `import_city_list` dated
//! the list day (the Arizona day of the latest run hour at or before the run, so a list fetched
//! between midnight and the run hour is the previous day's), so a second run for the same list day
//! records nothing new. A fetch or import failure is a failing list: its failure start is the run
//! hour on the day after its latest recorded list (`licensing.list_import` keeps successful
//! imports only), or, for a list never recorded, the start carried in the task's payload. A
//! failing run first commits, in one transaction, the next run (every `retry_every`, with the
//! failure start, this run's time and the lookup cursor already moved past this run's batch) and,
//! when that slot is new, `alert_list_failure`'s alerts due since the last run (no new table,
//! D-3106); only then, and only when the slot was new, it runs `lookup_while_list_fails` (ROC only)
//! for that batch within `sweep_budget`, so a slow agency site or a handler timeout can never lose
//! the chain, an alert or the cursor, and a retried run repeats no lookups (D-3416). The pairs come
//! from the caller's [`ActiveLicenses`] (`businesses`, wired by `server`). A good list ends the
//! failure and queues the next run hour before any active checks. The ROC run checks every
//! active ROC business (`check_once`, T654, D-4310), a page of `batch` at a time until
//! `sweep_budget` is spent, counted from the run's start (L-1989); the rest go on in a run at the next `retry_every` slot, whose payload
//! carries the cursor and its list day. An individual failure gets its own [`ACTIVE_CHECK_KIND`]
//! task (L-1988). A continuation uses that day's stored ROC import
//! without fetching it again. Every slot lies on one grid anchored at the run hour and
//! its dedupe key names the list and the instant, so a retried run lands on its own slot
//! (JOB-006, R11, D-3412).
//!
//! T655 (D-4310, LIC-008): [`roc_standing`] gives `businesses` one business's latest check and,
//! when that check is not after it, the ROC list's failure start; [`recheck_paused`] is the
//! database-only daily check of a business the list run skips because it is paused; [`next_slot`]
//! is the grid `businesses.license_standing` runs on.

use std::future::Future;
use std::ops::RangeInclusive;
use std::time::Instant;

use jiff::civil::Date;
use jiff::tz::{TimeZone, offset};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::LicenseSource;
use laftly_core::api::{Claimed, HandlerError, NewTask, SettingsError, due_or_running, enqueue};
use serde_json::{Value, json};
use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool, Postgres};

use crate::handlers::{
    FailureLimits, ListFailureAlert, alert_list_failure, arizona_day, lookup_while_list_fails,
};
use crate::imports::ImportError;
use crate::own_record::bound_roc_number;
use crate::service::{
    ImportSummary, check_once, import_city_list, import_roc_list, stored_summary,
};

/// The `core.task` kind of one list's daily run (LIC-007, LIC-039).
pub const DAILY_LISTS_KIND: &str = "licensing.daily_lists";
/// LIC-007, L-1988: recover one active business check independently of the list schedule.
pub const ACTIVE_CHECK_KIND: &str = "licensing.retry_active_check";
/// The Arizona hour the daily run is due, 0 to 23 (default 6, before `businesses`' 7 a.m. re-apply).
pub const LIST_HOUR_KEY: &str = "LAFTLY_LICENSE_LIST_HOUR";
/// Minutes between runs while a list fails, 5 to 720 and dividing 24 hours evenly, so one day's slots
/// go on from the last's (default 60, LIC-039, L-1974).
pub const LIST_RETRY_KEY: &str = "LAFTLY_LICENSE_LIST_RETRY_MINUTES";
/// The most live lookups one failing run makes, 1 to 1,000 (default 50, LIC-039).
pub const LOOKUP_BATCH_KEY: &str = "LAFTLY_LICENSE_LOOKUP_BATCH";
/// The handler's failure sentences (D-491).
const FAILED: HandlerError = HandlerError("the daily license list database call failed");
const BAD_PAYLOAD: HandlerError = HandlerError("the daily license list task names no list");
const DAY: SignedDuration = SignedDuration::from_hours(24);

/// The two daily lists, named as the license source and `licensing.list_import` name them (D-2954).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyList {
    /// The ROC's daily list (LIC-007).
    Roc,
    /// The city business-license list (LIC-010).
    City,
}

impl DailyList {
    /// Both lists, in seeding order.
    pub const ALL: [Self; 2] = [Self::Roc, Self::City];

    /// The list's name: `roc` or `city`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Roc => "roc",
            Self::City => "city",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|list| list.name() == name)
    }
}

/// The daily run's settings (LIC-039, D-942); `limits` are the LIC-008 and LIC-039 clocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyListSettings {
    /// The Arizona hour the daily run is due.
    pub run_hour: i8,
    /// The time between runs while a list fails.
    pub retry_every: SignedDuration,
    /// The most live lookups one run makes; the rest wait for the next run.
    pub batch: u32,
    /// The alert clocks and the lookup throttle.
    pub limits: FailureLimits,
    /// The longest one run's lookups may take, well under the worker's two-minute handler timeout
    /// (`Lease::WORKER`); it also caps the batch at this over the throttle (D-3416). Not a key.
    pub sweep_budget: SignedDuration,
}

impl Default for DailyListSettings {
    fn default() -> Self {
        Self {
            run_hour: 6,
            retry_every: SignedDuration::from_hours(1),
            batch: 50,
            limits: FailureLimits::default(),
            sweep_budget: SignedDuration::from_secs(60),
        }
    }
}

fn parse_in(
    key: &'static str,
    value: &str,
    range: RangeInclusive<u32>,
) -> Result<u32, SettingsError> {
    let n = value.parse::<u32>().ok().filter(|n| range.contains(n));
    n.ok_or(SettingsError::Invalid(key))
}

/// LIC-039, L-1974: a retry must divide the day, or its grid would break at Arizona midnight.
fn retry_every(value: &str) -> Result<SignedDuration, SettingsError> {
    let minutes = parse_in(LIST_RETRY_KEY, value, 5..=720)?;
    match 24 * 60 % minutes {
        0 => Ok(SignedDuration::from_mins(i64::from(minutes))),
        _ => Err(SettingsError::Invalid(LIST_RETRY_KEY)),
    }
}

impl DailyListSettings {
    /// The settings from `pairs` ([`LIST_HOUR_KEY`], [`LIST_RETRY_KEY`], [`LOOKUP_BATCH_KEY`]); an
    /// unset or empty key keeps its default.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Invalid`] naming the key of a value out of range.
    pub fn from_pairs<I>(pairs: I) -> Result<Self, SettingsError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let mut settings = Self::default();
        for (name, value) in pairs {
            let value = value.trim();
            match name.as_str() {
                _ if value.is_empty() => {}
                LIST_HOUR_KEY => {
                    let hour = parse_in(LIST_HOUR_KEY, value, 0..=23)?;
                    settings.run_hour = i8::try_from(hour).unwrap_or_default();
                }
                LIST_RETRY_KEY => settings.retry_every = retry_every(value)?,
                LOOKUP_BATCH_KEY => settings.batch = parse_in(LOOKUP_BATCH_KEY, value, 1..=1000)?,
                _ => {}
            }
        }
        Ok(settings)
    }
}

/// The active businesses holding a license on the ROC list, with the number their latest daily
/// check is under, given by the composition (licensing may not call `businesses`).
pub trait ActiveLicenses {
    /// Up to `limit` active businesses with an ID after `after`, by ID, with their numbers.
    fn active_after(
        &self,
        conn: &mut PgConnection,
        after: Option<Uuid>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<(Uuid, String)>, ImportError>> + Send;
}

/// What one run did (LIC-007, LIC-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRun {
    /// The list run.
    pub list: DailyList,
    /// The import's summary, or `None` when the list failed.
    pub recorded: Option<ImportSummary>,
    /// The alerts this run raised.
    pub alerts: Vec<ListFailureAlert>,
    /// The live lookups this run made.
    pub lookups: usize,
    /// When the next run is due.
    pub next_run: Timestamp,
}

/// D-3106, L-1981: only times, a date and business IDs travel with the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ListState {
    list: DailyList,
    failing_since: Option<Timestamp>,
    last_run: Option<Timestamp>,
    after: Option<Uuid>,
    wrap_at: Option<Uuid>,
    swept_on: Option<Date>,
}

impl ListState {
    fn sweep_end(self, today: Date) -> Option<Uuid> {
        match self.last_run.map(arizona_day) {
            Some(day) if day == today => self.wrap_at,
            _ => self.after,
        }
    }

    fn from_payload(payload: &Value) -> Option<Self> {
        let text = |key: &str| payload.get(key).and_then(Value::as_str);
        Some(Self {
            list: DailyList::from_name(text("list")?)?,
            failing_since: text("failing_since").and_then(|t| t.parse().ok()),
            last_run: text("last_run").and_then(|t| t.parse().ok()),
            after: text("after").and_then(|t| Uuid::parse_str(t).ok()),
            wrap_at: text("wrap_at").and_then(|t| Uuid::parse_str(t).ok()),
            swept_on: text("swept_on").and_then(|t| t.parse().ok()),
        })
    }

    fn payload(&self) -> Value {
        json!({
            "list": self.list.name(),
            "failing_since": self.failing_since.map(|t| t.to_string()),
            "last_run": self.last_run.map(|t| t.to_string()),
            "after": self.after.map(|id| id.to_string()),
            "wrap_at": self.wrap_at.map(|id| id.to_string()),
            "swept_on": self.swept_on.map(|d| d.to_string()),
        })
    }
}

/// The run hour, Arizona time, on `day`.
fn run_time(day: Date, run_hour: i8) -> Option<Timestamp> {
    let at = day
        .at(run_hour, 0, 0, 0)
        .to_zoned(TimeZone::fixed(offset(-7)));
    at.ok().map(|at| at.timestamp())
}

/// The list day of a run at `now`: the Arizona day of the latest run hour at or before `now`, so a
/// run between midnight and the run hour records the previous day's list (D-3416).
fn list_day(now: Timestamp, run_hour: i8) -> Date {
    let back = SignedDuration::from_hours(i64::from(run_hour));
    arizona_day(now.saturating_sub(back).unwrap_or(now))
}

/// The first instant after `now` on the grid of `every` anchored at today's run hour (Arizona):
/// the slots of the daily list run and its LIC-039 retries. Uses signed nanosecond Euclidean
/// division so fractional times select the full-precision slot and exact boundaries stay future
/// (L-1977).
#[must_use]
pub fn next_slot(now: Timestamp, run_hour: i8, every: SignedDuration) -> Option<Timestamp> {
    let anchor = run_time(arizona_day(now), run_hour)?;
    let step = every.as_nanos().max(1_000_000_000);
    let diff = now.duration_since(anchor).as_nanos();
    let k = diff.div_euclid(step).checked_add(1)?;
    let offset_ns = step.checked_mul(k)?;
    let offset = SignedDuration::from_nanos(i64::try_from(offset_ns).ok()?);
    anchor.checked_add(offset).ok()
}

/// The dedupe-key prefix of every slot of `list`.
fn key_prefix(list: DailyList) -> String {
    format!("{DAILY_LISTS_KIND}.{}.", list.name())
}

/// Queues `state`'s run at `run_at`; false when that slot of the list was already queued.
async fn queue(
    conn: &mut PgConnection,
    state: &ListState,
    run_at: Timestamp,
) -> Result<bool, HandlerError> {
    let mut task = NewTask::new(DAILY_LISTS_KIND, state.payload(), run_at);
    task.dedupe_key = Some(format!("{}{}", key_prefix(state.list), run_at.as_second()));
    let queued = enqueue(conn, &task).await.map_err(|_| FAILED)?;
    Ok(queued.is_some())
}

/// LIC-007, LIC-039, D-2704, D-3416: queues a run, at the next `retry_every` slot, for each list
/// with no run due or running, so a start-up never merges into or clobbers a live chain (a failing
/// one keeps its state) and a chain lost to a dead letter starts again.
///
/// # Errors
///
/// [`ImportError::Database`].
pub async fn schedule_daily_lists(
    conn: &mut PgConnection,
    now: Timestamp,
    settings: DailyListSettings,
) -> Result<(), ImportError> {
    let run_at = next_slot(now, settings.run_hour, settings.retry_every);
    let run_at = run_at.ok_or(ImportError::Database)?;
    for list in DailyList::ALL {
        let live = due_or_running(conn, DAILY_LISTS_KIND, &key_prefix(list)).await;
        if live.map_err(|_| ImportError::Database)? {
            continue;
        }
        let state = ListState::fresh(list, None);
        queue(conn, &state, run_at)
            .await
            .map_err(|_| ImportError::Database)?;
    }
    Ok(())
}

/// Fetches and records `list` for `day`: `Some` when recorded now or before, `None` when the list
/// failed to fetch, read or pass the import's checks (logged without a value).
async fn fetch_and_record<S: LicenseSource + Sync>(
    conn: &mut PgConnection,
    source: &S,
    list: DailyList,
    day: Date,
) -> Result<Option<ImportSummary>, HandlerError> {
    let bytes = match source.fetch_daily_list(list.name()).await {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(%error, list = list.name(), "daily license list not fetched");
            return Ok(None);
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let recorded = match list {
        DailyList::Roc => import_roc_list(conn, day, &text).await,
        DailyList::City => import_city_list(conn, day, &text).await,
    };
    match recorded {
        Ok(summary) => Ok(Some(summary)),
        Err(ImportError::Database) => Err(FAILED),
        Err(error) => {
            tracing::warn!(%error, list = list.name(), "daily license list refused");
            Ok(None)
        }
    }
}

/// The failure start from licensing's own records: the run hour on the day after the list's latest
/// recorded date; `None` for a list never recorded.
async fn recorded_failure_start(
    conn: &mut PgConnection,
    list: DailyList,
    run_hour: i8,
) -> Result<Option<Timestamp>, HandlerError> {
    let latest = sqlx::query_scalar!(
        r#"SELECT max(list_date)::text AS "day" FROM licensing.list_import WHERE source = $1"#,
        list.name(),
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| FAILED)?;
    let Some(day) = latest else {
        return Ok(None);
    };
    let day: Date = day.parse().map_err(|_| FAILED)?;
    let next = day.tomorrow().map_err(|_| FAILED)?;
    run_time(next, run_hour).map(Some).ok_or(FAILED)
}

/// One business's latest ROC check, as LIC-008's clocks need it (T655, D-4310).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RocStanding {
    /// Whether that check showed the license Active.
    pub active: bool,
    /// When that check was made.
    pub checked_at: Timestamp,
    /// The ROC list's failure start (the run hour on the day after its latest recorded list) when
    /// the check is not after it; the list is failing once the caller's clock reaches it.
    pub failing_since: Option<Timestamp>,
}

/// LIC-008, CARD-015, D-4310: `business`'s latest ROC check of whatever number (the row
/// `latest_check_allows_card` reads) with the list's failure start; `None` for a business with no
/// check row (no ROC number).
///
/// # Errors
///
/// [`ImportError::Database`].
pub async fn roc_standing(
    conn: &mut PgConnection,
    business: Uuid,
    run_hour: i8,
) -> Result<Option<RocStanding>, ImportError> {
    let latest = sqlx::query!(
        r#"SELECT status, checked_at AS "checked_at: jiff_sqlx::Timestamp"
           FROM licensing.license_check WHERE business_id = $1
           ORDER BY checked_at DESC, id DESC LIMIT 1"#,
        business,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| ImportError::Database)?;
    let Some(check) = latest else {
        return Ok(None);
    };
    let checked_at = check.checked_at.to_jiff();
    let start = recorded_failure_start(conn, DailyList::Roc, run_hour).await;
    let start = start.map_err(|_| ImportError::Database)?;
    Ok(Some(RocStanding {
        active: check.status == "active",
        checked_at,
        failing_since: start.filter(|s| checked_at <= *s),
    }))
}

/// LIC-008, D-4310 (Hermes L-2799): of the businesses `among`, by ID, those whose latest ROC check
/// ([`roc_standing`]'s row) is Active and not after the ROC list's failure start; none while the
/// list is not failing at `now` or was never recorded.
///
/// # Errors
///
/// [`ImportError::Database`].
pub async fn unknown_since(
    conn: &mut PgConnection,
    among: &[Uuid],
    (now, run_hour): (Timestamp, i8),
) -> Result<Vec<Uuid>, ImportError> {
    let start = recorded_failure_start(conn, DailyList::Roc, run_hour).await;
    let start = start.map_err(|_| ImportError::Database)?;
    let Some(start) = start.filter(|s| now >= *s) else {
        return Ok(Vec::new());
    };
    sqlx::query_scalar!(
        r#"SELECT b.id AS "id!" FROM unnest($1::uuid[]) AS b (id) CROSS JOIN LATERAL (
             SELECT status, checked_at FROM licensing.license_check WHERE business_id = b.id
             ORDER BY checked_at DESC, id DESC LIMIT 1) c
           WHERE c.status = 'active' AND c.checked_at <= $2 ORDER BY b.id"#,
        among,
        start.to_sqlx() as _,
    )
    .fetch_all(conn)
    .await
    .map_err(|_| ImportError::Database)
}

/// LIC-008, CARD-015, D-4310: the daily check of a business the list run skips because it is
/// paused: `check_once` of its bound ROC number against the latest recorded ROC list, a database
/// read only, never a lookup. True when it recorded a check; false with no number, no list yet or
/// a check already dated that list's day. A recorded check carries `now` as `checked_at` when it
/// is later than database time (D-7021).
///
/// # Errors
///
/// [`ImportError::Database`].
pub async fn recheck_paused(
    conn: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<bool, ImportError> {
    let Some(number) = bound_roc_number(conn, business).await? else {
        return Ok(false);
    };
    match check_once(conn, business, &number, now).await {
        Err(ImportError::NoList) => Ok(false),
        other => other,
    }
}

/// The most lookups one run makes: `batch`, and no more than fit in `sweep_budget` at the
/// throttle (D-3416).
fn batch_cap(settings: DailyListSettings) -> u32 {
    let spacing = settings.limits.lookup_spacing.as_millis();
    let fits = settings.sweep_budget.as_millis().checked_div(spacing);
    let fits = u32::try_from(fits.unwrap_or(i128::MAX).max(1)).unwrap_or(u32::MAX);
    fits.min(settings.batch)
}

/// LIC-039, D-230: picks this run's batch of the ROC list's active businesses (once per business
/// per Arizona day) and returns the state with the cursor past it, before any lookup is made.
async fn plan_sweep<A: ActiveLicenses + Sync>(
    conn: &mut PgConnection,
    active: &A,
    state: ListState,
    (now, settings): (Timestamp, DailyListSettings),
) -> Result<(ListState, Vec<(Uuid, String)>), HandlerError> {
    let today = arizona_day(now);
    if state.list != DailyList::Roc || state.swept_on == Some(today) {
        return Ok((state, Vec::new()));
    }
    let cap = batch_cap(settings);
    // The failure cursor follows Arizona midnight, even before the daily import hour.
    let end = state.sweep_end(today);
    let batch = sweep_page(conn, active, state.after, end, cap).await?;
    let last = batch.last().map(|(id, _)| *id);
    let full = batch.len() == usize::try_from(cap).unwrap_or(usize::MAX);
    // A rotated pass finishes on the boundary even when the last page is full.
    let done = !full || last == end;
    let next = ListState {
        after: if done { None } else { last },
        wrap_at: if done { None } else { end },
        swept_on: if done { Some(today) } else { state.swept_on },
        ..state
    };
    Ok((next, batch))
}

/// LIC-039, D-230, D-3416: the planned lookups at the throttle, stopped at `sweep_budget`; returns
/// how many finished (the rest wait for tomorrow's sweep).
async fn look_up<S: LicenseSource + Sync>(
    pool: &PgPool,
    source: &S,
    batch: &[(Uuid, String)],
    (now, settings): (Timestamp, DailyListSettings),
) -> Result<usize, HandlerError> {
    let pairs: Vec<(Uuid, &str)> = batch.iter().map(|(id, n)| (*id, n.as_str())).collect();
    let limits = (now, settings.limits, settings.sweep_budget);
    let looked = lookup_while_list_fails(pool, source, &pairs, limits).await;
    let (planned, finished) = (pairs.len(), looked.map_err(|_| FAILED)?.len());
    if finished < planned {
        tracing::warn!(planned, finished, "license lookups stopped at the budget");
    }
    Ok(finished)
}

/// D-4310: splits a payload's cursor by its meaning. With a failure start it is the lookups' own.
/// Without one it is the daily check's, used only for the list day `day` it was left on, and the
/// state a failing run reads starts its lookups afresh.
fn check_cursor(state: ListState, day: Date) -> (Option<Uuid>, ListState) {
    if state.failing_since.is_some() {
        return (None, state);
    }
    let lookups = ListState {
        after: None,
        wrap_at: None,
        swept_on: None,
        ..state
    };
    (state.after.filter(|_| state.swept_on == Some(day)), lookups)
}

/// LIC-007, L-1988: serialize the check and its date guard with retries (L-2800).
/// A failed statement rolls back before the caller queues the individual retry.
async fn check_one(
    conn: &mut PgConnection,
    id: Uuid,
    number: &str,
    now: Timestamp,
) -> Result<(), ImportError> {
    let mut tx = conn.begin().await.map_err(|_| ImportError::Database)?;
    lock_checks(&mut tx, id).await?;
    check_once(&mut tx, id, number, now).await?;
    tx.commit().await.map_err(|_| ImportError::Database)
}

/// One task per business and list day. The worker retries and escalates dead letters under
/// JOB-006 and OPS-004. Only the business ID travels, never its license number.
async fn retry_check(
    conn: &mut PgConnection,
    id: Uuid,
    day: Date,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let mut task = NewTask::new(ACTIVE_CHECK_KIND, json!({"business": id}), now);
    task.dedupe_key = Some(format!("{ACTIVE_CHECK_KIND}.{day}.{id}"));
    enqueue(conn, &task).await.map_err(|_| FAILED)?;
    Ok(())
}

/// CARD-015, LIC-007, D-4310: the daily check of every active ROC business against the list just
/// recorded, by ID from `after`, a page of `batch` at a time until `sweep_budget` is spent, the time
/// since `began`, the run's start, so a slow fetch or import counts (L-1989; at least one check a
/// run, and the rest wait for the next); a business already checked against that list's date is skipped. Returns
/// the cursor the next run goes on from, or `None` when every business is checked. Each check
/// carries the run's `now` (D-7021).
async fn check_active<A: ActiveLicenses + Sync>(
    conn: &mut PgConnection,
    active: &A,
    mut after: Option<Uuid>,
    (now, settings, began): (Timestamp, DailyListSettings, Instant),
) -> Result<Option<Uuid>, HandlerError> {
    let budget = std::time::Duration::try_from(settings.sweep_budget).unwrap_or_default();
    let full = usize::try_from(settings.batch).unwrap_or(usize::MAX);
    loop {
        let page = active.active_after(conn, after, settings.batch).await;
        let page = page.map_err(|_| FAILED)?;
        for (at, (id, number)) in page.iter().enumerate() {
            if check_one(conn, *id, number, now).await.is_err() {
                retry_check(conn, *id, list_day(now, settings.run_hour), now).await?;
            }
            after = Some(*id);
            let last = at + 1 == page.len() && page.len() < full;
            if !last && began.elapsed() >= budget {
                return Ok(after);
            }
        }
        if page.len() < full {
            return Ok(None);
        }
    }
}

/// LIC-007, L-1985: a cursor is valid only for the ROC import that produced it.
/// If the import is absent, fetch normally and check from the beginning.
async fn resume_or_fetch<S: LicenseSource + Sync>(
    conn: &mut PgConnection,
    source: &S,
    list: DailyList,
    day: Date,
    after: Option<Uuid>,
) -> Result<(Option<ImportSummary>, Option<Uuid>), HandlerError> {
    if list == DailyList::Roc
        && after.is_some()
        && let Some(summary) = stored_summary(conn, list.name(), day)
            .await
            .map_err(|_| FAILED)?
    {
        return Ok((Some(summary), after));
    }
    Ok((fetch_and_record(conn, source, list, day).await?, None))
}

/// The [`DAILY_LISTS_KIND`] handler (LIC-006, LIC-007, LIC-008, LIC-010, LIC-039, CARD-015,
/// D-2704, D-3416, D-4310): resumes or fetches the task's list, queues the next daily run,
/// then runs ROC checks ([`check_active`]). A partial sweep also queues a continuation
/// before the next run hour. A failed list goes to [`run_failing`].
///
/// # Errors
///
/// A fixed [`HandlerError`] for a payload naming no list or a database failure; the task retries
/// and a retry raises nothing twice.
pub async fn run_daily_list<S, A>(
    pool: &PgPool,
    parts: (&S, &A),
    task: &Claimed,
    (now, settings): (Timestamp, DailyListSettings),
) -> Result<ListRun, HandlerError>
where
    S: LicenseSource + Sync,
    A: ActiveLicenses + Sync,
{
    let began = Instant::now();
    let state = ListState::from_payload(&task.payload).ok_or(BAD_PAYLOAD)?;
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    let day = list_day(now, settings.run_hour);
    let (after, state) = check_cursor(state, day);
    let (recorded, after) = resume_or_fetch(&mut conn, parts.0, state.list, day, after).await?;
    if recorded.is_none() {
        return run_failing(pool, conn, parts, state, (now, settings)).await;
    }
    let fresh = ListState::fresh(state.list, Some(now));
    let mut next_run = next_slot(now, settings.run_hour, DAY).ok_or(FAILED)?;
    queue(&mut conn, &fresh, next_run).await?;
    if state.list == DailyList::Roc
        && let Some(cursor) =
            check_active(&mut conn, parts.1, after, (now, settings, began)).await?
        && let Some(slot) = next_slot(now, settings.run_hour, settings.retry_every)
        && slot < next_run
    {
        let next = ListState {
            after: Some(cursor),
            swept_on: Some(day),
            ..fresh
        };
        queue(&mut conn, &next, slot).await?;
        next_run = slot;
    }
    Ok(ListRun {
        list: state.list,
        recorded,
        alerts: Vec::new(),
        lookups: 0,
        next_run,
    })
}

/// LIC-039, D-942, D-3416: a failing list's run. One transaction queues the next slot (the failure
/// start, this run and the cursor past this batch) and, when that slot is new, raises the alerts
/// due since the last run (a seed's run, with no last run, counts from the failure start); then,
/// only when the slot was new, the batch's lookups within the budget, with `conn` given back first.
async fn run_failing<S, A>(
    pool: &PgPool,
    mut conn: PoolConnection<Postgres>,
    (source, active): (&S, &A),
    state: ListState,
    (now, settings): (Timestamp, DailyListSettings),
) -> Result<ListRun, HandlerError>
where
    S: LicenseSource + Sync,
    A: ActiveLicenses + Sync,
{
    let since = recorded_failure_start(&mut conn, state.list, settings.run_hour).await?;
    let since = since.or(state.failing_since).unwrap_or(now);
    let last_run = state.last_run.unwrap_or(since);
    let (next, batch) = plan_sweep(&mut conn, active, state, (now, settings)).await?;
    let next = ListState {
        failing_since: Some(since),
        last_run: Some(now),
        ..next
    };
    let next_run = next_slot(now, settings.run_hour, settings.retry_every).ok_or(FAILED)?;
    let mut tx = conn.begin().await.map_err(|_| FAILED)?;
    let fresh = queue(&mut tx, &next, next_run).await?;
    let alerts = match fresh {
        true => alert_list_failure(&mut tx, (since, last_run, now), settings.limits).await,
        false => Ok(Vec::new()),
    };
    let alerts = alerts.map_err(|_| FAILED)?;
    tx.commit().await.map_err(|_| FAILED)?;
    drop(conn);
    let lookups = match fresh {
        true => look_up(pool, source, &batch, (now, settings)).await?,
        false => 0,
    };
    Ok(ListRun {
        list: state.list,
        recorded: None,
        alerts,
        lookups,
        next_run,
    })
}

/// LIC-008, CARD-015: holds `business`'s ROC-check lock until the caller's transaction ends. Every
/// `licensing.license_check` insert takes the same lock in its own statement, so a caller that
/// takes it and then reads [`roc_standing`] decides on a standing no check can change before it
/// commits (Hermes L-2800).
///
/// # Errors
///
/// [`ImportError::Database`].
pub async fn lock_checks(tx: &mut PgConnection, business: Uuid) -> Result<(), ImportError> {
    let q = sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(
             hashtextextended($1::uuid::text, 4810))) AS lock"#,
        business
    );
    q.fetch_one(tx).await.map_err(|_| ImportError::Database)?;
    Ok(())
}

impl ListState {
    const fn fresh(list: DailyList, last_run: Option<Timestamp>) -> Self {
        Self {
            list,
            failing_since: None,
            last_run,
            after: None,
            wrap_at: None,
            swept_on: None,
        }
    }
}

/// LIC-039, L-1981: last_run dates the failure cursor, including legacy payloads.
/// At midnight start after yesterday's last ID so a short day cannot starve the
/// tail. Wrap once, ending at that same ID. A split page shares one lookup budget.
async fn sweep_page<A: ActiveLicenses + Sync>(
    conn: &mut PgConnection,
    active: &A,
    after: Option<Uuid>,
    end: Option<Uuid>,
    cap: u32,
) -> Result<Vec<(Uuid, String)>, HandlerError> {
    let page = active.active_after(conn, after, cap).await;
    let mut batch = page.map_err(|_| FAILED)?;
    let Some(stop) = end else {
        return Ok(batch);
    };
    if after < Some(stop) {
        // Already back at the head. Anything beyond the boundary ran earlier today.
        batch.retain(|(id, _)| *id <= stop);
    } else {
        let count = u32::try_from(batch.len()).map_err(|_| FAILED)?;
        if count < cap {
            let head = active.active_after(conn, None, cap - count).await;
            let head = head.map_err(|_| FAILED)?;
            batch.extend(head.into_iter().take_while(|(id, _)| *id <= stop));
        }
    }
    Ok(batch)
}
