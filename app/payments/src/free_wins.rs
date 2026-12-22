//! Free first wins and repeat customers: the $0 introductions (FEE-010 to FEE-013, D-019, D-069,
//! D-151, D-152, D-195).
//!
//! `payments` cannot read `licensing`, `businesses` or `catalog`, so the callers hand it what it
//! judges by (D-491): T081's sign-up (and the card-save step, for the card fingerprint) records
//! a business's [`EntityKey`]s with [`record_entity_keys`]; T224's Confirm page calls
//! [`waive_at_confirm`] before any Stripe charge, with the pick's business, its [`JoinDates`] and
//! the other jobs of the same customer still on record. That call decides, in this order:
//!
//! 1. a fee-free job type ($0 fixed at the pick) is not waived, but when its stored
//!    `payments.pick_fee` row says fee-free, its $0 `fee-free-job-type` entry is written here, with
//!    no card and no `may_confirm` proof, so `no_fee_release` clears it (FEE-036, FEE-045, D-2623);
//! 2. a (business, job) already in the ledger keeps the answer it got then, writing nothing
//!    (D-1422);
//! 3. repeat work: the business already had a confirmed introduction on one of those jobs, so a
//!    $0 `repeat-customer` entry, and the free first win is not touched (FEE-013); a charge whose
//!    pick was refunded with nothing released (a `late-success`, `fraud-warning` or
//!    `charged-after-cancel` refund) was no introduction and does not count;
//! 4. a free first win: the business joined inside the 90-day window ([`in_free_win_window`]) and
//!    neither it nor any business sharing one of its entity keys has used one, checked now, at
//!    use (FEE-011); a $0 `free-first-win` entry plus a `payments.free_win` row holding the
//!    waived amount (FEE-012), and every key of the business claimed;
//! 5. otherwise [`Waiver::NotWaived`]: the caller charges the fee.
//!
//! Everything runs on the caller's connection, inside its Confirm transaction, never across a
//! Stripe call (R11). Ledger keys come from the job and business IDs only (SEC-018, JOB-006).
//!
//! T929 (D-6225, CR-MONEY M01): the Confirm card save hands Stripe's card fingerprint to
//! [`record_card_fingerprint`], which stores it as a `card-fingerprint` key (digest only), so
//! [`waive_at_confirm`]'s `win_blocked` refuses a second business's win on the same card; a card
//! saved after this business's win that another winner also saved raises one
//! [`SHARED_CARD_ALERT`] for owner review, and nothing is charged.

use askhava_adapters::api::IdempotencyKey;
use askhava_ops::api::{Severity, raise_alert_once};
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::ledger::{Appended, EntryKind, LedgerEntry, LedgerError, NewEntry, ledger_append};
use crate::models::{BusinessId, EntityKey, EntityKind, FreeWinError, JoinDates};
use crate::rules::PickedFee;
use crate::service::CONFIRM_FEE_ACTION;

/// The free-first-win window: 90 days after launch or after a category is switched on (FEE-010).
pub const FREE_WIN_WINDOW_DAYS: i64 = 90;
/// The idempotency action of a free-first-win ledger entry (SEC-018, JOB-006).
pub const FREE_WIN_ACTION: &str = "payments.free_first_win";
/// The idempotency action of a repeat-customer ledger entry (SEC-018, JOB-006).
pub const REPEAT_ACTION: &str = "payments.repeat_customer";
/// FEE-011, D-6225: the owner-review alert raised when a business that used its free first win
/// saves a card another business that used its win also saved (subject: the saving business).
pub const SHARED_CARD_ALERT: &str = "payments.shared_card_free_win";
/// The alert subject kind of [`SHARED_CARD_ALERT`]: the business that saved the card.
const BUSINESS_SUBJECT: &str = "businesses.business";

/// FEE-010, D-152, D-195: true when the sign-up form was submitted strictly before 90 days after
/// launch, or strictly before 90 days after any of the business's categories was switched on
/// (a business that joined earlier, waitlisted, counts). Exactly 90 days is outside.
#[must_use]
pub fn in_free_win_window(dates: &JoinDates) -> bool {
    let window = SignedDuration::from_hours(FREE_WIN_WINDOW_DAYS * 24);
    std::iter::once(dates.launch)
        .chain(dates.trades_opened.iter().copied())
        .any(|start| {
            start
                .checked_add(window)
                .is_ok_and(|end: Timestamp| dates.joined < end)
        })
}

/// FEE-011, D-151, D-1422: records the business's entity keys (digests only); a key already
/// recorded is kept as it is. Keys are never removed, so a later change of ROC number or card
/// still counts the old one. When the business already used its win, its keys are claimed too, so
/// a key recorded after the win still blocks another business's win.
///
/// # Errors
/// [`FreeWinError::Database`] when a statement fails.
pub async fn record_entity_keys(
    conn: &mut PgConnection,
    business: BusinessId,
    keys: &[EntityKey],
) -> Result<(), FreeWinError> {
    for key in keys {
        sqlx::query!(
            "INSERT INTO payments.entity_key (business_id, kind, digest) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
            business.0,
            key.kind().code(),
            key.digest(),
        )
        .execute(&mut *conn)
        .await
        .map_err(|_| FreeWinError::Database)?;
    }
    sqlx::query!(
        "INSERT INTO payments.free_win_claim (kind, digest, business_id)
         SELECT k.kind, k.digest, k.business_id FROM payments.entity_key k
           JOIN payments.free_win w ON w.business_id = k.business_id
          WHERE k.business_id = $1 ORDER BY k.kind, k.digest
         ON CONFLICT DO NOTHING",
        business.0,
    )
    .execute(&mut *conn)
    .await
    .map_err(|_| FreeWinError::Database)?;
    Ok(())
}

/// FEE-011, FEE-014, D-151, D-6225 (T929, CR-MONEY M01): records a saved card's Stripe
/// `fingerprint` as the business's `card-fingerprint` entity key (its keyed digest only; the value
/// is never stored or logged), through [`record_entity_keys`], in one transaction. When this
/// business already used its free first win and another business that used its own has the same
/// key, one [`SHARED_CARD_ALERT`] about this business is raised for owner review (no card data,
/// no charge, nothing undone); answers whether it was raised (or was already open).
///
/// # Errors
/// [`FreeWinError::EmptyKey`] for a blank fingerprint (nothing written);
/// [`FreeWinError::Database`] when a statement fails (nothing written).
pub async fn record_card_fingerprint(
    conn: &mut PgConnection,
    secret: &SecretString,
    business: BusinessId,
    fingerprint: &SecretString,
) -> Result<bool, FreeWinError> {
    let key = EntityKey::new(
        secret,
        EntityKind::CardFingerprint,
        fingerprint.expose_secret(),
    )?;
    let mut tx = conn.begin().await.map_err(|_| FreeWinError::Database)?;
    record_entity_keys(&mut tx, business, std::slice::from_ref(&key)).await?;
    let shared = sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM payments.free_win WHERE business_id = $1)
              AND EXISTS (SELECT 1 FROM payments.entity_key o
                            JOIN payments.free_win w ON w.business_id = o.business_id
                           WHERE o.kind = $2 AND o.digest = $3 AND o.business_id <> $1))
           AS "shared!""#,
        business.0,
        key.kind().code(),
        key.digest(),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| FreeWinError::Database)?;
    if shared {
        let subject = (BUSINESS_SUBJECT, business.0);
        raise_alert_once(&mut tx, SHARED_CARD_ALERT, Severity::Normal, subject)
            .await
            .map_err(|_| FreeWinError::Database)?;
    }
    tx.commit().await.map_err(|_| FreeWinError::Database)?;
    Ok(shared)
}

/// What [`waive_at_confirm`] needs to know about the pick being confirmed.
#[derive(Clone, Copy, Debug)]
pub struct WinCheck<'a> {
    /// The business confirming the pick.
    pub business: BusinessId,
    /// The job picked.
    pub job: Uuid,
    /// The fee fixed at the pick (FEE-005).
    pub picked: &'a PickedFee,
    /// The dates FEE-010 judges the business by.
    pub dates: &'a JoinDates,
    /// The customer's other jobs still on record (none after the 180-day contact purge, PRIV-007).
    pub same_customer_jobs: &'a [Uuid],
}

/// Who a waiver is judged for: [`WinCheck`] without the fee (FEE-010, FEE-013).
#[derive(Clone, Copy, Debug)]
pub struct Standing<'a> {
    /// The picked business.
    pub business: BusinessId,
    /// The job picked.
    pub job: Uuid,
    /// The dates FEE-010 judges the business by.
    pub dates: &'a JoinDates,
    /// The customer's other jobs still on record, as [`WinCheck::same_customer_jobs`].
    pub same_customer_jobs: &'a [Uuid],
}

impl<'a> WinCheck<'a> {
    const fn standing(&self) -> Standing<'a> {
        Standing {
            business: self.business,
            job: self.job,
            dates: self.dates,
            same_customer_jobs: self.same_customer_jobs,
        }
    }
}

/// What a charged pick's Confirm would come to now, nothing written yet.
enum Ahead {
    /// The ledger already holds this job's answer (D-1422).
    Decided(Waiver),
    /// Repeat work: $0 (FEE-013).
    Repeat,
    /// The free first win: $0 (FEE-010).
    FreeWin,
    /// The fee is due.
    Fee,
}

/// What [`waive_at_confirm`] decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiver {
    /// Nothing waived: the caller charges the fee (or records a fee-free job type).
    NotWaived,
    /// Repeat work from the same customer: a $0 entry, the free first win untouched (FEE-013).
    Repeat(Appended),
    /// The free first win: a $0 entry and the fee it waived, in cents (FEE-012).
    FreeFirstWin {
        /// The ledger entry.
        entry: Appended,
        /// The introduction fee by job size the win waived.
        waived_cents: i64,
    },
}

/// FEE-010 to FEE-013, FEE-045, D-069, D-151: decides at Confirm, before any charge, whether the
/// pick is a repeat customer or the business's free first win, and writes the $0 entry (see the
/// module docs for the order); a fee-free job type answers [`Waiver::NotWaived`] after writing
/// its own $0 entry when its stored fee row says fee-free. A repeated call for the same job
/// returns the answer the ledger already holds for it and writes nothing new, whatever else
/// changed meanwhile (D-1422).
///
/// # Errors
/// [`FreeWinError::Race`] when a shared key or this business's win was used by another Confirm
/// at the same moment, or the claim hit a deadlock or serialization failure (nothing written;
/// run the Confirm again); [`FreeWinError::Ledger`] or
/// [`FreeWinError::Database`] when a write fails.
pub async fn waive_at_confirm(
    conn: &mut PgConnection,
    secret: &SecretString,
    check: WinCheck<'_>,
) -> Result<Waiver, FreeWinError> {
    if check.picked.cents() == 0 {
        fee_free_entry(conn, secret, &check).await?;
        return Ok(Waiver::NotWaived);
    }
    match ahead(conn, &check.standing()).await? {
        Ahead::Decided(waiver) => Ok(waiver),
        Ahead::Repeat => {
            let entry = append_zero(conn, secret, EntryKind::RepeatCustomer, &check).await?;
            Ok(Waiver::Repeat(entry))
        }
        Ahead::FreeWin => use_win(conn, secret, &check).await,
        Ahead::Fee => Ok(Waiver::NotWaived),
    }
}

/// FEE-010 to FEE-013, PICK-048: whether a pick whose fixed fee is above $0 would be charged at a
/// Confirm now, by the same rule as [`waive_at_confirm`] and writing nothing: false for a free
/// first win or repeat work. The auto-confirm asks it before it charges.
///
/// # Errors
/// [`FreeWinError::Database`]: charge nothing.
pub async fn fee_due(
    conn: &mut PgConnection,
    standing: Standing<'_>,
) -> Result<bool, FreeWinError> {
    Ok(matches!(
        ahead(conn, &standing).await?,
        Ahead::Fee | Ahead::Decided(Waiver::NotWaived)
    ))
}

/// The one order both callers judge a charged pick in: the ledger's own answer, repeat work, then
/// the free first win (see the module docs).
async fn ahead(conn: &mut PgConnection, standing: &Standing<'_>) -> Result<Ahead, FreeWinError> {
    if let Some(waiver) = decided(conn, standing).await? {
        return Ok(Ahead::Decided(waiver));
    }
    if is_repeat(conn, standing).await? {
        return Ok(Ahead::Repeat);
    }
    if !in_free_win_window(standing.dates) || win_blocked(conn, standing.business).await? {
        return Ok(Ahead::Fee);
    }
    Ok(Ahead::FreeWin)
}

/// D-1422, JOB-006: the answer already in the ledger for this business and job, if any: its
/// free first win or repeat entry, or `NotWaived` for a charge or fee-free entry.
async fn decided(
    conn: &mut PgConnection,
    check: &Standing<'_>,
) -> Result<Option<Waiver>, FreeWinError> {
    let row = sqlx::query!(
        "SELECT e.id, e.kind, w.waived_cents AS \"waived_cents?\" FROM payments.ledger_entry e
           LEFT JOIN payments.free_win w ON w.ledger_entry_id = e.id
          WHERE e.business_id = $1 AND e.job_id = $2
            AND e.kind IN ('charge', 'free-first-win', 'repeat-customer', 'fee-free-job-type')
          ORDER BY e.seq LIMIT 1",
        check.business.0,
        check.job,
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| FreeWinError::Database)?;
    Ok(row.map(|r| match (r.kind.as_str(), r.waived_cents) {
        ("free-first-win", Some(waived_cents)) => Waiver::FreeFirstWin {
            entry: Appended::Already(r.id),
            waived_cents,
        },
        ("repeat-customer", _) => Waiver::Repeat(Appended::Already(r.id)),
        _ => Waiver::NotWaived,
    }))
}

/// FEE-045, D-1419, D-2623: writes the $0 `fee-free-job-type` entry of the check's business and
/// job when a stored `payments.pick_fee` row of theirs says fee-free, under the
/// `CONFIRM_FEE_ACTION` key of the job and business, which the test-only `record_fee_at_confirm`
/// shares, so either appends it once; else nothing.
async fn fee_free_entry(
    conn: &mut PgConnection,
    secret: &SecretString,
    check: &WinCheck<'_>,
) -> Result<(), FreeWinError> {
    let fee_free = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.pick_fee
           WHERE business_id = $1 AND job_id = $2 AND kind = 'fee_free') AS "found!""#,
        check.business.0,
        check.job,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| FreeWinError::Database)?;
    if fee_free {
        append_zero(conn, secret, EntryKind::FeeFreeJobType, check).await?;
    }
    Ok(())
}

/// FEE-013, D-069: the business already had a confirmed introduction (charged, free first win,
/// repeat or fee-free) on another of the customer's jobs. A charge whose pick was refunded with
/// nothing released, a `late-success`, `fraud-warning` or `charged-after-cancel` refund, was no
/// introduction and is not counted; one refunded after a release (unreachable, cancelled before
/// talking) still is (D-2623, D-3656).
async fn is_repeat(conn: &mut PgConnection, check: &Standing<'_>) -> Result<bool, FreeWinError> {
    if check.same_customer_jobs.is_empty() {
        return Ok(false);
    }
    let found = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM payments.ledger_entry e
           WHERE e.business_id = $1 AND e.job_id = ANY($2) AND e.job_id <> $3
             AND e.kind IN ('charge', 'free-first-win', 'repeat-customer', 'fee-free-job-type')
             AND NOT EXISTS (SELECT 1 FROM payments.charge_evidence v
                   JOIN payments.refund r ON r.pick_id = v.pick_id
                  WHERE e.kind = 'charge' AND v.stripe_charge_id = e.stripe_id
                    AND r.trigger IN ('late-success', 'fraud-warning', 'charged-after-cancel')))",
        check.business.0,
        check.same_customer_jobs,
        check.job,
    )
    .fetch_one(conn)
    .await
    .map_err(|_| FreeWinError::Database)?;
    Ok(found.unwrap_or(false))
}

/// FEE-011, D-1422: the business already used its win, or one of its entity keys is claimed, or
/// is shared with another business that used its win (a key recorded after that win).
async fn win_blocked(conn: &mut PgConnection, business: BusinessId) -> Result<bool, FreeWinError> {
    let taken = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM payments.free_win WHERE business_id = $1)
             OR EXISTS (SELECT 1 FROM payments.entity_key k WHERE k.business_id = $1 AND (
                  EXISTS (SELECT 1 FROM payments.free_win_claim c
                           WHERE c.kind = k.kind AND c.digest = k.digest)
               OR EXISTS (SELECT 1 FROM payments.entity_key o
                            JOIN payments.free_win w ON w.business_id = o.business_id
                           WHERE o.kind = k.kind AND o.digest = k.digest
                             AND o.business_id <> $1)))",
        business.0,
    )
    .fetch_one(conn)
    .await
    .map_err(|_| FreeWinError::Database)?;
    Ok(taken.unwrap_or(false))
}

/// D-1422: a deadlock (40P01) or serialization failure (40001) is a lost race, not a fault.
fn claim_error(err: &sqlx::Error) -> FreeWinError {
    let code = err.as_database_error().and_then(|e| e.code());
    if matches!(code.as_deref(), Some("40P01" | "40001")) {
        FreeWinError::Race
    } else {
        FreeWinError::Database
    }
}

/// FEE-011, FEE-012: in a savepoint, the $0 entry, the `free_win` row with the waived amount and
/// a claim on every key; a claim or win taken meanwhile rolls it all back as [`FreeWinError::Race`].
async fn use_win(
    conn: &mut PgConnection,
    secret: &SecretString,
    check: &WinCheck<'_>,
) -> Result<Waiver, FreeWinError> {
    let waived_cents = i64::try_from(check.picked.cents()).map_err(|_| LedgerError::Amount)?;
    let mut tx = conn.begin().await.map_err(|_| FreeWinError::Database)?;
    let entry = append_zero(&mut tx, secret, EntryKind::FreeFirstWin, check).await?;
    let (Appended::New(entry_id) | Appended::Already(entry_id)) = entry;
    let won = sqlx::query!(
        "INSERT INTO payments.free_win (business_id, job_id, ledger_entry_id, waived_cents)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        check.business.0,
        check.job,
        entry_id,
        waived_cents,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| claim_error(&e))?;
    let claims = sqlx::query!(
        "WITH mine AS (SELECT kind, digest FROM payments.entity_key WHERE business_id = $1),
              added AS (INSERT INTO payments.free_win_claim (kind, digest, business_id)
                        SELECT kind, digest, $1 FROM mine ORDER BY kind, digest
                        ON CONFLICT DO NOTHING RETURNING 1)
         SELECT (SELECT count(*) FROM mine) AS \"keys!\", (SELECT count(*) FROM added) AS \"added!\"",
        check.business.0,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| claim_error(&e))?;
    if won.rows_affected() != 1 || claims.keys != claims.added {
        tx.rollback().await.map_err(|_| FreeWinError::Database)?;
        return Err(FreeWinError::Race);
    }
    tx.commit().await.map_err(|_| FreeWinError::Database)?;
    Ok(Waiver::FreeFirstWin {
        entry,
        waived_cents,
    })
}

/// Appends the $0 entry of `kind` for the check's job and business (FEE-012, FEE-013, FEE-028,
/// FEE-045).
async fn append_zero(
    conn: &mut PgConnection,
    secret: &SecretString,
    kind: EntryKind,
    check: &WinCheck<'_>,
) -> Result<Appended, FreeWinError> {
    let action = match kind {
        EntryKind::FreeFirstWin => FREE_WIN_ACTION,
        EntryKind::FeeFreeJobType => CONFIRM_FEE_ACTION,
        _ => REPEAT_ACTION,
    };
    let (job, business) = (check.job.to_string(), check.business.0.to_string());
    let key = IdempotencyKey::derive(secret, action, &[&job, &business]);
    let entry = LedgerEntry::new(NewEntry {
        kind,
        business: Some(check.business.0),
        job: Some(check.job),
        amount_cents: 0,
        stripe_id: None,
        idempotency_key: key.as_str(),
    })?;
    Ok(ledger_append(conn, &entry).await?)
}
