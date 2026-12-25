//! The one throttled live lookup and what happens when a lookup or a list fails (LIC-007, LIC-008,
//! LIC-009, LIC-039).
//!
//! [`lookup_at_pick`] makes exactly one live lookup of a business's ROC license, never retried. The
//! answer is read by the ROC list reader (D-282): a page that does not read (site down, CAPTCHA,
//! changed layout, a row for another number, no good row) is [`LookupOutcome::Unknown`] and records
//! nothing, so a misread never changes a verified status (LIC-008); a read answer is recorded as a
//! daily check dated the Arizona day. [`lookup_while_list_fails`] runs that lookup once for each
//! active business, one at a time and at least `lookup_spacing` apart (the throttle), while a list
//! fails to load (LIC-039, D-230), and holds a database connection only to record an answer. The clocks are pure: [`unknown_standing`] (kept, warned at 24
//! hours, paused at 72), [`end_date_pauses`] (paused from 00:00 Arizona time on a license-end or
//! bond-cancellation date) and [`list_failure_alerts`] (a listed alert at 12 hours, an OPS-032 push
//! item at 24, both `normal` so neither can start OPS-001 safe mode; D-942). The caller
//! (`businesses` and the worker) holds when the failure started and fills [`FailureLimits`] from its
//! settings.

use jiff::civil::Date;
use jiff::tz::{TimeZone, offset};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::LicenseSource;
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::imports::{ImportError, normalise_license_number, parse_roc_list};
use crate::service::record_lookup;

/// The alert kind for a license list failing to load for 12 hours, listed for Casey's next window
/// (LIC-039).
pub const LIST_FAILING_ALERT: &str = "licensing.list_failing";

/// The alert kind for a license list still failing 24 hours after it started: an item of the
/// OPS-032 daytime push, never a High alert (LIC-039, D-282, D-942).
pub const LIST_STILL_FAILING_ALERT: &str = "licensing.list_still_failing";

/// The LIC-008 and LIC-039 clocks; each is a setting the caller passes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailureLimits {
    /// An unknown status is warned after this long (24 hours, LIC-008).
    pub warn_after: SignedDuration,
    /// An unknown status pauses the business after this long (72 hours, LIC-008).
    pub pause_after: SignedDuration,
    /// A failing list raises a listed alert after this long (12 hours, LIC-039).
    pub alert_after: SignedDuration,
    /// A failing list goes in the OPS-032 push after this long (24 hours, LIC-039, D-282).
    pub push_after: SignedDuration,
    /// The least time between two live lookups while a list fails: the throttle (LIC-039).
    pub lookup_spacing: SignedDuration,
}

impl Default for FailureLimits {
    fn default() -> Self {
        Self {
            warn_after: SignedDuration::from_hours(24),
            pause_after: SignedDuration::from_hours(72),
            alert_after: SignedDuration::from_hours(12),
            push_after: SignedDuration::from_hours(24),
            lookup_spacing: SignedDuration::from_secs(2),
        }
    }
}

/// What one live lookup found (LIC-007, LIC-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupOutcome {
    /// The record shows the license Active; recorded as an `active` check.
    Active,
    /// The record shows the license, but not Active; recorded as an `inactive` check.
    Inactive,
    /// The lookup failed or the page did not read: nothing is recorded (LIC-008).
    Unknown,
}

impl LookupOutcome {
    /// Whether the business may Confirm on this answer: never while its status is unknown (LIC-008).
    #[must_use]
    pub const fn allows_confirm(self) -> bool {
        matches!(self, Self::Active)
    }
}

/// Where a business stands while its license status is unknown (LIC-008, D-199).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownStanding {
    /// It stays as it was.
    Kept,
    /// It stays as it was and is warned.
    Warned,
    /// It is paused; the pause clears without review when a list shows it Active.
    Paused,
}

/// LIC-008: kept before `warn_after`, warned from it, paused from `pause_after`, counted from
/// `unknown_since`, the first failed lookup.
#[must_use]
pub fn unknown_standing(
    unknown_since: Timestamp,
    now: Timestamp,
    limits: FailureLimits,
) -> UnknownStanding {
    let unknown_for = now.duration_since(unknown_since);
    match unknown_for {
        d if d >= limits.pause_after => UnknownStanding::Paused,
        d if d >= limits.warn_after => UnknownStanding::Warned,
        _ => UnknownStanding::Kept,
    }
}

/// The Arizona calendar day of `at` (UTC-7 all year, no daylight time).
#[must_use]
pub fn arizona_day(at: Timestamp) -> Date {
    at.to_zoned(TimeZone::fixed(offset(-7))).date()
}

/// LIC-009: a license-end or bond-cancellation date on the state record pauses the business from
/// 00:00 Arizona time on that date.
#[must_use]
pub fn end_date_pauses(
    license_ends_on: Option<Date>,
    bond_cancelled_on: Option<Date>,
    now: Timestamp,
) -> bool {
    let today = arizona_day(now);
    [license_ends_on, bond_cancelled_on]
        .into_iter()
        .flatten()
        .any(|day| day <= today)
}

/// One alert a failing license list raises (LIC-039, D-282).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListFailureAlert {
    /// Failing for 12 hours: listed for Casey's next window, never pushed.
    Listed,
    /// Still failing at 24 hours: an item of the OPS-032 daytime push.
    StillFailing,
}

impl ListFailureAlert {
    /// The `ops` alert kind this alert is raised under.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Listed => LIST_FAILING_ALERT,
            Self::StillFailing => LIST_STILL_FAILING_ALERT,
        }
    }
}

/// LIC-039, D-282, D-942: the alerts a list failing since `failing_since` raises on a run at `now`
/// whose previous run was at `last_run`: each whose limit falls in `(last_run, now]`, in order, so a
/// run that jumps past both limits raises both and each is raised once across runs.
#[must_use]
pub fn list_failure_alerts(
    failing_since: Timestamp,
    last_run: Timestamp,
    now: Timestamp,
    limits: FailureLimits,
) -> Vec<ListFailureAlert> {
    let crossed = |limit: SignedDuration| {
        let at = failing_since
            .saturating_add(limit)
            .unwrap_or(Timestamp::MAX);
        last_run < at && at <= now
    };
    [
        (limits.alert_after, ListFailureAlert::Listed),
        (limits.push_after, ListFailureAlert::StillFailing),
    ]
    .into_iter()
    .filter(|&(limit, _)| crossed(limit))
    .map(|(_, alert)| alert)
    .collect()
}

/// Raises the [`list_failure_alerts`] for this run as `normal` `ops` alerts, which never start
/// OPS-001 safe mode, and returns them (LIC-039, D-942).
///
/// # Errors
///
/// [`ImportError::Database`] when an alert cannot be written.
pub async fn alert_list_failure(
    conn: &mut PgConnection,
    (failing_since, last_run, now): (Timestamp, Timestamp, Timestamp),
    limits: FailureLimits,
) -> Result<Vec<ListFailureAlert>, ImportError> {
    let alerts = list_failure_alerts(failing_since, last_run, now, limits);
    for alert in &alerts {
        let new = NewAlert {
            kind: alert.kind(),
            severity: Severity::Normal,
            subject: None,
        };
        raise_alert(conn, &new).await.map_err(|error| {
            tracing::error!(%error, kind = alert.kind(), "license list alert not written");
            ImportError::Database
        })?;
    }
    Ok(alerts)
}

/// Reads one live lookup answer for `number` with the ROC list reader (D-282); anything that does
/// not read as rows for that number alone is `Unknown` (LIC-008).
fn read_answer(number: &str, answer: &[u8]) -> LookupOutcome {
    let Ok(Ok(list)) = std::str::from_utf8(answer).map(parse_roc_list) else {
        return LookupOutcome::Unknown;
    };
    if list.skipped > 0 || list.rows.iter().any(|r| r.license_number != number) {
        return LookupOutcome::Unknown;
    }
    match list.rows.iter().any(|r| r.status.is_active()) {
        true => LookupOutcome::Active,
        false => LookupOutcome::Inactive,
    }
}

/// Makes exactly one live lookup of `license_number` for `business_id` at a pick, never retried,
/// and records a read answer as a check dated the Arizona day of `now` (LIC-007, LIC-008).
///
/// # Errors
///
/// [`ImportError::Database`] when a read answer cannot be recorded; a failed lookup is not an
/// error but [`LookupOutcome::Unknown`].
pub async fn lookup_at_pick(
    conn: &mut PgConnection,
    source: &impl LicenseSource,
    (business_id, license_number): (Uuid, &str),
    now: Timestamp,
) -> Result<LookupOutcome, ImportError> {
    let number = normalise_license_number(license_number);
    let outcome = ask(source, &number).await;
    if outcome != LookupOutcome::Unknown {
        let active = outcome == LookupOutcome::Active;
        record_lookup(conn, business_id, &number, active, now).await?;
    }
    Ok(outcome)
}

/// The one live lookup of a normalised `number`, never retried; a failed one is `Unknown` (LIC-007,
/// LIC-008).
async fn ask(source: &impl LicenseSource, number: &str) -> LookupOutcome {
    match source.lookup_license(number).await {
        Ok(answer) => read_answer(number, &answer),
        Err(error) => {
            tracing::warn!(%error, "live license lookup failed; status unknown");
            LookupOutcome::Unknown
        }
    }
}

/// While a list fails to load, makes [`lookup_at_pick`]'s lookup once for each active business on it,
/// one at a time and at least `limits.lookup_spacing` apart (the throttle), and returns the outcomes
/// in order (LIC-039, D-230, D-942). It stops at `budget`: a lookup still waiting then is dropped
/// unrecorded and the outcomes so far are returned. No connection is held while it waits; each read
/// answer takes one from `pool` to be recorded (L-1995). Advance the supplied clock by elapsed lookup and throttle
/// time before dating each later request, including across Arizona midnight (L-1992).
///
/// # Errors
///
/// [`ImportError::Database`] when an answer cannot be recorded.
pub async fn lookup_while_list_fails(
    pool: &PgPool,
    source: &impl LicenseSource,
    businesses: &[(Uuid, &str)],
    (now, limits, budget): (Timestamp, FailureLimits, SignedDuration),
) -> Result<Vec<LookupOutcome>, ImportError> {
    let spacing = std::time::Duration::try_from(limits.lookup_spacing).unwrap_or_default();
    let mut outcomes = Vec::with_capacity(businesses.len());
    let started = tokio::time::Instant::now();
    let deadline = started + std::time::Duration::try_from(budget).unwrap_or_default();
    for (i, &(business, number)) in businesses.iter().enumerate() {
        if i > 0 {
            let turn = tokio::time::Instant::now() + spacing;
            if turn >= deadline {
                break;
            }
            tokio::time::sleep_until(turn).await;
        }
        let at = match i {
            0 => now,
            _ => now.checked_add(started.elapsed()).unwrap_or(Timestamp::MAX),
        };
        let number = normalise_license_number(number);
        let Ok(outcome) = tokio::time::timeout_at(deadline, ask(source, &number)).await else {
            break;
        };
        if outcome != LookupOutcome::Unknown {
            let mut conn = pool.acquire().await.map_err(|_| ImportError::Database)?;
            let active = outcome == LookupOutcome::Active;
            record_lookup(&mut conn, business, &number, active, at).await?;
        }
        outcomes.push(outcome);
    }
    Ok(outcomes)
}
