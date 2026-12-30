//! Compares every Stripe charge with the ledger each night, and repairs what is missing.
//!
//! [`reconcile`] reads the charges since the last finished run, a page at a time. For each it
//! writes what [`plan_charge`] decides in one short transaction. A charge that should not have been
//! kept is refunded after that commit, under a key that makes a repeat safe. Then the totals must
//! match Stripe's to the cent, or it raises [`MISMATCH_ALERT`].
//! A charge it can't settle goes to `payments.reconcile_open` and is tried every night until it is;
//! an old one raises [`OPEN_CHARGE_ALERT`]. The starting point moves only when a run finishes, so
//! an outage skips no charge.
//! Only a refund Stripe reports as `succeeded` is booked. [`money_view`] and [`business_statement`]
//! read only the ledger.
//! Requirements: FEE-029, FEE-030, FEE-032, FEE-051.

// Details for whoever changes this file.
//
// What a run reads. Every charge created since the last
// finished run started, less `CATCH_UP_MARGIN`, and at least
// the last `LOOKBACK`. There is no limit on how far back that
// goes, and a gap longer than `GAP_ALERT_AFTER` raises
// `RECONCILE_GAP_ALERT`. Charges come up to `PAGE_SIZE` at a time,
// each one handled in its own short transaction, and the
// totals are compared once at the end.
//
// What it repairs. A charge the ledger lacks is matched to its
// pick by PaymentIntent or metadata. Stripe's processing fee
// is added, and so is a refund Stripe already made. A charge
// on a closed job, a second charge for one pick and a charge
// that names no pick are sent back. A charge with an evidence
// record goes through `request_refund`, which has its own
// lock, retry and alert. Any other is refunded here, under a
// key made from the charge and the night, so a rerun that
// night can't refund twice and a refusal is tried again the
// next night. An unknown charge is written down once, with one
// `UNKNOWN_CHARGE_ALERT`.
//
// What counts as refunded. Only `succeeded`. A pending refund
// adds nothing: a later night sees it once Stripe finishes. A
// refund of another amount is booked at the amount Stripe
// reports, with an alert.
//
// What it compares. Charges, refunds and disputes, to the
// cent. A refund that failed later counts against the refunds.
// A dispute that was won is left out on both sides.
//
// What it can't settle. The charge is stored in
// `payments.reconcile_open` with the reason (`OpenWhy`). Every
// later run reads it from Stripe again, however old it is, and
// plans it like a listed charge, under the same keys, so a
// retry never adds an entry or a refund twice. A settled row
// is never tried again. A row open longer than
// `OPEN_ALERT_AFTER` raises one alert that names only the row.
// Retries raise no other alert, so a stuck charge doesn't
// alert every night.

mod dashboard;

use std::collections::HashSet;
use std::future::Future;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, IdempotencyKey, PaymentsAdapter};
use laftly_core::api::{HandlerError, NewTask, TaskError};
use laftly_ops::api::{NewAlert, Severity, raise_alert, raise_alert_once};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::charge::charge_key;
use crate::late::LATE_TRIGGER;
use crate::ledger::{
    DISPUTE_REVERSAL_CODE, EntryKind, LedgerEntry, NewEntry, REFUND_REVERSAL_CODE, ledger_append,
};
use crate::models::{
    MoneyEventError, MoneyTotals, MoneyView, PickFacts, RefundOutcome, RefundWhy, StripeCharge,
    plan_charge,
};
use crate::refund_state::{PickRefundState, refund_state};
use crate::refund_stripe::{Refund, RefundAmount, RefundState, RefundStripe};
use crate::refunds::{
    REFUND_FAILED_ALERT, REFUND_MISMATCH_ALERT, REFUND_UNCONFIRMED_ALERT, last_refund,
    request_refund,
};

/// The nightly task kind `server` registers with [`run_reconcile`].
pub const RECONCILE_KIND: &str = "payments.reconcile";
/// The idempotency action a reconcile refund's Stripe key derives under (SEC-018).
pub const RECONCILE_ACTION: &str = "payments.reconcile";
/// Raised once per unknown charge (FEE-029: the alert is kept).
pub const UNKNOWN_CHARGE_ALERT: &str = "payments.unknown_charge";
/// Raised when the ledger and Stripe differ by a cent or Stripe listed a malformed charge (FEE-030).
pub const MISMATCH_ALERT: &str = "payments.ledger_mismatch";
/// Raised once per run for each charge whose writes failed; the run goes on.
pub const CHARGE_FAILED_ALERT: &str = "payments.reconcile_charge_failed";
/// How far back each run reads: inside Stripe's 30-day event list, past its 3-day retries.
pub const LOOKBACK: SignedDuration = SignedDuration::from_hours(7 * 24);
/// The gap between nightly runs.
pub const RECONCILE_EVERY: SignedDuration = SignedDuration::from_hours(24);
/// Raised once per `payments.reconcile_open` row still unsettled [`OPEN_ALERT_AFTER`] after it
/// was first seen; its subject is the row (OPS-004's ledger difference, OPS-029).
pub const OPEN_CHARGE_ALERT: &str = "payments.reconcile_open";
/// How long a stored charge may stay unsettled before its one alert.
pub const OPEN_ALERT_AFTER: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Raised once per run, as information only, when the last finished run started more than
/// [`GAP_ALERT_AFTER`] ago; the run still reads every charge back to it (FEE-029).
pub const RECONCILE_GAP_ALERT: &str = "payments.reconcile_gap";
/// The gap since the last finished run past which [`RECONCILE_GAP_ALERT`] is raised.
pub const GAP_ALERT_AFTER: SignedDuration = SignedDuration::from_hours(2 * 24);
/// How far before the last finished run's start a run reads, when that is earlier than now less
/// [`LOOKBACK`].
pub const CATCH_UP_MARGIN: SignedDuration = SignedDuration::from_hours(24);
/// The most charges one page holds: Stripe's list limit.
pub const PAGE_SIZE: usize = 100;
/// The subject kind of an alert about one pick.
const PICK_SUBJECT: &str = "payments.pick_intent";

/// One page of Stripe's charge list and the cursor of the next, `None` after the last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChargePage {
    /// The page's charges.
    pub charges: Vec<StripeCharge>,
    /// The cursor to pass for the next page; `None` when this page is the last.
    pub next: Option<String>,
}

/// The Stripe reads the reconcile needs; the client implements it (FEE-029, FEE-051).
pub trait ReconcileStripe: PaymentsAdapter {
    /// Succeeded charges created at or after `since`, from Stripe's event list, each with its
    /// balance transaction's processing fee, refunded amount and dispute.
    fn list_charges(
        &self,
        since: Timestamp,
    ) -> impl Future<Output = Result<Vec<StripeCharge>, AdapterError>> + Send;

    /// One charge as Stripe holds it now, by its `ch_…` ID, or `None` when Stripe has no such
    /// charge; the retry of a stored charge reads its refund and dispute state here.
    /// The provided body searches [`list_charges`](Self::list_charges) from the start of time,
    /// which suits a fake; the client overrides it with Stripe's retrieve-a-charge call.
    fn fetch_charge(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<StripeCharge>, AdapterError>> + Send {
        let id = id.to_owned();
        let all = self.list_charges(Timestamp::MIN);
        async move { Ok(all.await?.into_iter().find(|c| c.id == id)) }
    }

    /// FEE-029: one page of the charges created at or after `since`: at most
    /// `limit` (1 to [`PAGE_SIZE`]) charges after the cursor `after`, with the next page's cursor.
    /// The provided body orders [`list_charges`](Self::list_charges) by charge ID: the cursor is
    /// the last ID of the previous page and a page holds the charges with a greater ID. The
    /// client overrides it with Stripe's paged `GET /v1/charges`, its own order and cursor.
    fn list_charges_page(
        &self,
        since: Timestamp,
        after: Option<&str>,
        limit: usize,
    ) -> impl Future<Output = Result<ChargePage, AdapterError>> + Send {
        let after = after.map(str::to_owned);
        let limit = limit.clamp(1, PAGE_SIZE);
        let all = self.list_charges(since);
        async move {
            let mut charges = all.await?;
            charges.retain(|c| after.as_deref().is_none_or(|a| c.id.as_str() > a));
            charges.sort_by(|a, b| a.id.cmp(&b.id));
            let next = (charges.len() > limit).then(|| charges[limit - 1].id.clone());
            charges.truncate(limit);
            Ok(ChargePage { charges, next })
        }
    }
}

/// Why a charge the reconcile read is still open, stored as `payments.reconcile_open.last_code`
/// (FEE-029).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenWhy {
    /// A database write for the charge failed (for example a reused ledger key).
    WriteFailed,
    /// Stripe refused, failed or canceled the refund the charge is owed.
    RefundRefused,
    /// The refund is in flight: Stripe holds it pending, or `request_refund`'s try is unanswered.
    RefundPending,
    /// The ledger's charge or refund for the charge differs from Stripe's.
    Mismatch,
    /// Stripe has no such charge any more.
    NotFound,
    /// Stripe could not be read for the charge, or answered with a malformed charge.
    StripeUnreadable,
}

impl OpenWhy {
    /// The stored code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::WriteFailed => "write-failed",
            Self::RefundRefused => "refund-refused",
            Self::RefundPending => "refund-pending",
            Self::Mismatch => "mismatch",
            Self::NotFound => "not-found",
            Self::StripeUnreadable => "stripe-unreadable",
        }
    }
}

/// What a refund attempt came to: taken (with the cents booked), nothing owed any more, or still
/// open.
enum Sent {
    Refunded(i64),
    Nothing,
    Open(OpenWhy),
}

/// What one run did and the FEE-030 match it ended with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReconcileReport {
    /// Charges read from Stripe.
    pub seen: usize,
    /// Unknown charges matched to a pick's job.
    pub auto_matched: usize,
    /// Refunds Stripe took this run.
    pub refunded: usize,
    /// Refunds Stripe refused or did not answer, each alerted: `request_refund` retries its own
    /// hourly, the reconcile's own go again the next night under that night's key.
    pub refund_failed: usize,
    /// Charges Stripe listed that are not well formed; left out of the match, they raise
    /// [`MISMATCH_ALERT`].
    pub malformed: usize,
    /// Charges whose database writes failed (for example a reused ledger key), each alerted with
    /// [`CHARGE_FAILED_ALERT`] and left out of the match.
    pub failed: usize,
    /// Stored unsettled charges from earlier runs,
    /// not in this run's list, that it retried.
    pub retried: usize,
    /// `payments.reconcile_open` rows still unsettled when the run ended.
    pub open: usize,
    /// Stripe's totals over the charges that name a known pick.
    pub stripe: MoneyTotals,
    /// The ledger's totals over the same charges.
    pub ledger: MoneyTotals,
}

impl ReconcileReport {
    /// FEE-030: the totals for charges naming known picks agree to the cent,
    /// every listed charge was well formed and no charge write failed.
    #[must_use]
    pub fn matched(&self) -> bool {
        self.cents_matched() && self.failed == 0
    }

    /// Failed writes have their own alerts and are excluded from both totals.
    fn cents_matched(&self) -> bool {
        self.stripe == self.ledger && self.malformed == 0
    }
}

#[track_caller]
fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, MoneyEventError> {
    result.map_err(laftly_core::api::database_failure(
        MoneyEventError::Database,
    ))
}

async fn alert(
    conn: &mut PgConnection,
    kind: &'static str,
    pick: Option<Uuid>,
) -> Result<(), MoneyEventError> {
    let subject = pick.map(|p| (PICK_SUBJECT, p));
    let alert = NewAlert {
        kind,
        severity: Severity::High,
        subject,
    };
    raise_alert(conn, &alert)
        .await
        .map(drop)
        .map_err(|_| MoneyEventError::Database)
}

/// FEE-029, FEE-030, FEE-051: one reconcile run (see the module comment). A malformed
/// charge is counted and raises [`MISMATCH_ALERT`]; a charge whose writes fail raises
/// [`CHARGE_FAILED_ALERT`] and the run goes on to the next; a charge left unsettled is
/// stored and every stored one retried. It reads from [`read_from`]'s time, page by
/// page, folds each page's FEE-030 totals before the next read, compares them once at the end and
/// only then moves the checkpoint to `now`.
///
/// # Errors
/// [`MoneyEventError::Stripe`] for an unreadable page or repeated cursor,
/// [`MoneyEventError::Ledger`] for totals outside signed cents, `Database` for storage errors.
/// Any error leaves the checkpoint where it was.
pub async fn reconcile(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    now: Timestamp,
) -> Result<ReconcileReport, MoneyEventError> {
    let mut report = listed(pool, stripe, id_secret, now).await?;
    loop {
        let rows = open_rows(pool, now).await?;
        if rows.is_empty() {
            break;
        }
        let page = progress::retry_page(pool, stripe, id_secret, (now, &mut report), rows).await?;
        let mut tx = db(pool.begin().await)?;
        progress::record_page(&mut tx, &page, now).await?;
        db(tx.commit().await)?;
    }
    // Direct callers drain the same bounded alert pages as worker continuations.
    // Publish totals only after every due row has its alert.
    progress::finish_direct(pool, now, report).await
}

/// FEE-030: publish the result and its checkpoint together, after the last retry page.
async fn complete(
    conn: &mut PgConnection,
    now: Timestamp,
    report: &mut ReconcileReport,
) -> Result<(), MoneyEventError> {
    report.open = progress::count_open(conn).await?;
    if !report.cents_matched() {
        alert(conn, MISMATCH_ALERT, None).await?;
    } else {
        // OPS-023: only a cents match clears the open ledger alerts.
        laftly_ops::api::acknowledge_cleared(conn, MISMATCH_ALERT, now)
            .await
            .map_err(|_| MoneyEventError::Database)?;
    }
    finish(conn, now).await
}

/// FEE-029: the time this run reads from: the earlier of `now` less [`LOOKBACK`] and the
/// last finished run's start less [`CATCH_UP_MARGIN`], with no cap. A gap since that start of over
/// [`GAP_ALERT_AFTER`] raises one High [`RECONCILE_GAP_ALERT`], as information only.
async fn read_from(
    pool: &PgPool,
    now: Timestamp,
    checked_at: Option<Timestamp>,
) -> Result<Timestamp, MoneyEventError> {
    let last = db(
        sqlx::query_scalar!("SELECT run_started_at FROM payments.reconcile_checkpoint")
            .fetch_optional(pool)
            .await,
    )?;
    let window = now - LOOKBACK;
    let Some(last) = last.map(|t| t.to_jiff()) else {
        return Ok(window);
    };
    if checked_at.is_some_and(|at| at.duration_since(last) > GAP_ALERT_AFTER) {
        alert(&mut *db(pool.acquire().await)?, RECONCILE_GAP_ALERT, None).await?;
    }
    Ok(window.min(last - CATCH_UP_MARGIN))
}

/// A finished run moves the checkpoint to its start, never backwards.
async fn finish(conn: &mut PgConnection, now: Timestamp) -> Result<(), MoneyEventError> {
    db(sqlx::query!(
        "INSERT INTO payments.reconcile_checkpoint (id, run_started_at) VALUES (true, $1)
         ON CONFLICT (id) DO UPDATE SET run_started_at =
           GREATEST(reconcile_checkpoint.run_started_at, EXCLUDED.run_started_at)",
        now.to_sqlx() as _,
    )
    .execute(conn)
    .await)?;
    Ok(())
}

/// FEE-029, FEE-030: handles one page (at most [`PAGE_SIZE`] charges, each in its
/// own short transaction) and folds its totals into `report`. A charge whose unsettled
/// `payments.reconcile_open` row was first seen before `now` less [`LOOKBACK`] is only in the
/// catch-up range; it is left out of the page and not counted in `seen`, and the retry settles it.
async fn one_page(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    (charges, now): (&[StripeCharge], Timestamp),
    report: &mut ReconcileReport,
) -> Result<Vec<(StripeCharge, Option<OpenWhy>)>, MoneyEventError> {
    let well: Vec<&StripeCharge> = charges.iter().filter(|c| c.is_well_formed()).collect();
    let carried = carried_over(pool, &well, now).await?;
    report.malformed += charges.len() - well.len();
    report.seen += charges.len() - carried.len();
    let mut attempts = Vec::new();
    let mut known = Vec::new();
    for &charge in well.iter().filter(|c| !carried.contains(&c.id)) {
        let attempt = (charge, now, false);
        let open = settle(pool, stripe, id_secret, attempt, report, &mut known).await?;
        attempts.push((charge.clone(), open));
    }
    add_totals(pool, &known, report).await?;
    Ok(attempts)
}

/// The IDs among `charges` with an unsettled `payments.reconcile_open` row first seen
/// before `now` less [`LOOKBACK`].
async fn carried_over(
    pool: &PgPool,
    charges: &[&StripeCharge],
    now: Timestamp,
) -> Result<Vec<String>, MoneyEventError> {
    let ids: Vec<String> = charges.iter().map(|c| c.id.clone()).collect();
    db(sqlx::query_scalar!(
        "SELECT stripe_charge_id FROM payments.reconcile_open
          WHERE settled_at IS NULL AND first_seen < $2 AND stripe_charge_id = ANY($1)",
        &ids,
        (now - LOOKBACK).to_sqlx() as _,
    )
    .fetch_all(pool)
    .await)
}

/// FEE-030, FEE-051: adds Stripe's and the ledger's totals over `known` to the run's.
async fn add_totals(
    pool: &PgPool,
    known: &[StripeCharge],
    report: &mut ReconcileReport,
) -> Result<(), MoneyEventError> {
    if known.is_empty() {
        return Ok(());
    }
    let (ledger, won) = ledger_totals(pool, known).await?;
    let open: Vec<StripeCharge> = known.iter().map(|c| without_won(c, &won)).collect();
    let page = MoneyTotals::of_stripe(&open)?;
    // Check both sums before publishing either half of the match.
    let stripe = report.stripe.checked_add(page)?;
    let ledger = report.ledger.checked_add(ledger)?;

    report.stripe = stripe;
    report.ledger = ledger;
    Ok(())
}

mod charges;
use charges::{open_rows, record, retry_charge, settle};

/// OPS-004, OPS-029: mark and alert one page in the caller's transaction.
/// Wait for competing writers so a rolled-back row cannot be skipped at completion.
/// A full page asks for another pass using the original run's cutoff.
async fn alert_open(conn: &mut PgConnection, now: Timestamp) -> Result<bool, MoneyEventError> {
    const PAGE: u16 = 32;
    let due = db(sqlx::query_scalar!(
        "WITH due AS (SELECT id FROM payments.reconcile_open
                       WHERE settled_at IS NULL AND alerted_at IS NULL AND first_seen <= $2
                       ORDER BY first_seen, id LIMIT $3 FOR UPDATE)
         UPDATE payments.reconcile_open r SET alerted_at = $1
           FROM due WHERE r.id = due.id RETURNING r.id",
        now.to_sqlx() as _,
        (now - OPEN_ALERT_AFTER).to_sqlx() as _,
        i64::from(PAGE),
    )
    .fetch_all(&mut *conn)
    .await)?;
    let full = due.len() == usize::from(PAGE);
    for id in due {
        let row = NewAlert {
            kind: OPEN_CHARGE_ALERT,
            severity: Severity::High,
            subject: Some((OPEN_CHARGE_ALERT, id)),
        };
        raise_alert(conn, &row)
            .await
            .map_err(|_| MoneyEventError::Database)?;
    }
    Ok(full)
}

/// The ledger's gross charges, refunds and disputes over the given charges' IDs (FEE-030), and
/// the listed disputes already won: those with a `dispute-reversal` row, whose `dispute` and
/// reversal are both left out, as [`without_won`] leaves them out of Stripe's side, so only
/// disputes not won are compared, with no Stripe read (FEE-029, FEE-050).
async fn ledger_totals(
    pool: &PgPool,
    charges: &[StripeCharge],
) -> Result<(MoneyTotals, HashSet<String>), MoneyEventError> {
    let ids: Vec<String> = charges.iter().map(|c| c.id.clone()).collect();
    let intents: Vec<String> = charges.iter().map(|c| c.payment_intent.clone()).collect();
    let disputes: Vec<String> = charges
        .iter()
        .filter_map(|c| c.dispute.as_ref().map(|(d, _)| d.clone()))
        .collect();
    let rows = db(sqlx::query!(
        "SELECT kind, amount_cents, stripe_id FROM payments.ledger_entry
          WHERE (kind = 'charge' AND stripe_id = ANY($1))
             OR (kind IN ('refund', 'refund-reversal') AND stripe_id = ANY($2))
             OR (kind IN ('dispute', 'dispute-reversal') AND stripe_id = ANY($3))",
        &ids,
        &intents,
        &disputes,
    )
    .fetch_all(pool)
    .await)?;
    let won: HashSet<String> = rows
        .iter()
        .filter(|r| r.kind == DISPUTE_REVERSAL_CODE)
        .filter_map(|r| r.stripe_id.clone())
        .collect();
    let entries = rows
        .iter()
        .filter(|r| r.stripe_id.as_ref().is_none_or(|id| !won.contains(id)))
        .filter_map(|r| fold(&r.kind, r.amount_cents));
    Ok((MoneyView::from_entries(entries)?.gross(), won))
}

/// The charge as Stripe's side of the FEE-030 match counts it: without its dispute when the
/// ledger shows that dispute won.
fn without_won(charge: &StripeCharge, won: &HashSet<String>) -> StripeCharge {
    let mut charge = charge.clone();
    charge.dispute = charge.dispute.filter(|(d, _)| !won.contains(d));
    charge
}

/// A stored entry as the money view folds it: its kind and cents, a `refund-reversal` as a
/// negative refund (FEE-028, FEE-030) and a `dispute-reversal` as a negative
/// dispute; `None` for an unknown code.
fn fold(code: &str, cents: i64) -> Option<(EntryKind, i64)> {
    if code == REFUND_REVERSAL_CODE {
        return Some((EntryKind::Refund, -cents));
    }
    if code == DISPUTE_REVERSAL_CODE {
        return Some((EntryKind::Dispute, -cents));
    }
    EntryKind::ALL
        .into_iter()
        .find(|k| k.code() == code)
        .map(|k| (k, cents))
}

/// The [`RECONCILE_KIND`] handler: queues the next night's task first, then runs, so a failed run
/// (a Stripe outage) never ends the nightly chain (JOB-006: the dedupe key names the next
/// run's day, so a rerun or a task retry queues it once). A continuation instead resumes the
/// original listing or open charges from the stored step, without scheduling another night.
/// Stale steps are harmless after the page and its successor commit.
///
/// # Errors
/// A fixed sentence when the queueing or the run fails; the task's own retries rerun it.
pub async fn run_reconcile(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    payload: &Value,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let failed = HandlerError("reconcile could not finish");
    if let Some(step) = payload.get("step") {
        let step = serde_json::from_value(step.clone()).map_err(|_| failed)?;
        return progress::advance(pool, stripe, id_secret, step, None)
            .await
            .map_err(|_| failed);
    }
    progress::start(pool, stripe, id_secret, now)
        .await
        .map_err(|_| failed)
}

/// One ledger line of a statement (FEE-030).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementLine {
    /// The entry type.
    pub kind: EntryKind,
    /// The job, if the entry has one.
    pub job: Option<Uuid>,
    /// Whole cents; a `refund-reversal` is a `Refund` line with negative cents.
    pub amount_cents: i64,
    /// When it was recorded.
    pub recorded_at: Timestamp,
}

/// A business statement: its ledger lines in order and their totals, from the ledger only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// Every entry of the business in `[from, to)`, by ledger order.
    pub lines: Vec<StatementLine>,
    /// The lines folded into a [`MoneyView`].
    pub totals: MoneyView,
}

mod reporting;
pub use reporting::{business_statement, money_view};

mod progress;

/// List and fold each Stripe page once before entering the open-charge pass.
async fn listed(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    now: Timestamp,
) -> Result<ReconcileReport, MoneyEventError> {
    let since = read_from(pool, now, Some(now)).await?;
    let mut report = ReconcileReport::default();
    let mut cursors: Vec<String> = Vec::new();
    loop {
        let page = read_page(stripe, since, &cursors, PAGE_SIZE).await?;
        let attempts = one_page(pool, stripe, id_secret, (&page.charges, now), &mut report).await?;
        progress::record_page(&mut *db(pool.acquire().await)?, &attempts, now).await?;
        match page.next {
            None => break,
            Some(next) => cursors.push(next),
        }
    }
    Ok(report)
}

/// FEE-029: 10:00 UTC is 3:00 a.m. in Arizona.
pub const RECONCILE_HOUR_UTC: i64 = 10;

/// Build the first regular reconcile strictly after `now`. Startup and the
/// nightly handler use the same UTC day for both the time and the dedupe key.
///
/// # Errors
/// [`TaskError::Db`] if the next scheduled time cannot be represented.
pub fn next_reconcile_task(now: Timestamp) -> Result<NewTask, TaskError> {
    let day_seconds = RECONCILE_EVERY.as_secs();
    let mut day = now.as_second().div_euclid(day_seconds);
    let hour = RECONCILE_HOUR_UTC * 3_600;
    if now.as_second().rem_euclid(day_seconds) >= hour {
        day += 1;
    }
    let at = Timestamp::from_second(day * day_seconds + hour).map_err(|_| TaskError::Db)?;
    let mut task = NewTask::new(RECONCILE_KIND, json!({}), at);
    task.dedupe_key = Some(format!("{RECONCILE_KIND}.{day}"));
    Ok(task)
}

/// Reject any repeated cursor before settling the page, including across worker steps.
async fn read_page(
    stripe: &impl ReconcileStripe,
    since: Timestamp,
    cursors: &[String],
    limit: usize,
) -> Result<ChargePage, MoneyEventError> {
    let page = stripe
        .list_charges_page(since, cursors.last().map(String::as_str), limit)
        .await
        .map_err(|_| MoneyEventError::Stripe)?;
    if page
        .next
        .as_ref()
        .is_some_and(|next| cursors.contains(next))
    {
        return Err(MoneyEventError::Stripe);
    }
    Ok(page)
}
